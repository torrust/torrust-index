// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! PEWEI extraction, layer iteration, and convenience
//! construction for `GvGraph`.
//!
//! Extracted from `graph.rs` per ADR-M-030 Phase D.

use crate::graph::{Config, GvGraph};
use crate::handle::{GSlotPointer, VSlotPointer};
use crate::traits::{Accumulator, Coordinate, Inspectable, Proratable};

#[cfg(test)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BulkItemSnapshot {
    pub state: crate::graph::CommitState,
    pub folds_coherent: bool,
    pub queue_empty: bool,
    pub live_count: u32,
    pub hard_ceiling: Option<u32>,
    pub operating_target: Option<u32>,
}

#[cfg(test)]
thread_local! {
    pub static CAPTURE_BULK_ITEM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub static BULK_ITEM_SNAPSHOT: std::cell::Cell<Option<BulkItemSnapshot>> = const { std::cell::Cell::new(None) };
    pub static BULK_CREATION_COUNTS: std::cell::RefCell<Vec<u32>> = const { std::cell::RefCell::new(Vec::new()) };
}

impl<C: Coordinate, V: Accumulator + Inspectable, const N: u32> GvGraph<C, V, N> {
    // ── PEWEI Extraction (Phase 4, Step 3 — ADR-M-021) ───────────

    /// Extract a PEWEI snapshot: a significance-ordered, layered
    /// representation of the current G-V Tree state.
    ///
    /// Performs a breadth-first walk of the V-Tree. Each V-entry is
    /// classified by the state of its backing G-node:
    ///
    /// - **Terminal** (`GState::Terminal`) → [`Terminal`](crate::pewei::Terminal).
    /// - **Internal / Semi-internal** → [`Transition`](crate::pewei::Transition)
    ///   (DC-021-5: semi-internal nodes are transitions).
    ///
    /// V-structural nodes are pure scaffolding and are not emitted —
    /// their children are enqueued for the next BFS depth.
    ///
    /// An all-zero tree produces a single layer with one zero-intensity
    /// terminal (DC-021-4: the root V-entry always exists physically).
    ///
    /// Cost: $O(L + S)$ — every V-node visited once.
    ///
    /// # Panics
    ///
    /// Panics with `GvGraph::extract_to(): unrepresentable detached addition`
    /// when a transition's current child sum is unavailable.
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{Config, GvGraph};
    /// # let cfg = Config {
    /// #     split_threshold: 5u64,
    /// #     depth_create: 3,
    /// #     depth_evict: 6,
    /// #     budget: None,
    /// #     alpha_relax: 0.75,
    /// #     bounded_eviction: true,
    /// # };
    /// # let mut g = GvGraph::<u64, u64, 8>::new(cfg);
    /// g.observe(42, 10u64);
    /// let pewei = g.extract();
    /// assert!(pewei.layer_count() >= 1);
    /// assert!(pewei.total_energy() >= 10);
    ///
    /// // Layers are significance-ordered: iterate from dominant to fine.
    /// for layer in &pewei.layers {
    ///     for t in &layer.terminals {
    ///         assert!(t.end.contains_from(t.start, t.start));
    ///     }
    /// }
    /// ```
    #[must_use]
    pub fn extract(&self) -> crate::pewei::Pewei<C, V> {
        self.extract_to(u32::MAX)
    }

    /// Extract a depth-limited PEWEI snapshot.
    ///
    /// Only V-Tree BFS depths `0..=v_depth_limit` are visited.
    /// Layers beyond `v_depth_limit` are absent from the result.
    /// Pass `u32::MAX` for a full extraction.
    ///
    /// `total_energy()` on a depth-limited PEWEI returns only
    /// the energy of the visible layers — energy in deeper layers
    /// is simply absent from the snapshot.
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{Config, GvGraph};
    /// # let cfg = Config {
    /// #     split_threshold: 5u64,
    /// #     depth_create: 3,
    /// #     depth_evict: 6,
    /// #     budget: None,
    /// #     alpha_relax: 0.75,
    /// #     bounded_eviction: true,
    /// # };
    /// # let mut g = GvGraph::<u64, u64, 8>::new(cfg);
    /// for _ in 0..20 { g.observe(42, 10u64); }
    /// let full = g.extract();
    /// let limited = g.extract_to(0);
    /// assert!(limited.layer_count() <= full.layer_count());
    /// assert!(limited.total_energy() <= full.total_energy());
    /// assert_eq!(limited.v_depth_limit, Some(0));
    /// assert!(full.v_depth_limit.is_none());
    /// ```
    ///
    /// # Panics
    ///
    /// Panics with `GvGraph::extract_to(): unrepresentable detached addition`
    /// when a transition's current child sum is unavailable.
    #[must_use]
    pub fn extract_to(&self, v_depth_limit: u32) -> crate::pewei::Pewei<C, V> {
        self.extract_internal::<false>(v_depth_limit)
            .unwrap_or_else(|_| panic!("GvGraph::extract_to(): unrepresentable detached addition"))
            .into_image()
    }

    /// Build a scalar image and its private evidence in the same traversal.
    pub(crate) fn extract_internal<const WITH_BOUNDS: bool>(
        &self,
        v_depth_limit: u32,
    ) -> Result<crate::pewei::BoundSnapshot<C, V>, crate::pewei::ReconstructionError> {
        use std::collections::VecDeque;

        use crate::gnode::GState;
        use crate::pewei::{BoundLayer, BoundSnapshot, Layer, Pewei, Terminal};
        use crate::vnode::VKind;

        let domain_start = C::zero();
        let domain_end = C::domain_end(N);

        let Some(v_root) = self.v_root else {
            return Ok(BoundSnapshot::new(
                Pewei {
                    domain_start,
                    domain_end,
                    domain_bits: N,
                    geometry_version: 2,
                    layers: vec![],
                    v_depth_limit: None,
                },
                Vec::new(),
                WITH_BOUNDS.then(|| self.consistency_evidence.clone()),
            ));
        };

        // BFS queue: (VSlotPointer, bfs_depth).
        let mut queue = VecDeque::new();
        queue.push_back((v_root, 0u32));

        let mut layers: Vec<Layer<C, V>> = Vec::new();
        let mut bound_layers: Vec<BoundLayer<V>> = Vec::new();
        let mut truncated = false;

        while let Some((vid, bfs_depth)) = queue.pop_front() {
            let vnode = self.vnodes.get(vid.index());

            match &vnode.kind {
                VKind::Entry { gnode, .. } => {
                    let g = self.gnodes.get(gnode.index());
                    let g_depth = self.gnode_depth(*gnode);

                    // Ensure the layer exists.
                    while layers.len() <= bfs_depth as usize {
                        layers.push(Layer {
                            transitions: Vec::new(),
                            terminals: Vec::new(),
                        });
                        if WITH_BOUNDS {
                            bound_layers.push(BoundLayer {
                                transitions: Vec::new(),
                                terminals: Vec::new(),
                            });
                        }
                    }
                    let layer = &mut layers[bfs_depth as usize];

                    match g.state() {
                        GState::Terminal => {
                            if WITH_BOUNDS {
                                bound_layers[bfs_depth as usize].terminals.push(g.own_pair());
                            }
                            layer.terminals.push(Terminal {
                                start: g.lo,
                                end: g.end(N),
                                intensity: g.own_value(),
                                depth: g_depth,
                                v_depth: bfs_depth,
                            });
                        }
                        GState::SemiInternal | GState::Internal => {
                            let transition = transition_from_node::<C, V, N, WITH_BOUNDS>(&self.gnodes, g, g_depth, bfs_depth)?;
                            if WITH_BOUNDS {
                                bound_layers[bfs_depth as usize].transitions.push(g.sum_pair());
                            }
                            layer.transitions.push(transition);
                        }
                    }
                }
                VKind::Structural { children, .. } => {
                    // Gate: only enqueue children if they'd be within
                    // the depth limit.
                    if bfs_depth < v_depth_limit {
                        for i in 0..children.len() {
                            let (child_id, _intensity) = children.get(i);
                            queue.push_back((child_id, bfs_depth + 1));
                        }
                    } else if !children.is_empty() {
                        truncated = true;
                    }
                }
            }
        }

        Ok(BoundSnapshot::new(
            Pewei {
                domain_start,
                domain_end,
                domain_bits: N,
                geometry_version: 2,
                layers,
                v_depth_limit: if truncated { Some(v_depth_limit) } else { None },
            },
            bound_layers,
            WITH_BOUNDS.then(|| self.consistency_evidence.clone()),
        ))
    }

    /// Reconstruct directly from a graph-backed private bound snapshot.
    /// A snapshot is consumed within this call, so its scalar fields and radii
    /// cannot be edited or truncated independently.
    ///
    /// # Errors
    ///
    /// Returns a reconstruction error if detached geometry or arithmetic is
    /// invalid, evidence is mismatched, a nonnegative residual cannot be
    /// certified as rounding noise, or the graph has an interrupted commit.
    pub fn try_reconstruct(&self, max_layer: usize) -> Result<Vec<crate::view::Span<C, V>>, crate::pewei::ReconstructionError>
    where
        V: Proratable,
    {
        if self.commit_state != crate::graph::CommitState::Ready {
            return Err(crate::pewei::ReconstructionError::GraphNeedsRevalidation);
        }
        let depth_limit = u32::try_from(max_layer).unwrap_or(u32::MAX);
        self.extract_internal::<true>(depth_limit)?.try_reconstruct(max_layer)
    }

    /// Lazy V-Tree BFS iterator yielding `(layer_index, Node<C, V>)`.
    ///
    /// Streaming counterpart to [`extract()`](Self::extract): same
    /// traversal order, same node classification (structural V-nodes
    /// skipped), but yields [`Node`](crate::view::Node) view types
    /// without building the full owned `Pewei` snapshot.
    ///
    /// Layer index is the V-Tree BFS depth — nodes at layer 0 are
    /// the most significant. Callers can distinguish terminals from
    /// transitions via [`Node::state`](crate::view::Node::state) or
    /// [`Node::to_cell()`](crate::view::Node::to_cell).
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{Config, GvGraph};
    /// # let cfg = Config {
    /// #     split_threshold: 5u64, depth_create: 3, depth_evict: 6,
    /// #     budget: None, alpha_relax: 0.75, bounded_eviction: true,
    /// # };
    /// # let mut g = GvGraph::<u64, u64, 8>::new(cfg);
    /// # g.observe(42, 10u64);
    /// // Each yielded node covers a valid interval.
    /// let nodes: Vec<_> = g.layers().collect();
    /// assert!(!nodes.is_empty());
    /// for (layer, node) in &nodes {
    ///     assert!(node.end.contains_from(node.start, node.start));
    /// }
    /// ```
    pub fn layers(&self) -> impl Iterator<Item = (usize, crate::view::Node<C, V>)> + '_ {
        self.layers_to(usize::MAX)
    }

    /// Depth-limited lazy V-Tree BFS iterator yielding
    /// `(layer_index, Node<C, V>)`.
    ///
    /// Streaming counterpart to [`extract_to()`](Self::extract_to):
    /// the BFS respects the depth limit, avoiding wasted structural
    /// expansion below the cutoff.
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{Config, GvGraph};
    /// # let cfg = Config {
    /// #     split_threshold: 5u64, depth_create: 3, depth_evict: 6,
    /// #     budget: None, alpha_relax: 0.75, bounded_eviction: true,
    /// # };
    /// # let mut g = GvGraph::<u64, u64, 8>::new(cfg);
    /// # for _ in 0..20 { g.observe(42, 10u64); }
    /// let full: Vec<_> = g.layers().collect();
    /// let limited: Vec<_> = g.layers_to(0).collect();
    /// assert!(limited.len() <= full.len());
    /// for (layer, _) in &limited {
    ///     assert_eq!(*layer, 0);
    /// }
    /// ```
    pub fn layers_to(&self, v_depth_limit: usize) -> impl Iterator<Item = (usize, crate::view::Node<C, V>)> + '_ {
        let mut queue = std::collections::VecDeque::new();
        if let Some(v_root) = self.v_root {
            queue.push_back((v_root, 0usize));
        }
        Layers {
            graph: self,
            queue,
            v_depth_limit,
        }
    }

    /// Construct a `GvGraph` and populate it with observations from
    /// an iterator.
    ///
    /// Equivalent to:
    /// ```ignore
    /// let mut g = GvGraph::new(config);
    /// g.extend(iter);
    /// ```
    ///
    /// This replaces `FromIterator`, which would require a fictitious
    /// `Config::default()` — `Config<V>` has no sensible `Default`.
    ///
    /// # Examples
    ///
    /// ```
    /// use torrust_mudlark::{Config, GvGraph};
    /// let cfg = Config {
    ///     split_threshold: 5u64,
    ///     depth_create: 3,
    ///     depth_evict: 6,
    ///     budget: None,
    ///     alpha_relax: 0.75,
    ///     bounded_eviction: true,
    /// };
    /// let observations = vec![(10u64, 1u64), (20, 2), (30, 3)];
    /// let g = GvGraph::<u64, u64, 8>::from_observations(cfg, observations);
    /// assert_eq!(g.total_sum(), 6);
    /// ```
    #[must_use]
    pub fn from_observations<O, I>(config: Config<V>, iter: I) -> Self
    where
        O: crate::traits::Observation<V>,
        I: IntoIterator<Item = (C, O)>,
    {
        let mut graph = Self::new(config);
        graph.extend(iter);
        graph
    }
}

fn transition_from_node<C: Coordinate, V: Accumulator, const N: u32, const WITH_BOUNDS: bool>(
    gnodes: &crate::arena::Arena<crate::gnode::GNode<C, V>>,
    node: &crate::gnode::GNode<C, V>,
    depth: u32,
    v_depth: u32,
) -> Result<crate::pewei::Transition<C, V>, crate::pewei::ReconstructionError> {
    let refinement = if WITH_BOUNDS {
        let child = |id: Option<GSlotPointer>| {
            id.map_or_else(crate::traits::consistency::Tracked::zero, |id| {
                gnodes.get(id.index()).sum_pair()
            })
        };
        child(node.left)
            .checked_add(child(node.right))
            .ok_or(crate::pewei::ReconstructionError::UnrepresentableAddition)?
            .parts()
            .0
    } else {
        let child = |id: Option<GSlotPointer>| id.map_or_else(V::zero, |id| gnodes.get(id.index()).sum_value());
        V::checked_add(child(node.left), child(node.right)).ok_or(crate::pewei::ReconstructionError::UnrepresentableAddition)?
    };
    Ok(crate::pewei::Transition {
        start: node.lo,
        end: node.end(N),
        baseline: node.own_value(),
        total: node.sum_value(),
        refinement,
        depth,
        v_depth,
    })
}

/// Bulk-insert observations from an iterator
///
/// Each `(coordinate, observation)` pair is fed to
/// [`GvGraph::observe`] in order.  This is the idiomatic way to
/// populate a graph from a collection or stream of data.
/// The first inner write arms one boundary for the whole call. A later
/// refused observation, iterator failure, or iterator destructor panic after
/// an earlier commit leaves the graph interrupted. Before any inner commit,
/// a refusal leaves the graph usable. An interrupted graph is refused before
/// the iterator is converted.
///
/// After an inner commit, a failure delegated from an observation follows the
/// outer mutation boundary: earlier items are not rolled back, and the graph
/// remains interrupted.
///
/// # Examples
///
/// ```
/// # use torrust_mudlark::{Config, GvGraph};
/// # let cfg = Config {
/// #     split_threshold: 5u64, depth_create: 3, depth_evict: 6,
/// #     budget: None, alpha_relax: 0.75, bounded_eviction: true,
/// # };
/// let mut g = GvGraph::<u64, u64, 8>::new(cfg);
///
/// let data = vec![(10u64, 1u64), (20, 2), (30, 3)];
/// g.extend(data);
///
/// assert_eq!(g.total_sum(), 6);
/// ```
impl<C, V, O, const N: u32> Extend<(C, O)> for GvGraph<C, V, N>
where
    C: Coordinate,
    V: Accumulator + Inspectable,
    O: crate::traits::Observation<V>,
{
    fn extend<I: IntoIterator<Item = (C, O)>>(&mut self, iter: I) {
        let mut scope = crate::graph::MutationScope::new(self);
        {
            let iterator = iter.into_iter();
            for (coord, delta) in iterator {
                scope.observe_inner(coord, delta);
                #[cfg(test)]
                if CAPTURE_BULK_ITEM.with(std::cell::Cell::get) {
                    let g_total = scope.gnodes.get(scope.g_root.index()).sum_value();
                    let snapshot = BulkItemSnapshot {
                        state: scope.commit_state,
                        folds_coherent: scope
                            .v_root
                            .is_some_and(|root| g_total == scope.vnodes.get(root.index()).intensity_value()),
                        queue_empty: scope.violations.is_empty(),
                        live_count: scope.gnodes.count(),
                        hard_ceiling: scope
                            .committed_limits
                            .as_ref()
                            .and_then(|limits| limits.effective().map(crate::config::NodeBudget::ceiling)),
                        operating_target: scope.committed_limits.as_ref().and_then(|limits| limits.soft_target()),
                    };
                    BULK_ITEM_SNAPSHOT.with(|capture| capture.set(Some(snapshot)));
                }
            }
        }
        scope.complete();
    }
}

/// BFS iterator over V-Tree entries, yielding `(layer_index, Node)`.
///
/// Created by [`GvGraph::layers()`] / [`GvGraph::layers_to()`].
/// Structural V-nodes are traversed but not yielded — only V-Entry
/// nodes (backing G-nodes) produce output, matching `extract()`'s
/// behavior. When `v_depth_limit < usize::MAX`, structural children
/// beyond the cutoff are not enqueued.
struct Layers<'a, C: Coordinate, V: Accumulator, const N: u32> {
    graph: &'a GvGraph<C, V, N>,
    queue: std::collections::VecDeque<(VSlotPointer, usize)>,
    v_depth_limit: usize,
}

impl<C: Coordinate, V: Accumulator, const N: u32> Iterator for Layers<'_, C, V, N> {
    type Item = (usize, crate::view::Node<C, V>);

    fn next(&mut self) -> Option<Self::Item> {
        use crate::vnode::VKind;

        loop {
            let (vid, bfs_depth) = self.queue.pop_front()?;
            let vnode = self.graph.vnodes.get(vid.index());

            match &vnode.kind {
                VKind::Structural { children, .. } => {
                    if bfs_depth < self.v_depth_limit {
                        for i in 0..children.len() {
                            let (child_id, _) = children.get(i);
                            self.queue.push_back((child_id, bfs_depth + 1));
                        }
                    }
                    // Skip structural nodes — continue loop.
                }
                VKind::Entry { gnode, .. } => {
                    let g = self.graph.gnodes.get(gnode.index());
                    let g_depth = self.graph.gnode_depth(*gnode);
                    let node = crate::view::Node {
                        start: g.lo,
                        end: g.end(N),
                        own: g.own_value(),
                        sum: g.sum_value(),
                        depth: g_depth,
                        state: g.state(),
                        gnode_id: self.graph.gnode_id_from_slot(*gnode),
                        parent: g.parent.map(|parent| self.graph.gnode_id_from_slot(parent)),
                    };
                    return Some((bfs_depth, node));
                }
            }
        }
    }
}

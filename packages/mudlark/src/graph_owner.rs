// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Exclusive ownership of ready or degraded graph storage.

use crate::degraded::DegradedGraph;
use crate::graph::{CommitState, GvGraph};
use crate::traits::{Accumulator, Coordinate};

enum OwnerState<C: Coordinate, V: Accumulator, const N: u32> {
    Ready(GvGraph<C, V, N>),
    Degraded(DegradedGraph<C, V, N>),
}

/// The actual storage extracted by consuming a [`GraphOwner`].
///
/// The degraded variant has no graph-read or restoration capability.
pub enum GraphOwnership<C: Coordinate, V: Accumulator, const N: u32> {
    /// Ready graph storage, available for ordinary ready reads.
    Ready(GvGraph<C, V, N>),
    /// Retained storage without ready graph capabilities.
    Degraded(DegradedGraph<C, V, N>),
}

/// Own exactly one ready graph or degraded graph object.
///
/// Ready reads require an immutable borrow returned by [`ready`](Self::ready).
/// A degraded borrow exposes only the restricted [`DegradedGraph`] surface.
/// Mutation methods will live on this owner when the public mutation surface
/// moves; no mutable ready reference is exposed.
///
/// ```compile_fail,E0599
/// # use torrust_mudlark::{Config, GraphOwner, GvGraph};
/// # let graph = GvGraph::<u64, u64, 8>::new(Config { split_threshold: 2, depth_create: 3, depth_evict: 6, budget: None, alpha_relax: 0.75, bounded_eviction: true });
/// let mut owner = GraphOwner::new(graph);
/// let _ = owner.ready_mut();
/// ```
///
/// ```compile_fail,E0308
/// # use torrust_mudlark::{Config, GraphOwner, GvGraph};
/// # let graph = GvGraph::<u64, u64, 8>::new(Config { split_threshold: 2, depth_create: 3, depth_evict: 6, budget: None, alpha_relax: 0.75, bounded_eviction: true });
/// let mut owner = GraphOwner::new(graph);
/// let _: &mut GvGraph<u64, u64, 8> = &mut owner;
/// ```
///
/// ```compile_fail,E0277
/// # use torrust_mudlark::{Config, GraphOwner, GvGraph};
/// # let graph = GvGraph::<u64, u64, 8>::new(Config { split_threshold: 2, depth_create: 3, depth_evict: 6, budget: None, alpha_relax: 0.75, bounded_eviction: true });
/// let mut owner = GraphOwner::new(graph);
/// let _: &mut GvGraph<u64, u64, 8> = AsMut::<GvGraph<u64, u64, 8>>::as_mut(&mut owner);
/// ```
///
/// ```compile_fail,E0277
/// # use std::borrow::BorrowMut;
/// # use torrust_mudlark::{Config, GraphOwner, GvGraph};
/// # let graph = GvGraph::<u64, u64, 8>::new(Config { split_threshold: 2, depth_create: 3, depth_evict: 6, budget: None, alpha_relax: 0.75, bounded_eviction: true });
/// let mut owner = GraphOwner::new(graph);
/// let _: &mut GvGraph<u64, u64, 8> = BorrowMut::<GvGraph<u64, u64, 8>>::borrow_mut(&mut owner);
/// ```
///
/// ```compile_fail,E0502
/// # use torrust_mudlark::{Config, GraphOwner, GvGraph};
/// # let graph = GvGraph::<u64, u64, 8>::new(Config { split_threshold: 2, depth_create: 3, depth_evict: 6, budget: None, alpha_relax: 0.75, bounded_eviction: true });
/// let mut owner = GraphOwner::new(graph);
/// let ready = owner.ready().unwrap();
/// let _exclusive = &mut owner;
/// let _ = ready.total_sum();
/// ```
pub struct GraphOwner<C: Coordinate, V: Accumulator, const N: u32> {
    state: OwnerState<C, V, N>,
}

impl<C: Coordinate, V: Accumulator, const N: u32> GraphOwner<C, V, N> {
    /// Install owned graph storage, preserving an existing interruption.
    ///
    /// A legacy graph already marked interrupted enters degraded ownership;
    /// its Rust type alone cannot certify readiness.
    #[must_use]
    pub const fn new(graph: GvGraph<C, V, N>) -> Self {
        let state = match graph.commit_state {
            CommitState::Ready => OwnerState::Ready(graph),
            CommitState::Interrupted => OwnerState::Degraded(graph.degrade()),
        };
        Self { state }
    }

    /// Install an already degraded object without inspecting its storage.
    #[must_use]
    pub const fn from_degraded(degraded: DegradedGraph<C, V, N>) -> Self {
        Self {
            state: OwnerState::Degraded(degraded),
        }
    }

    /// Borrow the ready graph while this owner contains one.
    #[must_use]
    pub const fn ready(&self) -> Option<&GvGraph<C, V, N>> {
        match &self.state {
            OwnerState::Ready(graph) => Some(graph),
            OwnerState::Degraded(_) => None,
        }
    }

    /// Borrow the degraded object without graph-read capability.
    #[must_use]
    pub const fn degraded(&self) -> Option<&DegradedGraph<C, V, N>> {
        match &self.state {
            OwnerState::Ready(_) => None,
            OwnerState::Degraded(degraded) => Some(degraded),
        }
    }

    /// Consume the owner and return the variant it actually holds.
    ///
    /// This does not attempt to validate or restore an interrupted graph.
    pub fn into_inner(self) -> GraphOwnership<C, V, N> {
        match self.state {
            OwnerState::Ready(graph) => GraphOwnership::Ready(graph),
            OwnerState::Degraded(degraded) => {
                // This is the field's only production read until owner-held
                // mutation and persistence consume the retained storage.
                let cause = degraded.cause();
                GraphOwnership::Degraded(DegradedGraph::from_live(degraded.live, cause))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    //! - `interrupted_legacy_installation_does_not_publish_ready_storage` checks owner classification.

    use super::*;
    use crate::degraded::DegradationCause;
    use crate::graph::Config;

    #[test]
    fn interrupted_legacy_installation_does_not_publish_ready_storage() {
        let mut graph = GvGraph::<u64, u64, 8>::new(Config {
            split_threshold: 2,
            depth_create: 3,
            depth_evict: 6,
            budget: None,
            alpha_relax: 0.75,
            bounded_eviction: true,
        });
        graph.commit_state = CommitState::Interrupted;
        let owner = GraphOwner::new(graph);
        assert!(owner.ready().is_none());
        assert_eq!(
            owner.degraded().map(DegradedGraph::cause),
            Some(DegradationCause::Interrupted)
        );
        assert!(matches!(owner.into_inner(), GraphOwnership::Degraded(_)));
    }
}

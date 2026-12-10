// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Retained graph storage without ready graph capabilities.

use crate::graph::{CommitState, GvGraph};
use crate::traits::{Accumulator, Coordinate};

/// Why graph storage became degraded.
///
/// This tag describes the ownership transition, not the contents of the
/// retained graph or a panic payload. More causes may be added; external
/// matches must include a wildcard arm.
///
/// ```
/// # use torrust_mudlark::{Config, DegradationCause, GvGraph};
/// # let graph = GvGraph::<u64, u64, 8>::new(Config { split_threshold: 2, depth_create: 3, depth_evict: 6, budget: None, alpha_relax: 0.75, bounded_eviction: true });
/// let label = match graph.degrade().cause() {
///     DegradationCause::Requested => "requested",
///     DegradationCause::Interrupted => "interrupted",
///     _ => "other",
/// };
/// assert_eq!(label, "requested");
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum DegradationCause {
    /// A caller consumed a ready graph to relinquish graph capabilities.
    Requested,
    /// A graph was already interrupted when its storage changed owner.
    Interrupted,
}

/// Opaque ownership of graph storage that has no ready graph capabilities.
///
/// The retained storage may be incomplete or inconsistent. Its graph methods,
/// cloning, formatting and conversion to a ready graph are unavailable. The
/// fixed [`cause`](Self::cause) tag does not inspect that storage. Persistence
/// may later encode its physical records without traversing graph links.
///
/// ```compile_fail,E0599
/// # use torrust_mudlark::{Config, GvGraph};
/// # let graph = GvGraph::<u64, u64, 8>::new(Config { split_threshold: 2, depth_create: 3, depth_evict: 6, budget: None, alpha_relax: 0.75, bounded_eviction: true });
/// let degraded = graph.degrade();
/// let _ = degraded.total_sum();
/// ```
///
/// ```compile_fail,E0599
/// # use torrust_mudlark::{Config, GvGraph};
/// # let graph = GvGraph::<u64, u64, 8>::new(Config { split_threshold: 2, depth_create: 3, depth_evict: 6, budget: None, alpha_relax: 0.75, bounded_eviction: true });
/// let mut degraded = graph.degrade();
/// degraded.observe(16, 1);
/// ```
///
/// ```compile_fail,E0599
/// # use torrust_mudlark::{Config, GvGraph};
/// # let graph = GvGraph::<u64, u64, 8>::new(Config { split_threshold: 2, depth_create: 3, depth_evict: 6, budget: None, alpha_relax: 0.75, bounded_eviction: true });
/// let degraded = graph.degrade();
/// let _ = degraded.extract();
/// ```
///
/// ```compile_fail,E0599
/// # use torrust_mudlark::{Config, GvGraph};
/// # let graph = GvGraph::<u64, u64, 8>::new(Config { split_threshold: 2, depth_create: 3, depth_evict: 6, budget: None, alpha_relax: 0.75, bounded_eviction: true });
/// let degraded = graph.degrade();
/// let _ = degraded.clone();
/// ```
///
/// ```compile_fail,E0277
/// # use torrust_mudlark::{Config, GvGraph};
/// # let graph = GvGraph::<u64, u64, 8>::new(Config { split_threshold: 2, depth_create: 3, depth_evict: 6, budget: None, alpha_relax: 0.75, bounded_eviction: true });
/// let degraded = graph.degrade();
/// let _ = format!("{degraded:?}");
/// ```
///
/// ```compile_fail,E0277
/// # use torrust_mudlark::{Config, GvGraph};
/// # let graph = GvGraph::<u64, u64, 8>::new(Config { split_threshold: 2, depth_create: 3, depth_evict: 6, budget: None, alpha_relax: 0.75, bounded_eviction: true });
/// let degraded = graph.degrade();
/// let _: GvGraph<u64, u64, 8> = degraded.into();
/// ```
pub struct DegradedGraph<C: Coordinate, V: Accumulator, const N: u32> {
    /// Live physical storage for the owning mutation path and persistence.
    /// Persistence enumerates physical containers only (DC-050-2); it must
    /// not call graph methods through this field. A later inert imported
    /// representation can replace this private shape.
    pub(crate) live: GvGraph<C, V, N>,
    cause: DegradationCause,
}

impl<C: Coordinate, V: Accumulator, const N: u32> DegradedGraph<C, V, N> {
    pub(crate) const fn from_live(live: GvGraph<C, V, N>, cause: DegradationCause) -> Self {
        Self { live, cause }
    }

    /// Report the fixed cause of degraded ownership without reading graph data.
    #[must_use]
    pub const fn cause(&self) -> DegradationCause {
        self.cause
    }
}

impl<C: Coordinate, V: Accumulator, const N: u32> GvGraph<C, V, N> {
    /// Consume graph storage and relinquish its ready graph capabilities.
    ///
    /// The transition only moves storage and reads its existing commit state.
    /// An already interrupted legacy graph retains the interrupted cause.
    #[must_use]
    pub const fn degrade(self) -> DegradedGraph<C, V, N> {
        let cause = match self.commit_state {
            CommitState::Ready => DegradationCause::Requested,
            CommitState::Interrupted => DegradationCause::Interrupted,
        };
        DegradedGraph::from_live(self, cause)
    }
}

#[cfg(test)]
mod tests {
    //! - `interrupted_legacy_storage_keeps_its_cause_and_contents` checks retained classification.

    use super::*;
    use crate::graph::Config;

    #[test]
    fn interrupted_legacy_storage_keeps_its_cause_and_contents() {
        let mut graph = GvGraph::<u64, u64, 8>::new(Config {
            split_threshold: 2,
            depth_create: 3,
            depth_evict: 6,
            budget: None,
            alpha_relax: 0.75,
            bounded_eviction: true,
        });
        graph.observe(16, 3);
        let retained_count = graph.node_count;
        graph.commit_state = CommitState::Interrupted;
        let degraded = graph.degrade();
        assert_eq!(degraded.cause(), DegradationCause::Interrupted);
        assert_eq!(degraded.live.commit_state, CommitState::Interrupted);
        assert_eq!(degraded.live.node_count, retained_count);
    }
}

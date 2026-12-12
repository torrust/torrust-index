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
/// # use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
/// # use torrust_mudlark::{CheckedConfig, DegradationCause, GvGraph};
/// # let graph = GraphOwner::<u64, u64, 8>::from_checked(CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(2).unwrap(), CreationDepth::new(3), None, None).unwrap());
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
/// # use torrust_mudlark::{CheckedConfig, CreationDepth, GraphOwner, SplitThreshold};
/// # let graph = GraphOwner::<u64, u64, 8>::from_checked(CheckedConfig::new(SplitThreshold::new(2).unwrap(), CreationDepth::new(3), None, None).unwrap());
/// let degraded = graph.degrade();
/// let _ = degraded.total_sum();
/// ```
///
/// ```compile_fail,E0599
/// # use torrust_mudlark::{CheckedConfig, CreationDepth, GraphOwner, SplitThreshold};
/// # let graph = GraphOwner::<u64, u64, 8>::from_checked(CheckedConfig::new(SplitThreshold::new(2).unwrap(), CreationDepth::new(3), None, None).unwrap());
/// let mut degraded = graph.degrade();
/// degraded.observe(16, 1);
/// ```
///
/// ```compile_fail,E0599
/// # use torrust_mudlark::{CheckedConfig, CreationDepth, GraphOwner, SplitThreshold};
/// # let graph = GraphOwner::<u64, u64, 8>::from_checked(CheckedConfig::new(SplitThreshold::new(2).unwrap(), CreationDepth::new(3), None, None).unwrap());
/// let degraded = graph.degrade();
/// let _ = degraded.extract();
/// ```
///
/// ```compile_fail,E0599
/// # use torrust_mudlark::{CheckedConfig, CreationDepth, GraphOwner, SplitThreshold};
/// # let graph = GraphOwner::<u64, u64, 8>::from_checked(CheckedConfig::new(SplitThreshold::new(2).unwrap(), CreationDepth::new(3), None, None).unwrap());
/// let degraded = graph.degrade();
/// let _ = degraded.clone();
/// ```
///
/// ```compile_fail,E0277
/// # use torrust_mudlark::{CheckedConfig, CreationDepth, GraphOwner, SplitThreshold};
/// # let graph = GraphOwner::<u64, u64, 8>::from_checked(CheckedConfig::new(SplitThreshold::new(2).unwrap(), CreationDepth::new(3), None, None).unwrap());
/// let degraded = graph.degrade();
/// let _ = format!("{degraded:?}");
/// ```
///
/// ```compile_fail,E0277
/// # use torrust_mudlark::{CheckedConfig, CreationDepth, GraphOwner, SplitThreshold};
/// # let graph = GraphOwner::<u64, u64, 8>::from_checked(CheckedConfig::new(SplitThreshold::new(2).unwrap(), CreationDepth::new(3), None, None).unwrap());
/// let degraded = graph.degrade();
/// let _: torrust_mudlark::GvGraph<u64, u64, 8> = degraded.into();
/// ```
pub struct DegradedGraph<C: Coordinate, V: Accumulator, const N: u32> {
    storage: DegradedStorage<C, V, N>,
    cause: DegradationCause,
}

struct DegradedStorage<C: Coordinate, V: Accumulator, const N: u32> {
    // Exactly one field is present. The private constructors establish this;
    // byte operations report Internal if an impossible pair is observed.
    live: Option<GvGraph<C, V, N>>,
    #[cfg(test)]
    imported: Option<crate::persistence::ValidatedSections>,
}

#[cfg(test)]
pub enum CodecStorageRef<'a, C: Coordinate, V: Accumulator, const N: u32> {
    Live(&'a GvGraph<C, V, N>),
    Imported(&'a crate::persistence::ValidatedSections),
}

impl<C: Coordinate, V: Accumulator, const N: u32> DegradedGraph<C, V, N> {
    pub(crate) const fn from_live(live: GvGraph<C, V, N>, cause: DegradationCause) -> Self {
        Self {
            storage: DegradedStorage {
                live: Some(live),
                #[cfg(test)]
                imported: None,
            },
            cause,
        }
    }

    /// Move either representation without interpreting its retained contents.
    /// Until byte operations and owner mutation consume the fields, this is
    /// also the production read of live storage needed by the library build.
    pub(crate) fn move_storage(self) -> Self {
        let storage = DegradedStorage {
            live: self.storage.live,
            #[cfg(test)]
            imported: self.storage.imported,
        };
        Self {
            storage,
            cause: self.cause,
        }
    }

    /// Install matching validated bytes without constructing a navigable graph.
    #[cfg(test)]
    pub(crate) fn from_validated_sections(
        sections: crate::persistence::ValidatedSections,
        cause: DegradationCause,
    ) -> Result<Self, crate::persistence::CodecError> {
        sections.ensure_type::<C, V, N>()?;
        Ok(Self {
            storage: DegradedStorage {
                live: None,
                imported: Some(sections),
            },
            cause,
        })
    }

    /// Borrow live retained storage only when this is the live representation.
    /// Persistence enumerates its physical containers; it calls no graph method.
    pub(crate) const fn live_storage(&self) -> Option<&GvGraph<C, V, N>> {
        self.storage.live.as_ref()
    }

    /// Borrow live retained storage only for an active owning mutation scope.
    pub(crate) const fn live_storage_mut(&mut self) -> Option<&mut GvGraph<C, V, N>> {
        self.storage.live.as_mut()
    }

    /// Take live storage after an owning mutation has completed.
    pub(crate) const fn take_live_storage(&mut self) -> Option<GvGraph<C, V, N>> {
        self.storage.live.take()
    }

    #[cfg(test)]
    pub(crate) const fn imported_sections(&self) -> Option<&crate::persistence::ValidatedSections> {
        self.storage.imported.as_ref()
    }

    /// Create an impossible storage pair for the private codec refusal test.
    #[cfg(test)]
    pub(crate) fn pair_storage_for_test(&mut self, sections: crate::persistence::ValidatedSections) {
        self.storage.imported = Some(sections);
    }

    #[cfg(test)]
    pub(crate) const fn codec_storage(&self) -> Result<CodecStorageRef<'_, C, V, N>, crate::persistence::CodecError> {
        match (&self.storage.live, &self.storage.imported) {
            (Some(live), None) => Ok(CodecStorageRef::Live(live)),
            (None, Some(imported)) => Ok(CodecStorageRef::Imported(imported)),
            _ => Err(crate::persistence::CodecError::Internal),
        }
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
    //! - `interrupted_storage_keeps_its_cause_and_contents` checks retained classification.
    //! - `impossible_storage_shape_is_internal` checks the exclusive representation boundary.

    use super::*;
    fn checked_graph() -> GvGraph<u64, u64, 8> {
        let checked = crate::config::CheckedConfig::new(
            crate::config::SplitThreshold::new(2).expect("positive threshold"),
            crate::config::CreationDepth::new(3),
            None,
            None,
        )
        .expect("checked configuration");
        GvGraph::new_with_checked_limits(checked)
    }

    #[test]
    fn interrupted_storage_keeps_its_cause_and_contents() {
        let mut graph = checked_graph();
        graph.observe(16, 3);
        let retained_count = graph.node_count;
        graph.commit_state = CommitState::Interrupted;
        let degraded = graph.degrade();
        assert_eq!(degraded.cause(), DegradationCause::Interrupted);
        let live = degraded.live_storage().unwrap();
        assert_eq!(live.commit_state, CommitState::Interrupted);
        assert_eq!(live.node_count, retained_count);
    }

    #[test]
    fn impossible_storage_shape_is_internal() {
        let graph = checked_graph();
        let mut degraded = graph.degrade();
        let CodecStorageRef::Live(live) = degraded.codec_storage().unwrap() else {
            panic!("live storage lost its representation");
        };
        assert!(live.gnodes.slot_len() > 0);
        degraded.storage.live = None;
        assert!(
            matches!(degraded.codec_storage(), Err(crate::persistence::CodecError::Internal)),
            "missing storage did not report an internal codec error"
        );
    }
}

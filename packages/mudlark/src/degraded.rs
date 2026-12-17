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
/// fixed [`cause`](Self::cause) tag does not inspect that storage. The bounded
/// byte operations retain physical records without traversing graph links;
/// decoding returns another degraded object and does not restore readiness.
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
    imported: Option<Box<crate::persistence::ValidatedSections>>,
}

pub enum CodecStorageRef<'a, C: Coordinate, V: Accumulator, const N: u32> {
    Live(&'a GvGraph<C, V, N>),
    Imported(&'a crate::persistence::ValidatedSections),
}

impl<C: Coordinate, V: Accumulator, const N: u32> DegradedGraph<C, V, N> {
    /// Encode retained physical storage within explicit resource allowances.
    ///
    /// Imported bytes are validated and re-encoded as supported records. This
    /// operation reads no graph contents through a navigable graph method.
    /// Recoverable allocation failures are errors; process or allocator aborts
    /// remain outside the return contract.
    ///
    /// # Errors
    ///
    /// Returns [`CodecError`](crate::CodecError) for an unsupported scalar
    /// encoding, unavailable resource allowance, invalid retained wire record
    /// or internal encoding failure. The borrowed object is unchanged.
    pub fn encode_bytes(&self, limits: crate::CodecLimits) -> Result<Vec<u8>, crate::CodecError> {
        crate::persistence::encode_archive(self, limits)
    }

    /// Validate an archive and retain it as inert degraded storage.
    ///
    /// This operation accepts either stored contour shape regardless of the
    /// importing build's contour feature. It never restores a ready graph.
    /// Recoverable allocation failures are errors; process or allocator aborts
    /// remain outside the return contract.
    ///
    /// # Errors
    ///
    /// Returns [`CodecError`](crate::CodecError) for unsupported version,
    /// schema or scalar encoding, malformed or truncated input, resource
    /// refusal, or a requested graph type that disagrees with stored types.
    pub fn decode_bytes(bytes: &[u8], limits: crate::CodecLimits) -> Result<Self, crate::CodecError> {
        let (cause, sections) = crate::persistence::decode_archive_typed::<C, V, N>(bytes, limits)?;
        Self::from_validated_sections(sections, cause)
    }

    pub(crate) const fn from_live(live: GvGraph<C, V, N>, cause: DegradationCause) -> Self {
        Self {
            storage: DegradedStorage {
                live: Some(live),
                imported: None,
            },
            cause,
        }
    }

    /// Move either representation without interpreting its retained contents.
    pub(crate) fn move_storage(self) -> Self {
        let storage = DegradedStorage {
            live: self.storage.live,
            imported: self.storage.imported,
        };
        Self {
            storage,
            cause: self.cause,
        }
    }

    /// Install matching validated bytes without constructing a navigable graph.
    pub(crate) fn from_validated_sections(
        sections: crate::persistence::ValidatedSections,
        cause: DegradationCause,
    ) -> Result<Self, crate::persistence::CodecError> {
        sections.ensure_type::<C, V, N>()?;
        Ok(Self {
            storage: DegradedStorage {
                live: None,
                imported: Some(Box::new(sections)),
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
    pub(crate) fn imported_sections(&self) -> Option<&crate::persistence::ValidatedSections> {
        self.storage.imported.as_deref()
    }

    /// Create an impossible storage pair for the private codec refusal test.
    #[cfg(test)]
    pub(crate) fn pair_storage_for_test(&mut self, sections: crate::persistence::ValidatedSections) {
        self.storage.imported = Some(Box::new(sections));
    }

    pub(crate) fn codec_storage(&self) -> Result<CodecStorageRef<'_, C, V, N>, crate::persistence::CodecError> {
        match (&self.storage.live, self.storage.imported.as_deref()) {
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

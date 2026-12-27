// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

/// Invalid geometry in a detached Mudlark image.
///
/// # Examples
///
/// ```
/// use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
/// use torrust_mudlark::{CheckedConfig, GeometryError, GvGraph};
/// let graph = GraphOwner::<u8, u64, 8>::from_checked(CheckedConfig::<u8, u64, 8>::new(SplitThreshold::new(5).unwrap(), CreationDepth::new(3), None, None).unwrap());
/// let mut image = graph.ready().unwrap().extract();
/// image.geometry_version = 1;
/// let error: GeometryError = image.assess_validity().accept_valid_or_indeterminate().unwrap_err();
/// assert!(error.to_string().contains("version"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeometryError {
    message: String,
}

impl GeometryError {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self { message: message.into() }
    }
}

impl std::fmt::Display for GeometryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for GeometryError {}

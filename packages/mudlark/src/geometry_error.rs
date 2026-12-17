// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

/// Invalid geometry in a detached Mudlark image.
///
/// # Examples
///
/// ```
/// use torrust_mudlark::{Config, GeometryError, GvGraph};
/// let graph = GvGraph::<u8, u64, 8>::new(Config {
///     split_threshold: 5, depth_create: 3, depth_evict: 6,
///     budget: None, alpha_relax: 0.75, bounded_eviction: true,
/// });
/// let mut image = graph.extract();
/// image.geometry_version = 1;
/// let error: GeometryError = image.validate().unwrap_err();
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

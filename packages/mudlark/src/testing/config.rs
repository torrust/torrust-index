// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Checked configurations for replayable observation plans.

use crate::config::{AddressableCapacity, CheckedConfig, CreationDepth, NodeBudget, SplitThreshold};
use crate::traits::{Accumulator, Coordinate};

/// Build a checked testing configuration from a threshold, creation depth and optional hard ceiling.
///
/// # Panics
///
/// Panics if the supplied geometry or threshold is invalid, or the ceiling is not addressable.
fn checked<C: Coordinate, V: Accumulator, const N: u32>(threshold: V, depth: u32, hard: Option<u64>) -> CheckedConfig<C, V, N> {
    let budget = hard.map(|requested| {
        NodeBudget::explicit(requested, AddressableCapacity::for_graph::<C, V>())
            .expect("testing ceiling is addressable")
            .budget()
    });
    CheckedConfig::new(
        SplitThreshold::new(threshold).expect("testing threshold is positive"),
        CreationDepth::new(depth),
        budget,
        None,
    )
    .expect("testing geometry is valid")
}

/// Standard unsigned configuration with threshold five and creation depth three.
#[must_use]
pub fn default_config<C: Coordinate, const N: u32>() -> CheckedConfig<C, u64, N> {
    checked(5, 3, None)
}

/// Standard unsigned configuration with an explicit hard ceiling.
#[must_use]
pub fn budget_config<C: Coordinate, const N: u32>(hard: usize) -> CheckedConfig<C, u64, N> {
    checked(5, 3, Some(hard.try_into().expect("testing ceiling fits u64")))
}

/// A small hard ceiling for pressure workloads.
#[must_use]
pub fn tight_budget_config<C: Coordinate, const N: u32>() -> CheckedConfig<C, u64, N> {
    checked(5, 3, Some(82))
}

/// Budgeted configuration with the standard threshold and creation depth.
#[must_use]
pub fn small_buffer_config<C: Coordinate, const N: u32>(hard: usize) -> CheckedConfig<C, u64, N> {
    budget_config(hard)
}

/// Configuration that keeps small observations at the root.
#[must_use]
pub fn no_split_config<C: Coordinate, const N: u32>() -> CheckedConfig<C, u64, N> {
    checked(100, 3, None)
}

/// Low threshold and deeper creation for structural workloads.
#[must_use]
pub fn low_threshold_config<C: Coordinate, const N: u32>() -> CheckedConfig<C, u64, N> {
    checked(2, 4, None)
}

/// Medium threshold and deeper creation for cascade workloads.
#[must_use]
pub fn cascade_config<C: Coordinate, const N: u32>() -> CheckedConfig<C, u64, N> {
    checked(3, 4, None)
}

/// Deep creation for structural workloads.
#[must_use]
pub fn deep_config<C: Coordinate, const N: u32>() -> CheckedConfig<C, u64, N> {
    checked(2, 5, None)
}

/// Aggressive splitting for structural workloads.
#[must_use]
pub fn aggressive_config<C: Coordinate, const N: u32>() -> CheckedConfig<C, u64, N> {
    checked(1, 5, None)
}

/// Shallow creation with a wider split threshold.
#[must_use]
pub fn wide_shallow_config<C: Coordinate, const N: u32>() -> CheckedConfig<C, u64, N> {
    checked(10, 2, None)
}

/// Worked-example configuration.
#[must_use]
pub fn worked_example_config<C: Coordinate, const N: u32>() -> CheckedConfig<C, u64, N> {
    default_config()
}

/// Configuration for decay workloads.
#[must_use]
pub fn decay_config<C: Coordinate, const N: u32>() -> CheckedConfig<C, u64, N> {
    default_config()
}

/// Configuration for a range tree with immediate splitting.
#[must_use]
pub fn range_tree_config<C: Coordinate, const N: u32>() -> CheckedConfig<C, u64, N> {
    checked(1, 3, None)
}

/// Configuration for contour range workloads.
#[must_use]
pub fn contour_range_config<C: Coordinate, const N: u32>() -> CheckedConfig<C, u64, N> {
    checked(2, 3, None)
}

/// Configuration for eviction topology workloads.
#[must_use]
pub fn evictable_config<C: Coordinate, const N: u32>() -> CheckedConfig<C, u64, N> {
    default_config()
}

/// Standard binary64 configuration.
#[must_use]
pub fn f64_default_config<C: Coordinate, const N: u32>() -> CheckedConfig<C, f64, N> {
    checked(5.0, 3, None)
}

/// Deep binary64 configuration.
#[must_use]
pub fn f64_deep_config<C: Coordinate, const N: u32>() -> CheckedConfig<C, f64, N> {
    checked(5.0, 8, None)
}

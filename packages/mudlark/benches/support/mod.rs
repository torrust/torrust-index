// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Checked construction shared by benchmark workloads.

use torrust_mudlark::{
    Accumulator, AddressableCapacity, CheckedConfig, Coordinate, CreationDepth, GraphOwner, NodeBudget, SplitThreshold,
};

pub fn owner<C: Coordinate, V: Accumulator, const N: u32>(threshold: V, depth: u32, hard: Option<u64>) -> GraphOwner<C, V, N> {
    let explicit = hard.map(|requested| {
        NodeBudget::explicit(requested, AddressableCapacity::for_graph::<C, V>())
            .expect("valid benchmark ceiling")
            .budget()
    });
    let config = CheckedConfig::new(
        SplitThreshold::new(threshold).expect("positive benchmark threshold"),
        CreationDepth::new(depth),
        explicit,
        None,
    )
    .expect("valid benchmark configuration");
    GraphOwner::from_checked(config)
}

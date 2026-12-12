// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! The checked ceiling is bounded by the addressable graph capacity.
//!
//! # Test index
//!
//! | Test | Focus |
//! |------|-------|
//! | [`explicit_ceiling_clamps_to_addressable_capacity`] | a wide explicit request is reported and stored at the responsible bound |

use torrust_mudlark::{AddressableCapacity, CheckedConfig, CreationDepth, GraphOwner, NodeBudget, SplitThreshold};

#[test]
fn explicit_ceiling_clamps_to_addressable_capacity() {
    let capacity = AddressableCapacity::for_graph::<u64, u64>();
    let clamp = NodeBudget::explicit(u64::MAX, capacity).unwrap();
    assert!(clamp.clamped());
    assert_eq!(clamp.responsible_bound(), capacity.maximum_ceiling());
    assert_eq!(clamp.budget().ceiling(), clamp.responsible_bound());

    let config = CheckedConfig::<u64, u64, 8>::new(
        SplitThreshold::new(1).unwrap(),
        CreationDepth::new(1),
        Some(clamp.budget()),
        None,
    )
    .unwrap();
    let owner = GraphOwner::from_checked(config);
    assert_eq!(owner.ready_limits().unwrap().effective, Some(clamp.budget()));
}

// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Conservation across repeated observations and current-terminal maintenance.
//!
//! | Test | Focus |
//! | --- | --- |
//! | `hotspot_maintenance_conserves_total` | a hotspot retains its total under a bounded population |
//! | `adversarial_maintenance_conserves_total` | alternating and central observations retain their total |

use torrust_mudlark::invariants::assert_invariants;
use torrust_mudlark::testing::Plan;
use torrust_mudlark::{AddressableCapacity, CheckedConfig, CreationDepth, GraphOwner, NodeBudget, PolicyLimit, SplitThreshold};

fn owner<const N: u32>(policy: u32) -> GraphOwner<u64, u64, N> {
    let capacity = AddressableCapacity::for_graph::<u64, u64>();
    let hard = NodeBudget::explicit(101, capacity).unwrap().budget();
    let config = CheckedConfig::new(
        SplitThreshold::new(5).unwrap(),
        CreationDepth::new(3),
        Some(hard),
        Some(PolicyLimit::new(policy).unwrap()),
    )
    .unwrap();
    GraphOwner::from_checked(config)
}

fn assert_conservation<const N: u32>(plan: &Plan<u64, u64>, policy: u32) {
    let mut graph_owner = owner::<N>(policy);
    let mut observed = 0_u64;
    for &(coord, delta) in &plan.observations {
        graph_owner.observe(coord, delta).unwrap();
        observed += delta;
        let graph = graph_owner.ready().unwrap();
        assert_eq!(graph.total_sum(), observed);
        assert_invariants(graph);
    }
    let limits = graph_owner.ready_limits().unwrap();
    assert!(limits.live_count <= limits.target.unwrap());
}

#[test]
fn hotspot_maintenance_conserves_total() {
    assert_conservation::<8>(&Plan::new().hotspot(42, 6, 60), 24);
}

#[test]
fn adversarial_maintenance_conserves_total() {
    assert_conservation::<16>(
        &Plan::new().adversarial_zigzag(0, 65535, 6, 10, 200).hotspot(32768, 100, 50),
        24,
    );
}

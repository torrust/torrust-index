// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Public size and conservation workloads under committed hard ceilings.
//!
//! | Test | Focus |
//! | --- | --- |
//! | `no_limit_keeps_the_root` | absent limits leave the initial graph ready |
//! | `sweep_stays_within_target` | sustained spread stays below the operating target |
//! | `small_ceiling_stays_within_target` | the minimum useful ceiling admits bounded growth |
//! | `hotspot_stays_within_target` | repeated observations at one point |
//! | `adversarial_zigzag_stays_within_target` | alternating distant points |
//! | `left_deep_stays_within_target` | a leftmost chain |
//! | `right_deep_stays_within_target` | a rightmost chain |
//! | `skewed_load_stays_within_target` | skewed intensity |
//! | `burst_stays_within_target` | spread followed by a hotspot |
//! | `random_spray_stays_within_target` | dispersed coordinates |
//! | `oscillating_hotspot_stays_within_target` | alternating hotspots |
//! | `growth_pressure_stays_within_target` | a multi-phase load |
//! | `wide_ceiling_stays_within_target` | a larger hard ceiling |
//! | `empty_plan_stays_ready` | zero observations retain one root |
//! | `budget_plan_serializes_correctly` | plan serialization is independent of limits |

use torrust_mudlark::invariants::assert_invariants;
use torrust_mudlark::testing::{
    Plan, plan_adversarial, plan_budget_burst, plan_growth_pressure_relax, plan_left_deep, plan_right_deep,
};
use torrust_mudlark::{AddressableCapacity, CheckedConfig, CreationDepth, GraphOwner, NodeBudget, SplitThreshold};

mod support;

fn owner(hard_ceiling: Option<u64>) -> GraphOwner<u64, u64, 8> {
    let capacity = AddressableCapacity::for_graph::<u64, u64>();
    let hard = hard_ceiling.map(|ceiling| NodeBudget::explicit(ceiling, capacity).unwrap().budget());
    let config = CheckedConfig::new(SplitThreshold::new(5).unwrap(), CreationDepth::new(3), hard, None).unwrap();
    GraphOwner::from_checked(config)
}

fn run_workload(plan: &Plan<u64, u64>, hard_ceiling: Option<u64>) {
    let _trace = support::init_tracing();
    let mut graph_owner = owner(hard_ceiling);
    let mut observed = 0_u64;
    for &(coordinate, delta) in &plan.observations {
        graph_owner.observe(coordinate, delta).unwrap();
        observed += delta;
        let graph = graph_owner.ready().expect("completed observation retains ready ownership");
        assert_eq!(graph.total_sum(), observed, "observations conserve the stored total");
        assert_invariants(graph);
        let limits = graph_owner.ready_limits().expect("checked graph has a committed snapshot");
        if let Some(target) = limits.target {
            assert!(limits.live_count <= target, "ready population exceeds its operating target");
        }
        if let Some(ceiling) = limits.effective {
            assert!(
                limits.live_count <= ceiling.ceiling(),
                "live population exceeds its hard ceiling"
            );
        }
    }
    assert!(graph_owner.ready().is_some());
}

macro_rules! workload {
    ($name:ident, $ceiling:expr, $plan:expr) => {
        #[test]
        fn $name() {
            run_workload(&$plan, $ceiling);
        }
    };
}

workload!(sweep_stays_within_target, Some(101), Plan::new().sweep(256, 1000));
workload!(small_ceiling_stays_within_target, Some(11), Plan::new().sweep(256, 500));
workload!(hotspot_stays_within_target, Some(101), Plan::new().hotspot(0, 10, 500));
workload!(adversarial_zigzag_stays_within_target, Some(101), plan_adversarial(256, 500));
workload!(left_deep_stays_within_target, Some(101), plan_left_deep(6, 500));
workload!(right_deep_stays_within_target, Some(101), plan_right_deep(256, 6, 500));
workload!(skewed_load_stays_within_target, Some(101), Plan::new().skewed(256, 500));
workload!(burst_stays_within_target, Some(101), plan_budget_burst(256, 80, 50));
workload!(
    random_spray_stays_within_target,
    Some(101),
    Plan::new().random_spray(42, 256, 6, 500)
);
workload!(
    oscillating_hotspot_stays_within_target,
    Some(101),
    Plan::new().oscillating_hotspot(0, 255, 10, 50, 8)
);
workload!(
    growth_pressure_stays_within_target,
    Some(101),
    plan_growth_pressure_relax(256, 100)
);
workload!(wide_ceiling_stays_within_target, Some(201), Plan::new().sweep(256, 1000));

#[test]
fn no_limit_keeps_the_root() {
    let graph_owner = owner(None);
    let graph = graph_owner.ready().unwrap();
    assert_eq!(graph.node_count(), 1);
    assert_eq!(graph.total_sum(), 0);
    assert_eq!(graph_owner.ready_limits().unwrap().target, None);
    assert_invariants(graph);
}

#[test]
fn empty_plan_stays_ready() {
    run_workload(&Plan::new(), Some(101));
    let graph_owner = owner(Some(101));
    assert_eq!(graph_owner.ready().unwrap().node_count(), 1);
}

#[test]
#[cfg(feature = "serde")]
fn budget_plan_serializes_correctly() {
    let plan: Plan<u64, u64> = Plan::new().sweep(256, 500);
    let json = support::to_json(&plan);
    let restored = support::from_json(&json);
    assert_eq!(plan, restored);
}

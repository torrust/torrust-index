// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Diagnostic plan replay through owned mutation.

#![allow(clippy::print_stderr)]

#[cfg(feature = "dynamic-contour-tracking")]
use std::fmt::Display;

#[cfg(feature = "dynamic-contour-tracking")]
use super::plan::Plan;
#[cfg(not(feature = "dynamic-contour-tracking"))]
use super::plan::Plan;
#[cfg(feature = "dynamic-contour-tracking")]
use crate::config::CheckedConfig;
#[cfg(not(feature = "dynamic-contour-tracking"))]
use crate::config::CheckedConfig;
#[cfg(feature = "dynamic-contour-tracking")]
use crate::graph::GvGraph;
#[cfg(not(feature = "dynamic-contour-tracking"))]
use crate::graph::GvGraph;
#[cfg(feature = "dynamic-contour-tracking")]
use crate::graph_owner::GraphOwner;
#[cfg(not(feature = "dynamic-contour-tracking"))]
use crate::graph_owner::GraphOwner;
#[cfg(feature = "dynamic-contour-tracking")]
use crate::invariants::{InvariantReport, check_all_invariants};
#[cfg(not(feature = "dynamic-contour-tracking"))]
use crate::invariants::{InvariantReport, check_all_invariants};
#[cfg(feature = "dynamic-contour-tracking")]
use crate::traits::{Accumulator, Coordinate, Inspectable};
#[cfg(not(feature = "dynamic-contour-tracking"))]
use crate::traits::{Accumulator, Coordinate, Inspectable};

/// Invariant reports keyed by the completed observation count.
pub type SoftErrors = Vec<(usize, InvariantReport)>;

/// Replay a plan through owned mutation and return only completed ready storage.
///
/// # Panics
///
/// Panics if an observation refuses or interrupts the owner.
#[must_use]
pub fn run<C, V, const N: u32>(config: CheckedConfig<C, V, N>, plan: &Plan<C, V>) -> GvGraph<C, V, N>
where
    C: Coordinate,
    V: Accumulator + Inspectable,
{
    let mut owner = GraphOwner::from_checked(config);
    for &(coord, delta) in &plan.observations {
        owner
            .observe(coord, delta)
            .unwrap_or_else(|failure| panic!("plan observation refused: {failure:?}"));
    }
    owner.ready().expect("successful replay retains ready storage").clone()
}

/// Replay a plan and assert graph invariants at each selected completed boundary.
///
/// # Panics
///
/// Panics if an observation refuses, the owner degrades or an invariant fails.
#[must_use]
pub fn run_checked<C, V, const N: u32>(config: CheckedConfig<C, V, N>, plan: &Plan<C, V>, check_every: usize) -> GvGraph<C, V, N>
where
    C: Coordinate,
    V: Accumulator + Inspectable,
{
    let mut owner = GraphOwner::from_checked(config);
    let interval = check_every.max(1);
    for (index, &(coord, delta)) in plan.observations.iter().enumerate() {
        owner
            .observe(coord, delta)
            .unwrap_or_else(|failure| panic!("plan observation refused: {failure:?}"));
        if (index + 1) % interval == 0 {
            crate::invariants::assert_invariants(owner.ready().expect("successful observation retains ready storage"));
        }
    }
    owner.ready().expect("successful replay retains ready storage").clone()
}

/// Replay a plan and collect invariant violations without panicking on them.
///
/// # Panics
///
/// Panics if an observation refuses or interrupts the owner.
#[must_use]
pub fn run_soft_checked<C, V, const N: u32>(
    config: CheckedConfig<C, V, N>,
    plan: &Plan<C, V>,
    check_every: usize,
) -> (GvGraph<C, V, N>, SoftErrors)
where
    C: Coordinate,
    V: Accumulator + Inspectable,
{
    let mut owner = GraphOwner::from_checked(config);
    let interval = check_every.max(1);
    let mut reports = Vec::new();
    for (index, &(coord, delta)) in plan.observations.iter().enumerate() {
        owner
            .observe(coord, delta)
            .unwrap_or_else(|failure| panic!("plan observation refused: {failure:?}"));
        if (index + 1) % interval == 0 {
            let report = check_all_invariants(owner.ready().expect("successful observation retains ready storage"));
            if !report.violations.is_empty() {
                reports.push((index + 1, report));
            }
        }
    }
    (
        owner.ready().expect("successful replay retains ready storage").clone(),
        reports,
    )
}

/// Replay a plan and assert a hard count bound after every completed observation.
///
/// # Panics
///
/// Panics if an observation refuses, the owner degrades, the bound is crossed or an invariant fails.
#[must_use]
pub fn run_budget_checked<C, V, const N: u32>(
    config: CheckedConfig<C, V, N>,
    plan: &Plan<C, V>,
    hard: usize,
    check_every: usize,
) -> GvGraph<C, V, N>
where
    C: Coordinate,
    V: Accumulator + Inspectable,
{
    let mut owner = GraphOwner::from_checked(config);
    let interval = check_every.max(1);
    for (index, &(coord, delta)) in plan.observations.iter().enumerate() {
        owner
            .observe(coord, delta)
            .unwrap_or_else(|failure| panic!("plan observation refused: {failure:?}"));
        let graph = owner.ready().expect("successful observation retains ready storage");
        assert!(
            graph.node_count() as usize <= hard,
            "hard ceiling crossed at observation {index}"
        );
        if (index + 1) % interval == 0 {
            crate::invariants::assert_invariants(graph);
        }
    }
    owner.ready().expect("successful replay retains ready storage").clone()
}

#[cfg(feature = "dynamic-contour-tracking")]
fn print_indeterminate(report: &InvariantReport) {
    for finding in &report.assessments {
        match &finding.outcome {
            crate::ConsistencyOutcome::Indeterminate(_) => eprintln!("{finding:?}"),
            crate::ConsistencyOutcome::Equal | crate::ConsistencyOutcome::WithinBound | crate::ConsistencyOutcome::Mismatch => {}
        }
    }
}

/// Apply a plan through owned mutation, checking each completed boundary.
///
/// The hard ceiling is checked separately from the graph's own admission and
/// maintenance, so a failed assertion names the observation that crossed it.
///
/// # Panics
///
/// Panics if an observation refuses, the owner degrades, an invariant fails,
/// or the completed node count exceeds `budget`.
#[cfg(feature = "dynamic-contour-tracking")]
#[must_use]
pub fn run_diagnostic_budgeted<C, V, const N: u32>(
    config: CheckedConfig<C, V, N>,
    plan: &Plan<C, V>,
    budget: usize,
    label: &str,
) -> GvGraph<C, V, N>
where
    C: Coordinate + Display,
    V: Accumulator + Inspectable + Display,
{
    use crate::invariants::{dump_gtree, dump_plateaus};

    let mut owner = GraphOwner::from_checked(config);
    for (index, &(coord, delta)) in plan.observations.iter().enumerate() {
        let before = owner.ready().expect("diagnostic graph remains ready");
        let pre_gtree = dump_gtree::<C, V, N>(before);
        let pre_plateaus = dump_plateaus::<C, V, N>(before);
        owner
            .observe(coord, delta)
            .unwrap_or_else(|failure| panic!("[{label}] observation #{index} refused: {failure:?}"));
        let graph = owner.ready().expect("successful observation leaves a ready graph");
        let errors = check_all_invariants(graph);
        print_indeterminate(&errors);
        if !errors.violations.is_empty() {
            let post_gtree = dump_gtree::<C, V, N>(graph);
            let post_plateaus = dump_plateaus::<C, V, N>(graph);
            eprintln!("\n── BEFORE ──\n{pre_gtree}\n{pre_plateaus}");
            eprintln!("\n── AFTER ──\n{post_gtree}\n{post_plateaus}");
            panic!(
                "[{label}] invariant violated after observation #{index}: {:?}",
                errors.violations
            );
        }
        assert!(
            graph.node_count() as usize <= budget,
            "[{label}] hard ceiling exceeded after observation #{index}: {} > {budget}",
            graph.node_count()
        );
    }
    owner.ready().expect("completed diagnostic graph remains ready").clone()
}

// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

// ── Plan Runners ────────────────────────────────────────────────
//
//  Each runner applies a `Plan` to a fresh `GvGraph`, optionally
//  checking invariants or budget constraints at a configurable
//  interval.

#![allow(clippy::print_stderr)]

use std::fmt::Display;

use super::plan::Plan;
use crate::graph::{Config, GvGraph};
use crate::invariants::{InvariantReport, assert_invariants, check_all_invariants};
use crate::traits::{Accumulator, Coordinate, Inspectable};

/// Invariant violations keyed by 1-based observation step.
pub type SoftErrors = Vec<(usize, InvariantReport)>;

fn print_indeterminate(report: &InvariantReport) {
    for finding in &report.assessments {
        match &finding.outcome {
            crate::ConsistencyOutcome::Indeterminate(_) => eprintln!("{finding:?}"),
            crate::ConsistencyOutcome::Equal | crate::ConsistencyOutcome::WithinBound | crate::ConsistencyOutcome::Mismatch => {}
        }
    }
}

// ── Unchecked run ───────────────────────────────────────────────

/// Apply a plan to a fresh graph.
#[must_use]
pub fn run<C, V, const N: u32>(config: Config<V>, plan: &Plan<C, V>) -> GvGraph<C, V, N>
where
    C: Coordinate,
    V: Accumulator + Inspectable,
{
    let mut g = GvGraph::new(config);
    for &(coord, delta) in &plan.observations {
        g.observe(coord, delta);
    }
    g
}

// ── Invariant-checked run ───────────────────────────────────────

/// Apply a plan, asserting invariants every `check_every`
/// observations.
///
/// # Panics
///
/// Panics if any invariant is violated at a check-point.
#[must_use]
pub fn run_checked<C, V, const N: u32>(config: Config<V>, plan: &Plan<C, V>, check_every: usize) -> GvGraph<C, V, N>
where
    C: Coordinate,
    V: Accumulator + Inspectable,
{
    let k = check_every.max(1);
    let mut g = GvGraph::new(config);
    for (i, &(coord, delta)) in plan.observations.iter().enumerate() {
        g.observe(coord, delta);
        if (i + 1) % k == 0 {
            assert_invariants(&g);
        }
    }
    g
}

// ── Soft-checked run ────────────────────────────────────────────

/// Apply a plan, collecting invariant violations every `check_every`
/// observations **without** panicking.
///
/// Returns `(graph, errors)` where `errors` is a list of
/// `(step, violations)` pairs.  The caller can dump diagnostics
/// before asserting.
#[must_use]
pub fn run_soft_checked<C, V, const N: u32>(
    config: Config<V>,
    plan: &Plan<C, V>,
    check_every: usize,
) -> (GvGraph<C, V, N>, SoftErrors)
where
    C: Coordinate,
    V: Accumulator + Inspectable,
{
    let k = check_every.max(1);
    let mut g = GvGraph::new(config);
    let mut all_errors = Vec::new();
    for (i, &(coord, delta)) in plan.observations.iter().enumerate() {
        g.observe(coord, delta);
        if (i + 1) % k == 0 {
            let errs = check_all_invariants(&g);
            print_indeterminate(&errs);
            if !errs.violations.is_empty() {
                all_errors.push((i + 1, errs));
            }
        }
    }
    (g, all_errors)
}

// ── Budget-checked run ──────────────────────────────────────────

/// Apply a plan, asserting `node_count <= budget` on every
/// observation **and** invariants every `check_every` steps.
///
/// # Panics
///
/// Panics on budget violation or invariant violation.
#[must_use]
pub fn run_budget_checked<C, V, const N: u32>(
    config: Config<V>,
    plan: &Plan<C, V>,
    budget: usize,
    check_every: usize,
) -> GvGraph<C, V, N>
where
    C: Coordinate + Display,
    V: Accumulator + Inspectable + Display,
{
    let k = check_every.max(1);
    let mut g = GvGraph::new(config);
    for (i, &(coord, delta)) in plan.observations.iter().enumerate() {
        g.observe(coord, delta);
        assert!(
            g.node_count() as usize <= budget,
            "hard budget violated at observation {i} (coord={coord}, \
             delta={delta}): node_count={}, budget={budget}",
            g.node_count()
        );
        if (i + 1) % k == 0 {
            assert_invariants(&g);
        }
    }
    g
}

// ── Diagnostic run ──────────────────────────────────────────────

/// Apply a plan one observation at a time, checking invariants after
/// each.  On first failure, dump full G-tree and plateau state to
/// stderr and panic.
///
/// Intended for step-by-step diagnostic replay of failing scenarios.
///
/// # Panics
///
/// Panics on the first invariant violation, after printing detailed
/// before/after diagnostic state.
#[cfg(feature = "dynamic-contour-tracking")]
#[must_use]
pub fn run_diagnostic<C, V, const N: u32>(config: Config<V>, plan: &Plan<C, V>, label: &str) -> GvGraph<C, V, N>
where
    C: Coordinate + Display,
    V: Accumulator + Inspectable + Display,
{
    use crate::invariants::{check_all_invariants, dump_gtree, dump_plateaus};

    let mut g = GvGraph::new(config);
    for (i, &(coord, delta)) in plan.observations.iter().enumerate() {
        let pre_gtree = dump_gtree::<C, V, N>(&g);
        let pre_plateaus = dump_plateaus::<C, V, N>(&g);

        g.observe(coord, delta);

        let errors = check_all_invariants::<C, V, N>(&g);
        print_indeterminate(&errors);
        if !errors.violations.is_empty() {
            let post_gtree = dump_gtree::<C, V, N>(&g);
            let post_plateaus = dump_plateaus::<C, V, N>(&g);
            eprintln!("\n╔══════════════════════════════════════════════════╗");
            eprintln!("║  FIRST VIOLATION in [{label}]");
            eprintln!("║  observation #{i}: observe({coord}, {delta})");
            eprintln!("║  node_count = {}", g.node_count());
            eprintln!("╚══════════════════════════════════════════════════╝");
            eprintln!("\n── BEFORE observation #{i} ──\n{pre_gtree}\n{pre_plateaus}");
            eprintln!("\n── AFTER observation #{i} ──\n{post_gtree}\n{post_plateaus}");
            eprintln!("\n── Violations ({}) ──", errors.violations.len());
            for e in &errors.violations {
                eprintln!("  • {e}");
            }
            panic!(
                "[{label}] invariant violated after observation #{i}: \
                 observe({coord}, {delta}). {} violations. \
                 See stderr for full dump.",
                errors.violations.len()
            );
        }
    }
    g
}

/// Like [`run_diagnostic`] but also calls `check_evictions` after
/// each observation that pushes `node_count` above `budget`.
///
/// Checks invariants both after `observe` and after
/// `check_evictions`, dumping full state on the first failure.
///
/// # Panics
///
/// Panics on the first invariant violation with diagnostic dump.
#[cfg(feature = "dynamic-contour-tracking")]
#[must_use]
pub fn run_diagnostic_budgeted<C, V, const N: u32>(
    config: Config<V>,
    plan: &Plan<C, V>,
    budget: usize,
    label: &str,
) -> GvGraph<C, V, N>
where
    C: Coordinate + Display,
    V: Accumulator + Inspectable + Display,
{
    use crate::invariants::{check_all_invariants, dump_gtree, dump_plateaus};

    let mut g = GvGraph::new(config);
    for (i, &(coord, delta)) in plan.observations.iter().enumerate() {
        let pre_gtree = dump_gtree::<C, V, N>(&g);
        let pre_plateaus = dump_plateaus::<C, V, N>(&g);

        g.observe(coord, delta);

        // Check after observe, before eviction.
        let errors = check_all_invariants::<C, V, N>(&g);
        print_indeterminate(&errors);
        if !errors.violations.is_empty() {
            let post_gtree = dump_gtree::<C, V, N>(&g);
            let post_plateaus = dump_plateaus::<C, V, N>(&g);
            eprintln!("\n╔══════════════════════════════════════════════════╗");
            eprintln!("║  VIOLATION after observe (pre-eviction)");
            eprintln!("║  [{label}] obs #{i}: observe({coord}, {delta})");
            eprintln!("╚══════════════════════════════════════════════════╝");
            eprintln!("\n── BEFORE ──\n{pre_gtree}\n{pre_plateaus}");
            eprintln!("\n── AFTER observe ──\n{post_gtree}\n{post_plateaus}");
            eprintln!("\n── Violations ({}) ──", errors.violations.len());
            for e in &errors.violations {
                eprintln!("  • {e}");
            }
            panic!(
                "[{label}] invariant violated after observe #{i}. {} violations.",
                errors.violations.len()
            );
        }

        // If over budget, evict and re-check.
        if g.node_count() as usize > budget {
            let pre_evict_gtree = dump_gtree::<C, V, N>(&g);
            let pre_evict_plateaus = dump_plateaus::<C, V, N>(&g);

            g.check_evictions();

            let evict_errors = check_all_invariants::<C, V, N>(&g);
            print_indeterminate(&evict_errors);
            if !evict_errors.violations.is_empty() {
                let post_evict_gtree = dump_gtree::<C, V, N>(&g);
                let post_evict_plateaus = dump_plateaus::<C, V, N>(&g);
                eprintln!("\n╔══════════════════════════════════════════════════╗");
                eprintln!("║  VIOLATION after check_evictions");
                eprintln!("║  [{label}] obs #{i}: observe({coord}, {delta})");
                eprintln!("╚══════════════════════════════════════════════════╝");
                eprintln!("\n── BEFORE eviction ──\n{pre_evict_gtree}\n{pre_evict_plateaus}");
                eprintln!("\n── AFTER eviction ──\n{post_evict_gtree}\n{post_evict_plateaus}");
                eprintln!("\n── Violations ({}) ──", evict_errors.violations.len());
                for e in &evict_errors.violations {
                    eprintln!("  • {e}");
                }
                panic!(
                    "[{label}] invariant violated after check_evictions at obs #{i}. \
                     {} violations.",
                    evict_errors.violations.len()
                );
            }
        }
    }
    g
}

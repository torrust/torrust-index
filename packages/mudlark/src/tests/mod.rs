// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

pub mod admission;
pub mod arena;
pub mod checked_config;
pub mod checked_limits;
pub mod decay;
#[cfg(feature = "dynamic-contour-tracking")]
pub mod decay_f64_depth;
pub mod decompose_basis;
pub mod detached_reconstruction;
pub mod diagnostic;
pub mod endpoint;
pub mod evict;
pub mod gnode;
pub mod graph;
pub mod graph_init;
pub mod gtree;
pub mod handle;
pub mod invariant_self;
pub mod maintenance;
pub mod observe;
pub mod pewei;
pub mod plan_builders;
pub mod plateau;
pub mod rebalance;
pub mod rebalance_stress;
pub mod referee_repro;
#[cfg(feature = "dynamic-contour-tracking")]
pub mod semi_internal_plateau;
pub mod spiked_vtree;
pub mod split;
pub mod structural;
pub mod traits;
pub mod value_consistency;
pub mod view;
pub mod vnode;
pub mod vtree;
pub mod worked_example;

/// Construct a structural fixture through checked values and committed limits.
pub fn checked_fixture<C: crate::traits::Coordinate, V: crate::traits::Accumulator, const N: u32>(
    threshold: V,
    depth: u32,
    hard: Option<u64>,
) -> crate::graph::GvGraph<C, V, N> {
    crate::graph::GvGraph::new_with_checked_limits(checked_config(threshold, depth, hard))
}

/// Build checked configuration for crate fixtures that replay observation plans.
pub fn checked_config<C: crate::traits::Coordinate, V: crate::traits::Accumulator, const N: u32>(
    threshold: V,
    depth: u32,
    hard: Option<u64>,
) -> crate::config::CheckedConfig<C, V, N> {
    let explicit = hard.map(|requested| {
        crate::config::NodeBudget::explicit(requested, crate::config::AddressableCapacity::for_graph::<C, V>())
            .expect("fixture hard limit is addressable")
            .budget()
    });
    crate::config::CheckedConfig::new(
        crate::config::SplitThreshold::new(threshold).expect("fixture threshold is positive"),
        crate::config::CreationDepth::new(depth),
        explicit,
        None,
    )
    .expect("fixture configuration is valid")
}

/// Stage a transient population against a checked limit for an internal boundary fixture.
/// The caller must finish the requested maintenance before asserting ready invariants.
pub fn stage_limits<C: crate::traits::Coordinate, V: crate::traits::Accumulator, const N: u32>(
    graph: &mut crate::graph::GvGraph<C, V, N>,
    hard: Option<u64>,
    policy: Option<u32>,
) {
    let capacity = crate::config::AddressableCapacity::for_graph::<C, V>();
    let explicit = hard.map(|requested| {
        crate::config::NodeBudget::explicit(requested, capacity)
            .expect("fixture hard limit is addressable")
            .budget()
    });
    let policy = policy.map(|value| crate::config::PolicyLimit::new(value).expect("fixture policy is positive"));
    graph.committed_limits = std::sync::Arc::new(
        crate::config::LimitState::derive_for_test(explicit, policy, capacity).expect("fixture limits are valid"),
    );
}

// ── Tracing ─────────────────────────────────────────────────────

/// Init tracing subscriber and return an INFO-level span named after
/// the current test.
///
/// Respects `RUST_LOG` for filtering (default: no output unless set).
/// Uses `.with_test_writer()` so output is captured by `cargo test`
/// and only shown on failure (or with `--nocapture`).
///
/// Span close events include elapsed time.  With `RUST_LOG=info` (or
/// higher) every test prints its wall-clock duration on close, making
/// it easy to spot slow tests:
///
/// ```text
/// INFO test{name=budget_200_sustained_load}: close time.busy=412ms
/// ```
///
/// **Must** bind the return value to keep the span alive for the
/// duration of the test: `let _t = init_tracing();`
pub fn init_tracing() -> tracing::span::EnteredSpan {
    use tracing_subscriber::fmt::format::FmtSpan;

    drop(
        tracing_subscriber::fmt()
            .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
            .with_span_events(FmtSpan::CLOSE)
            .with_test_writer()
            .try_init(),
    );

    let test_name = std::thread::current().name().unwrap_or("unknown").to_string();
    tracing::info_span!("test", name = %test_name).entered()
}

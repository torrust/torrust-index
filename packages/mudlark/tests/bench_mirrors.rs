// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Invariant-checked debug-mode mirrors of every benchmark workload.
//!
//! Each mirror replays a representative size of the corresponding plan
//! shape and configuration pair with invariant checks. Larger Criterion
//! sweeps retain the same shape without making this ordinary test run a
//! timing workload.
//!
//! See Phase 9 of `docs/benchmarking-implementation-plan.md`.

mod bench_mirrors {
    mod extract;
    mod lifecycle;
    mod observe;
    mod pathological;
    mod query;
    mod spray;
}

mod support;

pub use support::init_tracing;

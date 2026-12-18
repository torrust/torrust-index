# ADR-S-004: Config Validation Over Panic · `rec:sentinel:structured-prevalidation-before-mudlark-construction`

**Status:** Decided **Date:** 2026-03-09 **Spec:** §ALGO S-13.3 (config constraints) **Relates to:** [ADR-S-003](003-mudlark-integration.md) (mudlark integration)

## Context · `sec:sentinel:configguard-context`

Mudlark's `GvGraph::new(config)` internally calls `config.validate()`, which uses `assert!` to enforce constraints such as:

- `split_threshold > 0`
- `depth_evict > depth_create`
- `budget > max(3^(buffer+1), 2*(depth_create − 1))` where `buffer = depth_evict − depth_create`

If any constraint is violated, the process panics. This is acceptable for mudlark as a data-structure library — callers are expected to pass valid configs, and panicking on programmer error is idiomatic Rust.

The sentinel, however, is a library consumed by the Torrust Index application. Panicking on bad user configuration is unacceptable:

1. The Torrust process would abort if a TOML config file contained an invalid `d_create` / `d_evict` combination.
2. The caller has no opportunity to report the error, retry, or fall back to defaults.
3. Multiple config errors cannot be collected — `assert!` fires on the first violation and halts.

## Decision · `sec:sentinel:configguard-decision`

**The sentinel re-derives mudlark's config constraints in its own `SentinelConfig::validate()` method and returns `Result<(), ConfigErrors>` where `ConfigErrors` is a list of `ConfigError` variants.**

The sentinel's validation runs *before* `GvGraph::new()` is ever called, so mudlark's `assert!` paths are unreachable under normal operation. The redundancy is intentional.

### Headroom formula · `sec:sentinel:configguard-headroom-formula`

The most complex constraint is the budget headroom check:

```rust
fn headroom_requirement(d_create: u32, d_evict: u32) -> Option<usize> {
    let buffer = d_evict.checked_sub(d_create)?;
    let exponent = buffer.checked_add(1)?;
    let headroom = 3usize.checked_pow(exponent)?;
    let convergence = (d_create as usize).saturating_sub(1).checked_mul(2)?;
    Some(headroom.max(convergence))
}

// In validate(), reached only once the budget is non-zero and the
// depth pair has cleared its own check:
match headroom_requirement(self.d_create, self.d_evict) {
    Some(required) if self.budget <= required => {
        errors.push(ConfigError::BudgetTooSmall {
            budget: self.budget,
            required_minimum: required,
        });
    }
    Some(_) => {}
    None => {
        errors.push(ConfigError::DepthBufferTooLarge {
            d_create: self.d_create,
            d_evict: self.d_evict,
        });
    }
}
```

This mirrors mudlark's internal calculation. A comment in the sentinel code cross-references the mudlark source so that future changes to the formula can be synchronised.

## Alternatives Considered · `sec:sentinel:configguard-alternatives`

- **Catch the panic.** `std::panic::catch_unwind()` around `GvGraph::new()`. Rejected — fragile, opaque (string error), cannot collect multiple violations, and `catch_unwind` is a last resort in idiomatic Rust.

- **Ask mudlark to return `Result`.** A longer-term option. Even then, sentinel's pre-validation remains useful — it collects *all* errors at once and produces sentinel-specific error types for the UI.

- **Trust the caller.** Document constraints and `debug_assert!` only. Rejected — config comes from user-edited TOML; any typo could crash the server.

## Consequences · `sec:sentinel:configguard-consequences`

- Callers receive structured, actionable `ConfigError` variants listing every constraint violation, not a single panic message.
- If mudlark changes its headroom formula, the sentinel's re-derivation must be updated. The comment `// mirrors mudlark Config::validate()` marks this coupling.
- Mudlark's own `assert!` paths become dead code in production — they serve only as a defence-in-depth safety net.

### Panic-vs-Result boundary · `sec:sentinel:configguard-panic-result-boundary`

The ADR's `Result` policy applies to `SentinelConfig` parameters that originate from user-edited TOML. Decay parameters (`att`, `q`) passed to `decay()` and `decay_subtree()` are programmer-controlled call-site values. Invalid decay parameters (negative `att`, `q` outside $[0, 1]$) trigger panics, not `Result` — these are programming errors, not user-input errors. The boundary is: **config = `Result`, call-site = panic**.

### Depth 128 rejection · `sec:sentinel:configguard-depth-128-rejection`

At G-tree depth $N$, suffix width $w = N - N = 0$, making the tracker dimensionless — no suffix bits remain for statistical analysis. The rejection is real but it is not a config constraint, and this record is not where it lives. `analysis_depth_cutoff` bounds V-Tree depth, and the analysis set's ancestor closure walks the G-tree independently of the V-depth an entry was selected at, so no value of the cutoff keeps a depth-$N$ cell out of the tracked set; `validate()` accordingly carries no clause for it, and a clause it could carry would have to predict traffic rather than read configuration. What rejects the cell is the suffix-width filter, applied twice at runtime: candidate collection admits an entry only while $w$ is at least `MIN_TRACKER_DIM`, and reconciliation skips anything narrower and counts the skip for the host. With `MIN_TRACKER_DIM` at 2 the effective G-tree depth for a tracked non-root cell is therefore $[1, N-2]$ rather than $[1, N-1]$, and it is a runtime property of the traffic that produced the cell, not a property the configuration can be validated for. ADR-S-011 is the record that owns it.

## Checked-construction and operational-failure amendment · `sec:sentinel:configguard-checked-owner-amendment`

The constructor, depth buffer, reserve formula and `BudgetTooSmall` example above describe the retired Mudlark configuration interface. Sentinel still validates user configuration into structured `ConfigErrors` before constructing its graph, including a positive split threshold, creation depth and hard budget of at least three. Checked Mudlark construction independently validates its typed inputs; no headroom formula or eviction depth is re-derived by Sentinel. The default budget of 100,000 is a hard ceiling with operating target 49,999.

**Decision.** The `Result` boundary covers configuration errors. `ingest`, `decay` and `decay_subtree` keep their infallible signatures and convert a Mudlark operational refusal or interruption into a panic at one adapter, documented by each method. These failures do not come from user configuration. An interrupted graph is degraded with no in-place repair; `reset()` replaces it. Until that reset, `graph()` and later mutation calls also panic. A failed operation promises neither rollback nor resumption. Invalid programmer-supplied decay parameters continue to panic as described above. Returning `Result` from these methods would break their signatures and requires a separate API decision.

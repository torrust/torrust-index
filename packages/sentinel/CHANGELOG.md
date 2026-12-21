# Changelog

## [2.0.0] - Unreleased

Sentinel supports 32-bit and 64-bit targets. Package suites and doctests passed
on native x86-64 GNU/Linux and an i686 GNU/Linux container with GNU C Library 2.44,
in all-feature and featureless selections. Other targets have not been tested.
The addressable graph ceiling depends on pointer width and stored
node types.

### Changed

- `SpectralSentinel::new` refuses a `budget` above Mudlark's addressable hard ceiling for the sentinel's coordinate and value types with `ConfigError::BudgetAboveAddressableCeiling { requested, ceiling }`; the installed hard ceiling always equals `config().budget`.
- Keep the default `budget` at 100,000 as a hard live G-node ceiling. Checked Mudlark maintenance derives an operating target of 49,999 from it and selects current terminal candidates without an eviction depth floor.
- `ingest`, `decay` and `decay_subtree` panic when Mudlark refuses or interrupts graph mutation. After an interruption, `graph()`, `health()` and later `ingest`, `decay` and `decay_subtree` calls keep panicking until `reset()` replaces the degraded owner.
- Feed retained observations in one owner bulk operation: repair and budget maintenance still finish after each item, but a later refusal after a committed prefix retains degraded ownership instead of exposing an unscored ready graph. A refusal before the first graph write leaves the graph ready; tracker promotion before graph feeding is not rolled back.
- Complete Mudlark dependency coverage can change repair order and therefore the selected cells, live tracker count and batch carrying a coordination context; the investment-set bound still applies.
- Use Mudlark's exact tagged exclusive endpoints for scoring cells and interval reports.
- Rebuild trained state from observations when upgrading from the prior full-width geometry.
- Expose tagged exclusive ends in cell reports, coordination reports, cell inspections, member scores and analysis entries; callers compare `Endpoint` values directly instead of treating an unsigned maximum as the domain end.
- Re-export Mudlark's `Endpoint` at the Sentinel crate root so callers can name `Endpoint::AboveMax` without a direct Mudlark dependency.
- Score the same depth-derived dyadic cells that Mudlark routes to, including the full-width seam and `MAX`. The suffix analysis dimension remains `N - depth`; selection and ancestry closure retain their existing policy.

### Removed

- Remove `SentinelConfig::d_evict` and its depth-buffer validation. Remove `DEvictNotGreaterThanDCreate`, `BudgetTooSmall` and `DepthBufferTooLarge`; a hard ceiling below three now reports `BudgetBelowThree`.
- Remove the former coordinate-bound assumptions inherited from Mudlark's `domain_max` and `is_final` methods. Custom coordinate implementations must provide depth-based midpoint and cell-end methods.

### Migration

- The default `budget` remains 100,000 as the hard live G-node ceiling. Plain-count admission derives an operating target of 49,999 unless a lower policy limit binds; the reserve permits restoration outside maintenance, so `budget` is not an operating-size setting. Size a custom ceiling from the desired operating target.
- Before constructing a Sentinel with a large custom `budget`, handle `BudgetAboveAddressableCeiling` and choose a value at or below its reported ceiling. On 64-bit targets that ceiling is 2,147,483,646 for built-in graph types. The limit depends on the graph's coordinate and value types; `SentinelConfig::validate()` alone cannot assess it.
- Sentinel constructs the underlying graph with checked Mudlark inputs through owning storage; hosts still construct Sentinel through its validated configuration. `SentinelConfig::d_evict` and the old reserve errors are removed; the creation depth still limits refinement, while current-terminal maintenance has no eviction-depth floor.
- `ingest`, `decay` and `decay_subtree` retain infallible signatures and panic on operational graph refusal or interruption. An interrupted owner has no ready graph access; `reset()` replaces it. This is separate from Sentinel configuration validation.
- Treat every published end as exclusive. Handle `Endpoint::AboveMax` explicitly in reports and persistence; do not convert it to `MAX`. Rebuild full-width trained cell state, routing indexes, retained aggregates and seam-sensitive reports from original observations or start a new epoch. An old scalar total cannot recover which side of a moved seam received its observations.
- Hosts using custom Mudlark accumulators must implement its required checked arithmetic, sealed consistency choice and sign domain. Sentinel's built-in `u64` substrate remains exact; a host using rounded values should inspect both violations and indeterminate assessments before treating numerical checks as certified. Assayer integration instructions describe a downstream consumer whose source is outside this tree, so its build is not established here.

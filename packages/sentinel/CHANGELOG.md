# Changelog

## [2.0.0] - Unreleased

### Changed

- Complete Mudlark dependency coverage can change repair order and therefore the selected cells, live tracker count and batch carrying a coordination context; the investment-set bound still applies.
- Use Mudlark's exact tagged exclusive endpoints for scoring cells and interval reports.
- Rebuild trained state from observations when upgrading from the prior full-width geometry.
- Expose tagged exclusive ends in cell reports, coordination reports, cell inspections, member scores and analysis entries; callers compare `Endpoint` values directly instead of treating an unsigned maximum as the domain end.
- Re-export Mudlark's `Endpoint` at the Sentinel crate root so callers can name `Endpoint::AboveMax` without a direct Mudlark dependency.
- Score the same depth-derived dyadic cells that Mudlark routes to, including the full-width seam and `MAX`. The suffix analysis dimension remains `N - depth`; selection and ancestry closure retain their existing policy.

### Removed

- Remove the former coordinate-bound assumptions inherited from Mudlark's `domain_max` and `is_final` methods. Custom coordinate implementations must provide depth-based midpoint and cell-end methods.

### Migration

- Treat every published end as exclusive. Handle `Endpoint::AboveMax` explicitly in reports and persistence; do not convert it to `MAX`. Rebuild full-width trained cell state, routing indexes, retained aggregates and seam-sensitive reports from original observations or start a new epoch. An old scalar total cannot recover which side of a moved seam received its observations.
- Hosts using custom Mudlark accumulators must implement its required checked arithmetic, sealed consistency choice and sign domain. Sentinel's built-in `u64` substrate remains exact; a host using rounded values should inspect both violations and indeterminate assessments before treating numerical checks as certified. Assayer integration instructions describe a downstream consumer whose source is outside this tree, so its build is not established here.

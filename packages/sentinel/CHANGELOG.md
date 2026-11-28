# Changelog

## [2.0.0] - 2026-11-27

### Changed

- Use Mudlark's exact tagged exclusive endpoints for scoring cells and interval reports.
- Rebuild trained state from observations when upgrading from the prior full-width geometry.
- Expose tagged exclusive ends in cell reports, coordination reports, cell inspections, member scores and analysis entries; callers compare `Endpoint` values directly instead of treating an unsigned maximum as the domain end.

### Removed

- Remove the former coordinate-bound assumptions inherited from Mudlark's `domain_max` and `is_final` methods. Custom coordinate implementations must provide depth-based midpoint and cell-end methods.

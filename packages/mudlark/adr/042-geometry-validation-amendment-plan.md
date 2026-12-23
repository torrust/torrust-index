# ADR-M-042 Amendment Plan: Validation and Migration Corrections

**Status:** Implemented

**Updated:** 2026-12-06

**2.0 target qualification:** Geometry validation and detached PEWEI witnesses remain independent of the selected configuration and owner migrations. Checked configuration and operation-refining properties are specified separately. A degraded-only archive preserves retained records but is neither an exact image of a ready graph nor a continuation or restoration API; snapshot Serde does not supply that archive. The geometry corrections below describe their own scope and do not imply those later APIs are implemented.
**Relates to:** [Depth-derived midpoints](042-depth-derived-midpoints.md)
**Spec:** [Domain, geometric tree, contour and extraction](../docs/idea.md), [Binary partition as a code](../docs/theory.md)
**API:** [Public API](../docs/api.md)
**Surface:** 1 (Prints), 2 (Film), 3 (Emulsion)

## Context

The tree at `988df7635164bff83505b4a877b860e92e9a8537` implements the depth-derived geometry but leaves validation coverage and migration documentation incomplete. These corrections are independent of the value-consistency policy. The validation paths below implement the selected correction; geometry findings are not numerical certification.

## Options considered

The existing checker already checks child occupancy before reading a child; the root read and the panic-catching geometry derivation remained to be replaced. Panic-catching validation cannot recover under an aborting panic strategy. A root-down walk validates identity before geometry and occupancy before dereference, so expected malformed input can become findings without an unwind dependency. Select that traversal and targeted validation/documentation corrections; no value-policy dependency is needed.

## Decision

| Problem and evidence | Correction | Initial witness |
| --- | --- | --- |
| `pewei::descend` says validation checked the same subtractions. `Pewei::validate` subtracts baseline, then left, then right for all image entries; a layer cutoff can hide the left while exposing the right, leaving `total - baseline - right` unchecked. | Retain the combined-child validation and explicitly validate both single-child subtraction branches from the same `total.checked_sub(baseline)` result. Do not infer the right-only case from the successful left-then-right case. Correct the comment to describe coverage of both visibility cases. No new downward-closure law is required on the public trait; agreement between `checked_sub` and `sub` remains its existing contract. | A custom subtraction-domain accumulator and a cutoff in each orientation demonstrate that validation returns an error before reconstruction reaches an unrepresentable subtraction. |
| `Accumulator::checked_sub` is required. The changelog's Added entry does not state the mandatory implementation migration; ADR-M-042's migration paragraph omits it. The bit validator rejects negative-zero cell starts, including final cells, but the public migration and changelog omit this behavior. | State the required method in both migration descriptions. Document that float `Coordinate::midpoint` and `cell_end` panic on negative-zero starts in every profile, while generated cell starts are canonical positive zero. Do not describe the internal implementation/test documentation as absent. | Check the migration text against the trait declaration and existing signed-zero cases in both profiles. |
| The unsigned `checked_sub` doctest resolves to the inherent method rather than the trait. | Use `<u64 as Accumulator>::checked_sub` and explicitly qualify the float example too. | The doctest exercises trait dispatch; the custom-type validation witness supplies nonprimitive coverage. |
| `invariants::check_g_geometry` catches panic from `cell_end`, then calls `midpoint` only after `cell_end` succeeds for the same identity. Child occupancy is already checked before `get(child_id.index())`; root occupancy and validation before geometry derivation were missing. `catch_unwind` cannot recover under an aborting panic strategy. | Walk from a confirmed valid root. Check occupancy before dereferencing, compare each child's stored identity to the expected child identity, and derive midpoints only from confirmed nonfinal cells. Report invalid parents, repeated visits/cycles and unreachable occupied nodes without deriving geometry from rejected identities. Remove the unwind guard. This avoids expected malformed-input panics for conforming coordinate implementations, not arbitrary panics from dishonest user code. | An invalid child identity and an unoccupied child return findings without computing their midpoint or reading an unoccupied slot. |

## Implementation package

The implemented correction owns `src/pewei.rs`, `src/invariants.rs`, the `checked_sub` doctest in `src/traits/accumulator.rs`, the migration paragraph of ADR-M-042, public API/changelog wording and focused witnesses. It requires neither an associated consistency policy nor float error metadata. The affected package tests and doctests, malformed-image cases, and debug/release geometry refusal exercise this contract. A failed G-geometry validation prevents all later structural and numerical checks from traversing rejected links. The report retains the geometry failures and adds a withheld-check finding; omitted checks are not reported as successful certification. Negative reconstructed float spans are a separate value-arithmetic decision in [ADR-M-043](043-value-consistency.md).

## Consequences

Malformed geometry is refused through findings for conforming coordinate implementations, and migration documentation matches required methods and signed-zero behavior. The amendment changes validation coverage without selecting value-consistency policies; negative reconstructed spans follow the separate domain-selected reconstruction contract in ADR-M-043.

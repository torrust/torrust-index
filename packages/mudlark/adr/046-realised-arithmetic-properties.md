# ADR-M-046: Realised Arithmetic Properties and Publication

**Status:** Partially implemented for 2.0; remaining mechanisms are selected targets

**Date:** 2026-12-06

**Spec:** §IDEA M-2.9, §IDEA M-8.8.4, §THEORY M-5.4, §THEORY M-A.17

**Spec divergence:** Yes — the law associations and derived-only addition and difference properties are available, and observation plateaus dispatch on those declarations with a current-basis fallback. `NonnegativeOrder` and `BoundedShare` remain direct assertions. Unsigned sharing satisfies the declared bounded-share contract, and partial range queries retain the general cap. Observation and decay check their prospective whole G totals before the first write; required current G and V refolds check each addition and publish a coupled value and evidence pair only after that fold completes. New structural V nodes fold their actual children; enclosing regrouped nodes retain current totals only under declared exact addition and otherwise refold with current child caches. Local repair candidates are retained across these new general-carrier refolds. Graph extraction folds current child sums with checked arithmetic, and detached image totals and reconstruction check performed additions. An Opaque carrier with non-associative addition can still retain stale ancestor sums and plateau values after absorption: that path selects extra refolding from consistency policy rather than an arithmetic law. Absorption still adds the child's sum to the parent's own value without a checked addition; contour plateau-energy and cross-energy arithmetic remain unchecked. Query-local exact and rounded overlap providers are available, and required partial-range and contour-basis additions refuse unrepresentable results. The remaining graph arithmetic changes and contour overlap consumers remain targets.

**API:** §API M-2 and affected observation, decay, query and reconstruction contracts

**Surface:** 3 (Emulsion); property contracts and results also affect Film and Prints

**Relates to:** ADR-M-009, ADR-M-011, ADR-M-012, ADR-M-014, ADR-M-020, ADR-M-023, ADR-M-037, ADR-M-043, ADR-M-044

## Context

An operation supplies behavior. A property adds a law about that behavior. Rounded subtraction and signed pro-ration remain useful without satisfying stronger exact or nonnegative laws.

A-I1 applies to particular carriers and folds under its premises. Selecting a consistency policy does not establish those premises.

## Decision

**DC-046-1 — Properties refine operations.** Traits are named for their mathematical or semantic assertions.

| Property trait | Contract and premises |
|---|---|
| `NonnegativeOrder` | The ledger’s mathematical domain satisfies the specified total, addition-compatible order laws; admitted represented values are nonnegative; realised comparison agrees with that order. Represented values need not be closed under addition. |
| `ExactRealisedAddition` | Mathematical addition is associative, commutative and cancellative, with `zero()` as identity even for unrepresented mathematical values; realised addition agrees with it when representable, and checked addition refuses other results rather than rounding, saturating or wrapping. Regrouped finite folds agree when required intermediates are representable. It does not assert represented closure, sign, order, a represented difference, exact sharing or current stored aggregates. |
| `ExactDifference` | Under Exact Realised Addition, for represented `a,b`, the difference returns the unique represented `d` satisfying `a+d=b`, if one exists; otherwise it reports that no representable difference exists. |
| `BoundedShare` | Assuming Nonnegative Order, for finite nonnegative `x`, `0≤p≤t`, `t>0`, the realised pro-rated share lies between zero and `x`. The same holds for scaling by a ratio in `[0,1]`. |
| `ExactOverlapCarrier` | Assuming exact realised ledger addition, a provider keyed to the ledger and selected for a query supplies an exact carrier whose mathematical domain is a commutative group and an injective embedding preserving represented sums. The carrier represents every admitted plateau-energy and cross-plateau-energy result. |
| `RoundedOverlapCarrier` | For binary floating ledger values, a provider keyed to the ledger and selected for a query supplies a signed binary floating carrier representing each ledger value exactly on entry. Derived arithmetic rounds; results may be infinite. An undefined result is reported as NaN or explicit unavailability, not as invalid stored state. A returned NaN is unequal to itself; every defined carrier value equals itself. |

Trait documentation states these contracts and their premises explicitly. Without a selected provider, contour overlap quantities are not computed.

Consistency-policy selection does not automatically implement a property. A type asserting none remains a full core realization. Existing operation contracts are not withdrawn.

For a captured prior aggregate, let `a` be the replaced old part, `F` the fold of the other current parts and `d` the checked difference between the prior aggregate and `a`. Then `a+d=a+F`; mathematical cancellation under Exact Realised Addition gives `d=F`. A missing represented remainder cannot justify replacement; the current parts must be folded instead.

A fallback attempts to evaluate the authoritative current parts; it does not guarantee that each intermediate is represented. Under both exact declarations, a successful captured-part replacement establishes the mathematical current aggregate even if a different fold order is unavailable. If a required fallback cannot complete, the operation reports failure and follows the mutation boundary's defined aftermath. The failing fold publishes no partial aggregate for its key and does not substitute a different arithmetic meaning; earlier graph and plateau writes are not rolled back. Cancellation establishes a represented remainder when subtraction succeeds, and exact addition then establishes the replacement total; neither law establishes represented closure. A-I1 supplies separate sufficient premises for designated-fold representability. A partial published fallback, an assumption that successful replacement makes every fold order executable, or readiness restored after an armed unfinished fallback would falsify this rule.

**DC-046-6 — Law declarations and derived properties.** Every accumulator selects sealed library-owned `Addition` and `Difference` laws. `Unspecified` asserts no optional arithmetic law; `ExactCancellativeAddition` asserts Exact Realised Addition; `ExactRepresentedDifference` asserts Exact Difference. The property traits are derived from those associations and cannot be implemented independently. Exact addition may be declared without represented difference, and a difference declaration alone does not authorize stored replacement. Both qualifying declarations select a checked replacement from captured old and new parts, with an authoritative fresh fold if a required check refuses. For a stored change, all other combinations use the general fold; retention of unchanged parts under exact addition follows DC-046-4. A numerical consistency policy does not supply an arithmetic declaration. The declarations name mathematical assertions rather than algorithms, and no existing operation acquires a required property bound.

**DC-046-2 — General paths remain available.**

- Prospective totals can be computed by a read-only fold of proposed parts, including shadow refolding along affected ancestors.
- Current, disjoint sibling sums may be reused.
- Exact Realised Addition together with Exact Difference permits updates from captured prior values and actual stored changes.
- If a required difference is unavailable, recompute from authoritative current parts.
- A required fresh fold can itself refuse when an intermediate is unrepresentable; such a failure follows the mutation boundary and the failing fold publishes no partial aggregate for its key.
- Extraction of refinement folds the children’s sums rather than subtracting own value from total.
- Truncated detached reconstruction retains its separate subtraction requirement: absent hidden operands cannot be recovered by refolding.

These paths require no unstable specialization. An implementation may initially use the general fold even for a type asserting both exact laws.

**DC-046-3 — Prospective publication.** For every carrier meeting A-I1’s premises, validate the total of the values actually to be stored before the first commit write.

Observation stages the receiving value after conversion or accumulation. The requested increment is not a substitute for that result.

Decay stages affected values once, validates them, and checks their contribution to the whole graph. A representable subtree total does not establish a representable whole total.

Ledger and importance totals are checked separately when their carriers differ.

Validation refusal leaves the graph and its ready ownership unchanged. Arbitrary user arithmetic may still panic; a panic before commit begins does not degrade an initially ready graph.

**DC-046-4 — Currency and transfers.** Implement A-O1 and A-O2 directly:

- no designated fold counts a transferred part twice;
- no fold or governance comparison consumes a stale aggregate as current;
- an identified prior aggregate is used only by the stated stored-change operation;
- publication completes required G, V, cache and plateau maintenance.

An enclosing aggregate may be retained when declared exact realised addition establishes that its current represented parts are unchanged by regrouping or transfer. New aggregates and aggregates whose parts change require their specified computation. This retention argument does not require represented subtraction and does not establish that every alternative refold order is executable. Exact associative and commutative addition preserves the mathematical sum of the unchanged parts, so retaining an already current value requires no new intermediate fold. Retention does not follow from unspecified addition, a changed contribution without a separate stored-change argument, or an uninitialized new aggregate.

Exact plateau maintenance follows actual stored changes or recomputation.

IEEE evidence retains ADR-M-044’s prerequisites. Missing evidence remains missing. A valid radius around an incremental value is not, by itself, proof that the value is a fresh fold of current parts. Rebuild rounded plateau aggregates where equivalence of incremental maintenance to the required current fold is unproved.

**DC-046-5 — Shares.** Partial range sums use the specification’s cap for qualifying nonnegative exact ledgers when Bounded Share is not asserted.

The justification is per share. It supplies no general improvement theorem for the accumulated query’s rounding error.

## Consequences

Recomputation avoids making optional traits mandatory, at a possible cost on large plateau bases. Property-qualified updates add paths and proof obligations.

A focused cost comparison uses fixed batches of value-changing floating observations on verified small and larger affected bases, with construction and checks outside the timed interval. The same workload on the incremental and fresh-fold producers distinguishes their observed costs; elapsed times are observations of a build and host, not a release threshold.

Wider intermediates do not repair stale accounting or double storage. Errors detected after writing do not replace prospective validation.

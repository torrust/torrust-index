# ADR-M-048: Value-Ordered Budget Maintenance

**Status:** Selected target for 2.0

**Date:** 2026-12-06

**Spec:** §§IDEA M-7.2–7.5, §IDEA M-12, §THEORY M-A.11

**Spec divergence:** Yes — inner bulk observations finish their current work under one outer completion boundary, and internal split and eviction participate in their enclosing mutation. Current candidate selection, every maintenance boundary and suppression through trailing repair remain targets.

**API:** Observation, bulk insertion, decay and policy-limit setting

**Surface:** 3 (Emulsion); maintenance boundaries constrain Film operations

**Relates to:** ADR-M-013, ADR-M-014, ADR-M-015, ADR-M-017, ADR-M-018, ADR-M-047, ADR-M-049

## Decision

**DC-048-1 — Maintenance.** Adopt BM-I1 and BM-I2 with plain node count.

Remove non-root terminal G-nodes by current value-tree priority while `n` exceeds the maintenance target. Ordinary maintenance uses the derived soft limit; policy-limit setting may use its validated prospective target. Include all associated repair. Hold restorations back throughout maintenance; resolve the affected promotions by skip promotion.

There is no protected eviction depth. Internal and semi-internal nodes remain ineligible because they have descendants. Collection of one-child ancestors is not part of this operation.

**DC-048-2 — Boundaries.** Maintenance completes:

- at the end of each observation;
- after each observation inside bulk insertion;
- when setting a policy limit whose prospective soft limit requires contraction;
- before successful completion of decay or another mutation whose work can raise node count.

When either limit input is present, successful public mutations return ready at or below the committed derived soft limit. For an operation that cannot raise node count from an already bounded state, maintenance is a no-op. An accepted explicit-hard-limit move or removal preserves that soft limit and needs no removals. A policy-derived ceiling uses the same maintenance contract as an equal explicit ceiling.

Inner maintenance does not publish the outer ready type. An interruption leaves degraded ownership; maintenance is not attempted during unwinding.

**DC-048-3 — Candidate selection.** Ranking is among current eligible terminals, not all entries and not a frozen vector. A newly terminal parent enters the candidate population.

Completing repair and rescanning before each next selection is a valid implementation. An optimized candidate structure must preserve current ranking, identity validation and completeness.

The tie rule is fixed, geometric, deterministic and documented. It makes no optimal-churn claim.

**DC-048-4 — Completion and cost.** Removals are bounded by the initial non-root population. Completion of each repair remains subject to its own theorem’s premises.

Under plain count, each removal lowers `n` by one. Maintenance starting at `nentry` removes exactly `max(0,nentry−L)` nodes when it stops as soon as its target is met.

An ordinary interval starting at `n0≤L` creates at most `S0+2≤L+1` nodes. Its maintenance therefore needs at most `L+1` removals. This is a shape-dependent allowance bounded in terms of the operating target, not a constant bound independent of the target.

The ordinary-interval bound does not apply to a policy-limit decrease from a larger operating target. The initial non-root-population bound still applies; a policy-setting call itself creates no nodes.

A selection pass visits at most `|V|≤2n−1` V-nodes. With `k` removals, selection takes `O(k·n)` work; contraction to the root is `O(n²)`. Repair adds work under its own completion premises. The open hypothesis (C) (§IDEA M-12.9.3) is not assumed (§IDEA M-12.6).

**DC-048-5 — Retained refinement.** Maintenance restores size, not persistent fine detail.

For any terminal at geometric depth `d`,

$$
n\ge d+1.
$$

Each ancestor contributes a distinct path node, and the terminal contributes one. Consequently, at a successful boundary,

$$
d\le L-1,
$$

also subject to geometric depth limits. Here `L` is the current derived soft limit. An isolated chain attains the structural equality; this is not a workload-attainment theorem.

A new split may survive because maintenance removes a different terminal. If a saturated isolated chain’s new children are the only candidates and both removals are needed, maintenance removes both during that observation. The G-shape returns; values and V-topology need not.

Churn frequency and accuracy cost require measurement. No additional churn-suppression rule is introduced in 2.0.

**DC-048-6 — Maintenance after future restoration.** A future restoration operation must complete certification and then maintenance under committed limits before returning ready ownership or permitting ordinary creation.

Restoration-producing certification repair must not borrow an unestablished soft bound. It remains suppressed until the required maintenance has completed; skip promotion supplies the noncreation path.

An interrupted, uncommitted limit-setting request is not automatically resumed.

This is a requirement on future restoration, not a 2.0 recovery entry point or implementation stage.

## Consequences

Maintenance does not use a protected floor, gate-adjustment lag, creation–eviction buffer, restoration quota or initial-excess count as a substitute for checking completion.

For plain count, the initial excess does equal the required number of removals, but the implementation must still establish current ranking, complete repair and the final bound.

Creation policy may still decline a split. Restoration outside maintenance is unrestricted by a restoration quota or depth-protection policy. Structural preconditions, creation admission and arena addressability still apply.

Path compression is a representation optimization. It does not delete logical nodes from the budget or change the rules. Arbitrary values along a chain cannot be assumed to disappear into constant storage.

# ADR-M-049: Budget-Triggered Eviction and Policy-Limit Setting

**Status:** Implemented for live 2.0 graphs

**Date:** 2026-12-06

**Spec:** §IDEA M-7.4, §IDEA M-12.7, §IDEA M-14.4, §IDEA M-19, §THEORY M-A.11

**Spec divergence:** Current-terminal maintenance, runtime setters and decay completion implement the selected scope. The old manual sweep and depth-gated controller are retired.

**API:** Replacement of `check_evictions()` and `Config.bounded_eviction` by runtime hard-limit and policy-limit setting

**Surface:** 2 (Film); stopping and repair also affect Emulsion

**Relates to:** ADR-M-015, ADR-M-017, ADR-M-018, ADR-M-024, ADR-M-045, ADR-M-047, ADR-M-048

## Context

The public `check_evictions()` contract supplies a manual sweep of all depth-eligible candidates independently of the budget. A policy-limit setter instead requests a retained size and leaves that policy in force.

A hard limit reserves space for the transient. A policy limit can request a smaller operating size. Their distinct purposes permit host-controlled contraction without a second removal eligibility rule.

## Decision

**DC-049-1 — Budget-triggered eviction only.** All eviction is budget maintenance. The policy limit is part of the budget policy.

Setting a lower policy limit derives a prospective soft limit and removes current weakest eligible terminals until node count is at or below that target. It uses BM-I1 and BM-I2, including rediscovery and suppression through trailing repair. No separate value threshold is introduced.

Current-terminal rediscovery uses the `O(k·n)` selection bound for `k` removals stated in ADR-M-048, DC-048-4; repair adds its own work.

The setter runs as an outer mutation under ADR-M-047. It stages the requested limit and, where its source is policy-derived, the prospective effective hard limit. It performs any required maintenance under the old committed limit state and publishes the new state only after the target is satisfied. Successful finalization returns ready ownership.

If interrupted before publication, the degraded object retains the old committed limits and whatever removals occurred. If interrupted after publication, it retains the new committed limits. Neither case provides rollback or a 2.0 path to finish the request.

Raising the policy limit cannot lower the derived soft limit. It does not itself create nodes or require eviction. A policy limit above an explicit hard limit’s implied maximum is accepted and stored as nonbinding. The hard limit then determines the soft limit; a later hard-limit move is refused until the policy limit binds.

With no explicit hard limit, policy setting derives `H=2Q+1` and `L=Q`, validating and publishing both together. This is the same effective ceiling used by admission, maintenance and the moving rule. Subsequent policy changes recompute the derived ceiling at each committed state.

Decay can change ranking but does not, by that fact alone, trigger contraction below the current derived soft limit. The host can request further contraction by lowering the policy limit.

With neither explicit hard nor policy input, there is no effective hard limit and no budget eviction.

Remove the public `Config.bounded_eviction` field. Required maintenance has one stopping contract; there is no flag that enables an unbounded contraction sweep or weakens maintenance completion.

## Public migration

Replace `check_evictions()` with policy-limit setting through `set_policy_limit` and `set_hard_limit`; their concrete signatures follow the owning mutation surface.

This is a breaking source and behavioral change:

- the old depth-eligible sweep is not retained;
- the host supplies a node-count policy, not a depth gate or value predicate;
- a successful policy change persists;
- removal stops when the derived target is satisfied, even if other weak terminals remain;
- the explicit-hard-limit setter does not perform contraction;
- removing an explicit hard limit retains a policy-derived ceiling while the policy limit remains;
- removing `Config.bounded_eviction` breaks configuration literals;
- hard-limit values use the checked admission-policy enum;
- a setter interrupted after commit leaves a degraded object, not a reusable graph.

No separately eligible contraction sweep is provided.

## Alternative considered: independent contraction sweeps

A sweep independent of the budget could remove resolution according to a depth or value threshold. It would require separate eligibility, ordering, stopping, restoration and composition contracts.

Policy-limit maintenance supplies host control over retained size using the same removal mechanism as ordinary maintenance. An independent sweep is therefore not included.

## Consequences

There are no automatic quiescent tides or below-limit removals merely because decay exposes weak detail. The host can nevertheless contract after a spray or decay by lowering the policy limit.

For either source of effective hard limit,

$$
n(t)\le H(t)
$$

at every structural instant to which the sequential model applies. In the policy-derived mode this is exactly

$$
n(t)\le 2Q(t)+1.
$$

At successful maintenance boundaries and successful limited public mutation returns,

$$
n\le L(E,Q).
$$

A pending lower policy target does not retroactively bound the graph. The committed effective ceiling remains active during contraction.

These bounds follow from D-I6, BM-I2 and LM-I2. The existing plateau bound `P≤n` and coherent V-tree bound `|V|≤2n−1` give corresponding logical-count bounds at coherent boundaries. They are not byte-memory, latency or accuracy bounds.

An arbitrary decoded degraded archive has not established a G-shape, its recorded counts, or these bounds. Persistence does not certify it.

**A hard limit supporting an operating target of `N` nodes must be at least `2N+1`.** The reserve permits unrestricted restoration outside maintenance; it is not additional retained operating capacity.

The local intensity gate, creation-rank gate and structural split conditions still constrain which creations are eligible. They do not prove that every spray workload remains insignificant.

The expression

$$
\frac{R\Delta}{(1-\lambda)\theta}
$$

is not a node-count guarantee of this eviction policy. Attenuation or annihilation alone does not guarantee contraction. A successful host request for a lower policy target establishes the requested size bound, subject to the maintenance premises; it does not restore lost detail or a previous spatial distribution. With a valid target of one, successful maintenance leaves only the root.

With neither limit input, this record provides no workload-independent resource bound and performs no eviction.

There is no normative sweep-composition contract or supported static-gate contraction operation. A fixed-point theorem for such an operation is not the proof of policy-limit maintenance.

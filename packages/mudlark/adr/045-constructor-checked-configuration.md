# ADR-M-045: Constructor-Checked Configuration and Runtime Limits

**Status:** Partially implemented for 2.0; arena checks in DC-045-5 are implemented, while remaining mechanisms are selected targets

**Date:** 2026-12-06

**Spec:** §§IDEA M-7.2–7.5, §IDEA M-15.1

**Spec divergence:** Yes — graph construction validates the split-threshold domain in DC-045-2, including the never-crossed meaning of positive infinity. The public checked configuration representations, capacity guarantees and runtime setters remain targets; CFG-I1 is not yet fully implemented.

**API:** §API M-5.1 and §API M-5.2; constructors, limit setters and accessors require amendment

**Surface:** 2 (Film); allocation checks also affect Emulsion

**Relates to:** ADR-M-018, ADR-M-025, ADR-M-040, ADR-M-042, ADR-M-047, ADR-M-049

## Context

Configuration establishes preconditions of admission and maintenance. Primitive public fields leave invalid combinations expressible and can defer failure until mutation.

Addressable G-node counts alone do not establish addressable graphs. The V-tree also contains structural nodes, and creation primitives may require temporary arena capacity.

Explicit hard limits and policy limits are runtime inputs. Their checked value types validate individual values; graph construction and setting operations validate the resulting pair, effective hard limit and derived soft limit.

## CFG-I1 — Constructed configuration validity

Every accepted graph configuration and every committed runtime limit state contains validated parameter values and valid cross-parameter relationships. A constructed explicit hard-limit value identifies its admission policy and contains an effective, addressable ceiling. Any reduction of an oversized explicit request is visible to the host before the value is installed. A policy-derived effective hard limit satisfies the same representability and addressability requirements.

**Argument.** Private checked payloads and checked constructors prevent ordinary construction or deserialization into usable configuration values from bypassing validation. Runtime setters validate the prospective pair before commit. Capacity calculations include both arenas and the admission policy’s maintenance relation.

A degraded archive may preserve invalid or inconsistent recorded metadata. Decoding it does not construct a usable configuration or ready graph and does not establish CFG-I1 for its contents.

**Falsifiers.** Unchecked public payloads or ready-state deserialization; silent budget narrowing; unrepresentable admission arithmetic; an unaddressable derived ceiling; or a ceiling permitting a graph whose V-nodes cannot be addressed.

## Decision

**DC-045-1 — Checked values.** Configuration values have checked representations and constructors. The containing configuration validates cross-parameter relationships. Deserialization into usable configuration values uses the same checks.

The public roles are `SplitThreshold<V>`, `NodeBudget` for the hard-limit enum, and `PolicyLimit` for a policy-limit value, together with validated parameters for the independent creation controller.

`NodeBudget` has exactly one case in 2.0: plain node count with unrestricted restoration outside maintenance, carrying its checked effective ceiling:

```rust
PlainNodeCountUnrestrictedRestorations(CheckedNodeCeiling)
```

The payload’s representation is private and constructor-checked. A public enum case must not permit constructing an unchecked primitive ceiling.

The enum is non-exhaustive. Its relation is associated with its case; the sole case has

$$
f(H)=\left\lfloor\frac{H-1}{2}\right\rfloor.
$$

Adding cases and allowing changes between admission policies are future work. Moving the numeric limit within the sole case is supported at runtime under ADR-M-018.

Runtime limit changes pass through checked setting operations under the ownership contract of ADR-M-047. There is no public unchecked write to the current limit state and no limit setter on a degraded object.

The effective hard-limit readout uses this same admission-policy case whether the ceiling is explicit or derived. Its source is reported separately.

**DC-045-2 — Refusing split threshold.** The split threshold must compare strictly above neutral importance. Zero, negative and unordered thresholds are refused. There is no zero-threshold mode.

A positive infinite threshold is admitted where the value representation provides it. Its documented meaning is a threshold that is never crossed: threshold eligibility never authorizes a split at that setting. It does not disable observation accumulation, maintenance or independent structural checks.

**DC-045-3 — Visible upper clamping.** The host constructs an explicit hard-limit enum value before initial installation or a runtime move. The construction result exposes the requested ceiling, effective ceiling, whether clamping occurred, and the capacity limit responsible. The graph receives the policy case and effective ceiling.

The capacity calculation includes G-slot and V-slot addressing and live-count representation, structural V-nodes, temporary allocation peaks of the primitive schedule, and representability of admission and reserve calculations.

A coherent V-tree containing `n` entries has at most `n−1` structural nodes. Thus a G ceiling cannot be copied from the G-handle maximum without accounting for up to `2n−1` V-nodes.

Use a proved conservative addressability cap. This is an addressing guarantee, not a reservation of physical memory or a guarantee against allocation failure.

Retired public-handle slots remain physical and can consume addressability over an exhausting lifetime even while the live-node count stays low; a live-node limit alone does not bound that cumulative use.

Runtime acceptance is tested against the **effective clamped value**, not the oversized request. Constructing a valid value does not itself authorize installing it in a particular graph.

A policy-derived ceiling must equal `2Q+1`. If that value cannot be represented or addressed, the pair is refused rather than clamping the ceiling and silently changing the relation. Visible clamping of an explicit request produces a different effective value; it is not an exception allowing an invalid derived pair.

**DC-045-4 — Derived limits.** The graph derives its effective hard limit and soft limit as specified by LM-I1. The soft limit is not independently configured.

For the sole 2.0 case, the effective hard limit must be at least three. Values below three are undersized because their implied soft limit is below the root’s node count:

$$
\left\lfloor\frac{H-1}{2}\right\rfloor<1.
$$

They are refused, not silently raised. Initial construction and runtime installation apply the same minimum. An upper clamp must still produce a valid value; if the addressability cap is below three, no hard-limit value of this case can be constructed.

A hard limit of three permits the transient root split, but derives a soft limit of one. Successful maintenance then retains only the root. It does not promise persistent refinement.

A policy limit is at least one. With no explicit hard limit, construction or setting validates the effective hard limit `2Q+1`. A policy value above `f(H)` under an explicit hard limit is accepted and stored as nonbinding; that pair does not need to be valid in derived mode until removal of the explicit input is requested.

**DC-045-5 — Arena checks.** Allocation validates addressability and required capacity before altering free lists, occupied slots or counters. Graph admission and arena validation serve different purposes.

Current public graph mutations arm their commit scope before arena allocation. An allocation refusal on those paths therefore leaves the graph interrupted; direct arena preflight outside a mutation scope has no graph commit transition.

## Consequences

Configuration literals migrate to constructors and accessors. Both limits are expressed in G-node counts. Creation and maintenance parameters are validated without a creation–eviction buffer relationship.

**An operating target of `N` nodes requires a hard limit of at least `2N+1`.** About half the hard limit is reserve. This reserve permits unrestricted restoration outside maintenance without a restoration quota.

Construction establishes a valid initial pair and the root-state boundary. It may install an explicit hard limit without a policy limit at that initial boundary. It is not a runtime hard-limit move. At runtime, a policy limit must be set before installing an explicit hard limit. That policy already establishes a derived effective hard limit, so installing the explicit value obeys the ordinary moving rule.

Initial configuration, if retained for inspection, must be distinguished from the current runtime limit state.

CFG-I1 does not solve generation wraparound. Concrete capacity limits and constructor examples become implementation claims only when their checks exist.

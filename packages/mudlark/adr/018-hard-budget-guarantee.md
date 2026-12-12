# ADR-M-018: Hard Budget Guarantee by Creation Admission

**Status:** Implemented for live 2.0 graphs

**Date:** 2026-02-25

**Updated:** 2026-12-06

**Spec:** §§IDEA M-7.2–7.5, §THEORY M-A.11

**Spec divergence:** Admission, complete maintenance and runtime limit publication are integrated for live checked ownership. The depth-gated reserve below is a historical alternative.

**API:** Admission-policy enum, explicit and effective limits, setters, source, binding and admission diagnostics

**Surface:** 3 (Emulsion); limit construction, setting and diagnostics also affect Film

**Relates to:** ADR-M-045, ADR-M-047, ADR-M-048, ADR-M-049

## Context

The hard ceiling follows from admission independently of eviction progress. A separate relation reserves room for a complete maintenance interval.

A reserve based on shallow entries and gate-adjustment lag does not establish progress when deeper entries remain structurally ineligible.

Runtime limits require an additional induction step: publishing a changed ceiling must preserve the bound on the unchanged or already-contracted shape.

## OPEN-BUDGET-PROGRESS — Retired

The depth-protected progress question does not govern this realization. Terminal maintenance has no protected floor and restores its valid target under BM-I1–BM-I2’s premises. Retention of useful refinement remains a separate limitation; admission establishes the hard ceiling independently of either claim.

## Decision

**DC-018-1 — Admission.** Use plain G-node count, `μ=n`, with unrestricted restoration outside maintenance. Enforce D-I5 at both split paths and every restoration site. Check construction separately. Account for earlier creation in the same mutation.

Admission uses the committed effective hard limit `H`, also denoted `A` in the interval argument. If an explicit hard-limit input `E` is present, `H=E`. Otherwise a present policy limit supplies `H=2Q+1`. With neither input, there is no budget-admission comparison; addressability checks still apply.

Admission does not branch on the source of an equal effective ceiling.

A refused split leaves the terminal accumulating. A suppressed or budget-refused restoration resolves through skip promotion. Neither refusal, by itself, refuses the public observation.

If a primitive passes through a larger-count structural state, admission covers that peak; otherwise the primitive must satisfy the stated indivisible-step model.

“Unrestricted restoration” means no restoration quota or depth-based suppression outside maintenance. It does not remove structural preconditions, D-I5, addressability checks or maintenance suppression.

**DC-018-2 — Node-count bookkeeping.** Maintain current G-node count at structural creation and removal, not when a drain later reports its created nodes.

Admission requires no semi-internal counter, no `Φ` bookkeeping and no restoration-quota counter. Existing terminal counts and other counts needed for unrelated functions remain subject to their own contracts.

All admission calculations use checked or sufficiently wide arithmetic.

**DC-018-3 — Derived operating limit.** The host supplies optional checked explicit-hard and policy inputs. The effective hard limit and soft limit are derived by LM-I1; the soft limit is not set directly.

The hard limit is represented by a non-exhaustive enum carrying its admission policy and checked ceiling. Its sole 2.0 case is plain node count with unrestricted restoration outside maintenance:

$$
2L+1\le H,\qquad
f(H)=\left\lfloor\frac{H-1}{2}\right\rfloor.
$$

With a policy limit, `L=min(f(H),Q)`; with an explicit hard limit alone, `L=f(H)`. With policy alone, `H=2Q+1` and therefore `L=Q`.

A present effective hard limit must be at least three. A present policy limit must be at least one. All arithmetic and capacity checks precede acceptance.

A policy-derived pair whose exact `2Q+1` is unrepresentable or unaddressable is refused. It is not accepted with a smaller hidden ceiling.

The API associates the relation with the enum case. Other cases and runtime changes between admission policies are future work.

## AC-I1 — Admission outcome accounting

A recorded budget refusal means that an otherwise eligible creation reached budget admission and failed its prospective-measure test against the active admission ceiling. A policy decline is recorded separately.

A suppressed restoration, failed threshold test, geometric finality, creation-controller decline or churn-policy decline is not a budget refusal. Diagnostic counter exhaustion is observable and does not change mutation behavior.

**Argument.** Classifying outcomes at the branch that determines them separates the ceiling mechanism from policy. Marking counter exhaustion prevents a saturated count from appearing exact.

**Falsifiers.** Counting maintenance suppression as budget refusal; omitting an executed admission refusal; or treating a saturated counter as complete evidence.

**DC-018-4 — Outcome diagnostics.** Implement AC-I1 using the existing mutation/admission diagnostics owner.

Expose budget refusals separately from policy declines. Distinguish split and restoration outcomes sufficiently to test the interval guarantee and measure churn. Report diagnostic saturation or loss of count validity.

Policy rejection before admission is not a budget refusal. A read-only capacity probe is not a creation attempt. Refusal of a limit-setting request is a separate operation result.

These are ready-state diagnostics. Degraded serialization may preserve their raw stored fields, but 2.0 offers no diagnostic graph-read interface through the degraded object.

**DC-018-5 — Runtime limit publication.** Implement LM-I1 and LM-I2.

For a meaningful explicit-hard-limit setting or removal, require a present `Q` that binds both before and after:

$$
\mathop{\mathrm{policy\char95 binds}}(H,Q)
\iff Q\text{ present and }
Q\le\left\lfloor\frac{H-1}{2}\right\rfloor.
$$

The old and prospective `H` are effective ceilings, irrespective of source. Equality is accepted.

Installing the first explicit hard limit at runtime requires the policy limit first. The policy already supplies an effective `H=2Q+1`; installation is an ordinary move from that ceiling. A prospective explicit ceiling smaller than `2Q+1` fails the binding test. Construction may instead establish a valid initial explicit-hard-only state.

Removing an explicit hard limit is accepted only while policy binds. The prospective state has no explicit input but has effective hard limit `2Q+1`, derived from policy. Validate the pair before publication. Removing the explicit input does not remove budget enforcement.

Reject unless the binding predicate holds for both old and prospective states. All validation and arithmetic precede commit. Rejection from ready changes neither limits, graph state nor ready ownership.

An accepted hard-limit move or removal preserves `L=Q`, performs no eviction and publishes only the validated limit state. It does not change the admission policy.

A policy limit above `f(H)` under an explicit hard limit is accepted and stored as nonbinding. The hard relation sets `L`. A later meaningful hard-limit move or removal is rejected until policy is lowered to bind.

Policy-limit setting stages its validated prospective inputs and derived limits, performs any required removal-only maintenance, and then publishes the entire new limit state. Changing `Q` also changes `H=2Q+1` in derived mode. This is a policy-setting transition, with its contraction/publication contract, rather than a separate hard-setting operation. Interruption follows ADR-M-047; the setter cannot be resumed on a degraded object in 2.0.

The reporting and removal interface is:

- a request that leaves the complete limit state unchanged reports an unchanged no-op;
- removing a policy limit is allowed when the resulting pair is valid;
- setters report typed pre-write refusal and changed/unchanged outcomes;
- binding at equality is reported as “Both.”

Equality of numeric ceilings alone does not mean the complete state is unchanged. Installing explicit `E=2Q+1` in a derived state changes the source; removing that explicit input changes it back. The report distinguishes an unchanged numeric ceiling from a changed source. Both source transitions obey the binding rule and perform no eviction.

If no explicit input exists, another request to remove it leaves the derived ceiling in force. It reports unchanged; it does not remove the effective ceiling. To reach a state with neither input, the policy input must also be removed under its operation contract.

Removing policy while an explicit ceiling remains leaves an explicit-hard-only state. Every meaningful hard-limit move or removal then refuses until policy is set again.

Typed refusal reasons distinguish invalid value or pair, unaddressable derived ceiling, missing policy and nonbinding-before/after conditions. A post-write failure is degradation, not an unchanged validation rejection.

## Alternatives considered

| Measure and restoration policy | Interval growth | Required relation | Reserve at maximal valid `L` | Cost and disposition |
|---|---:|---:|---:|---|
| `Φ=n+S`; unrestricted outside maintenance | `2` | `L+2≤H` | `2` measure units | One-child nodes cost two units; restoration is measure-neutral. Not selected. |
| Plain `n`; restoration always held back | `2` | `L+2≤H` | `2` nodes | Missing-half restoration unavailable; skip path used. Not selected. |
| Plain `n`; at most `r` restorations per interval | `2+r` | `L+2+r≤H` | `2+r` nodes | Interval quota and policy declines. Not selected. |
| **Plain `n`; unrestricted outside maintenance** | **`L+1`** | **`2L+1≤H`** | **`H−⌊(H−1)/2⌋` nodes** | **Selected. No restoration quota; larger conservative reserve.** |

The selection keeps the operating measure equal to host-visible node count and leaves restoration unrestricted outside maintenance. It pays with reserve rather than additional admission bookkeeping or restoration-policy declines.

## Argument

Let `n0` and `S0` be the G-node and semi-internal counts immediately after a successful maintenance boundary.

Before the next maintenance:

1. An observation attempts at most one split.
2. A split adds two terminal children to a terminal parent and does not increase `S`.
3. Each restoration adds one terminal child and consumes one semi-internal parent.
4. Contraction and standard or skip promotion change only the V-tree.
5. No G-node removal occurs before maintenance; once removal starts, restoration is suppressed through trailing repair.

Thus at most `S0` restorations occur, even across several drains within the scope:

$$
n_t\le n_0+S_0+2.
$$

Every nonempty finite G-tree has a terminal, so `S0≤n0−1`. Starting from `n0≤L` gives

$$
n_t\le2n_0+1\le2L+1,\qquad
n_t-n_0\le S_0+2\le L+1.
$$

`S0` is a mathematical quantity; production admission need not store it.

Without a split, omit the two-node contribution. Decay and other restoration-producing, nonsplitting mutations satisfy that smaller bound when they start from the same boundary premise.

During maintenance no creation occurs. The relation `2L+1≤H` covers the whole interval for either source of effective ceiling.

**Bulk insertion.** Each inner observation completes repair and maintenance before the outer scope advances. Each therefore starts at `n≤L` and has its own `L+1` allowance. Bulk size does not multiply the reserve. The outer ready capability remains withdrawn across those boundaries.

An unwind performs no maintenance. Once commit began, the owner remains degraded and no subsequent ordinary interval is available in 2.0.

**Policy-limit setting.** The setter performs non-writing validation, stages its target and any recomputed effective hard limit, and runs removal-only maintenance if needed. No split or restoration occurs in its scope, including trailing repair. Its creation growth is zero.

A policy decrease may require more than `Lnew+1` removals because the graph began under a larger target. BM-I2 supplies termination. Publication establishes `n≤Lnew` before the new effective ceiling applies.

**Moving limits.** Between publications, creations obey the current `H`; other structural steps do not increase `n`. At publication, LM-I2 supplies `n≤Hnew`. This extends the ceiling induction.

While a policy decrease is pending, the old committed `H` remains active, including when it was derived from the old `Q`. Publication occurs after `n≤Lnew≤Hnew`. If no ceiling was previously active, the bound begins at publication.

For an explicit-hard-limit move or removal, readiness gives `n≤Lold`; policy binding gives `Lold=Lnew=Q`, and the relation gives `Q≤Hnew`. No removal is required.

In derived mode, `f(2Q+1)=Q`, so the binding test is satisfied at equality. Installing an explicit ceiling uses that existing state as its starting point. Removing a binding explicit ceiling yields the same derived state. These transitions need no special admission exception.

These relations are sufficient, not necessary. Absence of budget refusal also needs BM-I3’s remaining premises.

## Shrink and grow sequences

To shrink an explicitly limited graph, lower the policy limit and complete maintenance, then move the explicit hard limit to a value whose implied maximum still admits that policy limit.

To grow it, move the explicit hard limit while the policy limit still binds, then raise the policy limit. Raising either limit does not itself create resolution.

For example, `E=100,Q=49,H=100,L=49` can become `Q=24`, contracting to `n≤24`, then `E=50,H=50` without eviction. Reverse by setting `E=100` while `Q=24` still binds, then `Q=49`.

With `Q=10` and no explicit input, the readout is `H=21`, source **DerivedFromPolicy**, `L=10`, binding **Both**. Installing `E=20` is rejected; installing `E=21` or a larger valid ceiling passes the moving rule. Installing `E=21` changes the source without changing the numeric ceiling or soft limit. Removing that explicit input returns to derived `H=21`.

In derived mode, lowering `Q` contracts to its new target before publishing both the new `Q` and `H=2Q+1`. Raising `Q` raises the derived ceiling and target after validation. With an explicit input, policy changes leave that input fixed. The source therefore describes a real policy distinction, not merely a display label.

## Alternative considered: a depth-gated reserve

For creation depth `Dc` and buffer `b`:

$$
R=\max(3^{b+1},\thinspace2(D_c-1)).
$$

The first term counts shallow entries, not every structurally ineligible entry. The second reserves for a gate’s one-level-per-call adjustment. Neither supplies terminal-removal progress.

At buffer one, the expression equals nine only when the convergence term is no larger.

## Worked comparisons

A lower policy limit lowers the effective soft limit and leaves additional reserve.

For `H=1000`, `b=1`, `Dc=1`:

| Alternative | Maximal `L` | Reserve |
|---|---:|---:|
| Depth-gated expression | 991 | 9 |
| `Φ` | 998 | 2 measure units |
| Plain count, no restorations | 998 | 2 nodes |
| Plain count, quota `r` | `998−r` | `2+r` nodes |
| **Plain count, unrestricted — selected** | **499** | **501 nodes** |

For `H=100`, `b=3`, `Dc=1`:

| Alternative | Maximal `L` | Reserve |
|---|---:|---:|
| Depth-gated expression | 19 | 81 |
| `Φ` | 98 | 2 measure units |
| Plain count, no restorations | 98 | 2 nodes |
| Plain count, quota `r` | `98−r` | `2+r` nodes |
| **Plain count, unrestricted — selected** | **49** | **51 nodes** |

Quota rows require a nonnegative quota and valid root-state limit. Reserve alone does not compare retained resolution.

On every G-shape,

$$
n\le\Phi\le2n-1.
$$

A boundary promise `Φ≤L` belongs only to a `Φ`-limited realization. It is not the selected plain-count promise; a plain-count boundary may have `n=L` and `Φ>L`.

The identity

$$
S=(n-T)-(T-1)
$$

and the worked admissibility proof for `Φ` remain mathematical results, not requirements for a semi-internal admission counter.

## Observable limit state

A ready reader can obtain one coherent snapshot containing:

- explicit hard-limit input `E`, or absence;
- effective hard-limit enum value `H`, or absence;
- hard-limit source: **Explicit**, **DerivedFromPolicy**, or **None**;
- policy limit `Q`, or absence;
- derived soft limit `L`, or absence;
- binding source;
- the admission ceiling, if separately exposed, equal to `H`.

| State | Effective hard limit and source | Binding source |
|---|---|---|
| Explicit hard only | `H=E`, Explicit | Hard relation |
| Policy only | `H=2Q+1`, DerivedFromPolicy | Both |
| Explicit hard and `Q<f(H)` | `H=E`, Explicit | Policy |
| Explicit hard and `Q=f(H)` | `H=E`, Explicit | Both |
| Explicit hard and `Q>f(H)` | `H=E`, Explicit | Hard relation |
| Neither input | Absent, None | None |

The explicit-hard-only row describes the state permitted by construction or policy removal; it does not authorize runtime installation without a policy limit.

The derived mode is reported as having an effective hard limit. It is not reported as having an explicit host input that was never supplied.

A degraded object offers no limit accessor in 2.0. Its archive preserves recorded fields as unverified data; an archive is not a successful soft-bound certificate.

## Consequences

The ceiling does not depend on a protected depth floor, gate lag or eviction-progress conjecture. The soft bound depends on complete maintenance.

**To support an operating target of `N` G-nodes, the effective hard limit must be at least `2N+1`.** About half is transient reserve. It buys the absence of a restoration quota or outside-maintenance restoration restriction; it does not promise attainment or retained resolution.

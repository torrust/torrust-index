# ADR-M-043: Consistency Site Inventory

**Updated:** 2026-12-06

This inventory accompanies [Value consistency without diagnostic projection](043-value-consistency.md). Paths below are relative to `packages/mudlark`; line anchors describe the tree at `988df7635164bff83505b4a877b860e92e9a8537`. Observed predicates are distinguished from proposed replacements. A site is a logical predicate, not a count of conversion calls, loop iterations or callers. `P(v)` means `Inspectable::to_f64_approx(v)`; it is not an exact embedding contract.

## Generic value predicates

`R(e)` below means the existing rejection predicate `a != b && abs(a-b) > e`; `A(e)` means the existing acceptance predicate `a == b || abs(a-b) < e`. They differ at the boundary and on NaN. “Release callable” includes explicitly invoked diagnostic APIs: `invariants` is a public, unconditionally compiled module, even though its intended callers are tests. The plateau feature is `dynamic-contour-tracking`.

| ID | File, function and line | Values and arithmetic observed | Projection/tolerance | Reachability and failure | Proposed relation |
| --- | --- | --- | --- | --- | --- |
| C01 | `src/invariants.rs`, `check_g_i1_summation`, 396–400 | Own plus left/right subtree sums versus stored G-sum; absent children become floating zero | Sum of P(terms), `R(1e-9)` | Release callable; append error string, `assert_invariants` wrapper panics | Native checked sum relation |
| C02 | `src/invariants.rs`, `check_g_i4_entry_consistency`, 442–445 | G-own versus backing V-entry intensity | P on both, `R(1e-9)` | Release callable; append error | Native copy coherence for every value type |
| C03 | `src/invariants.rs`, `check_v_i1_structural_sum`, 494–495 | Cached child intensity versus authoritative intensity | P on both, `R(1e-9)` | Release callable; append error; missing child is separately reported | Native copy coherence |
| C04 | `src/invariants.rs`, `check_v_i1_structural_sum`, 505–509 | Structural V-intensity versus sum of cached child intensities | Floating sum of P(cache), `R(1e-9)` | Release callable; append error | Native sum, using authoritative children after copy check |
| C05 | `src/invariants.rs`, `check_clean_accounting`, 686–690 | Sum of V-entry intensities versus G-root sum | Floating sum of P(entries), `R(1e-9)` | Release callable; append error | Native checked sum relation |
| C06 | `src/invariants.rs`, `check_plateau_sum_consistency`, 975–978 | Basis G-sums versus plateau sum | Floating sum of P(basis), `R(1e-9)` | Release callable with plateau feature; silently filters unoccupied basis IDs, then appends sum error | Check occupancy and report every absent basis node, then use native checked sum relation |
| C07 | `src/evict.rs`, `evict_tip`, 90–99 | Recompute `own_new + (left_sum + right_sum)` in V and compare with old parent sum | P on native totals, strict `abs(a-b) < 1e-9`, no equality short circuit | Predicate is debug assertion; panic in debug. Recompute and assignment execute in release too | Native checked conservation or a priori sum enclosures with before/after counts |
| C08 | `src/graph_plateau.rs`, `normalize_plateaus`, 954–959 | Per-key collected element sum versus sweep plateau sum | Floating sum of P(elements), `A(1e-9)` | Debug only and plateau feature; debug assertion panics | Native per-key sum relation |
| C09 (retired) | No active site | Both operands rebuild unchanged G values; no consistency comparison remains. | None | Retired without renumbering. |
| C10 | `src/graph_plateau.rs`, `debug_check_plateau_sums`, 1064–1070 | Tracked plateau sum versus sum of basis G-sums | Floating sum of P(basis), `A(1e-9)` | Ordinary assertion; debug or release DEBUG tracing with plateau feature. `observe` calls it at 170; normalization's calls are debug-gated | Finding-producing native/a priori sum check, profile-specific wrapper |
| C11 | `src/contour_range.rs`, `debug_assert_contour_range_invariants`, 402–406 | Native V fold of basis sums versus stored contour energy | P on native totals, `A(1e-10)` | Entire function debug-gated; debug assertion panics; called from `graph_query::contour_range` | Native deterministic replay with invalid-value check; no independent conservation claim |
| C12 | Same file/function, 418–425 | Cross-plateau energy versus contour energy minus plateau energy | P first, subtraction in f64, `A(1e-10)`; skips NaN expected difference | Debug only; debug assertion panics unless skipped | Native checked subtraction replay; indeterminate for IEEE undefined subtraction involving admitted infinity |
| C13 | `src/graph_plateau.rs`, `debug_assert_plateau_mirror_consistency`, 106–114 | Tracked plateau map versus `build_plateaus`; derived map/plateau equality includes sums as well as geometry | No projection or tolerance; native `PartialEq` | Debug or release DEBUG tracing with plateau feature; logs divergence, does not assert despite name | Exact map structure, policy-based sum fields |
| C14 | `src/graph_plateau.rs`, `plateau_after_observe`, 1385–1392 | Native fold of basis G-sums versus incrementally maintained plateau sum | No projection in predicate; native `assert_eq!`; projections at 1381/1396 only format evidence | Debug-gated with plateau feature; ordinary assertion panics | Native checked exact relation or a priori enclosures for regrouped floats |
| C15 | `src/graph_plateau.rs`, `plateau_recompute_sums`, 1641–1647 | Repeat same native fold just assigned to plateau sum | No projection/tolerance; native `assert_eq!` | Debug-gated with plateau feature; ordinary assertion panics | Deterministic copy/replay equality, explicit invalid-NaN handling; independent conservation witness needed |

For the proposed IEEE policy, the domain flag gates sum-conservation claims; the additional plateau-history flag gates C06, C08, C10, C13 sums and C14 only. C02/C03 remain native copy checks, and C11/C12/C15 remain native replay checks with explicit invalid-value handling. The `Opaque` policy declines every sum relation. The structured report and wrapper behavior are specified in the decision record.

Active sites are C01–C08 and C10–C15: fourteen exact-capable generic predicates, eleven using approximate projection in the predicate and three using native equality. C09 is retired without renumbering. Historical projection counts describe the earlier inventory, not additional active checks. No generic predicate is float-only or test-only: debug-only production checks are not test-only. C13's repeated per-key map comparisons are diagnostics of the same map predicate, not additional independent consistency invariants. C11 and C12 replay the fold and subtraction in `graph_query::contour_range` on unchanged locals, just as C15 repeats its assignment. All three are close to tautological for deterministic finite arithmetic; initial negative witnesses must mutate the result between production and checking. C11/C12 can use a crate-internal `ContourRange` test because the checker module is `pub(crate)`. C07 writes back its regrouped parent sum without recomputing G ancestors, which can retain one-ulp-scale differences for floats. C13's native whole-map equality can log false divergence after float regrouping.

## Other value checks and numerical boundaries

| File and function | Observed behavior | Why separate |
| --- | --- | --- |
| `src/pewei.rs`, `Pewei::validate`, 316–325 | `checked_sub` of baseline and then visible children; returns `GeometryError` on `None`; release reachable. Floats always return `Some`, including negative/nonfinite results | Two representability guard expressions, not equality comparisons; relevant to reconstruction safety and the subtraction contract |
| `src/pewei.rs`, `descend`, 753–771 | Right/left hidden-half remainders use `checked_sub` then `expect`; release panic on `None` | Arithmetic precondition, not a tolerance check; validation coverage must match both visibility orientations; see the independent [geometry-validation amendment plan](042-geometry-validation-amendment-plan.md) |
| `src/observe.rs`, `observe`, 68–79 | Updates own through `Observation::accumulate`, then debug-asserts own is at least zero | P2 domain guard, not a guarantee of nonnegative input: negative-delta cancellation to zero passes. Plateau bounds need input-history evidence; G/V bounds use nonnegative finite represented own leaves and the count. Proposed domain enforcement refuses a negative prospective own in every profile before writing it. |
| `src/rebalance.rs`, `rebalance`, 1466–1471 | DEBUG tracing or debug builds trigger a plain assertion that residual native governance violations are empty | Separate from C01–C15; proposed release logging with retained debug assertion makes the same optional-tracing wrapper decision explicit. |
| `src/invariants.rs`, `check_v_i3_max_uncle`, 536–545 | Calls native `rebalance::is_violated`; projections only appear in error text | Governance order is already native, not a conservation equation |
| `src/diagnostic.rs`, `diagnose_missed_violation`, 192–208 | Computes projected max uncle and projected `is_violation` field for an error event | Diagnostic classification can itself be misleading after projection; replace the flag computation with native ordering, retain projected numbers as labels |
| `src/graph_query.rs`, contour/range computation; `traits/proratable.rs` | Approximate pro-rating is an operation that can introduce error even for an exactly additive value | Do not assert exact equality between distinct pro-rating expressions solely because the accumulator selects `Exact`; C11/C12 compare their actual stored terms, not an ideal continuous integral |
| `src/testing/runner.rs`, `run_checked`, `run_soft_checked`, `run_budget_checked`, diagnostic runners | Delegate to invariant APIs; hard wrappers panic, soft wrappers return/print findings | No additional numerical comparator; helpers can be compiled outside test binaries under their module gates |

## Projection uses retained for display or synthesis

The source-line search in the named tree reports `to_f64_approx` on 22 lines of `invariants.rs`, 3 of `evict.rs`, 8 of `graph_plateau.rs` and 4 of `contour_range.rs`. A line can contain multiple calls or serve both comparison and formatting; these are not site counts. The following ten file/function contexts contain display uses, including failure-message projections. Nine projection-bearing lines in `diagnostic.rs` belong to three contexts, with the classification caveat above.

| File and function context | Uses | Build/failure behavior |
| --- | --- | --- |
| `src/invariants.rs`, `dump_gtree`, 178 | G-sum and own in formatted dump | Release callable; display, no numerical decision |
| `src/invariants.rs`, `dump_plateaus`, 229 and 256 | Plateau sum and basis G-sum | Feature gated; display |
| `src/invariants.rs`, `check_g_i1_summation`, 404 | Own in failure text | Only after a finding; C01 separately counts predicate |
| `src/invariants.rs`, `check_v_i1_structural_sum`, 501–502 | Cached/actual values in failure text | Only after finding; C03/C04 separately count predicates |
| `src/invariants.rs`, `check_v_i3_max_uncle`, 543–544 | Intensity and max uncle in error text | Native violation already decided |
| `src/evict.rs`, `evict_tip`, 98–99 | Recomputed and old parent sum | Assertion message; C07 is predicate |
| `src/graph_plateau.rs`, `plateau_after_observe`, 1381 and 1396 | Basis state tuple and delta in assertion context | Debug block; C14 is native predicate |
| `src/diagnostic.rs`, `diagnose_missed_violation`, 192–208 and 281 | Uncle list/max, current/parent/grandparent/ancestor intensity, event flag | Release tracing; display except projected diagnostic flag noted above |
| `src/diagnostic.rs`, `Gn::fmt`, 329 | G-sum display | Release callable |
| `src/diagnostic.rs`, `Pl::fmt`, 353 | Plateau sum display | Release callable with plateau feature |

`debug_check_plateau_sums` also displays its projected operands, but those same conversions feed C10 and are counted there. C11/C12 format already projected local variables rather than extra conversion calls. `Inspectable`'s declaration, implementations, links and conversion doctests describe/prove conversions; they are not accumulated-value checks. `Weighable` mentions `to_f64_approx` only in documentation distinguishing probability from diagnostics; its actual `weight` methods remain correctness-critical sampling operations.

`src/testing/plan.rs` uses projection and `from_f64` to synthesize test inputs in `adversarial_zigzag` (132), `cousin_rivalry` (250), `neighborhood_burst` (325), `staircase` (411), `sawtooth` (612) and `pulse_decay` (646). These six generator contexts are neither display nor consistency checks and deliberately create approximate inputs. `src/tests/traits.rs::{u64_to_f64_approx,f64_to_f64_approx,f32_to_f64_approx}` test conversion with binary64 epsilon; they do not justify projected sum equality. `src/tests/decay.rs` uses projections to capture before/after values and compare attenuation behavior; those numerical test expectations do not define a generic consistency policy.

## Initial test locations

Concrete tests compare totals to constants, saved values or other totals through native equality, absolute difference or a stated numerical bound. They are test-only, including release tests, and panic on failed assertions. The following function-name inventory identifies useful existing accumulated-value expectations for implementation; it excludes coordinate widths, random-number checks and string/structural assertions. These tests are input-specific witnesses, not additional generic predicates, and their numerical allowances must not automatically become the policy relation.

| File | Functions and existing comparison purpose |
| --- | --- |
| `src/tests/decay.rs` | `decay_uniform_global_scales_all_nodes`, `decay_uniform_global_all_own_scaled`, `decay_uniform_subtree_scales_only_target`, `decay_selective_q1_root_undecayed`, `decay_selective_midpoint_matches_attenuation`, `decay_selective_coarse_persists_fine_fades`, `decay_selective_subtree_leaves_other_half_unchanged`, `decay_composition_k_steps`, `decay_energy_conservation_uniform`, `decay_energy_conservation_selective`, `decay_noop_at_attenuation_one`, `decay_noop_at_attenuation_one_with_q`: projected before/after own or aggregate values and operation-specific tolerance checks. |
| `src/tests/decay_f64_depth.rs` | `f64_decay_energy_conservation_uniform`, `f64_decay_selective_q1_root_undecayed`, `f64_decay_subtree_scoped`, `f64_decay_annihilation_zeroes_all`, `f64_decay_noop_at_attenuation_one`: concrete float energy/own behavior. |
| `src/tests/pewei.rs` | `total_energy_f64`, `extract_via_graph_creator_conserves_energy`, `reconstruct_from_graph_energy_conservation`, `reconstruct_from_graph_full_depth_conserves_energy`, `reconstruct_concentrated_observation`, `reconstruct_f64_coordinates`, `reconstruct_cross_check_against_range_sum`: total/reconstructed energy with float or integer pro-rating allowances. |
| `tests/cross_type.rs` | `f32_f32_energy_conservation`, `f32_f32_extract_and_reconstruct`, `f32_f32_range_sum`, `f32_f32_decay`, `u128_f64_energy_conservation`, `u128_f64_single_observation`: explicit binary32/binary64 value expectations. |
| `tests/graph_extract.rs` | `extract_reconstruct_energy_conserved`, `extract_f64_coordinates`: extraction/reconstruction energy. |
| `tests/graph_range.rs` | `range_sum_f64_prorate`, `range_sum_f64_range_from`, `range_sum_f64_unbounded`: numerical range totals, with pro-rating distinct from sum consistency. |
| `tests/depth_geometry.rs` | `wide_graph_publishes_top_boundary_and_queries_top_unit`: binary64 epsilon for concrete range-total comparisons. |
| `tests/negative_f64.rs` | `debug_exact_cancellation_to_zero_does_not_panic`, `release_exact_cancellation_to_zero`, `release_observe_negative_delta_goes_below_zero`, `release_total_sum_is_algebraic_sum_of_deltas`: signed-history/total behavior. These prevent claiming that nonnegative stored values certify nonnegative deltas. |
| `tests/pedagogy_advanced.rs` | `step_15_reconstruct_energy`, `step_16_reconstruct_truncation`: reconstruction energy and truncation allowances. |
| `src/tests/decompose_basis.rs` | `assert_basis_properties`: native unsigned contour energy and cross-energy identities; use its operation targets, but a separate crate-internal mutation witness is needed for C11/C12. |
| `src/pewei.rs`, `Pewei::reconstruct` doctest | Native unsigned reconstructed total versus image energy with `abs_diff <= 8`, a pro-rating allowance, not a generic consistency tolerance. |

Sentinel enables `dynamic-contour-tracking` explicitly in its dependency declaration, and the feature is also in Mudlark's defaults. C10 is therefore reachable in Sentinel release builds with a DEBUG subscriber; it is not merely a hypothetical optional configuration. The source of arithmetic counts and the handling of mixed-precision input are specified in the decision record rather than inferred from these concrete test tolerances.

The listed negative-float tests describe observed behavior, not the new domain contract. The decision record names all-profile nonnegative refusal witnesses, retains cancellation-to-zero cases, and moves the negative-value behavior cases to the signed float wrapper while retaining their governance-limit warnings.

Admitted infinite values preserve ADR-M-038 behavior. Infinity-dependent numerical assessments, including undefined detached subtraction, are indeterminate rather than panic-triggering violations; native equal-infinity copy checks remain possible. The decision record names the infinity tests retained in migration and separates NaN-own refusal from admitted infinity.

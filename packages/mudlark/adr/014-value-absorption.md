# ADR-M-014: Value Absorption Semantics

**2.0 qualification:** ADR-M-044 selects a checked receiving deposit and law-selected G maintenance after nonzero absorption. IEEE values refold G ancestors and reconcile plateau references; a general unqualified carrier refolds G ancestors and current plateau bases. Declared exact addition permits retaining unchanged enclosing totals. Exact-zero absorption retains the ghost fast path.

**Status:** Decided

**Date:** 2026-02-25

**Prior update:** 2026-03-03

**Updated:** 2026-12-06

**Spec divergence:** The shipped graph withdraws the child's V leaf before the adjacent G unlink and deposit, then refolds the receiving paths and completes affected plateau maintenance. The value-ordered budget maintenance of ADR-M-048 uses this transfer for each removal.

**API:** §API M-5.2 (`GraphOwner::maintain` — absorption on removal)

**Surface:** 3 (Emulsion)

**Spec references:** §IDEA M-12.4 (absorption semantics), §IDEA M-12.5 (the eviction operation — Steps 1–10), §IDEA M-12.5.1 (Two-Path Coverage Lemma), §IDEA M-12.9.3(G.1) (ghost numerical fast path — skip redundant zero updates), §IDEA M-8 (observation flow — energy conservation identity).

**Related ADRs:**

- [ADR-M-003](003-violation-tracking.md): violation tracking strategy
  (sources 1–2, ancestor-walk pattern)
- [ADR-M-012](012-g-sum-recomputation.md): G-sum recomputation —
  absorption refolds changed parts where algebraic conservation does not
  establish the required stored fold (see Consequences)
- [ADR-M-013](013-eviction-eligibility.md): terminal eligibility and root exclusion
- [ADR-M-015](015-eviction-scan-design.md): scan trigger, ordering,
  batching, trailing rebalance
- [ADR-M-016](016-semi-internal-state.md): semi-internal state
  representation (parent transitions after absorption)
- [ADR-M-027](027-observation-receiving-reframe.md): `is_exposed` /
  `is_evictable` flag split — semi-internal nodes are exposed but
  not evictable

## Context

Eviction removes a terminal G-node from the tree. The evicted
child's `sum` (equal to `own` for a terminal) represents real
observation energy. Discarding it would violate energy
conservation. Re-distributing it across multiple nodes would add
complexity. The spec prescribes a single clean operation: the
parent absorbs everything (§IDEA M-12.4).

Two G-Tree invariants are at stake:

- **G-I1 (Summation):** `g.sum = g.own + Σ children.sum` for every
  G-node (§IDEA M-5.4).
- **G-I4 (Entry Consistency):** `g.entry ≠ null ⟹ g.entry.int =
g.own` (§IDEA M-5.4).

And a global accounting identity:

- **Energy conservation under exact standard accumulation without decay:** the G-root's `sum` equals the total of represented observations; the V-Tree's total intensity equals the G-root's `sum` (§IDEA M-8, §IDEA M-12.4).

## Decision

### Absorption rule (§IDEA M-12.4, §IDEA M-12.5)

When terminal G-child `c` is removed, its G-parent `p` absorbs the child's energy. Membership, values, old adjacency and required identities are captured before commit, and the receiving value is checked before either source is overwritten. An unavailable deposit refuses before the eviction's first write:

```
p.own += c.sum
```

The child's V-leaf is withdrawn before the parent's V-entry is raised. Removal-path refolds and removal, collapse, reparenting and changed-uncle candidates are retained. G withdrawal, unlink and absorption form a primary transfer block, so no designated fold counts both source and replacement. Storage retained for unlinking is not a second live part. The parent then transitions state (§IDEA M-12.4):

- **Had 2 children → semi-internal.** One child vacated; the
  sibling remains. The parent is now partially exposed, receiving
  observations in the vacated half.
- **Had 1 child → fully exposed (terminal).** Both children gone.
  The parent sits on the contour at one level shallower.

For qualifying nonnegative exact values, withdrawal lowers the intermediate total and deposit restores it. That monotonicity supports the receiving increase's off-path argument but does not replace removal-path coverage.

### G-sum is invariant under terminal absorption

Under declared exact realised addition, the final G-sum is algebraically invariant under absorption of a terminal child. This does not excuse a designated intermediate fold that has not yet been updated.

Proof of the end-state identity (§IDEA M-12.5):

```
Before:  p.sum = p.own_old + c.sum + sibling.sum
After:   p.own_new = p.own_old + c.sum        (absorption)
         c removed: p.sum = p.own_new + 0 + sibling.sum
                         = (p.own_old + c.sum) + sibling.sum
                         = p.own_old + c.sum + sibling.sum
                         = old p.sum  ✓
```

When `c` is the only child (no sibling), `sibling.sum = 0` and the
identity holds trivially. When both children are evicted in the same
pass, each absorption independently preserves `p.sum`.

For other arithmetic, the algebraic identity does not establish equality of stored values after regrouping. The parent and its ancestors are refolded from their current own and child sums after nonzero absorption, carrying their evidence with the centers. The G-side cost then includes the ancestor walk; a stale scalar is not treated as fresh evidence. An unqualified non-IEEE carrier also refolds its maintained plateau bases from current parts. IEEE values reconcile unchanged references and rebuild changed bases instead.

**Both trees conserve represented energy algebraically** (§IDEA M-12.4).
Under declared exact addition, the G-Tree root's sum is unchanged and the V-Tree's
total intensity is also unchanged:
the parent's entry gains `g.sum` while the evicted entry (also
carrying `g.sum`, since `g` is terminal) is removed. The two trees'
totals remain equal after eviction, preserving the accounting
identity from §IDEA M-8. IEEE refolding can change stored totals by
rounding; the paired radii and retained count assessment check their
relation.

**Implementation:** check the receiving deposit before writing, then assess the prior parent sum against an independent current-operand fold. An unavailable independent fold is indeterminate; a completed mismatch remains a violation. Under declared exact addition the unchanged enclosing sum is retained without requiring another represented fold. Other carriers refold the G ancestor path with checked additions. For IEEE values, translate the previous radius by the child reference uncertainty and absorption rounding before comparing it with the fresh fold. The count certificate does not apply across this leaf-reference change.

### Ghost fast path (§IDEA M-12.9.3(G.1))

When `c.sum = 0` is a proven exact identity, absorption leaves `p.own` unchanged. The receiving scalar addition and its numerical propagation can be skipped. Structural transfer, removed-path refolds, candidate coverage, flags, counts, plateau maintenance and deallocation still execute (§IDEA M-12.5).

The selected fast path avoids redundant numerical work for a zero-identity absorption; it does not establish a total contraction-work bound. The estimates in §IDEA M-12.9.3 depend on open hypothesis (C), and §THEORY M-A.7 supplies no quadratic-height replacement when P4 fails. Topology changes still require complete coverage and other maintenance. The IEEE exact-zero eligibility condition is specified by ADR-M-044.

### V-entry intensity update (§IDEA M-12.5)

The child's represented V-entry value is withdrawn before the parent's V-entry is raised to maintain G-I4. Complete removal-path refolds precede that raise; it occurs in the resulting topology. For a nonnegative terminal child, this order transfers the value without a transient V-sum above the graph's total. A signed child can have different intermediate headroom requirements.

```text
capture child and parent values, topology and entry identities
withdraw child V-leaf and refold the removal path
unlink child and deposit its captured value into the parent G-node
retain justified unchanged aggregates or refold current G and plateau sums
raise parent V-entry in the resulting topology; refold its path
refresh flags and counts; retain both paths' violation candidates
```

Each intensity write also updates the consistency evidence and the
entry's error radius in the implementation.

The parent's entry persists: it had a child when that child was selected, so it was nonterminal at selection and could not itself be selected. This argument uses current topology, not a frozen candidate list.

### Violation tracking after absorption (§IDEA M-12.5)

Eviction creates violations from **two** sources:

**(a) Absorption intensity increase.** The intensity
increase on `p`'s V-entry may cause max-uncle violations (V-I3),
exactly as an observation does. The same ancestor-walk pattern from
[ADR-M-003](003-violation-tracking.md) (sources 1–2) is performed:

```rust
let mut check_id = Some(p_entry_id);
while let Some(id) = check_id {
    if is_violated(id) { violations.push(id); }
    check_id = vnodes.get(id.index()).parent;
}
```

**(b) Child withdrawal and V-Tree structural removal.**
Removing the child's V leaf before the parent's deposit changes ancestor
intensities and can change uncle shields in either direction for a signed
carrier. The selected amendment in ADR-M-003 dispatches these checks by the
V-parent's pre-removal child count:

| Child count | Case                          | Push functions                                           | §IDEA M-11.12 source |
| ----------- | ----------------------------- | -------------------------------------------------------- | -------------------- |
| any         | Refolded path and nephews     | `push_refolded_path_violations(change_point)`            | 6                    |
| 2           | Collapse (V-parent destroyed) | `push_current_candidate(collapse_sibling)`, `push_collapse_violations(collapse_sibling)` | 7 |
| 2           | Cousins' children             | `push_cousin_violations(collapse_sibling, change_point)` | 9                    |
| 3           | 3→2 transition                | `push_remaining_sibling_violations(v_parent, v_id)`      | 8                    |

The transfer pre-captures the V-Tree context (change point, surviving
sibling) before `vtree_remove_leaf` potentially destroys the
V-parent in the collapse case.

The Two-Path Coverage Lemma (§IDEA M-12.5.1) proves that the receiving and removal paths together discover every V-I3 violation that persists after the transfer and structural removal. Duplicates are filtered by the rebalance loop's re-check
(§IDEA M-11.8).

All violations queue for repair before ready publication under required maintenance ([ADR-M-015](015-eviction-scan-design.md)).

### Flag updates (§IDEA M-12.5)

After detaching child `c`, the parent's V-entry flags are updated
to maintain V-I6 and V-I6b:

- **`is_exposed ← true`** (V-I6): removing a child always exposes
  range (the parent is now on the contour for at least the vacated
  sub-region).
- **`is_evictable ← ¬has_dependents(p)`** (V-I6b): if the parent's
  remaining child was `c`'s sibling and it too was evicted (or
  was already gone), the parent is now terminal and evictable.
  Otherwise, it still has a child and is not evictable.

Then `propagate_evictable_flags` walks up the V-Tree from the
parent's V-entry, maintaining V-I7 (`has_evictable` on structural
nodes).

**Flag and candidate ordering (§IDEA M-12.5).** A key comparison reads current intensity and uncle context, not exposure flags. Flags may therefore be refreshed after the transfer's numerical paths, but they must be current before candidate selection or ready publication. Queued violations are repaired after flags and caches are refreshed.

### V-entry removal (§IDEA M-12.5)

`vtree_remove_leaf(v)` removes the evicted entry from the V-Tree.
In the 2-node case this collapses the structural parent (destroying
it and re-parenting the surviving sibling). In the 3→2 case the
structural parent survives as a 2-node. The function also nulls
`g.entry` on the backing G-node (§IDEA M-9.2).

### Plateau maintenance (§IDEA M-12.5)

After structural changes, the plateau ordered map (§IDEA M-5.6.7) must be
updated. The evicted terminal's basis element (if any) is removed,
and the parent is placed in the plateau map with its new contour
state. The implementation handles three cases: parent was already a
basis element, an ancestor's tile covered the parent, or the parent
was descendant-covered. Displaced sibling subtrees are collected
and re-placed via sorted left-to-right insertion
([ADR-M-031](031-sorted-placement-normalize-elimination.md)).

### Deallocation (§IDEA M-12.5)

The evicted G-node's arena slot is deallocated and `node_count` is
decremented by 1. `terminal_count` is decremented by 1 for the
evicted terminal; if the parent is now terminal (both children
gone), `terminal_count` is incremented by 1.

## Options Considered

### A. Absorption into parent (chosen)

Parent takes the child's energy. The algebraic total is preserved.
Exact sums retain their value; IEEE sums are refolded with radii.

### B. Distribute to nearby entries

Split the evicted energy among siblings or ancestors proportionally.
More "fair" but adds complexity and changes multiple nodes'
energies. Violates the clean-accounting property.

## Consequences

- Nonzero IEEE eviction refolds the G ancestor path and the affected V
  path. Zero-identity absorption skips the redundant numerical update;
  topology and candidate coverage work still applies.
- G propagation is required where rounded regrouping or changed parts require a fresh fold; algebraic conservation alone does not remove that work.
- The ghost numerical fast path (§IDEA M-12.9.3(G.1)) remains required for proven zero-identity absorption; IEEE eligibility follows ADR-M-044. Structural maintenance and complete candidate coverage remain required.
- Semi-internal parents re-enter the observation routing topology
  for the vacated half ([ADR-M-027](027-observation-receiving-reframe.md)).
  Legacy promotion (§IDEA M-11.6) can regrow the contour without
  re-splitting from scratch.

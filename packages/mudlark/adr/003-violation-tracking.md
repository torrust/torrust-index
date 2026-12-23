# ADR-M-003: Violation Tracking Strategy

**Status:** Decided (revised 2026-03-07)  
**Spec divergence:** Earlier sections preserve implementation and decision context. Complete dependency coverage and explicit unsuccessful drains implement the selected amendment below. Value-ordered maintenance and public owning mutation apply to completed operations. The producer catalogue governs repair scheduling without generic structural captures. Observation, contraction, promotion and successful splits schedule their stated candidates, and the nonzero absorption receiver schedules its path and nephews. The escalation composition has a witness, residual actions are generation-qualified, and the drain, eviction and split rely on primitive scheduling without neighborhood recollection. Split preprocessing uses the contraction scheduler, including when a later gate declines.

**Date:** 2026-02-24  
**Updated:** 2026-12-06

**Relates to:** [ADR-M-002](002-vtree-node-enum.md) (V-Tree node
representation — `VNode<V>`, `PackedChildren<V>`)  
**Spec:** §IDEA M-11 (V-Tree Rebalancing), §IDEA M-11.8 (rebalance loop),
§IDEA M-11.11 (side-effect violations), §IDEA M-11.12 (violation source catalogue),
§IDEA M-10.1 (split preprocessing)  
**API:** [§API M-5.2](../docs/api.md#52-gvgraphc-v-n--the-negative)
(observe pipeline — violation check step),
[§API M-6](../docs/api.md#6-surface-3--emulsion)
(`rebalance` module)  
**Surface:** 3 (Emulsion)

## Context

The V-Tree's max-uncle constraint (V-I3) may be violated when an
entry's intensity grows past its max uncle. The rebalance loop
(§IDEA M-11.8) must find and resolve all violations. Two strategies:

- **Eager:** Check for violations at the point of mutation, push
  violators onto a work queue immediately.
- **Lazy:** Scan the V-Tree during `rebalance()` to find violations.

## Decision

**Eager tracking with a `Vec<VSlotPointer>` work queue.**

### Rationale

Every intensity mutation already touches the node and its parent
during sum propagation. The uncle check reads the grandparent's
`PackedChildren` — which is in the same cache line, already loaded.
The violation check is **free in cache terms**.

Pushing a `VSlotPointer` onto a `Vec` is a single write. Scanning the
entire V-Tree to find the same violations would re-read nodes
already in hand.

> Write the check where the mutation happens. Let the compiler
> elide what it can.

### Design

```rust
struct GvGraph<C, V, const N: u32> {
    // ... arenas, roots, config ...

    /// Work queue — scoped to one mutation batch (observe, evict, decay).
    /// Built during propagation, drained by rebalance(), empty on return.
    violations: Vec<VSlotPointer>,
}
```

### Push sites

There are eleven numbered violation sources (§IDEA M-11.12). Their producers
use the push functions and primitive schedulers below; several sources share
one scheduler. Sources 1–5 were identified during
initial development; sources 6–9 were discovered while implementing
eviction when `debug_assert!` full-tree audits caught residual
violations; source 10 was added when g-contraction during promotion
created uncovered grandchild violations. Source 11 names the shared changed-uncle dependency and its additional path obligations. Source 5b is a special
sub-case of source 5 — post-split violations under non-standard
configurations — not a separate source.

The sources arise in three contexts, served by the current push
functions (§IDEA M-11.11):

| Context      | Sources     | Push functions                                                                                                              | Cost   |
| ------------ | ----------- | --------------------------------------------------------------------------------------------------------------------------- | ------ |
| Observation  | 1–2         | Changed path and off-path nephews (`push_changed_path_violations`)                                                         | O(h_V) |
| Rebalancing  | 3–5, 5b, 10–11 | `try_contract_and_schedule`, the promotion schedulers, `schedule_bootstrap_split`, `schedule_catalytic_split`, `push_contraction_child_violations` | O(h_V) when a non-exact carrier refolds; otherwise bounded local work |
| Leaf removal | 6–9         | `push_refolded_path_violations`, `push_current_candidate`, `push_collapse_violations`, `push_remaining_sibling_violations`, `push_cousin_violations`   | O(h_V) |

Source 5 (split preprocessing, §IDEA M-10.1) uses the contraction primitive's scheduler. `push_contraction_child_violations` is
resolve-dispatcher bookkeeping (§IDEA M-11.9) — a child-level check that
skips the target node `c` to avoid duplicate work.

---

#### Sources 1–2. Changed path and nephews after intensity propagation (§IDEA M-11.11.2)

Starting at the changed entry, visit each node on its path to the root and the children of each path node's off-path siblings. Check each candidate with `may_need_repair`. A changed path node may acquire a violation of its own; its changed key or evidence may also weaken satisfaction for a nephew that reads it as an uncle. The walk applies to increases and decreases in every value regime. Given coherent child caches when propagation starts, no other cached child pair changes during propagation.

Cost: O(V-depth) candidate visits, at most seven per path node.

---

#### Source 3. Grandchild dependencies covered by primitive scheduling (§IDEA M-11.11.1)

After contraction at `p` creating merged node `m`:

- Grandchildren of `p` (at most 6): uncle shield may have weakened.
- Grandchildren of `m` (at most 6): uncle context changed — their
  uncle is now their former sibling's intensity, not the
  pre-contraction uncle.

Promotion primitives check their affected grandchildren directly. Split
preprocessing uses the contraction primitive's scheduler for these groups.

---

#### Source 4. Child-level dependencies covered by primitive scheduling (§IDEA M-11.11.1)

After promotion or contraction changes `p`'s children, reparented direct children of `p` can have a new grandparent and uncle context. Primitive schedulers may also check unchanged direct children as a bounded cover; their inclusion does not mean each has a changed predicate input.

**Why distinct from source 3:** Grandchild checks (source 3) look
two levels below the restructured node. Child checks look one level
below. After contraction makes `p` a 2-node `[isolate, merged]`,
either child might be violated against its uncle at `p`'s parent.
The grandchild check misses this because it examines nodes _below_
the children, not _at_ them.

Split preprocessing uses the contraction primitive's scheduler for the
affected children; contraction and promotion schedule their affected roles directly.

---

#### Source 5. Split preprocessing (§IDEA M-10.1)

Split preprocessing contracts the receiver's parent before subdividing.
This contraction creates the same effects as sources 3–4: grandchildren
face weakened uncles and children face new uncle contexts. The contraction
primitive schedules these dependencies even if a later depth or admission
gate declines the split.

---

#### Source 5b. Post-split violations (§IDEA M-10.1)

After a catalytic split, a zero-valued structural newcomer violates V-I3
when its key exceeds every uncle's key. For a zero newcomer this requires every uncle to be negative, so P2 (minimum newcomer) cannot
hold. The receiving entry is above a positive threshold and has the same
uncles, so it already violates and remains queued across the split. P3
(idempotent addition) can fail in a wider theoretical
configuration, but the implemented accumulator contract requires zero
identity for every representable successful addition. Under standard
configurations (P2 + P3), catalytic splits are violation-free
(§IDEA M-10.4).

Bootstrap and catalytic schedulers examine the completed roles in the dependency catalogue below. A catalytic split also examines the parent path and its nephews when declared addition is not exact, including changed evidence with an unchanged centre (ADR-M-044). These schedulers cover the completed split without old/new adjacency recollection.

---

#### Resolve bookkeeping: `push_contraction_child_violations` (§IDEA M-11.11.1)

During `resolve(c)`, Phase 1 contracts parent `p`, changing the
uncle context for all of `p`'s children. But `c` itself is about to
be handled by Phase 2. `push_contraction_child_violations(p, skip = c)`
avoids a duplicate from that helper; the primitive scheduler may still
queue an uncertain `c`, which the drain safely rechecks.

This is not a distinct violation source (it covers the same class of
violations as source 4) but an implementation detail of the resolve
dispatcher (§IDEA M-11.9) that avoids redundant queue entries.

---

#### Escalation after standard promote (`escalate_after_promote`) (§IDEA M-11.10)

After `standard_promote` makes `p` a 3-node `{c₁, c₂, sib}`:

1. Find heaviest child `h`.
2. Check: is `h` violated at grandparent (direct), OR is any child
   of `h` violated at `p` (indirect)?
3. If neither → return (no cycle risk).
4. Contract `p` (isolating `h`); the contraction scheduler checks its affected nodes.
5. Re-check the trigger condition; if contraction resolved it →
   return.
6. Ensure grandparent `g` is a 2-node (contract if 3-node);
   re-check again.
7. Skip-promote `h` to `g` — breaking the cycle.

**Why needed:** Without escalation, the following infinite cycle
occurs:

```
standard_promote(c) → p is 3-node {c₁, c₂, sib}
c₁ violated → resolve(c₁): contract p → 2-node {c₁, merged}
c₁ still violated → standard_promote(c₁) → p is 3-node again → ∞
```

Even if `c₁` is not directly violated, a _child of c₁_ may be
violated against its new uncle (the indirect variant). Resolving
that child would contract `p`, then standard_promote recreates the
3-node.

Escalation detects this before it loops and takes a different
path — skip_promote — that advances `h` one level higher instead
of oscillating.

---

#### Source 6. Leaf-removal ancestor walk (`push_refolded_path_violations`) (§IDEA M-11.11.3)

Removing a V-entry calls `propagate_v_sums_from`, which refolds every structural ancestor from the change point to the root. Without a proved direction, check each refolded path node and the children of its off-path siblings. The removal producer walks both groups and checks the surviving sibling after a binary collapse. Eviction uses these producer checks without a structural recollection.

Cost: O(h_V), matching `propagate_v_sums_from`.

---

#### Source 7. Collapse: promoted node's children (`push_collapse_violations`) (§IDEA M-11.11.3)

When a 2-node parent collapses, the surviving sibling (`sole`) is
re-parented to the grandparent. Children of `sole` now see entirely
different uncles — the grandparent's other children, rather than the
removed entry.

**Why distinct from source 6:** The ancestor walk walks _upward_
from the change point, checking siblings' children. But `sole` is
now a _child_ of the grandparent, not a sibling — the walk doesn't
examine its children.

---

#### Source 8. 3→2 transition: remaining siblings' children (`push_remaining_sibling_violations`) (§IDEA M-11.11.3)

When an entry is removed from a 3-node parent (making it a 2-node),
the remaining siblings' children lose the removed entry as a
potential uncle. If the removed entry was the heaviest uncle,
`max_uncle` decreases, potentially violating the remaining
siblings' children.

---

#### Source 9. Collapse: cousins' children (`push_cousin_violations`) (§IDEA M-11.11.3)

When a 2-node collapses, the grandparent's other children's children see `sole` replace the collapsed parent as uncle. The changed uncle may weaken their satisfaction; no direction follows from the carrier or operation name alone.

---

#### Source 10. g-contraction + promotion: intermediate-level grandchildren (§IDEA M-11.12)

When `resolve(c)` or `escalate_after_promote` contracts the
grandparent `g` before a skip/legacy promote, the contraction
creates a merged intermediate node. Promotion then disperses the
uncle aggregate below this intermediate structural node.
Grandchildren of the merged node face a new uncle context —
their uncle is now the importance of the other merged child rather
than the pre-contraction aggregate.

This is a composition dependency: each completed contraction and promotion establishes queue coverage before a later comparison or normal return. Contraction schedules the changed children and grandchildren; the following skip or legacy promotion schedules the current grandparent's affected child groups, including the children of an uncle merged with the old parent. The resolve dispatcher and escalation make no separate post-composition grandchild scan.

#### Source 11. Changed uncles

A surviving node requires reconsideration when an uncle key changes, an uncle disappears or is replaced, or regrouping changes the node's uncle context. A changed key is enumerated through its nephews; changed child lists and parent links are enumerated through the primitive's surviving reparented nodes and affected child groups. Examine completed keys and coherent caches in every value regime. Sources 3, 4 and 6–10 cover particular instances and do not require duplicate pushes.

Evidence-only refolding is a separate scheduling obligation of [ADR-M-044](044-derived-value-error-radii.md): even an unchanged scalar centre requires reconsideration when its retained evidence changes. It does not by itself create a key violation.

### Primitive dependency catalogue

Each completed producer examines its new nodes, surviving reparented nodes, changed-uncle groups, every node whose key or evidence changed or was refolded, and the children of each such node's off-path siblings, in every value regime. This table reduces the general old/new adjacency envelope by the primitive's actual writes. Local groups use packed child order; `path(x)` includes `x` and each ancestor, and its nephew walk includes the children of off-path siblings at each level. A listed role is captured before its owner is deleted or reparented, then the candidate walk reads completed current state. The previous queue retains existing violations, except for the resolver's one in-flight candidate.

| Producer | Local topology candidates | Key and evidence walk | Surviving roles retained before topology writes |
| --- | --- | --- | --- |
| Value-only observation | None | Receiving entry's path and nephews after propagation | Entry identity |
| Contraction `p[h,a,b] → p[h,m[a,b]]` | New `m`, `a`, `b`, children of `h`, `a` and `b` | `p` path and nephews when enclosing refold runs | `p`, `h`, `a`, `b`; returned `m` |
| Standard promotion `p[c[a,b],s] → p[a,b,s]` | `a`, `b`, children of `a`, `b` and `s` | `p` path and nephews when enclosing refold runs | `p`, `a`, `b`, `s` before deleting `c` |
| Skip promotion `g[p[c,s],u] → g[c,s,u]` | `c`, `s`, children of `c`, `s` and `u` | `g` path and nephews when enclosing refold runs | `g`, `c`, `s`, `u` before deleting `p` |
| Legacy promotion `g[p[c,s],u] → g[c,p[z,s],u]` | New `z`, `c`, `s`, children of `s` and `u` | Recomputed `p` and its nephews; enclosing path when refold runs | `g`, `p`, `c`, `s`, `u`; returned `z` |
| Bootstrap split | New outer and inner nodes and both new entries; reparented old entry | No enclosing path | Old entry and returned nodes |
| Catalytic split | New structural node and entries; children of the existing structural sibling | Current parent path and nephews when refold runs | Current parent, entry and sibling after any preprocessing |
| Ternary leaf shrink | Children of both remaining children | Remaining parent path and nephews | Parent and both remaining children before deleting entry |
| Binary leaf collapse | Surviving sibling, its children and children of the grandparent's other children | Grandparent path and nephews, if present | Surviving sibling, grandparent and removal case before deletion |
| Absorption | Removal row, then receiving replacement | For a nonzero transfer, walk the receiving entry's path and nephews after propagation; a zero transfer makes no value write | Departing entry and receiving G-parent entry |
| Decay | Complete post-recompute scan | Whole V tree | No bounded local capture |

The three promotion primitives and the two successful split producers schedule their listed local and refolded dependencies on completion. The drain composes those boundaries and does not recollect the old neighborhood. Eviction also uses its producer rows without recollection. Splits rely on their completed role schedulers and the contraction scheduler for preprocessing.

Split preprocessing uses the contraction row even if a later depth or admission gate declines. A resolver or escalation composes the rows it actually performs; it establishes each row's coverage before the next topology-steering comparison or normal return. An error partway through composition transfers the armed mutation to degraded ownership under the selected amendment; it establishes no successful queue boundary. Construction starts with a lone entry; clone carries pending work; degraded import grants no ready state.

---

### Rebalance drains the queue

```rust
fn rebalance(&mut self) {
    while let Some(c) = self.violations.pop() {
        if !self.vnodes.is_occupied(c.index()) { continue; }
        if !self.is_violated(c) { continue; }
        self.resolve(c);
        // resolve() may push new side-effect violations
    }
}
```

The guard checks handle three cases:

- Node was destroyed by a prior resolution (stale handle).
- Violation was resolved as a side effect of another resolution.
- Duplicate entries in the queue (harmless, skipped).

A full-tree audit runs after the loop in debug
builds, asserting no residual violations in the nonnegative domain and
reporting signed residuals diagnostically. Pre-rebalance and post-resolve audits also run when debug tracing is enabled to expose push-site omissions early.

The implementation has a defensive iteration ceiling proportional to arena size (`20 × node_count`, floor 10 000). Under exact nonnegative and finite nonnegative IEEE stopping premises it reports the ceiling once and continues required repair. Other nonnegative drains refuse completion with pending work retained; signed drains stop diagnostically with pending work retained. The ceiling is not a bound on the number of repairs.

The production drain returns its private outcome with the G-nodes created by legacy promotions (§IDEA M-11.6), so the caller can complete plateau and depth-control bookkeeping after a successful or signed-diagnostic drain. The direct test adapter returns that node list and converts unsuccessful repair to the legacy panic surface.

### Decay uses full-tree scan

Decay modifies intensities across many nodes simultaneously
(per-depth attenuation factors). Rather than tracking individual
violations during the bulk mutation, `decay()` calls
`find_violated_nodes` — an O(V) scan — to seed the violations
queue, then drains it through the same `rebalance()` loop. This
is correct because decay is a batch operation, not a hot-path
per-observation step.

### Testing: `ViolationSources` configuration

A `ViolationSources` struct allows selectively enabling/disabling
individual sources for testing. Focused witnesses disable a scheduler
and assert queue coverage at the producer boundary; full-tree audits
provide a debug backstop.

The struct covers sources 7, 8 and 9 with production switches;
source 6 has a test-only comparison switch. Sources 1–2 use
`push_changed_path_violations` in `rebalance.rs` after observation propagation,
visiting the changed path and its nephews in every value regime. Source 5
(split preprocessing) uses the contraction primitive's scheduler. Source 5b is
covered by the split schedulers and has no switch.

Whole-history replay on the production split path checks producer composition, successful drains and retained invariants. In a nonnegative history it can expose a missing preprocessing candidate, but P2 and P3 prevent bootstrap or catalytic newcomers from acquiring a new key violation. The signed newborn and bounded visit witnesses establish those split scheduler obligations separately.

```rust
pub struct ViolationSources {
    #[cfg(test)]
    pub source_6_leaf_removal_ancestors: bool,
    pub source_7_collapse_children: bool,
    pub source_8_three_to_two_siblings: bool,
    pub source_9_collapse_cousins: bool,
}
```

## Consequences

- Candidate checks use current cached `PackedChildren` data and, where required, reference evidence.
- Bounded candidate enumeration per primitive: local topology groups cost O(1); changed or refolded paths and their nephews cost O(h_V); decay's complete scan costs O(|V|). Cascades can perform multiple primitives.
- No queue-wide `HashSet` needed: a queued index's current predicate is rechecked when consumed. Queue order is LIFO over producer pushes, so changing which duplicate indices are pushed, or when, can change the next candidate. A different order can produce a different valid V tree and, through the split depth gate in later operations, a different G refinement and plateau basis; queue coverage and validity are unaffected.
- Successful mutation batches on valid trees within the applicable stopping theorem’s scope drain the queue before returning; structural failure does not establish boundary emptiness. See Q-I1 in §IDEA M-11.1.3 and the exact/finite-IEEE theorems in §§THEORY M-A.8–M-A.8.6.
- No full-tree scan required in release builds for observe/evict;
  debug-only audit catches any push-site omissions during
  development. Decay uses the full-tree scan by design.
- Escalation (§IDEA M-11.10) participates in the neutral-repair exclusion under the full premises of §THEORY M-A.8; the selected finite IEEE protocol uses §THEORY M-A.8.6. Escalation alone is not a termination proof for arbitrary configurations.
- Eleven violation sources (§IDEA M-11.12) cover three contexts:
  observation (sources 1–2), rebalancing (sources 3–5, 10),
  and leaf removal (sources 6–9). Source 11 states their shared changed-uncle dependency. Source 5b (post-split under non-standard configurations) is a special sub-case of source 5.

## Selected 2.0 amendment

Required budget maintenance retains removal, collapse, reparenting, changed-uncle and receiving-path candidates until each affected repair completes. A mutation interrupted after commit begins transfers ownership to degraded state; an in-flight candidate is never a ready-state omission.

Required repair coverage follows predicate dependencies rather than numerical-policy selection. At each completed primitive, coherent keys, evidence and cached child pairs precede candidate examination. A value-only update with unchanged topology checks, after propagation that starts with coherent caches, every node on the changed entry-to-root path and every child of each path node's off-path siblings, whatever the direction of change. A topology primitive checks its new nodes, surviving reparented nodes, changed-uncle groups, every node whose key or evidence changed or was refolded, and every child of each such node's off-path siblings, in every value regime. The catalogue above specifies the bounded role identities to retain before deletion or reparenting and the completed current-state walk. Generic old/new adjacency snapshots are not used; each producer supplies that coverage.

Pending work persists across primitives. Each primitive establishes queue coverage before a subsequent coherent comparison or normal early return. The resolver identifies its single in-flight candidate by its index and the generation captured before resolution. Residual requeue, the post-resolve warning and the drain's error-arm push apply only while that pair remains live; a replacement in a freed slot depends on its own producer for coverage. A queued index, including a stale one, is rechecked against its current occupant when popped, and the test queue oracle uses index membership to match. Failure or interruption does not establish a successful boundary. The test queue oracle under `with_queue_oracle` checks producer coverage in every regime; the debug full-tree audit is a backstop and does not assert for signed graphs. The comparison method, evidence obligations and stopping theorem retain their own premises; complete scheduling supplies none of them by itself.

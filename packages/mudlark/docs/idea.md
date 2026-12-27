# Formal Specification: Dual-Tree Value-Stratified Index

A φ-Bounded Geometric-Value Graph.

This document specifies the structure. It does not state which realisations satisfy it.

## Chapter 1. Overview

This chapter introduces the architecture at a conceptual level. It presents the two trees and their shared structure (§1.2), the measures each tree maintains and the rankings they produce (§1.3), a brief operational summary of the observation and importance machinery (§1.4), the governance mechanisms by which the two trees protect and drive each other (§1.5), the design principles that emerge from the architecture (§1.6), and the separation between architectural mechanism and user policy (§1.7). The algebraic framework that underpins the importance interface — the value space, its properties, and the features they enable — is developed in Chapter 2.

---

## 1.1 Conceptual Summary

The G-V Graph adaptively allocates spatial precision. The geometric tree maintains a dynamic base-2 description code — a Kraft equality $\sum 2^{-d_i} = 1$ over the spatial domain, where $d_i$ is contour word length: a terminal's receiver depth, or one more for a semi-internal's missing-half virtual leaf — allocating precision toward observed structure, not away from it. A rate-distortion formulation additionally needs a specified distortion and resource model. The value tree governs this allocation through competitive ranking: the max-uncle constraint (§1.5.3), for coherent exact nonnegative additive masses of positive total, gives the pointwise Fibonacci depth bound (§18.1). Sampling those same masses has sharp mean depth at most $1+5H/(3\log_2 3)$ (§18.2), where H is their entropy. The pointwise and mean coefficients have different extremal families (§18.3). The G-Tree is the code. The V-Tree is the policy that shapes it. $\varphi$ lives in the policy's efficiency — in how quickly the system identifies where the code's precision budget should next be spent — not in the code's structure.

---

## 1.2 The Two Trees

The structure consists of two trees sharing a common set of G-nodes. Each tree owns a different aspect of the system's state.

### 1.2.1 The Geometric Tree

The **Geometric Tree (G-Tree)** is a binary tree over dyadic intervals of $[0, 2^N)$. It is the **ledger**: every materialised node stores the accumulated observation value for its range since creation. Ledger values are of type $T$ — signed, complex, or any additive type the domain needs.

The G-Tree answers spatial queries. It maintains a **contour** — the observation-receiving surface of the domain — a step function whose depth at each coordinate reflects how finely the tree has resolved that region. The contour is the tree's external interface: stability guarantees, query results, and structural complexity measures (§5.6) are all stated in terms of contour cells, not individual nodes.

### 1.2.2 The Value Tree

The **Value Tree (V-Tree)** is a dynamic tree with branching factor 2 or 3, governed by the **max-uncle constraint**: no node may outrank every one of its uncles.

The V-Tree is a tournament bracket. G-nodes sit at the leaves as competitors; internal nodes are pure structural scaffolding. The V-Tree ranks by **importance** — values satisfying an opaque `Importance` interface (§1.4, Chapter 2). The V-Tree is blind to the ledger type $T$ and to the G-Tree's spatial topology; it sees only what the interface exposes: comparison, aggregation, and — when the importance type is non-negative — a bottom element that enables fast paths and the full analytical regime (§2.7).

High-importance entries reside near the root; low-importance entries are consolidated deeper.

### 1.2.3 Shared Structure

Both trees reference the same G-nodes. The G-Tree owns spatial structure and the ledger ($T$). The V-Tree owns attention structure and the importance ranking ($I$). A G-node exists simultaneously in both trees: it occupies a position in the G-Tree's dyadic hierarchy (determined by its interval) and a position in the V-Tree's tournament bracket (determined by its competitive importance).

---

## 1.3 Measures and Rankings

Every G-node carries three accumulators. The two trees see different ones and produce different rankings from them.

### 1.3.1 The Three Accumulators

| Measure               | Type         | Definition                                                          | Used by |
| --------------------- | ------------ | ------------------------------------------------------------------- | ------- |
| $g.\text{sum}$        | $T$          | $g.\text{own} + \sum_{\text{children}} c.\text{sum}$                | G-Tree  |
| $g.\text{own}$        | $T$          | Direct ledger accumulation at this node                             | G-Tree  |
| $g.\text{importance}$ | `Importance` | Accumulated via the projection function $\pi$ (see §1.4, Chapter 2) | V-Tree  |

### 1.3.2 The Spatial Ranking

The G-Tree ranks by sum — spatial containment. Under coherent exact nonnegative ledger parts, parents are at least as heavy as children because they contain them: $g.\text{sum} = g.\text{own} + \sum c.\text{sum}$, and all terms are non-negative. The root carries the maximum sum. Under signed observations, $g.\text{own}$ may be negative, so the containment monotonicity $g.\text{sum} \geq c.\text{sum}$ can fail even though G-I1 still holds.

The G-Tree answers: _where is activity concentrated spatially?_

### 1.3.3 The Importance Ranking

The V-Tree ranks by importance — the user-defined signal exposed through the value space (Chapter 2) and projection $\pi$. Under the standard configuration (identity projection), importance equals own and the two rankings agree at terminal nodes. Under absolute projection, importance tracks cumulative $|\Delta|$ while own tracks signed accumulation — the two measures diverge even at leaves. For a fully internal node, new observations go to descendants. Own importance is fixed while no transfer or filter changes it; pristine pre-split provenance requires that additional history premise. Surpassing a fixed positive benchmark requires sufficient subsequent mass, not merely elapsed time.

The V-Tree answers: _where is importance concentrated, and at what scale?_

### 1.3.4 The Inversion

For a node that remains fully internal, with no decay, absorption or other own mutation, let its fixed exact nonnegative own be $B$ and its descendant total be $A_t$. Then $g.\text{own}/g.\text{sum}=B/(B+A_t)$ when the denominator is positive. This tends to zero if $A_t\to\infty$; nonnegative increments alone do not imply that premise. Summable positive increments can leave a positive limit. Neither the root's age nor the uncle constraint makes its importance the least: an untouched descendant can remain zero below a positive frozen root.

The analogy is structural rather than algebraic: sum aggregates downward; importance records the selected contribution at a scale. One is the integral. The other is the derivative. This does not order all entries by age, value or V-depth.

### 1.3.5 Temporal Regimes

Under user-applied temporal scaling (§14), the V-Tree's ranking reflects the user's chosen temporal policy:

- **Attenuation** ($\text{att} < 1$) produces recency — "what matters now."
- **Amplification** ($\text{att} > 1$) with depth selectivity ($q > 0$) produces sharpening — fine-scale structure is reinforced relative to coarse.
- **Zero base** ($\text{att} = 0$) zeroes positive-exponent entries. At q=1 with positive materialized depth the root is preserved; a zero-depth target is fully zeroed (§14.3).

Under raw accumulation (the default), the ranking reflects scale-specific historical significance — "what mattered most at each level of refinement." The architecture adapts to whichever regime the user's temporal filter produces.

---

## 1.4 Observations and Importance

This section provides the operational summary needed to follow the governance mechanisms of §1.5. The formal algebraic framework — the value space, its properties, and the features they enable — is developed in Chapter 2.

### 1.4.1 What Arrives

Observations are scalar values arriving at coordinates in the domain $[0, 2^N)$. Each observation carries a coordinate $x$ and a delta $\Delta$. Under the standard configuration, $\Delta$ is a non-negative real. Under the absolute configuration, $\Delta$ may be any real (importance tracks $|\Delta|$). Under the signed configuration, $\Delta$ may be any real (importance tracks $\Delta$ directly). The system does not interpret the semantic meaning of observations — it accumulates, compares, and aggregates them through an opaque interface.

### 1.4.2 What the System Does With It

The importance interface exposes four operations to the V-Tree:

| Operation     | Notation         | Intuition                                 | Standard example              |
| ------------- | ---------------- | ----------------------------------------- | ----------------------------- |
| **Aggregate** | $a \oplus b$     | Combine two importance values into one    | $3 + 5 = 8$                   |
| **Compare**   | $a \preceq b$    | Decide which value is more important      | $3 \leq 8$                    |
| **Project**   | $\pi(i, \Delta)$ | Update importance given a new observation | $\pi(i, \Delta) = i + \Delta$ |
| **Ground**    | $\nu$            | The importance a fresh entry starts with  | $0$                           |

These four operations, together with a set of algebraic axioms and optional properties, determine which architectural features are available: proportional sampling, violation-free splits, the Fibonacci depth bound, and others. Chapter 2 defines the axioms, proves the collapse theorem for additive value spaces, and establishes the feature table.

### 1.4.3 Quick Reference: Recommended Configurations

| Name         | Observations          | Ground | Importance equals          | All features?                        |
| ------------ | --------------------- | ------ | -------------------------- | ------------------------------------ |
| **Standard** | $\mathbb{R}_{\geq 0}$ | $0$    | $g.\text{own}$             | Yes                                  |
| **Absolute** | $\mathbb{R}$          | $0$    | $\sum\lvert\Delta_i\rvert$ | Yes                                  |
| **Signed**   | $\mathbb{R}$          | $0$    | $g.\text{own}$             | No — loses sampling, Fibonacci bound |

Chapter 2 (§2.5) characterises the additive carrier under its stated order and nondegeneracy premises; it does not classify all observation projections. These are recommended examples, not an exhaustive menu. Exact nonnegative importance supports the sampling/depth model; ledger representability and spatial interpretation have their separate premises.

---

## 1.5 Governance

The two trees govern each other through complementary protection mechanisms. This section presents the shields (§1.5.1), traces a G-node through its complete lifecycle under these shields (§1.5.2), and distils the competitive mechanism that drives the lifecycle (§1.5.3).

### 1.5.1 The Three Shields

| Direction           | Shield                                                      | What it protects                                                                                                 | Mechanism            |
| ------------------- | ----------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- | -------------------- |
| V-Tree → downward | Current maximum uncle bounds a node | No violation at that node until it exceeds every current uncle; other repairs may still move it | Max-uncle constraint |
| G-Tree → upward | Both G-children intercept direct observations | Parent own is fixed against these observations; transfers and filters are separate | Observation routing |
| G-Tree → structural | Only unprotected G-nodes (0 children) are eviction-eligible | Protected G-nodes from premature removal — they cannot be evicted while structurally load-bearing                | Dependents check     |

**Without the upward shield (routing interception):** Copying each nonnegative child observation into the parent's own importance would make that benchmark grow too. When it also serves as the child's V-uncle, this can prevent the child from outgrowing it. G-parenthood alone does not make that V-uncle relationship permanent.

**The downward shield (uncle constraint)** supplies a local satisfaction test. It gives no minimum noise margin: in $((1,1),1)$ an arbitrarily small positive increase of an inner unit violates its unit uncle. A different comparison policy would need its own stability argument.

**Without the structural shield (dependents check):** Evicting an entry could destroy a G-node that supports other contour cells. The contour would tear — creating orphaned cells with no backing G-node. Instead, only unprotected G-nodes (zero children, no dependents) can be evicted. The contour contracts smoothly from the tips inward.

### 1.5.2 The G-Node Lifecycle

A G-node breathes through a full cycle. The three shields govern every transition.

```
    ON THE CONTOUR — fully exposed (no dependents)
        │                                                   ┄┄┄► DESTROYED
        │ catalytic split → 2 children created              (evicted: V-deep,
        ▼                                                    unprotected, §§12.3–12.5)
    ABOVE THE CONTOUR (not exposed, has dependents, frozen benchmark)
        │                              ↑
        │ one child evicted            │
        │ (absorb, partially exposed)  │
        ▼                              │
    ON THE CONTOUR — partially exposed (has one dependent)
        │                              │
        ├─── other child evicted ──► ON THE CONTOUR — fully exposed
        │         (absorb,                 (no dependents, cycle restarts
        │          no dependents)           — or selected by maintenance)
        │
        └─── legacy promotion ─────► ABOVE THE CONTOUR
               (entry outgrew              (not exposed, has dependents,
                all uncles)                 frozen benchmark, cycle continues)
```

The dashed exit arrow represents budget maintenance: a selected non-root terminal is removed when the current target requires it. These are possible transitions, not eventuality guarantees. A hot terminal may be removed to meet the target; a repeatedly observed missing half can remain coarse (§12.7).

#### 1.5.2.1 Creation (Catalytic Split)

When children are created (by refinement or restoration): the parent leaves the contour. It stops accumulating because children intercept all observations in the parent's range. The children join the contour at ground importance ($\nu$) and must earn their way up against a fixed bar. The parent is now eviction-immune.

The split is **catalytic**: the parent is not consumed. It persists as a V-entry carrying pre-split history, retaining a scale-local ledger that participates in the V-tree's uncle comparisons. No information is destroyed by spatial refinement.

#### 1.5.2.2 Eviction and Absorption

When a child is evicted: the parent absorbs that child's accumulated value, partially re-joins the contour for the vacated range, and starts receiving observations there again. Its V-entry strengthens under exact nonnegative additive importance. Whether that entry shields a surviving descendant depends on current V-topology, not G-parenthood. If both children are gone, the parent fully re-joins the contour and becomes eviction-eligible once more.

#### 1.5.2.3 Restoration (Legacy Promotion)

When the parent earns legacy promotion: its V-entry has outgrown every one of its uncles (a V-I3 violation), and admission permits restoration (§7.2). The missing child returns (§11.6), the parent goes back above the contour, and its entry freezes as a benchmark. If admission declines, skip promotion resolves the violation without creating a child.

Competition selects a restoration candidate; D-I5 admits its creation at the boundary. No separate regrowth operation or importance threshold is needed.

### 1.5.3 The Competitive Mechanism

The max-uncle constraint encodes local competitive dominance: **a node violates when it exceeds every current V-uncle.** A split retains the G-parent's own and creates zero-ground children in the Standard model. The bootstrap arrangement can make that parent entry their uncle; later V-restructuring can change the relationship.

Under exact nonnegative additive updates, an unchanged entry can only gain importance from observations or absorption. P1 alone does not constrain the projection. Uncles may shrink through filtering or withdrawal, or change identity through repair; these changes can expose a violation without a new observation at the node (§11.1.4). A successful repair establishes the uncle relation, not a significance test on physical regions.

A node whose grandparent has three children must exceed two uncles; a binary grandparent supplies one. Siblings are not one another's uncles. Satisfaction persists while the relevant keys and links stay fixed, but no strictly positive dominance margin is required.

---

## 1.6 Design Principles

The following principles are individually named for cross-reference throughout this document. Each captures a structural commitment that shapes the architecture.

### 1.6.1 Catalytic Creation

When a G-node splits, it is not consumed. It persists as a V-entry carrying pre-split history, retaining a scale-local ledger that participates in the V-tree's uncle comparisons. No information is destroyed by spatial refinement.

### 1.6.2 Dual Shielding

The V-Tree shields downward through current uncle comparisons. The G-Tree shields upward while both children intercept observations, fixing parent own against that traffic. The G-Tree also shields structurally: only unprotected G-nodes (no dependents) are eviction-eligible, so the contour contracts from the tips inward, never leaving orphans. Each tree's protection enables the other tree's dynamics.

### 1.6.3 Tournament Structure

The V-Tree is a bracket. G-node entries are competitors at the leaves. Structural internal nodes are freely created and destroyed with no external consequences. The decision that internal V-nodes carry no external identity is what allows rebalancing to restructure the tournament without side effects.

### 1.6.4 Single-Entry Accounting

Each observation updates exactly one V-entry's importance — the receiving node's. The V-Tree's total importance is the fold of its stored entry importances. Under the standard exact configuration it agrees with the G-root sum; other projections can produce a different, derived total (§2.9.2). No entry is stored twice.

### 1.6.5 Max-Uncle Stability

The heaviest current uncle acts as a shield: a node is satisfied precisely while it does not exceed that key. The rule compares uncles, not all neighbors; queued repairs can alter other positions.

### 1.6.6 Contour as Interface

The G-Tree's bottom contour is the observation-receiving surface — the tree's external interface. Refinement adds resolution to the contour. Eviction removes it. Nodes realise the structure; the contour is what the tree exposes. Stability guarantees are stated in terms of contour cells, not individual nodes.

### 1.6.7 Legacy Promotion

When a semi-internal entry earns competitive promotion, it restores the missing child only if D-I5 admits the creation; otherwise skip promotion resolves the violation. Competition selects a restoration candidate; D-I5 admits its creation at the boundary. No separate regrowth operation or importance threshold is needed.

### 1.6.8 Bottom-Up Contraction

Eviction removes only unprotected contour cells — G-nodes with zero children. Parents absorb the evicted value and may themselves join the contour, eligible for eviction in the next round. The contour coarsens through gradual tip-smoothing, never catastrophic subtree removal.

---

### 1.6.9 Bounded Parts

Consider a carrier whose realised arithmetic is exact, whose values are nonnegative, whose representable values form an initial segment, and whose mathematical domain satisfies P0, P2, P4 and P5 (for the ledger, this is Nonnegative Order). For such a carrier, every designated aggregate folds disjoint stored values or bounded shares of them. It therefore cannot exceed the carrier's total, and it is representable whenever that total is.

Totals of a proposed state are checked before use. Sums over overlapping aggregates are formed in a carrier named for them. Signed carriers, and carriers with rounded arithmetic, fall outside this principle.

### 1.6.10 Admission at Creation

G-nodes enter the tree only through creations that are admitted, at the moment they occur, against the hard ceiling under an admissible measure. The ceiling holds because of admission. Successful maintenance restores the derived operating target; creation-depth policy is independent of that obligation.

### 1.6.11 Defined Aftermath

A mutation interrupted after it began to write leaves a graph that no later mutation uses until a certification of that graph succeeds. If no certification is available, or it fails, the later mutation refuses. A refusal before the first write is not an interruption.

## 1.7 Separation of Concerns

### 1.7.1 Mechanism vs. Policy

The architecture provides two mechanisms. The user provides two policies. The four are mutually independent:

| Concern               | Mechanism                                                      | Responsibility                                |
| --------------------- | -------------------------------------------------------------- | --------------------------------------------- |
| Value space           | $(I, \oplus, \nu, \preceq)$ with P0 required (Chapter 2)       | **User**                                      |
| Projection            | $\pi : (I, O) \to I$, with observation type $O$ (§8.5), carrier-preserving (§2.6)                | **User**                                      |
| Property satisfaction | P1–P5, checkable at construction time (§2.3)                   | **User** declares; **Architecture** validates |
| Feature availability  | Derived from properties (§2.4)                                 | **Architecture**                              |
| Spatial structure     | Depth-gated catalytic splits (G-Tree)                          | **Architecture**                              |
| Competitive ranking   | Uncle constraint + promotion/contraction (V-Tree)              | **Architecture**                              |
| Temporal semantics    | User-supplied filter on values (exact accumulation by default) | **User**                                      |

The architecture provides scaffolding. The user plugs in meaning. A user who wants "what matters now" applies decay. A user who wants "most significant ever" does nothing. The V-Tree adapts to whatever the numbers say.

### 1.7.2 Terminology Conventions

The following terms are used consistently throughout this specification:

| Term                       | Meaning                                                               |
| -------------------------- | --------------------------------------------------------------------- |
| **Value space**            | The quadruple $(I, \oplus, \nu, \preceq)$ (Chapter 2)                 |
| **Carrier**                | The set $I$                                                           |
| **Aggregation**            | The operation $\oplus$                                                |
| **Ground**                 | The distinguished element $\nu$ (`New()`)                             |
| **Projection**             | The function $\pi : I \times O \to I$ (`accumulate_importance`)       |
| **Property tag**           | One of P0–P5 (defined in §2.3)                                        |
| **Feature**                | A capability of the architecture enabled by one or more property tags |
| **Configuration**          | A specific $\lbrace$value space, projection$\rbrace$ pair                       |
| **Standard configuration** | $(\mathbb{R}_{\geq 0}, +, 0, \leq)$ with identity projection          |
| **Absolute configuration** | $(\mathbb{R}_{\geq 0}, +, 0, \leq)$ with absolute projection          |
| **Signed configuration**   | $(\mathbb{R}, +, 0, \leq)$ with identity projection                   |

> _Note._ The standard and absolute configurations share the same value space and differ only in projection. Informally, when the distinction is unimportant, "standard modes" refers to both. Where precision matters, the specific configuration name is used.

In the main body, `§PEWEI M-` names a section of the PEWEI part of this document, `§§PEWEI M-` names a range there, and `§CR` names a section of its contour-range part. Unqualified section references in the main body remain local to it. Within the PEWEI part, its own convention distinguishes local sections from the main body.

## Chapter 2. The Value Space

The V-Tree requires its ranking values to inhabit an algebraic structure with specific properties. This chapter defines the structure (§2.1), its base axioms (§2.2), the optional properties that enable specific features (§2.3), the feature table those properties unlock (§2.4), the collapse theorem that simplifies the property landscape under ordinary addition (§2.5), the projection function that bridges ledger values to governance importance (§2.6), the recommended configurations for common use cases (§2.7), and the binding that connects the abstract framework to concrete G-node fields (§2.8).

Features are enabled by properties of the algebraic structure, not by membership in a named tier. The remainder of this specification develops the additive case fully and provides the general framework for non-additive cases. Sections that specialise to the additive case note this.

---

## 2.1 The Importance Interface

### 2.1.1 Formal Definition

The importance interface is expressed as a quadruple:

$$\mathcal{V} = (I,\mskip 5mu \oplus,\mskip 5mu \nu,\mskip 5mu \preceq)$$

where:

| Component | Name        | Type                                  |
| --------- | ----------- | ------------------------------------- |
| $I$       | Carrier     | A set of importance values            |
| $\oplus$  | Aggregation | A binary operation $I \times I \to I$ |
| $\nu$     | Ground      | A distinguished element of $I$        |
| $\preceq$ | Ordering    | A binary relation on $I$              |

The carrier is the type of importance values. The aggregation combines children's importances into a parent's structural aggregate. The ground is the importance assigned to freshly created entries. The ordering governs competitive comparisons — uncle constraints, violation detection, and proportional sampling.

### 2.1.2 Design Intent

The value space is the user's declaration of what "mattering" means. The architecture never interprets importance semantically — it only aggregates, compares, and routes based on the interface. A user who cares about raw intensity uses identity projection on non-negative reals. A user who cares about activity regardless of sign uses absolute projection. A user with a domain-specific notion of significance defines a custom value space and projection.

The interface is opaque: the V-Tree accesses importance through $\oplus$, $\preceq$, and $\nu$ without knowing the concrete type. The G-Tree stores the importance accumulator on each G-node; the V-Tree holds a reference to it (§2.8). Updates happen at the G-node via the projection function (§2.6); the V-entry sees them through the shared reference.

---

## 2.2 Base Axioms (P0)

The base axioms are **always required** by the abstract importance interface. Together they constitute property **P0** — the floor of the property hierarchy. They type aggregation and comparison; they do not prove that a repair drain terminates or that a regrouping preserves its old aggregate.

### 2.2.1 Axiom Summary

| Axiom             | Statement                                            | Purpose                         |
| ----------------- | ---------------------------------------------------- | ------------------------------- |
| **Closure**       | $\forall\thinspace a, b \in I:\mskip 5mu a \oplus b \in I$           | Aggregation is type-correct     |
| **Well-typing**   | $\nu \in I$                                          | Ground is in the carrier        |
| **Commutativity** | $\forall\thinspace a, b \in I:\mskip 5mu a \oplus b = b \oplus a$    | Sibling order irrelevant        |
| **Compatibility** | $a \preceq b \implies a \oplus c \preceq b \oplus c$ | Governance respects aggregation |
| **Totality**      | $\preceq$ is a total order on $I$                    | `Ord` requirement               |

P0 is the floor. Each rewrite still needs its stated topology, current-value and coverage premises. Preservation under regrouping and finite repair have the stronger arithmetic premises of §§2.3.3 and 11.13; P0 alone supplies neither.

### 2.2.2 Closure and Well-Typing

Closure ensures that aggregating two importance values produces a value in the mathematical carrier. A finite realisation can still find the result unrepresentable in its stored set (§2.9.1); its prospective total is checked before use (A-O5).

Well-typing ensures that freshly created entries carry a valid importance. Without it, initialization and catalytic split (§10.2) would produce entries with values outside the carrier.

Under ordinary addition on a half-line $[m, \infty)$, closure requires $m \geq 0$: if $m < 0$, then $m + m = 2m < m \notin [m, \infty)$. This is the concrete constraint that rules out carriers like $[-1, \infty)$ under addition.

> _Note._ Closure is stated as an explicit axiom rather than derived from the carrier definition. Under ordinary addition on $[m, \infty)$, closure requires $m \geq 0$ — a constraint implementors must verify.

### 2.2.3 Commutativity

**Commutativity is a hard structural requirement.** Rebalancing merges sibling V-nodes with $a \oplus b$ where the argument order depends on rotation direction — an internal detail invisible to the user. Without commutativity, the same logical merge produces different values depending on which rotation the architecture chose.

Concretely, commutativity makes the binary merge in contraction (§11.3) independent of which merged child is the left operand. It does not erase the order of a longer, parenthesised fold without P5: for $a\oplus b=(a+b)/2$, $(0\oplus0)\oplus4=2$ but $0\oplus(0\oplus4)=1$. This averaging operation satisfies P0 on the reals.

### 2.2.4 Compatibility

**Compatibility is the unique axiom binding the ordering to the aggregation.** The V-Tree uses ordering for governance (uncle comparisons) and aggregation for structural sums. Compatibility ensures coherence: if $a$ is less important than $b$, then $a$ combined with any $c$ is less important than $b$ combined with the same $c$.

$$a \preceq b \implies a \oplus c \preceq b \oplus c$$

Compatibility permits replacement of an operand by a larger one without lowering the result in that fixed context. It does not compare a group with each member's uncle: under ordinary addition, two children of weight four are each below five but their sum eight is above five. Group-level predicates therefore remain separate from child-level predicates.

### 2.2.5 Total Ordering

The ordering $\preceq$ must be a total order: reflexive, antisymmetric, transitive, and total (every pair of elements is comparable). This is the standard `Ord` requirement. Partial orders with incomparable elements would make violation detection (§11.2) non-deterministic: `is_violated` could encounter a pair where neither $c.\text{int} \preceq u.\text{int}$ nor $u.\text{int} \preceq c.\text{int}$ holds, leaving the violation status undefined.

---

## 2.3 Optional Properties (P1–P5)

Properties P1–P5 are optional, individually checkable properties of the value space. Each enables specific features (§2.4). They form a partial order of logical dependencies, not a linear chain.

### 2.3.1 Property Definitions

```
P0  Closure + Commutativity + Compatibility + Totality + Well-typing
│
├── P1  Bounded Below       ∃ ⊥ ∈ I : ∀ x ∈ I, ⊥ ⪯ x
│
├── P2  Grounded            ∀ a ∈ I : ν ⪯ a              (implies P1)
│
├── P3  Idempotent Ground   ν ⊕ ν = ν         (independent of P1, P2)
│
├── P4  Identity Element    ∀ a ∈ I : ν ⊕ a = a
│                                          (implies P3; independent of P1, P2)
│
└── P5  Associativity       ∀ a,b,c ∈ I : (a ⊕ b) ⊕ c = a ⊕ (b ⊕ c)
                                           (independent of P1–P4)
```

All five optional properties are direct children of P0. Two internal implications exist: P2 $\implies$ P1 and P4 $\implies$ P3. No other implication holds in the general (non-additive) case.

Informally:

- **P1** says the carrier has a floor — a value that nothing can be less important than.
- **P2** says the ground _is_ the floor — fresh entries start at minimum importance.
- **P3** says combining two fresh entries produces another fresh entry ($\nu \oplus \nu = \nu$).
- **P4** says the ground is invisible under aggregation — adding a fresh entry to anything leaves it unchanged.
- **P5** says aggregation is associative — parenthesisation doesn't matter.

### 2.3.2 Logical Relationships

The two internal implications:

- **P4 $\implies$ P3.** Substitute $a = \nu$ in $\nu \oplus a = a$: $\nu \oplus \nu = \nu$.
- **P2 $\implies$ P1.** If $\nu \preceq a$ for all $a \in I$, then $\nu$ is a lower bound: take $\bot = \nu$.

The following non-implications are established by counterexample:

**P1 $\not\implies$ P2.** $([0, \infty),\mskip 5mu +,\mskip 5mu 1,\mskip 5mu \leq)$: $\bot = 0$ exists (P1 holds), but $\nu = 1 \not\preceq 0$ (P2 fails).

**P2 $\not\implies$ P3.** $([1, \infty),\mskip 5mu +,\mskip 5mu 1,\mskip 5mu \leq)$: $\nu = 1 \leq a$ for all $a \geq 1$ (P2 holds), but $1 + 1 = 2 \neq 1$ (P3 fails).

**P3 $\not\implies$ P2 (in general).** $(\mathbb{R},\mskip 5mu +,\mskip 5mu 0,\mskip 5mu \leq)$: $0 + 0 = 0$ (P3 holds), but $0 \not\preceq -1$ (P2 fails).

**P3, P4, P5 are each independent of P1 and P2.** The mathematical signed configuration $(\mathbb{R},\mskip 5mu +,\mskip 5mu 0,\mskip 5mu \leq)$ demonstrates: P3 holds ($0 + 0 = 0$), P4 holds ($0 + a = a$), P5 holds (real addition is associative), but P1 fails ($\mathbb{R}$ has no minimum) and P2 fails ($0 \not\preceq -1$). IEEE floating addition does not inherit P5 from this real-number example.

**P5 is independent of P1–P4 in both directions.** A non-associative operation can satisfy P1–P4, and an associative operation can lack a lower bound.

> _Note (additive collapse)._ Under mathematical real addition on connected carriers, the independence structure collapses dramatically: P3 $\iff$ P4 $\iff$ $\nu = 0$, and P5 follows. IEEE floating addition does not satisfy that exact law. Given P1, P3 additionally forces P2. The full collapse is developed in §2.5.

### 2.3.3 Axiom Classification

The property hierarchy separates into structural and semantic groups:

**Comparison and initial values.** P0 gives ordered binary aggregation. P1 asserts a minimum; P2 identifies the fresh value with a minimum. Neither makes probabilities, additive depth recurrences or a stopping proof available by itself.

**P4 (identity).** A ground operand may be omitted only when it is a realised identity for that carrier. The ledger contract requires its own identity (§8.8.1); the abstract importance interface need not share it. Eviction tests the two captured parts independently (§12.5), so an importance identity alone does not permit omitting a nonidentity ledger transfer.

**P5 (associativity).** The architecture nests sums in a fixed convention. Without P5, the expression includes its grouping and child order; a structural rewrite can change the aggregate even with the same leaves. Current sums then require refolding, complete dependent checks and an independently justified stopping contract. The selected library refold starts at zero and adds present children in stored order; its zero is an identity, but native rounded addition still need not be associative. With exact P5 and representable operands, regrouped mathematical sums agree; propagation may be omitted only when the realised arithmetic establishes that agreement.

**Ground grouping (P3).** P3 makes a fresh pair's aggregate equal to its ground. It does not preserve old ancestor keys under insertion; neutral appends require the stronger premises of §10.4.

---

## 2.4 The Feature Table

| Feature | Sufficient premises / limit |
| --- | --- |
| Comparison and binary aggregation | P0; no stopping conclusion |
| Finite exact repair | Current nonnegative additive entry keys, selected ordered rewrites, complete finite coverage (§11.13) |
| Exact proportional mass sampling | Nonnegative additive masses of positive total and exact cumulative selection; P1 alone is insufficient |
| Fibonacci entry-depth and sharp mean-depth bounds | Governed coherent nonnegative additive masses; the mean samples those same masses (§§18.1–18.2) |
| Numerically inert eviction transfer | Each carrier's captured part is a realised identity for its receiving update; topology and coverage still complete (§12.5) |
| Neutral insertion or zero append | The specific post-preprocessing premises of §§9.1 and 10.4; P2/P3 alone do not preserve old shields |
| Early numerical propagation stop | The relevant stored value and evidence are unchanged; pending structural work remains owned |
| Propagation-free regrouping | Exact realised associative folds and unchanged represented result; P5 for real arithmetic alone does not cover native rounding |
| Grouping-independent mathematical aggregate | P5, with a stated identity for empty folds |
| Representable designated folds (A-I1) | Exact nonnegative initial segment, current disjoint expansions and bounded shares (§2.9) |

Features are unlockable, not tier-gated. Declared type properties can be bound at construction or compilation. State premises such as positive total, current caches, representability and supported arithmetic history still need their own checks; a property declaration does not certify them.

> _Note (regrouping)._ Contraction (§11.3) takes a 3-node parent with children $\lbrace h, a, b\rbrace$ and produces a 2-node with children $\lbrace h, s\rbrace$ where $s.\text{int} = a \oplus b$. Exact P5 makes the parent's old and new aggregates equal. IEEE additions can change their rounded center under this regrouping, so changed enclosing V-nodes are refolded through the root before dependent comparisons. Governance of finite nonnegative rounded values compares exact represented-leaf keys, using certified intervals or exact fallback as specified in §6.2.1 and §11.13. A native float center comparison or an iteration ceiling alone does not establish successful repair. Pseudocode comments in §§11.3–11.5 about propagation-free rearrangement describe the exact P5 case only.

> _Note (ghost detection vs. transfer)._ Under P2, importance equal to $\nu$ is at the minimum; this does not prove that the node was never observed. Zero updates or later value changes can leave or return a node there. P4 makes a ground importance invisible to that carrier's aggregate, but the ledger transfer has its own identity test. Even a numerically inert removal still changes topology and may need repair (§12.5).

---

## 2.5 Collapse Under Ordinary Addition

When $\oplus$ is ordinary addition on a non-singleton connected subset of $\mathbb{R}$ with its usual order, the five optional properties lose most of their independence. These hypotheses concern the mathematical carrier, not closure of a finite represented set.

### 2.5.1 The Additive Collapse Theorem

**Theorem.** Let $\oplus=+$ on a non-singleton connected carrier $I\subseteq\mathbb R$, closed under addition, with usual order and $\nu\in I$. Then:

1. P3 $\iff$ P4 $\iff$ $\nu = 0$
2. P1 $\iff$ $I = [m, \infty)$ for some $m \geq 0$
3. P2 $\iff$ $I = [\nu, \infty)$ with $\nu \geq 0$
4. P2 + P3 $\iff$ $I = [0, \infty)$ and $\nu = 0$
5. P1 through P5 all hold if and only if $\mathcal{V} = (\mathbb{R}_{\geq 0},\mskip 5mu +,\mskip 5mu 0,\mskip 5mu \leq)$

_Proof._

**(1)** P3: $\nu + \nu = \nu \implies \nu = 0$. Conversely, $0 + 0 = 0$. P4: $\nu + a = a$ for all $a \implies \nu = 0$. Conversely, $0 + a = a$.

**(2)** If a minimum $m$ exists, closure gives $2m\in I$, hence $m\geq0$. Non-singletonness supplies $a>m\geq0$. All positive integer multiples of $a$ lie in $I$, so $I$ is unbounded above; connectedness and the attained minimum give $I=[m,\infty)$. Conversely this ray is closed under addition and has minimum $m$. The singleton $\lbrace0\rbrace$ also satisfies P0–P5 but is excluded from the uniqueness claim. Usual order is essential: $(-\infty,0]$ with reversed order and ground zero satisfies the same axioms. $\square$

**(3)** ($\Rightarrow$) P2 says $\nu \leq a$ for all $a \in I$, so $\nu$ is the minimum of $I$. By (2), $I = [\nu, \infty)$ with $\nu \geq 0$. ($\Leftarrow$) If $I = [\nu, \infty)$, then $\nu \leq a$ for all $a \in I$. $\square$

**(4)** ($\Rightarrow$) By (3), P2 gives $I = [\nu, \infty)$. By (1), P3 gives $\nu = 0$. So $I = [0, \infty)$. ($\Leftarrow$) $\nu = 0$ on $[0, \infty)$ gives P2 ($0 \leq a$ for all $a \geq 0$) and P3 ($0 + 0 = 0$). $\square$

**(5)** (4) gives the carrier and ground. P5 follows for real addition, not IEEE floating addition. P4 follows from (1) since $\nu = 0$. P1 follows from P2. $\square$

> _Note (P2 does not imply P3)._ $([1, \infty),\mskip 5mu +,\mskip 5mu 1,\mskip 5mu \leq)$ satisfies P2 ($\nu = 1 \leq a$ for all $a \geq 1$) but fails P3 ($1 + 1 = 2 \neq 1$). This configuration has properties $\lbrace\text{P0, P1, P2, P5}\rbrace$ — strictly dominated by the standard configuration, which additionally satisfies P3 and P4. The corrected statement of the P2 + P3 relationship is part (4): P2 + P3 $\iff$ $I = [0, \infty)$ and $\nu = 0$.

### 2.5.2 Corollaries

**Corollary (Uniqueness of the Standard Configuration).** Under the theorem's non-singleton, connected, usual-order hypotheses, the unique value space satisfying P0–P5 is $(\mathbb{R}_{\geq 0},\mskip 5mu +,\mskip 5mu 0,\mskip 5mu \leq)$. The distinguished element $\nu = 0$ is simultaneously the least element, the additive identity, and the unique idempotent of $+$.

**Corollary (Practical Reduction).** Under the theorem's hypotheses, P0–P5 together select the nonnegative ray with zero ground. Other carriers or grounds lose at least one of these properties. This classifies algebraic laws, not all projections or all useful policies; the operational features retain the additional premises of §2.4.

**Corollary (Zero-Centrality).** Under ordinary addition, the ground element $\nu$ must equal $0$ for P3 or P4 to hold — regardless of the carrier. Given P1 (carrier $= [m, \infty)$), $\nu = 0$ additionally forces $m = 0$ (by well-typing $\nu \in I$) and thereby implies P2. No value of $\nu$ other than $0$ admits P3 or P4.

Note that $\nu \neq 0$ does not reduce the value space to P0 and P5 alone. The configuration $([1, \infty),\mskip 5mu +,\mskip 5mu 1,\mskip 5mu \leq)$ satisfies P0, P1, P2, and P5 with $\nu = 1$; it loses only P3 and P4. The configuration $([0, \infty),\mskip 5mu +,\mskip 5mu 1,\mskip 5mu \leq)$ satisfies P0, P1, and P5 with $\nu = 1$; it loses P2, P3, and P4.

**Corollary (Additive Dependency Chain).** Under the same non-singleton connected usual-order hypotheses, the implications between P1–P4 form a strict chain with P5 orthogonal:

$$\text{P4} \mskip 5mu\longleftrightarrow\mskip 5mu \text{P3} \mskip 5mu\Longrightarrow\mskip 5mu \text{P2}\mskip 5mu(\text{given P1}) \mskip 5mu\Longrightarrow\mskip 5mu \text{P1}$$

No reverse arrow holds. On the specific carrier $[0, \infty)$, P2 additionally implies P3 (since P2 forces $\nu = 0$ on this carrier), tightening the chain to P2 $\iff$ P3 $\iff$ P4 with P1 always holding. This tighter equivalence is specific to $[0, \infty)$ and does not generalise to arbitrary connected carriers.

### 2.5.3 Scope of the Classification

When a minimum exists, the theorem characterises the carrier and ground by $m,\nu$ with $I=[m,\infty)$ and $\nu\geq m\geq0$. Carriers without a minimum also exist, including $(0,\infty)$ and $\mathbb R$; they are not described by an attained minimum. The theorem does not classify the observation projection. For instance, accumulating squared increments is another map into the same nonnegative additive carrier. The configurations in §2.7 are useful examples, not an exhaustive set of non-dominated policies.

---

## 2.6 The Projection Function

### 2.6.1 Definition and Role

The projection is part of the value space's interface:

$$\pi : I \times O \to I$$

where $O$ is the observation type (§8.5); the formulas using additive increments specialise to $O=T$. A projection originally defined on ledger increments must explicitly compose with an $O\to T$ conversion or supply its own map on $O$. This is the user's declaration of what "mattering" means. The architecture calls $\pi$ exactly once per observation, on the receiving entry. The result replaces the entry's current importance:

$$g.\text{importance} \leftarrow \pi(g.\text{importance},\mskip 5mu \Delta)$$

**The projection is a construction-time binding**, not a runtime parameter. It is associated with the value space, not stored as a field on the graph. Changing the projection after the first observation invalidates the semantic relationship between all stored importance accumulators and the ledger — a construction-time constraint, not a dynamic one.

The projection must preserve the carrier: $\pi(i, \delta) \in I$ for all valid $i, \delta$. Under identity projection, this requires non-negative $\delta$ (to keep $i + \delta \geq 0$ on the carrier $[0, \infty)$). Under absolute projection, this is automatic ($|\delta| \geq 0$ for all $\delta$).

### 2.6.2 Identity vs. Absolute Projection

| Name | Update for $O=T$ | Admitted increments | Meaning in exact arithmetic |
| --- | --- | --- | --- |
| Identity | $\pi(i,\delta)=i+\delta$ | Nonnegative on the nonnegative carrier | Nondecreasing own accumulation when initialisation and all other updates match |
| Absolute | $\pi(i,\delta)=i+\lvert\delta\rvert$ | Signed or nonnegative | Nondecreasing accumulated absolute activity; a zero increment does not increase it |

Identity projection permits one field only when both accumulators have the same realised initial value, observation mapping, absorption and temporal updates (§2.8). Ground $\nu>0$ with ledger own initially zero already prevents that alias, even before an observation.

Under absolute projection, `g.importance` and `g.own` diverge as soon as a negative $\delta$ arrives. `g.own` may decrease (net-negative accumulation); `g.importance` can only grow (absolute activity always adds). The V-Tree ranks by activity volume, not net signed value.

---

## 2.7 Recommended Configurations

### 2.7.1 Standard (Non-Negative, Identity)

```
T = ℝ≥0,   I = ℝ≥0,   ν = 0,   ⊕ = +,   π(i, Δ) = i + Δ
```

_Properties:_ P0–P5 hold in the exact real model (§2.5.1 part 5); each operational theorem retains §2.4's premises.

Importance equals `g.own`. The two accumulators are redundant — a single field suffices. When all deltas are non-negative, closure is satisfied by construction and $\nu = 0$ is the bottom element.

This is the default configuration. It is used throughout §16 (Worked Example) and serves as the reference case for most algorithmic discussions.

### 2.7.2 Absolute (Non-Negative, Absolute)

```
T = ℝ,     I = ℝ≥0,   ν = 0,   ⊕ = +,   π(i, Δ) = i + |Δ|
```

_Properties:_ P0–P5 all hold. Same value space as standard; different projection.

The ledger is signed; importance tracks cumulative absolute activity. `g.importance` diverges from `g.own` as soon as a negative $\Delta$ arrives. Closure is satisfied unconditionally ($|\Delta|$ is always non-negative) and $\nu = 0$ is the bottom element. Its importance values meet the nonnegative additive premises despite mixed-sign ledger observations; ledger queries retain their signed qualifications.

### 2.7.3 Signed (All Reals, Identity)

```
T = ℝ,     I = ℝ,     ν = 0,   ⊕ = +,   π(i, Δ) = i + Δ
```

_Properties:_ P0, P3, P4, P5 in the real model. P1 fails ($\mathbb{R}$ has no minimum element). P2 fails ($0 \not\preceq -1$). P3 holds ($0 + 0 = 0$). P4 holds ($0 + a = a$). P5 holds for real addition, not IEEE floating addition. These properties are independent of P1 under the general hierarchy (§2.3.2) — the signed configuration demonstrates their independence.

Both types are signed. P0 supplies comparison and aggregation; no general signed repair stopping theorem is established here. What is **unavailable** when P1 fails:

- **Sampling** is undefined — no bottom element, so probability ratios are meaningless.
- **The Fibonacci depth bound** (§18.1) does not hold. Depth may reach $O(L)$ under adversarial sign patterns.
- **Violation-free insertion** is not guaranteed — new entries at importance $\nu = 0$ may exceed existing entries with negative importance.

What **is** available despite P1 failure:

- **The ghost eviction fast path** (§12.9.3(G.1)) — P4 holds ($0 + a = a$), so absorption of a ghost's importance is a no-op.
- **Ground-valued fresh pair** — P3 gives $0+0=0$; a negative uncle can still be exceeded. This is not violation-free insertion.
- **Sum-propagation early termination** — P4 holds, so adding $\nu$ is a no-op and propagation can stop.
- **Propagation-free structural rearrangement** — P5 holds, so regrouped sums are exact.

This is a legitimate configuration when the user wants spatial adaptation driven by net signed value but does not need proportional sampling.

### 2.7.4 Dominance and Equivalence

These configurations exhibit distinct observation semantics. Inclusion of satisfied axioms compares feature premises, not the usefulness of projections: cumulative absolute increments and cumulative squared increments can both have P0–P5 and answer different questions. No ordering of all user objectives is assumed.

**Dominated examples:**

- $([1, \infty),\mskip 5mu +,\mskip 5mu 1,\mskip 5mu \leq)$ has $\lbrace\text{P0, P1, P2, P5}\rbrace$ — strictly dominated by Standard, which adds P3 and P4.
- $([0, \infty),\mskip 5mu +,\mskip 5mu \nu,\mskip 5mu \leq)$ with $\nu > 0$ has $\lbrace\text{P0, P1, P5}\rbrace$ — also dominated by Standard.

**Configuration comparison:**

| Property                      | Standard | Absolute |   Signed    |
| ----------------------------- | :------: | :------: | :---------: |
| Properties                    |  P0–P5   |  P0–P5   | P0,P3,P4,P5 |
| Exact mass sampling (additional premises)                 |    ✓     |    ✓     |      ✗      |
| Additive governed depth bound       |    ✓     |    ✓     |      ✗      |
| Ghost fast path [P4]          |    ✓     |    ✓     |      ✓      |
| Neutral zero append (§10.4) |    ✓     |    ✓     |      ✗      |
| Mixed-sign observations       |    ✗     |    ✓     |      ✓      |
| Importance = own              |    ✓     |    ✗     |      ✓      |

The configurations share G-Tree routing and sum propagation. Their importance updates and grounds differ. P0 supplies the V-Tree's comparison and aggregation interface; preservation, coverage and stopping need the additional premises stated for each result.

> _Note (neutral append)._ The row refers to coherent exact nonnegative additive keys with zero ground, after preprocessing (§10.4). P2 and P3 protect the new nodes but do not by themselves preserve old shields. Signed keys do not supply this guarantee; a new zero node can exceed a negative uncle. Rounded carriers retain the coverage and comparison obligations of §11.12.

> _Design note (the separation)._ The ledger type $T$ and the importance type are intentionally distinct concerns. The G-Tree stores $T$ — signed, complex, or vector-valued, whatever the domain needs. The V-Tree sees only importance through the opaque interface: ordered, aggregatable, optionally non-negative. The projection $\pi$ is the user's declaration of what "mattering" means — specifically, how the user projects ledger data into the governance signal. Under the standard configuration with non-negative deltas, the two types coincide and the distinction is invisible. It becomes meaningful when deltas carry mixed signs: the user chooses whether to project via absolute value (absolute configuration, retaining P0–P5) or identity (signed configuration, accepting the loss of P1–P2 features).

---

## 2.8 Binding to G-Nodes

### 2.8.1 The Three Accumulator Fields

The G-node carries a logical importance accumulator implementing the value space interface. The V-entry references that value through shared storage or a coherent copy; the V-Tree accesses importance through the opaque interface.

| Field                 | Type | Updated by                               | Seen through         |
| --------------------- | ---- | ---------------------------------------- | -------------------- |
| $g.\text{sum}$        | $T$  | G-Tree sum propagation (§8.3.4)          | G-Tree range queries |
| $g.\text{own}$        | $T$  | Observation accumulation (§8.3.2)        | G-Tree range queries |
| $g.\text{importance}$ | $I$  | Projection $\pi$ at observation (§8.3.3) | V-Tree governance    |

Under the standard configuration (identity projection), `g.importance` and `g.own` are numerically identical at all times for terminal nodes. An implementation may use a single storage field for both, provided the V-entry's reference (§2.8.2) resolves to the same storage.

Under absolute projection, `g.importance` and `g.own` are independent fields with independent update paths. Both must be maintained and both must be scaled in place by temporal filters (§14.1).

Updates happen at the G-node via $\pi(g.\text{importance}, \Delta)$ whenever the node receives an observation; the V-entry observes the coherent result. Different configurations (§2.7) pair different projections with the same or different value spaces, producing different property profiles and different semantic relationships between the ledger and the importance signal.

### 2.8.2 Invariants

The binding between the two trees is captured by a single invariant (formally numbered as G-I4; restated in §5.4 alongside the other G-Tree invariants):

$$\textbf{G-I4 (Importance Reference):}\quad g.\text{entry} \neq \text{null} \implies g.\text{entry.int}\ \text{references}\ g.\text{importance}$$

G-I4 connects the two trees. A V-entry's importance is not an independent measurement: it denotes its backing G-node's logical importance. A shared reference exposes an update directly; a stored copy is refreshed before use. The V-Tree accesses that value through the opaque interface.

**Logical authority and copy coherence.** G-I4 denotes the same logical importance at the G-node and its V-entry. It may be realised by shared storage or by copies refreshed from one prepared authoritative result before any dependent read and at ready publication. A stale copy is not a second admissible value. The selected single-value implementation prepares own once and copies it into the entry; it does not implement independent Absolute and ledger accumulators merely because those are mathematical examples above.

**Aliasing own and importance.** One field is valid only when their realised initialisation, observation, transfer and temporal updates coincide. Standard's matching updates allow it. Independent carriers require independent transfer (§8.7); if a filter operates on an aliased field, compute its replacement once rather than scaling the same storage twice. Numeric equality at one instant or an identity formula alone does not establish this lifecycle property.

When the node is internal (both children present), direct observations do not reach it (§5.2). Its own and importance are frozen against that observation route, not against temporal scaling or a later child absorption. When the node splits, its children start at $\nu$; when a child is evicted, the parent absorbs the child's importance via $p.\text{importance} \leftarrow p.\text{importance} \oplus g.\text{importance}$ (§8.7).

---

## 2.9 Finite Realisation and Bounded Parts

### 2.9.1 Realisations

A **realisation** of a carrier has two parts:
- a value space $(D, \oplus, \nu, \preceq)$ of the values it denotes exactly, satisfying P0 and whatever properties its configuration requires;
- a **representable set** $R \subseteq D$ with $\nu \in R$.

An aggregation whose exact result lies outside $R$ is **unrepresentable**. $R$ is an **initial segment** of $D$ when $b \in R$, $a \in D$ and $a \preceq b$ imply $a \in R$.

*Example.* Unsigned integers of width $w$ realise $(\mathbb{N}, +, 0, \leq)$ with $R = \lbrace 0, \ldots, 2^w - 1 \rbrace$. $\mathbb{N}$ satisfies P0–P5, and because it is disconnected, the additive collapse of §2.5 does not touch it. $R$ is not closed under addition, but $D$ is.

The realisation's **arithmetic** is one of two kinds:
- **exact:** realised $\oplus$ returns the exact aggregation of $D$ wherever that result lies in $R$;
- **rounded:** results are rounded to a binary floating format, to nearest with ties to even and with gradual underflow, and overflow goes to an admitted infinity.

A realisation also declares:
- a **sign domain:** nonnegative (every admitted value $a$ satisfies $\nu \preceq a$) or signed;
- a **consistency policy:** exact (native equality and exact certification), rounded (the certificates of §6.2.1) or opaque (sums are not certified).

The importance carrier is a value space (§2.1). The ledger's core contract is a commutative monoid (§8.8.1). The ledger falls under this section only where it asserts Nonnegative Order (§8.8.4).

### 2.9.2 Parts, Expansions, Currency and Designated Folds

A **part** is a stored value: a G-node's own value in the ledger, or its importance in the importance carrier. A carrier's **total** is the fold of all its stored parts.

Each operand of an aggregation has an **expansion**, the set of parts it stands for:
- a part stands for itself;
- a G sum stands for the own values of its subtree (G-I1);
- a structural V-node's intensity stands for the importances of the entries below it (V-I1, V-I4);
- a **share** of part $x$, meaning a value $c$ with $\nu \preceq c \preceq x$, stands for $\lbrace x \rbrace$.

A fold is **bounded** when its operands' expansions are pairwise disjoint and each operand is at most the fold of its own expansion.

A stored aggregate is **current** when it equals the fold of the stored parts of its expansion.

**Publication boundaries** are the successful completion of construction and of every mutation. Under the sequential execution model, every query, sampling draw and extraction happens at one. A refused call publishes nothing new.

At a publication boundary the state is **coherent**:
- every stored aggregate is current (G-I1, V-I1 with its cached child intensities, and plateau sums);
- G-I4 holds, or, where copies are stored, each copy equals its backing importance;
- V-I4 holds.

Within a mutation an aggregate may be stale.

The **designated folds** are:
- (a) G sums;
- (b) structural V intensities;
- (c) a single plateau's sum;
- (d) a contour range's energy $E(\mathcal{R})$;
- (e) range sums on a ledger meeting A-I1's premises, with one bounded share per partially intersected own part as in A-O3; alignment does not remove ancestor shares;
- (f) the fold of all entries;
- (g) the fold of a node's children's sums;
- any other fold whose operands' expansions are pairwise disjoint.

Two kinds of fold are not designated:
- **derived quantities:** folds whose operands' expansions overlap, and differences of unfixed sign;
- **prospective calculations:** totals of a proposed state.

Under Exact Realised Addition and Exact Difference for the ledger, a node's sum less its own value equals (g). Otherwise (g) is used directly.

$$\textbf{A-I1 (Bounded Parts):}\quad \text{each designated fold the structure performs is a bounded fold of one carrier's parts}$$

**Premises**, for the carrier concerned:
- its arithmetic is exact and it is nonnegative;
- $R$ is an initial segment of $D$;
- $D$ satisfies P0, P2, P4 and P5 (for the ledger, Nonnegative Order);
- when the fold is performed, every stored aggregate it reads is current, no part is stored twice (A-O1), and the fold of all stored parts lies in $R$.

**Representability.** Under these premises, every intermediate result of a designated fold lies in $R$.

*Proof.* Let $X$ be the fold of all stored parts.
1. By P5 and commutativity, an intermediate result is a fold of some of the operands.
2. Each operand is current or a share, so it is at most the fold of its expansion. By compatibility, replacing each operand with the fold of its expansion does not decrease the result.
3. The expansions are disjoint, so the result is at most a fold of distinct parts.
4. Each remaining part is at least $\nu$ (P2), and $\nu$ is an identity (P4), so adding the remaining parts gives at most $X$ by compatibility.
5. $R$ is an initial segment containing $X$. $\square$

In a coherent state, folds (a) to (g) are bounded:
- G-I1, and V-I1 with V-I4, give disjoint decompositions.
- Plateau and contour bases are non-ancestral (§5.6.1; CR-I4, §CR.7).
- A range sum takes one share per own value.
- An upward refold reads only current operands (§8.9), so it meets the premises even while the ancestors above it are still stale.

A carrier's consistency policy is not among the premises. An opaque carrier meets them exactly when it meets each one, and the structure then certifies none of its sums.

### 2.9.3 Producer Contracts

The structure adopts the following contracts for carriers that meet A-I1's premises. Each contract, with its lemma, is sufficient to keep A-I1; none is the only way to do so.

**A-O1 (No double storage during transfer).** While a mutation moves a part between nodes, no designated fold is performed on a state in which that part is stored at both its source and its destination. Withdrawing before depositing meets this, and so does publishing a fully built replacement state in one step. The contract does not constrain derived quantities.
- *Lemma:* for one transferred part in a nonnegative additive ledger, withdrawal precedes its redeposit, so each intermediate total is at most the endpoint total. For several transfers or replacements, this requires a publication schedule that preserves the same bounded-total premise at every fold; pairwise withdrawal order alone does not prove a global intermediate bound. Publishing a fully built replacement has no visible intermediate state.

**A-O2 (Currency).** At every publication boundary, every stored aggregate is current. Within a mutation, a fold, comparison or check reads a stored aggregate as an operand only while that aggregate is current. An aggregate becomes current in one of two ways:
- by recomputation from current operands: an upward refold recomputes each ancestor from its current children (§8.9);
- or, under both Exact Realised Addition and Exact Difference for its carrier, by applying a stored change. The part's prior and new values are captured before the part is overwritten, and the update combines the aggregate's identified prior-state value with that change. A prior-state value is read only for this purpose, never as a current operand.

An aggregate is never changed by a requested amount that the part did not receive (§8.5). Each carrier follows its own stored change.

**A-O3 (Shares).** A partial range sum on a ledger meeting A-I1's premises uses, for each partial overlap:
- the type's pro-rated share, where the ledger asserts Bounded Share;
- otherwise, the lesser of a nonnegative share and the part.

Range pro-ration keeps its contract (§5.5.2) on signed ledgers too, but this bounded-part argument requires $x\geq0$. Then $0\leq xp/t\leq x$ for $0\leq p\leq t$, $t>0$. Capping a nonnegative approximate share at x cannot increase its absolute error relative to that exact share. An upper cap alone cannot repair a negative share. The claim is share by share; independently capped complementary shares need not sum to x (RC-I1 in the PEWEI part separately assigns the remainder).

**A-O4 (Derived quantities).** A derived quantity is computed only in a carrier that represents every value it takes, or by arithmetic that reports, rather than returns, a result that is undefined or unrepresentable. The contour range's plateau energy and cross-plateau energy are computed in the overlap carrier supplied by a provider keyed to the ledger and selected for the query (§CR.10.5). Where no provider is supplied, the structure does not compute them.

**A-O5 (Prospective totals).** An observation or non-bulk mutation that can raise a carrier's total computes each qualifying carrier's prospective total before its first write, using arithmetic that reports an unrepresentable result. It refuses if any total is unrepresentable. Bulk insertion applies this rule to each inner observation, not to the whole input in advance; M-O1 governs a refusal after earlier items commit. The prospective total is the fold of the parts the mutation will store. Under both Exact Realised Addition and Exact Difference for that carrier, it may instead be computed as the current total with the replaced parts removed and their replacements added.
- *Lemma:* if every prospective total lies in $R$, the written state has its total in $R$.

These contracts are stated for the sequential execution model (§17.3). A concurrent realisation makes each prospective check indivisible with the writes it guards.

### 2.9.4 Scope

A-I1 and its contracts do not apply to:
- signed carriers;
- carriers with rounded arithmetic, whose comparisons and certificates follow §6.2.1;
- images built outside the structure (§PEWEI M-10.4), whose arithmetic reports unrepresentable results itself;
- sampling weights.

Nothing here states liveness or cost.

## Chapter 3. Domain

Fix an integer $N \geq 0$. The domain is $[0, 2^N)$, a one-dimensional
half-open interval. The coordinate type $C$ must be capable of
representing every value in the domain; that is, $N$ must not exceed the
representable bit-width of $C$. This is a construction-time constraint:
an $N$ that overflows $C$ is rejected before the first observation.

The domain is required to be a power-of-two interval starting at zero.
This is a structural requirement of dyadic bisection: every subdivision
produces two half-width children whose widths remain exact powers of two.
Arbitrary ranges $[a, b)$ can be handled by embedding into the smallest
containing dyadic interval $[0, 2^{\lceil\log_2(b - a)\rceil})$ and
translating coordinates at the interface boundary. The unused portion of
the domain remains structurally valid but receives no observations.

This specification describes the one-dimensional case. It does not specify a multi-dimensional interface.

The system begins with a single G-node covering the entire domain. It grows
only where the V-Tree authorizes spatial refinement.

### 3.1 Coordinate Space Properties

The coordinate type $C$ supplies exact dyadic cell identity independently of
the intensity type. A cell stores its aligned start $l$ and geometric depth
$d$, with $0 \leq d \leq N$. Its mathematical width is $2^{N-d}$ and its
exclusive end is derived from that identity. At $d\lt N$, its midpoint is
$l+2^{N-d-1}$; at $d=N$ it is final and has no midpoint. Both children have
depth $d+1$. Geometric depth is distinct from V-Tree BFS depth.

The root is $(0,0)$. At every depth the cells partition $[0,2^N)$, and
following a coordinate through exact midpoints agrees with its binary
prefix. Starts are aligned to cell width. These laws apply to library-produced
cells and every coordinate realisation satisfying §3.1; the cells of an externally supplied image are validated before reconstruction. A semi-internal's
uncovered half is published with the child's geometric depth. A clipped
range tile or plateau union is not itself a dyadic cell, so its backing
depth does not assert alignment of the whole range.

Coordinate admission rejects NaN before routing. Midpoint, end and width
operations reject invalid depth, start, alignment and ordering in both build
profiles. Projection to binary64 is an approximation used for
pro-rating, never for cell identity or endpoint comparison.
Admitted coordinate values have a total order; the plateau map depends on that order for its basis-edge keys.

### 3.2 Integer and Floating-Point Domains

Both families use the half-open mathematical domain $[0,2^N)$. Unsigned
coordinates admit $N$ through their storage width; `N=0` is the accepted
one-point domain. At full width, the exclusive end $2^N$ is represented by
an above-maximum endpoint, a finite boundary above the largest coordinate.
`MAX` is an ordinary point in the rightmost unit cell. Narrow ends use
a finite endpoint $x$. The full extent represents the full-width root distance;
other distances are computed in the coordinate type before approximate
conversion. A finite end at the largest finite coordinate excludes that coordinate, while the above-maximum endpoint
includes it.

For binary32, the exact dyadic resolution is 24 bits; for binary64, it is 53 bits. These are maximum
exact dyadic resolutions, not storage widths. Every integer cell boundary
up to $2^N$ is representable at those limits. Floating ends are finite endpoints; the above-maximum endpoint and full extent are invalid for them. The structure stops at unit cells even though some finer floating subdivisions could be represented.

#### 3.2.1 The Split Guard and Finality

A split first requires $d\lt N$. $\text{midpoint}(l,d,N)$ is absent
at final depth and an exact interior boundary for every valid non-final
cell. A terminal arena node may still split later when its geometric depth
is below $N$. The unit-depth ceiling applies to integers and floats alike;
neither an endpoint-collapsing midpoint nor width-derived finality is part
of the admitted geometry.

#### 3.2.2 The Role of $N$ in Floating-Point Domains

For floats, $N$ determines both the domain end and the unit-cell depth
ceiling. Choosing $N$ above 24 for binary32 or 53 for binary64 is refused because
an interior midpoint could round to an endpoint. Reducing $N$ preserves
the exact-cell contract; applications needing a wider address space can
map observations to an integer coordinate explicitly.

#### 3.2.3 Midpoint Precision

The midpoint derives from start and depth, not subtraction of two stored
endpoints. For an unsigned non-final cell, the shift $N-d-1$ is below the
storage width, even at a full-width root. For admitted floats, integer
boundaries and their midpoint are exactly representable. Exact geometry does
not make floating observation values, fractional range overlaps, pro-rated
energies or accumulator sums exact.

#### 3.2.4 Coordinate Validation by Interface

NaN has no numerical ordering suitable for routing. The selected interfaces reject it, but not all by the same mechanism. The table assumes ready ownership and library-produced cell/map geometry; value arithmetic can independently refuse or panic.

| Interface | Boundary policy | Invalid or empty input |
| --- | --- | --- |
| Observation through the owner | Coordinates below zero route to the leftmost receiver; at or above a finite domain end they route to the rightmost receiver. Infinities follow these rules; either zero sign routes as zero. | NaN coordinate returns a pre-write refusal. A later invalid item in bulk input interrupts an already-started outer commit (§17.4). |
| Point query `get(x)` | Clamp below zero to zero and above a finite end to that end, then route. The returned cell lies inside the domain even when the routing sentinel does not. Either zero sign routes as zero. | NaN panics. |
| `range_sum(bounds)` | Convert bounds to half-open endpoints, clip the lower bound against zero and the upper bound against the domain end, then query. Numerical comparisons identify the two zero signs. | NaN panics. Empty, reversed or disjoint clipped ranges return zero. Float excluded-start or included-end bounds panic before clipping. |
| `select_plateaus(lo,hi)` | Clip only the upper endpoint to the domain end. Find the greatest map key at most `lo` and the greatest key strictly below `hi`; return their enclosing lattice endpoints, not numeric ranks. | NaN or float `AboveMax` panics. Empty/reversed input, absent overlap or a start with no floor key returns `None`. A negative float start, including `-0.0`, has no floor key. |
| `contour_range`, its energy convenience method and overlap-provider variants | Require the start to be a current plateau key, the end to be a current key or the domain sentinel, and start strictly below end. No snapping or clamping. | Invalid lattice endpoints return `None`, including NaN, negative zero and an inadmissible `AboveMax`. Required arithmetic may separately panic; refusal is not an empty numeric answer. |

A caller using the returned plateau map directly supplies its own lookup policy; that map does not perform point-query clamping. These interfaces intentionally need not identify the same out-of-domain or signed-zero inputs.

#### 3.2.5 Point Clamping and the Upper Sentinel

The domain is $[0,2^N)$. A representable upper end can act as a routing sentinel: comparisons against every interior midpoint send it rightward, selecting the rightmost receiver without making that end a point of the returned half-open cell. At full unsigned width, `Endpoint::AboveMax` denotes the exclusive boundary beyond `MAX`; it is not a coordinate and is never passed as a point to routing. Every representable unsigned point is then already within the domain.

The two IEEE infinities are accepted by point routing and follow the same edge behavior. Range interfaces instead follow their own clipping or lattice rules (§3.2.4).

#### 3.2.6 Range Query Bound Resolution

For unsigned coordinates, excluded start $a$ and included end $b$ are converted through their successor boundaries. The successor of `MAX` is `AboveMax`, with no integer overflow. Thus an excluded `MAX` start yields an empty range, whereas an included `MAX` end can include the final unit cell. Unbounded bounds mean the domain start/end.

Float `range_sum` accepts included starts, excluded ends and unbounded bounds; it does not supply an implicit successor for the other two kinds. Every finite binary float is a dyadic rational; a successor need not be an integer boundary of this unit-depth cell hierarchy. A caller may explicitly choose another representable boundary, including `nextUp`, thereby changing the continuous interval and its pro-ration. Such a choice is not exact recovery of strict/inclusive historical point mass.

Bound resolution precedes clipping and the empty-range test. In particular, even an empty float query using an unsupported bound kind panics. For a finite end, clipping a large upper endpoint does not convert an invalid lower endpoint into a valid plateau key.

#### 3.2.7 Ordered Map Keys

The plateau representation (§5.6) stores contour edges as keys in
an ordered map. Ordered maps require their key type to be totally
ordered. Floating-point types are only partially ordered (NaN is
incomparable with all values). The plateau key type must therefore
provide a total-order comparator that extends the partial order to
a total order.

The standard approach is the IEEE 754 `totalOrder` predicate, which
defines a deterministic total order over all floating-point bit
patterns, including NaNs ordered by sign and payload, signed zeros
($-0 < +0$), and subnormals. This comparator is used exclusively
for map key ordering — it does not affect the spatial semantics of
coordinates (which use the standard partial order for routing).

Library-produced plateau keys are finite cell starts with positive zero at the origin. A caller-supplied key still uses the total order: negative zero sorts before the origin and fails the selector's floor lookup. Lattice validation rejects NaN because it is not a stored key (§3.2.4).

---

## Chapter 4. Node Types

### 4.1 G-Node

A G-node $g$ carries:

| Field                            | Type            | Description                                                                                              |
| -------------------------------- | --------------- | -------------------------------------------------------------------------------------------------------- |
| $g.l,\ g.\text{depth}$            | $C$, integer    | Stored aligned start and geometric depth; the exclusive $g.r$ and width are derived as in §3.1 |
| $g.\text{sum}$                   | $T$             | Total ledger value: own accumulation plus children's sums                                                |
| $g.\text{own}$                   | $T$             | Direct ledger accumulation at this node (observations received here)                                     |
| $g.\text{importance}$            | $I$             | Ranking accumulator — initialized to $\nu$ at G-node creation, updated via $\oplus$ and $\pi$ (§8.6)     |
| $g.\text{left},\ g.\text{right}$ | G-Node or null  | Children (null if absent)                                                                                |
| $g.\text{geo\char95 parent}$           | G-Node or null  | Parent in G-Tree                                                                                         |
| $g.\text{entry}$                 | V-Entry or null | V-Tree membership token                                                                                  |

Throughout the algorithms below, $g.r$ denotes the derived tagged
exclusive end, never a stored coordinate. Subtracting two endpoints is
shorthand for an exact `Extent` operation before any approximate numeric
projection. At full unsigned width, `AboveMax` is a boundary rather than a
coordinate value.

A G-node exists in one of three states:

| Children | State         | Contour relationship                   | Observation behavior                    | Can be refined         | Can be restored            | Can be evicted          |
| -------- | ------------- | -------------------------------------- | --------------------------------------- | ---------------------- | -------------------------- | ----------------------- |
| 0        | Terminal      | **On the contour** — fully exposed     | Receives all observations in $[l, r)$   | Yes (catalytic split)  | No (nothing to restore)    | **Yes** (no dependents) |
| 1        | Semi-internal | **On the contour** — partially exposed | Receives observations in uncovered half | No (not fully exposed) | Yes (via legacy promotion) | No (has dependents)     |
| 2        | Internal      | **Above the contour** — not exposed    | Receives no observations                | No (not exposed)       | No (nothing missing)       | No (has dependents)     |

The following predicates formalize the three states and the two
orthogonal properties — exposure and dependents — that govern
operations throughout this document.

```
has_dependents(g) → bool:
    return g.left ≠ null or g.right ≠ null
```

```
uncovered_range(g) → interval or null:
    if g.left = null and g.right = null:
        return [g.l, g.r)              // terminal: entire range is exposed
    m ← midpoint(g.l, g.depth, N)     // exact dyadic midpoint (§3.2.3)
    if g.left = null:
        return [g.l, m)                // semi-internal: left half exposed
    if g.right = null:
        return [m, g.r)               // semi-internal: right half exposed
    return null                        // internal: above the contour
```

```
is_semi_internal(g) → bool:
    return (g.left = null) ≠ (g.right = null)
```

A node is **exposed** (on the contour) iff `uncovered_range(g) ≠ null`.
Terminal nodes are **fully exposed**; semi-internal nodes are
**partially exposed**.

A node **has dependents** iff it has at least one G-child
(`has_dependents(g)` returns true).

These are orthogonal properties. Semi-internal nodes are exposed AND
have dependents. Eviction requires **no dependents**. Restoration
requires **has dependents AND exposed** (i.e., semi-internal).

The one-child state arises when one branch is evicted and its sibling
survives (§12.6). The parent absorbs the evicted child's accumulated value,
becomes semi-internal, and receives observations in the vacated half while
the surviving child continues to shield the other half.

Only G-nodes with no dependents (zero children) are eviction-eligible.
Nodes with dependents are structurally load-bearing — their G-children
depend on them — and must persist until all descendants have been removed
first. The tree contracts from the tips inward.

> _Pseudocode convention._ Throughout this specification, `new G-Node(...)`,
> `new V-Entry(...)`, and `new V-Structural(...)` constructors list only
> the fields being explicitly initialized. Unlisted reference-typed fields
> (e.g., `entry`, `geo_parent`, `left`, `right`, `val_parent`) default to
> null. Unlisted value-typed fields default to their type's zero or identity
> element. The same convention applies to all constructor call sites.

### 4.2 V-Entry (V-Tree Leaf)

Every V-Tree leaf is a G-node's membership token in the tournament. V-Entries
are permanently distinct from V-Structural nodes (V-I5): an entry never
becomes structural, and a structural node never becomes an entry. Entries
are always leaves of the V-Tree — they have no V-children.

| Field                    | Type                 | Description                                                                                                                                                          |
| ------------------------ | -------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| $v.\text{int}$           | `Importance`         | Reference to $v.\text{gnode}.\text{importance}$ — the backing G-node's ranking accumulator; the V-Tree accesses this value through the opaque `Importance` interface |
| $v.\text{val\char95 parent}$   | V-Structural or null | Parent in V-Tree                                                                                                                                                     |
| $v.\text{gnode}$         | G-Node               | Backing G-node                                                                                                                                                       |
| $v.\text{is\char95 exposed}$   | bool                 | True iff backing G-node has uncovered range (terminal or semi-internal)                                                                                              |
| $v.\text{is\char95 evictable}$ | bool                 | True iff backing G-node has zero children (caches $\neg\thinspace\text{has\char95 dependents}(v.\text{gnode})$)                                                                    |

The exposed flag tracks whether the backing G-node is on the contour —
whether it receives observations. It is true for terminals AND
semi-internals. It describes what the node **is** (exposed to observations),
not what can be done to it. It changes when the G-node splits (flips to
false when both children exist) and when children are removed (flips to true
when uncovered range reappears).

The evictable flag caches the dependents check for the backing G-node.
A terminal G-node (zero children) is evictable; a semi-internal or fully
internal node is not. This cache avoids repeated pointer chasing into the
G-Tree during eviction scans and flag propagation. It is maintained by
split (flips to false when a child is added) and eviction/restoration
(flips to true when all children are removed). The G-root may have
`is_evictable = true` (when it is terminal with zero children); the root
exemption (§12.5) is a separate eviction guard that prevents the root from
being destroyed regardless of this flag.

> _Naming note._ `is_evictable` is a structural predicate — it caches
> whether the backing G-node has zero children (no dependents). It does
> not account for the root exemption or current terminal selection (§12.3),
> which are separate eviction guards. The G-root’s entry may have
> `is_evictable = true` while being permanently exempt from eviction.

> **Logical reference.** `v.int` denotes the backing G-node's importance. Shared storage or a coherently refreshed copy implements that reference (§2.8.2); an independently drifting copy does not. Refresh the entry and its dependent caches before a comparison uses the new value.

### 4.3 V-Structural (V-Tree Internal)

Pure scaffolding. No external identity. Freely created and destroyed by
rebalancing.

| Field                     | Type                 | Description                                                                                                |
| ------------------------- | -------------------- | ---------------------------------------------------------------------------------------------------------- |
| $v.\text{int}$            | `Importance`         | Aggregate of children's importance values (computed via `Add`)                                             |
| $v.\text{val\char95 parent}$    | V-Structural or null | Parent in V-Tree                                                                                           |
| $v.\text{children}$       | List of V-nodes      | Length 2 or 3                                                                                              |
| $v.\text{has\char95 evictable}$ | bool                 | True iff any descendant entry has `is_evictable = true` (i.e., backs a terminal G-node with zero children) |

The structural flag is the logical OR over children's flags — standard
bottom-up propagation. For entry children, the propagation reads
`c.is_evictable`; for structural children, it reads `c.has_evictable`.
The flag enables efficient eviction scanning: subtrees where
$\text{has\char95 evictable}$ is false contain nothing evictable and can
be skipped entirely.

Note the asymmetry: `is_exposed` tracks whether the entry receives
observations (contour membership — governs refinement and restoration
eligibility). `is_evictable` on entries caches whether the backing G-node
has zero children (governs eviction eligibility). `has_evictable` on
structural nodes tracks whether anything in the subtree is unprotected and
can be safely deallocated (governs eviction scanning). These serve
different purposes.

**Why no flag for legacy promotion?** The `has_evictable` flag exists
because the eviction scan must search the entire V-Tree for evictable
leaves — the flag lets it prune cold subtrees in $O(1)$. The `is_exposed`
flag tracks contour membership — whether the backing G-node receives
observations. The `is_evictable` flag on entries caches the backing
G-node's terminal status, avoiding repeated pointer chases into the G-Tree.
For `has_evictable` propagation, the V-Structural node reads
`c.is_evictable` on each entry child (the cached terminal check), because
semi-internal entries are exposed but not evictable (they have a surviving
child). Structural children contribute their own `has_evictable`.
Legacy promotion needs neither kind of flag. It has no scan — it
piggybacks on the V-Tree's violation resolution, which naturally visits
exactly the entry that just promoted. At that point, a single pointer chase
into `c.gnode` determines whether the node is semi-internal (one child
present, one missing). No subtree aggregate, no propagation path, so no
flag.

The V-Tree is **blind to G-Tree topology and to the ledger type** for
ranking purposes. It does not distinguish terminal G-nodes from internal
G-nodes in the tournament — both appear as V-Tree leaf entries carrying
importance values through the opaque interface. The exposed and evictable
flags reference G-node _state_ (number of children), not G-node _geometry_
(coordinates, intervals). They are used solely for contour membership and
eviction eligibility, not for competitive ranking.

### 4.4 Destruction and Liveness

`destroy(node)` deallocates a node. After destruction, any handle to the
node is invalid. Destruction applies to V-Structural nodes (removed
during rebalancing collapses and promotions), V-Entries (removed during
eviction), and G-nodes (removed during eviction). Each eviction destroys
two objects: the V-entry and its backing G-node. The allocator may reuse
the slot.

`slot_occupied(node)` returns true iff the arena slot backing `node` is
currently occupied by a live object. Used as a liveness guard where
stale handles may persist in work queues — the rebalance loop (§11.8)
and the eviction scan (§12.6) both check `slot_occupied` before
accessing a queued node. With bitset-tracked arena allocation, this
is an $O(1)$ operation.

---

## Chapter 5. The Geometric Tree

### 5.1 Structure

The G-Tree is a tree of variable depth and variable fanout (0, 1, or 2
children per node) over $[0, 2^N)$.

- The root covers $[0, 2^N)$ and always exists.
- Each child $[l, m)$ or $[m, r)$ is a dyadic half of its parent $[l, r)$
  where $m = l+2^{N-d-1}$ for parent depth $d\lt N$, computed by the start/depth/width midpoint of §3.2.3.
- Terminal nodes (0 children) exist at variable depths, from 0 (root is
  terminal) to $N$ (unit cell $[x, x{+}1)$).
- The tree grows by **contour refinement** (§10), subdividing fully
  exposed contour cells into finer cells, and by **contour
  restoration** (§11.6), where a semi-internal entry's competitive
  promotion creates the missing child. It shrinks by **contour
  simplification** (§12), removing an unprotected contour cell. The
  contour is the observation-receiving surface — the bottom edge of
  the tree — and every mutation either refines it (adds resolution),
  restores it (regrows a gap through competition), or simplifies it
  (removes resolution).

**The G-Tree only adds or removes resolution. It never moves boundaries.**

**Midpoint convention.** Use $\text{midpoint}(l,d,N)$ from §3.2.3: the cell start and geometric depth determine the dyadic cut, without requiring the right endpoint to be a representable coordinate. A rearranged endpoint average does not make an unrepresentable midpoint exact: in binary32, the midpoint of $[2^{24},2^{24}+2)$ rounds back to its left endpoint. The admitted depth and coordinate representation, not an overflow-avoiding algebraic spelling alone, establish exact cuts.

---

### 5.2 Routing

**Observation routing** finds the G-node that should receive an observation
at coordinate $x$:

```
function route_to_receiver(g, x) → G-node:
    if g.left = null and g.right = null: return g
    m ← midpoint(g.l, g.depth, N)  // exists: a nonterminal has depth < N
    if x < m:
        if g.left ≠ null: return route_to_receiver(g.left, x)
        else: return g
    else:
        if g.right ≠ null: return route_to_receiver(g.right, x)
        else: return g
```

This handles all three G-node states uniformly:

| State         | Behaviour                                                            |
| ------------- | -------------------------------------------------------------------- |
| Terminal      | Return before requesting a midpoint, including at final depth       |
| Semi-internal | Routes to the surviving child, or falls through for the vacated half |
| Internal      | Always routes to one of the two children                             |

The routing function is the mechanism that freezes and unfreezes V-entries
(§5.3). When a G-node is internal, all observations to its range are
intercepted by children. The node's V-entry never receives $\Delta$. When
one child is evicted, the parent becomes the receiver for the vacated half —
its V-entry unfreezes for that range. Cost: $O(1+d_{\text{geo}})$, at most $O(1+N)$. A nonterminal has depth below $N$ because children are created only at a valid split boundary (§3.2.1). Thus every requested midpoint exists; at $N=0$ the root is terminal and returns immediately.

**Geometric depth.** `g.depth` is stored in the G-node and assigned on
creation: zero at the root and parent depth plus one for either child or
restored half. Its derived width is $2^{N-g.depth}$. No logarithm or
rounded width is used to infer identity. A unit cell has depth $N$;
this is distinct from V-Tree depth.

---

### 5.3 Accounting

For any G-node $g$, $g.\text{own}$ records the total of all observations
received directly at $g$. $g.\text{sum} = g.\text{own} + \sum_{\text{children}} c.\text{sum}$ (G-I1). $g.\text{importance}$ is updated via `accumulate_importance` whenever $g$ receives an observation (§8.3.3; configurations in §8.6).

When $g$ is internal (not receiving observations), both $g.\text{own}$ and $g.\text{importance}$ are frozen — a direct consequence of observation routing (§8.4.2). When $g$ splits, its children start at zero; when a child is evicted, $g$ absorbs the child's sum into $g.\text{own}$ (§8.7).

**The inversion.** Under §1.3.4's exact fixed-own premises, $B/(B+A_t)$ tends to zero when descendant mass diverges. Nonnegative importance alone does not establish a nonnegative ledger, fixed own, or divergence. Signed cancellation, summable traffic, absorption and temporal scaling supply no such general limit.

For terminal nodes, the ledger measures are identical: $g.\text{own} =
g.\text{sum}$. Under the standard configuration, importance also equals
own. No inversion occurs. Leaves are where the two trees agree.

---

### 5.4 Invariants

Under A-I1 (§2.9), a designated exact nonnegative fold is bounded by the represented total of its carrier; the certificate terms for rounded folds are defined in §6.2.1.

$$\textbf{G-I1 (Summation):}\quad g.\text{sum} = g.\text{own} + \textstyle\sum_{c\thinspace\in\thinspace\text{children}(g)} c.\text{sum}$$

For exact values this is checked native equality. For IEEE values the
stored scalar is a fresh local fold, while its radius encloses the exact
sum of the currently represented leaves. The invariant checker assesses
that relation through applicable radius and companion count certificates;
unsupported or missing evidence is indeterminate, not success. The
reference excludes error already present in an own leaf when written.

At terminal nodes, $g.\text{sum} = g.\text{own}$ (no children).

$$\textbf{G-I2 (Variable Fanout):}\quad \text{Every G-node has zero, one, or two children.}$$

Zero children: fully exposed. One child: semi-internal (created by
asymmetric eviction). Two children: internal (created by catalytic split).
G-I2 is enforced by construction — splits add exactly two children and
evictions remove exactly one — but is stated as an invariant for reference
by other sections.

$$\textbf{G-I3 (Dyadic):}\quad \text{Every G-node covers a dyadic interval } [l, r) \text{ where } r - l = 2^k \text{ for some } k \geq 0.$$

$$\textbf{G-I4 (Importance Reference):}\quad g.\text{entry} \neq \text{null} \implies g.\text{entry.int}\ \text{references}\ g.\text{importance}$$

(Restated from §2.8.2 for completeness.)

G-I4 is the logical-importance and copy-coherence contract of §2.8.2. Shared storage satisfies it directly; copied storage is checked against the backing importance and refreshed before dependent reads. Standard's matching initialisation and realised updates also identify importance with own. Absolute importance and signed ledger own remain different quantities.

Internal nodes receive no direct observations; this freezes their own values against that route, not against temporal scaling or absorption. Terminal and semi-internal receivers follow their selected observation mapping, which need not strictly increase a value.


---

### 5.5 Queries

#### 5.5.1 Point Query

**Point query** for coordinate $x$: route (§5.2) to the deepest-expanded
G-node whose range contains $x$ (the receiver). Returns the receiver's
**uncovered range** ($\text{uncovered\char95 range}(g)$ as defined in §4.1) and
own-accumulation. For terminal nodes, the uncovered range is the full
interval $[g.l, g.r)$. For semi-internal nodes, it is the uncovered half —
the sub-interval not shielded by the surviving child. Cost:
$O(1+d_{\text{geo}})$, at most $O(1+N)$.

A complementary plateau-level query (§5.6.7) returns the structural region
containing $x$ with thatched energy, at cost $O(\log P)$ where $P$ is
the plateau count. The two queries serve different purposes: the routing
point query gives the **observation-level truth** (which cell receives
$x$), while the plateau query gives the **structural truth** (what
contiguous region $x$ belongs to and what energy it carries).

#### 5.5.2 Range Sum

**Range sum** over $[a, b)$: segment-tree decomposition. Fully-contained
nodes contribute $g.\text{sum}$ exactly. At partial overlaps, the node's
own accumulation is pro-rated uniformly within the cell.

```
function range_sum(g, a, b) → T:
    if a ≥ b or g = null: return 0
    if b ≤ g.l or g.r ≤ a: return 0
    if a ≤ g.l and g.r ≤ b: return g.sum
    child_sum ← range_sum(g.left, a, b) + range_sum(g.right, a, b)
    overlap ← min(g.r, b) − max(g.l, a)
    own_share ← prorate(g.own, overlap, extent(g.l, g.r))
    if the ledger meets A-I1 and lacks Bounded Share:
        own_share ← min(own_share, g.own)
    return own_share + child_sum
```

Cost: $O(1+N)$ node visits, apart from carrier arithmetic. Null children contribute zero. A fully contained subtree contributes its stored sum; a query aligned to that child's boundaries can still partially intersect every ancestor's own support.

**Counterexample.** Deposit ten into either half of a root and then split it. Both histories leave root own ten and zero children. The left subtree sum is zero, the uniform query returns five, and the historical left mass is respectively ten or zero. Boundary alignment recovers neither the history nor an addition-only implementation of this query.

**Capability requirement.** Every public `range_sum` call requires pro-ration, even with aligned query bounds. A subtree sum or a fold of a chosen antichain of whole subtrees uses addition alone, but is a different query: it omits own parts of unselected ancestors. Full-domain `range_sum` returns the stored root total. A fully contained subtotal is exact as a stored value, not necessarily an exact historical or unrounded value.

The selected implementation converts geometric extents to binary64 for the overlap ratio, calls the carrier's share operation, and caps a share where A-O3 requires it. Integer rounding can make complementary query shares fail to sum to their own part. Partial-fold additions are checked; an unavailable addition panics without changing the graph. Exact nonnegative bounded-part guarantees require the premises of §2.9.3.

> _Design note (semi-internal pro-ration)._ For a semi-internal node,
> $g.\text{own}$ conflates two populations with different spatial
> distributions: (a) pre-split observations, which were spatially
> undifferentiated across $[g.l, g.r)$, and (b) post-eviction
> observations, which routed specifically to the uncovered half.
> The uniform pro-ration treats both populations identically. This is a
> deliberate simplification — tracking the spatial split within
> $g.\text{own}$ would require an additional accumulator per
> semi-internal node. The routing point query (§5.5.1) correctly
> distinguishes the two halves; `range_sum` does not.

---

### 5.6 The Bottom Contour: Plateaus

Imagine the G-Tree drawn as a filled shape: the domain $[0, 2^N)$ on the
$x$-axis, depth on the $y$-axis increasing downward. The tree fills in
wherever it has refined. Deeper regions are where it invested more
resolution; shallower regions are where it did not. The **bottom contour**
is the edge along the underside of that shape — a step function over the
domain.

```
depth 0:  ┌─────────────────────────────────────────────┐
depth 1:  │  ┌────────────────┐                         │
depth 2:  │  │  ┌──────┐      │                         │
          │  │  │[0,2) │[2,4) │        [4,8)            │
          └──┴──┴──────┴──────┴─────────────────────────┘
          0     2      4                                 8

Contour:  ▁▁▁▁▁▁ ▁▁▁▁▁▁▁ ▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁
          depth2  depth1          depth0
              3 plateaus
```

At every position $x$, there is a unique deepest-expanded G-node (either a
terminal or a semi-internal node whose child at $x$ is null). The depth of
that node is the contour's value at $x$.

> **Definition.** A **plateau** is a maximal contiguous run of the contour
> at a single depth $d$. Equivalently, it is a maximal set of adjacent
> terminal (or null-child semi-internal) nodes that all sit at depth $d$.

**Plateaus, not terminals, are the semantic unit of the G-Tree's output.**
Within a plateau, all receivers have the same geometric depth. A terminal at depth $d$ receives over width $2^{N-d}$; a semi-internal at depth $d$ receives over half that width. The second example in §CR.14.10 has both widths at depth one. Equal receiver depth is therefore not equal contour word length, nor a statistical test of uniformity. Plateau boundaries record changes in allocated resolution; sub-plateau variation remains in individual values even when no depth change represents it.

#### 5.6.1 Plateau Basis

Each plateau maintains a **basis**: the minimal set of G-nodes whose `sum`
values capture the plateau's energy.

A G-node $R$ is a basis element of plateau $P$ if:

1. $R$'s contour contribution falls entirely within $P$ — either $R$'s
   subtree produces only contour cells belonging to $P$, or $R$ is a
   semi-internal whose uncovered half belongs to $P$.
2. No ancestor of $R$ also satisfies condition 1 for $P$.
3. $R$ belongs to exactly one plateau's basis.

The plateau bases partition the G-Tree's structurally relevant nodes
across plateaus. The plateau's total energy is:

$$P.\text{sum} = \sum_{R\thinspace \in\thinspace \text{basis}(P)} R.\text{sum}$$

Three cases govern which nodes serve as basis elements:

- **Terminal nodes** are basis elements of their plateau, unless a higher
  balanced ancestor subsumes them.
- **Semi-internal nodes** are always basis elements. Their uncovered half
  belongs to exactly one plateau, and their `sum` — which includes the
  child subtree's energy — becomes part of that plateau's total. These
  are **partial-basis** elements: the source of thatching (§5.6.3).
- **Balanced internal nodes** are basis elements when their entire subtree
  falls within a single plateau. One basis element replaces potentially
  many terminals. When a balanced internal node's children span different
  plateaus, it cannot be a basis element of either.

A tree with no missing halves and all terminals at one depth has one plateau whose sole basis element is the G-Tree root. $P.\text{sum} = \text{root}.\text{sum}$. The $2^d$ terminals
do not appear individually — the balanced root subsumes them all.

A plateau can have **multiple** basis elements when contiguous same-depth
terminals span a region whose lowest common ancestor also covers other
plateaus.

> _Note._ Condition 1 determines plateau membership using the node's
> **tile** — its contour contribution (§5.6.2). The sum formula uses
> $R.\text{sum}$, which covers the node's full **span** (§5.6.2). For
> semi-internal nodes, the span extends beyond the tile into the child's
> territory. This deliberate asymmetry between membership and measurement
> is the source of thatching (§5.6.3).

#### 5.6.2 Tiles, Edges, and Spans

Every basis element has three spatial extents — the tile, the edge, and the
span — which coincide for terminals and balanced internals but diverge for
semi-internals.

> **Definition.** The **tile** of a basis element $R$ is the interval of
> the domain where $R$ contributes to the contour:
>
> | Basis element type                              | $\text{tile}(R)$              |
> | ----------------------------------------------- | ----------------------------- |
> | Terminal $[l, r)$                               | $[l, r)$                      |
> | Balanced internal $[l, r)$                      | $[l, r)$                      |
> | Semi-internal $[l, r)$, child on left $[l, m)$  | $[m, r)$ — the uncovered half |
> | Semi-internal $[l, r)$, child on right $[m, r)$ | $[l, m)$ — the uncovered half |
>
> The **edge** of $R$ is $\text{edge}(R) = \min(\text{tile}(R))$ — the
> leftmost coordinate of the tile. The **span** of $R$ is the full
> G-node interval $[R.l,\thinspace R.r)$, which for semi-internals extends
> beyond the tile into the thatched child's territory.

For terminals and balanced internals, tile = span. For semi-internals,
$\text{tile} \subsetneq \text{span}$. The excess — the covered half where
the surviving child intercepts observations — is the thatched territory.
The plateau sum formula uses $R.\text{sum}$ (computed over the full span),
while plateau membership is determined by the tile. This divergence is by
design (§5.6.3).

#### 5.6.3 Thatching: Multi-Counting by Design

A semi-internal basis node's sum contains all own parts in its present-child subtree, which can span several other plateaus. Some of those same parts occur again in those plateaus' energies. Their basis spans overlap; their tiles remain disjoint. This is structural multi-counting, not independent historical mass.

**Every layer of thatch is real energy:** its stored parts may come from pre-split observations, observations in a vacated half, or absorbed children. That provenance does not make repeated appearances of one part distinct contributions.

The multi-counting is correct and by design. The ordered map's basis edge
keys tile the domain — consecutive keys partition $[0, 2^N)$ with no gaps
(P-I1). But each plateau's run reflects its basis elements' true footprint,
which overlaps at every semi-internal boundary like overlapping layers of
thatch. Where there is no thatching (a fully balanced tree, no
partial-basis elements), every plateau's run matches its key range exactly.

**Bilateral thatching.** A plateau $P_M$ can be thatched from both sides
simultaneously — a left-side semi-internal in $\text{basis}(P_L)$ and a
right-side semi-internal in $\text{basis}(P_R)$ each thatch $P_M$
independently:

```
[0,16) internal
  ├─ [0,8)  semi-int (right child only)  ← partial-basis of P_L
  │    └─ [4,8) terminal
  └─ [8,16) semi-int (left child only)   ← partial-basis of P_R
       └─ [8,12) terminal

Contour:  [0,4) d1    [4,12) d2    [12,16) d1
          P_L         P_M          P_R
```

$P_M$ is thatched from the left by $P_L$'s basis element $[0,8)$ and from
the right by $P_R$'s basis element $[8,16)$. Each thatch relationship is
independent and one-hop (P-I4).

**Transitive stacking.** Nested semi-internals create multi-layer thatch at
a single coordinate:

```
[0,8) semi-int (left child only)        ← thatches P_A
  └─ [0,4) semi-int (right child only)  ← thatches P_B
       └─ [2,4) terminal

Contour:  [0,2) d1    [2,4) d2    [4,8) d0
          P_A         P_B         P_C
```

At coordinate 3: covered by $P_C$'s basis $[0,8)$, $P_A$'s basis $[0,4)$,
and $P_B$'s basis $[2,4)$. Thatch depth = 3. Each layer is one-hop per
P-I4; the stacking is the transitive consequence. The depth is bounded by
P-I5.

#### 5.6.4 Plateau Invariants

$$\textbf{P-I1 (Deterministic Tiling).}$$

Let $\sigma\colon [0, 2^N) \to \mathbb{N}$ be the receiver-depth function on the contour (the depth of the materialized receiving node, not the contour-word length)
and $0 = a_0 < a_1 < \cdots < a_{P-1}$ its step coordinates
($a_0 = 0$; the receiver depth changes at $a_i$ for $i > 0$).
Set $a_P = 2^N$. Then:

$$\text{(i)}\mskip 5mu\mskip 5mu \text{keys}(\text{plateaus}) = \lbrace a_0,\thinspace \ldots,\thinspace a_{P-1}\rbrace$$

$$\text{(ii)}\mskip 5mu\mskip 5mu \bigcup_{R\thinspace \in\thinspace \text{basis}(P_i)} \text{tile}(R) \mskip 5mu=\mskip 5mu [a_i,\mskip 5mu a_{i+1})$$

$$\text{(iii)}\mskip 5mu\mskip 5mu P_i.\text{run} \mskip 5mu=\mskip 5mu \Bigl[\min_R R.l,\mskip 5mu\max_R R.r\Bigr) \mskip 5mu\supseteq\mskip 5mu [a_i,\mskip 5mu a_{i+1})$$

with equality in (iii) iff $\text{basis}(P_i)$ contains no semi-internal
element.

P-I1(i) says the map keys are exactly the contour step coordinates — each
key marks where the receiver depth changes (or the domain origin). Because
the step set is derived from $\sigma$, the key set is unique.

P-I1(ii) says the contour tiles of a plateau's basis elements partition
the domain along those steps — no gaps, no excess.

P-I1(iii) says the run — the basis elements' full spatial extent — contains
the contour tile range. The excess is thatched territory (§5.6.3), where
semi-internal basis elements contribute their full $[R.l, R.r)$ rather than
just the uncovered half.

**Implication.** Consecutive plateaus have different depths (since each key
requires a depth transition in $\sigma$). Together with P-I2 (unique minimal
basis), the entire plateau structure — count, keys, basis sets, runs, and
sums — is a deterministic function of the G-Tree state.

$$\textbf{P-I2 (Minimal Deterministic Basis):}\quad \forall\thinspace R \in \text{basis}(P):\mskip 5mu (1)\mskip 5mu R\text{'s contour} \subseteq P, \mskip 5mu(2)\mskip 5mu \nexists\thinspace A \supset R \text{ s.t. } A\text{'s contour} \subseteq P, \mskip 5mu(3)\mskip 5mu R \in \text{basis}(P) \text{ only}$$

The basis is the **minimal** set: no element can be replaced by an ancestor
that also satisfies condition (1). This is the formalization of §5.6.1
conditions 1–3. A tree with all $2^d$ terminal cells at depth $d$ has a single basis element — the root — rather than its terminals or lower internal nodes.

> **Lemma (Non-minimal bases can change energy).** In exact additive arithmetic, replacing the canonical ancestor by descendants omits intermediate own parts. Suppose ancestor $A$
> satisfies condition (1) for plateau $P$, but the basis contains $A$'s
> descendants $\lbrace D_1, \ldots, D_k\rbrace$ instead of $A$. By G-I1,
> $A.\text{sum} = A.\text{own} + \sum_c c.\text{sum}$, expanded
> recursively down to the $D_i$. Each intermediate internal node on the
> path from $A$ to the $D_i$ contributes a frozen $\text{own}$ term —
> energy accumulated before that node split. The formula
> $P.\text{sum} = \sum_{R} R.\text{sum}$ sums only the basis elements'
> `sum` values; it does not add intermediate nodes' `own` separately.
> Therefore $\sum_i D_i.\text{sum} \neq A.\text{sum}$ whenever the
> intermediate nodes' $\text{own}$ values have non-zero net sum —
> undercounting when the net is positive, overcounting when it is
> negative. (Under non-negative $T$, every non-zero intermediate `own`
> is positive, so any single positive intermediate suffices for strict
> undercounting.) Canonical consolidation includes all intermediate parts; equality in a special zero-part case does not justify omitting them in general.

$$\textbf{P-I3 (Tile Disjointness):}\quad \forall\thinspace P_i \neq P_j,\mskip 5mu \forall\thinspace R \in \text{basis}(P_i),\mskip 5mu \forall\thinspace R' \in \text{basis}(P_j):\mskip 5mu \text{tile}(R) \cap \text{tile}(R') = \emptyset$$

The tiles of basis elements from different plateaus are pairwise disjoint.
This is a corollary of P-I1(ii) — distinct plateaus own disjoint tile
ranges $[a_i, a_{i+1})$, and by (ii) each plateau's tiles partition its
range exactly. Nevertheless, P-I3 is stated separately as a checkable
cross-invariant: it catches basis bookkeeping errors that P-I1's
contour-derived check alone would miss.

Note that tiles, not spans, are disjoint. Semi-internal basis elements'
spans extend into the child plateau's territory — that overlap is
thatching, governed by P-I4.

$$\textbf{P-I4 (Thatch — one-hop):}\quad g \in \text{basis}(P),\mskip 5mu g \text{ semi-internal},\mskip 5mu \text{child}(g) \in \text{basis}(P') \implies P' \neq P \mskip 5mu\wedge\mskip 5mu P' \text{ is unique}$$

This is a conditional one-hop relation: it applies only if the direct child is itself a basis element. A child spanning several receiver depths need not belong to any basis. For example, $[0,4)$ under the semi-internal $[0,8)$ in §CR.14.10 spans two plateaus and belongs to neither basis. Its parent's sum still includes all descendant own parts. Thus spatial span overlap and own-part multiplicity do not require a chain of direct-child basis memberships. P-I5 follows by counting ancestors, independently of this conditional relation.

$$\textbf{P-I5 (Thatch Depth):}\quad \text{thatch\char95 depth}(x) \leq d_{\text{geo}}(x) + 1$$

where $d_{\text{geo}}(x)$ is the G-Tree depth of the contour cell at
coordinate $x$, and $\text{thatch\char95 depth}(x)$ is the number of plateaus
whose basis elements' spans (not tiles) include $x$.

The owning plateau always contributes 1. Each semi-internal ancestor along
the root-to-contour path can contribute at most one additional thatch layer,
and there are at most $d_{\text{geo}}(x)$ such ancestors.

| Configuration                           | Thatch depth             | Bound           |
| --------------------------------------- | ------------------------ | --------------- |
| Fully balanced tree                     | 1 everywhere             | $d + 1$         |
| One semi-internal ancestor at the coordinate | 2 at covered coordinates | One owning plateau plus one ancestor |
| Nested semi-internal chain to depth $d$ | $d + 1$ at deepest coord | $d + 1$ (tight) |

#### 5.6.5 Basis Edge and Floor-Key Lookup

The ordered map key for plateau $P_i$ is the **basis edge**:
$\text{key}(P_i) = \min_{R\thinspace \in\thinspace \text{basis}(P_i)} \text{edge}(R) = a_i$,
which by P-I1(i) is the contour step coordinate where depth transitions to
$P_i$'s depth. The tile and edge definitions appear in §5.6.2.

**Floor-key lookup.** A plateau query for coordinate $x$:
$\text{plateaus}.\text{range}(..{=}\text{BasisEdge}(x)).\text{next\char95 back}()$.
For a valid in-domain key, this returns the unique plateau whose tile contains $x$, in $O(\log P)$ on an available map. Raw map lookups do not validate or clamp an out-of-domain coordinate; the interface policies are in §3.2.4.

#### 5.6.6 Structural Complexity

The number of distinct plateaus $P$ is a natural measure of the G-Tree's
structural complexity. A perfectly uniform tree has $P = 1$; a maximally
fragmented tree has $P \propto L$ (number of contour cells). Each elementary split, restoration or terminal removal replaces the receiver depth on one interval by a new constant; only its two endpoint adjacencies can change, so $|\Delta P|\leq2$ (the removal case is Lemma 12.2). A whole observation or limit change may contain many such primitives.

The invariant $P \leq L \leq |G|$ always holds, where $L$ is
the contour cell count and $|G|$ is the total live node count.
$P \approx L$ means maximal structural variation. $P \ll L$ means the tree
is mostly uniform.

**Proof of $P \leq L \leq |G|$.** Define a _contour cell_ as a maximal
interval where a single G-node is the receiver: each terminal contributes
its full range; each semi-internal contributes its uncovered half. Let $L$
be the contour cell count. Each contour cell belongs to exactly one plateau
(plateaus are maximal same-depth runs of the contour). Each plateau is
non-empty, so $P \leq L$. Each contour cell corresponds to a distinct
G-node (the receiver), and these form a subset of all G-nodes, so
$L \leq |G|$. $\square$

#### 5.6.7 Live Projection

The ordered map is the contour's external interface. The G-Tree
maintains the contour internally; the ordered map projects it.

The optional maintained mirror is an $\text{OrderedMap}\langle\text{BasisEdge},\thinspace\text{Plateau}\rangle$ updated with the G-tree; without dynamic tracking, a query builds the equivalent map on demand. Each entry carries the thatched spatial extent (run), receiver depth, canonical basis (§5.6.1), and energy. Mirror consistency is required at ready publication, not at every intermediate write.

| Field   | Type           | Description                                                |
| ------- | -------------- | ---------------------------------------------------------- |
| `depth` | integer        | Contour depth of this plateau                              |
| `basis` | set of G-nodes | Minimal set of basis elements (§5.6.1)                     |
| `sum`   | $T$            | Total energy: $\sum_{R \in \text{basis}} R.\text{sum}$     |
| `run`   | interval       | Thatched spatial extent: $[\min R.l, \max R.r)$ over basis |

The basis edge key (§5.6.5) determines the plateau's
position in the map. A maintained mirror is consistent at ready publication.

- **Point query:** floor-key lookup on BasisEdge, $O(\log P)$. Returns the
  plateau containing the coordinate — a structural summary with thatched
  energy.
- **Range query:** all plateaus stepping across $[a, b)$, via range lookup.
- **Iteration:** plateaus in spatial order, left to right.
- **Length:** $O(1)$ on an available map — the plateau count as a structural heartbeat. Rising or falling means more or fewer equal-depth runs, not a monotone change in total spatial resolution.

Incremental maintenance refreshes sums from current G values and repairs the canonical tiling before publication (A-O2). A primitive changes only a bounded number of contour boundaries, but basis membership can change along an ancestor path and among many co-members of an affected plateau. Boundary count alone does not bound the traversal, sorting, consolidation or refolding work. Temporal scaling also refreshes the map's energies.

**The contour governs.** The operations that mutate the G-Tree —
refinement (§10), restoration (§11.6), and eviction (§12) — are
contour mutations. Refinement raises local receiver depth; restoration fills a missing half; eviction lowers local resolution. Each can create, move or remove plateau boundaries, depending on neighboring depths. The V-Tree decides
_which_ contour cells to refine or evict; competitive promotion
decides which partially exposed cells to restore; the contour is the
surface where those decisions are executed.

**Two complementary point queries** exist at different abstraction levels.
The routing point query (§5.5.1) returns the individual terminal or
semi-internal receiver with its uncovered range — observation-level truth,
$O(1+d_{\text{geo}})$. The ordered map's floor-key returns a plateau with
thatched energy — structural truth, $O(\log P)$. The first answers "where
does this observation route?"; the second answers "what structural region
contains this coordinate?"

**Split maintenance.** Locate the basis element covering the splitting terminal's region; it may be an ancestor rather than the terminal. Remove that covering element, expose the siblings along the changed path, and retain displaced co-members of the affected plateau for spatial re-placement. Place the split parent at its children's new receiver depth, place the displaced subtrees in edge order, then consolidate eligible ancestors and restore maximal equal-depth runs. Recompute affected keys, spans and sums before publication. Merely removing the terminal from a basis that does not contain it leaves a stale ancestor.

**Eviction maintenance.** Remove the evicted terminal's membership if present. Locate the parent's old covering basis element by tile coverage, not span overlap; if it is an ancestor, decompose it along the changed path. Retain the surviving child and displaced siblings/co-members, place the now-exposed parent, and re-place affected elements in spatial order. Restore canonical consolidation and adjacent tiling, including neighboring co-members that a new boundary separates, then refold affected energies. The fully terminal parent may replace descendants that no longer supply a separate row.

**Restoration maintenance.** Remove each restored parent's old partial-basis membership and collect its new child with any displaced surviving-child elements. Place collected elements in edge order, then consolidate the now-balanced ancestors and refold affected plateaus. Several restorations in one mutation share this placement phase. A surviving child's stored sum can stay unchanged while its plateau disappears or gains an ancestor's own part.

**Counterexample.** A semi-internal root has own ten and a surviving terminal of own two. Its uncovered-half plateau has root basis and energy twelve, and the child's plateau has energy two. Restoring a zero sibling makes a uniform-depth contour with one plateau, root basis and energy twelve. There is no surviving plateau row of energy two whose value the operation must preserve.

**Cost boundary.** Ordered-map searches and edits cost $O(\log P)$ each. Exposing covered paths, enumerating displaced basis members, checking uniform subtrees, sorting, normalising and folding are additional work. A bound on changed endpoints is not an $O(d_{\mathrm{geo}}+\log P)$ bound on the complete maintenance algorithm, and physical path compression (§5.7) does not make that work constant. A full rebuild is the simpler reference construction; incremental maintenance avoids rebuilding unaffected regions but must produce the same canonical geometry and obey the selected numerical-fold contract.

---

### 5.7 Path Compression (Implementation Note)

Physical compression of a one-child path can save edge and allocation overhead only if the realization preserves every logical node and its designated folds. It does not reduce the logical node count charged to admission or maintenance, and arbitrary retained values do not admit constant storage. A compressed representation must preserve the same observable geometry, values and traversal results.

---

## Chapter 6. The Value Tree

### 6.1 Structure

The V-Tree is a dynamic tree where:

- **Leaves** are V-Entries (G-node membership tokens).
- **Internal nodes** are V-Structural (pure scaffolding with 2 or 3
  children).
- The root may be either an entry (when only one entry exists) or structural. A split can make it structural, and removal can return it to an entry.

The V-Tree knows nothing about spatial coordinates or the ledger type $T$.
It ranks entries purely by importance, accessed through the opaque
`Importance` interface. The exposed and evictable flags reference G-node
_state_ (number of children), not G-node _geometry_ (coordinates,
intervals). They are used solely for contour membership and eviction
eligibility, not for competitive ranking.

### 6.2 Invariants

$$\textbf{V-I0 (Non-emptiness):}\quad \text{After initialization, the V-Tree contains at least one entry.}$$

The G-root's entry is permanently exempt from eviction (§12.5). This
guarantees that the sampling distribution (§6.5) is always defined when
total importance is positive, and that the V-Tree is never structurally
empty during operation.

$$\textbf{V-I1 (Summation):}\quad v.\text{int} = \sum_{c\thinspace \in\thinspace v.\text{children}} c.\text{int} \qquad \text{for every structural V-node}$$

At every publication boundary V-I1 holds for every structural node. Within a mutation it must hold whenever $v.\text{int}$ is read for sampling (§6.5),
violation detection (§11.2), or structural aggregation (§11.3). It is a
correctness condition on the values that callers observe, not a constraint
that must hold at every intermediate machine state. How and when
propagation maintains this between operations is an implementation concern;
the `observe()` flow (§8) eagerly propagates in Step 3 before any
rebalancing or sampling occurs, and each rebalancing primitive (§§11.3–11.6)
locally restores V-I1 at the nodes it touches.

$$\textbf{V-I2 (Branching):}\quad |\thinspace v.\text{children}\thinspace| \in \lbrace 2,\thinspace 3\rbrace \qquad \text{for every structural V-node}$$

$$\textbf{V-I3 (Max-Uncle):}\quad c.\text{int}\ \leq\ \max\negthinspace\bigl\lbrace u.\text{int} : u \in \text{siblings}(p,\thinspace g)\bigr\rbrace \qquad \text{for every V-node } c \text{ with parent } p \text{ and grandparent } g$$

The finite nonnegative rounded specialization is V-I3-K in §6.2.1. Replace each structural `int` in the governance relation by K, the exact sum of authoritative represented V-entry intensities below that node. The copy-coherence clause of §2.9.2 requires each standard entry intensity to equal its backing G own; caches are not reference leaves. Certified current intervals decide strict order, valid zero-radius singleton centers also decide equality, and unresolved comparisons use exact leaf sums with leftmost ties. Refold/cache refresh precedes every dependent comparison. Public invariant checks and debug audits use K as well; rounded center order is not this invariant. V-K1/V-KO in §6.2.1 specify comparison obligations, V-K2–V-K4 in §11.1.6 specify state/producer/queue obligations, and §11.13 proves stopping when those obligations hold. Signed/nonfinite and exact and opaque retain their declared regimes. V-I3 is a governed-state condition: signed ready ownership can retain violations after diagnostic repair completion (§11.1.3), rather than certifying this relation.

A node is in violation only when it is strictly heavier than **every**
uncle. In a 2-node grandparent (one uncle), the node must beat that single
uncle. In a 3-node grandparent (two uncles), a violation requires beating
both.

(Nodes at V-depth 0 or 1 have no grandparent and are unconstrained by
V-I3. The `is_violated` function in §11.2 handles this by returning false
when the grandparent is null. This is an important architectural property:
the shallowest entries are free to hold any importance without constraint,
which permits heavy entries at depth 1 without requiring the heaviest entry to be there (§11.2).)

$$\textbf{V-I4 (Unique Backing):}\quad \text{Every V-Entry corresponds to exactly one G-node.}$$
$\text{Every G-node has exactly one V-Entry at a usable boundary.}$

The reciprocal links form a bijection. Construction supplies the root entry; split and restoration create each child with its entry; eviction removes the corresponding pair; V-only repair preserves entry identities. These are publication conditions, not claims about an interrupted intermediate allocation.

$$\textbf{V-I5 (Entry-Leaf):}\quad \text{Every V-Entry is a leaf of the V-Tree.}$$
$$\text{Every V-Tree internal node is structural.}$$

V-I5 implies entries never become structural; structural nodes never become
entries. The two types are permanently distinct. Rebalancing creates and
destroys only structural nodes. Entries are rearranged but never transmuted.

$$\textbf{V-I6 (Exposed Flag):}\quad v.\text{is\char95 exposed} = \bigl(\text{uncovered\char95 range}(v.\text{gnode}) \neq \text{null}\bigr)$$
$$\text{for every V-Entry } v.$$

$$\textbf{V-I6b (Evictable Flag):}\quad v.\text{is\char95 evictable} = \neg\thinspace\text{has\char95 dependents}(v.\text{gnode})$$
$$\text{for every V-Entry } v.$$

$$\textbf{V-I7 (Subtree Evictable Flag):}\quad v.\text{has\char95 evictable} = \bigvee_{e\thinspace \in\thinspace \text{entry-descendants}(v)} e.\text{is\char95 evictable}$$
$$\text{for every V-Structural node } v.$$

The disjunction in V-I7 ranges over all descendant V-entries (not
descendant structural nodes). This matches the propagation in §9.3, which
reads `c.is_evictable` for entry children and `c.has_evictable` for
structural children — the structural flag is the transitive summary of its
entry-leaf descendants' evictability.

V-I6, V-I6b, and V-I7 are maintained by flag propagation piggy-backed on
split, restoration, and eviction operations.

### 6.2.1 Certificates for Rounded Values

A stored rounded value $a$ has an exact reference $s$: the exact fold of the currently represented leaves in its expansion. A **certificate** is an interval guaranteed to contain $s$. It is valid only while its premises hold; otherwise it is **unavailable**.

**Arithmetic environment.** Every certificate assumes:
- binary32 or binary64 arithmetic, rounded to nearest with ties to even;
- gradual underflow, with no flush to zero;
- no reassociation, and no fused operation replacing a specified stage.

In any other environment, certificates are unavailable.

Bound arithmetic is binary64 and rounded outward: upper bounds upward, lower bounds downward. Overflow of a bound, division by a nonpositive denominator, or an invalid endpoint makes the certificate unavailable, never a finite saturated bound.

For a format $p$, $u_p$ is its unit roundoff ($2^{-24}$ for binary32, $2^{-53}$ for binary64) and $\eta_p$ is its smallest positive subnormal.

**Radius certificate.** A number $E_a \geq 0$ with $|a - s| \leq E_a$.
- *Local allowance for addition and subtraction.* For a finite same-format addition or subtraction with result $c$ in format $p$, the allowance $\rho_p(c)$ is a nonnegative bound, computed outward, that is at least the actual local rounding error.
  - For a normal $c$, the bound $\rho_p(c) = \text{up}(\text{up}(u_p / \text{down}(1-u_p)) \cdot |c|)$ qualifies. Rounding to nearest gives $|c - \hat c| \leq u_p|\hat c| \leq u_p|c|/(1-u_p)$, where $\hat c$ is the operation's exact result.
  - For a subnormal or zero result, the operation is exact and $\rho_p(c) = 0$.
- *Propagation.* $E_c = \text{up}(\text{up}(E_a + E_b) + \rho_p(c))$. Copies add nothing, and the exact identities $x + 0$ and $x - 0$ contribute no local error.
- *Narrowing.* Narrowing a finite value $x$, which has radius $E_x$, into format $p$ with result $r$ gives $E_r = \text{up}(E_x + \mu_p(r))$. Here $\mu_p(r) = \text{up}(\rho^{\text{n}}_p(r) + \eta_p)$, and $\rho^{\text{n}}_p$ is the normal-range expression above, applied even when $r$ is subnormal or zero. Rounding into $p$ errs by at most $u_p|r|/(1-u_p)$ in the normal range, and by less than $\eta_p$ in the subnormal range. Exact widening keeps the radius unchanged.
- *Halving.* For a finite format-p center x with radius $E_x$, let $r=\mathrm{RN}_p(x/2)$. The exact reference is halved too. Let $m_p$ be the smallest positive normal value. Halving is exact when $\lvert x\rvert\geq2m_p$; otherwise its absolute error is at most $\eta_p/2$. Thus an outward enclosure uses $E_r=\mathrm{up}(E_x/2+\delta_p(x))$, with $\delta_p(x)=0$ when $\lvert x\rvert\geq2m_p$ and $\eta_p/2$ otherwise. At $x=2m_p-\eta_p$, the exact half is $m_p-\eta_p/2$ and rounds to the normal result $m_p$: the operand, not the result, decides the zero-error case. All bound arithmetic rounds outward; an unrepresentable half-unit allowance must round upward, not to zero. The selected implementation conservatively charges the normal relative-error bound for normal r and a whole $\eta_p$ for a nonzero x rounded into the subnormal/zero range; zero halved incurs no local error. These charges cover the local rounding error, including the boundary tie above. No general product or quotient rule follows.
- *The radius is unavailable when:* the result is nonfinite while the operands are finite; any operand is nonfinite; or the operation is undefined.

**Count certificate.** Its premises are:
- **(i) Arithmetic:** the environment above. $u$ and $\eta$ are those of the stored value's format, and every counted stage is performed at a precision at least that of that format, so $u$ and $\eta$ bound every stage.
- **(ii) History:** every leaf is a finite, nonnegative represented value. Every operation since the leaves were represented is a recognised rounded addition of nonnegative values, a copy, or a recognised narrowing. None overflowed.
- **(iii) Count:** $k$ bounds the rounded-operation occurrences in the unfolded expression for this result, and $ku\lt1$. A chronological global count suffices for disjoint expression trees; reused intermediate expressions must be counted with their multiplicity or covered by a separately proved bound.

Then, with $\gamma_k = ku/(1 - ku)$:

$$s \in \bigl[a/(1+\gamma_k),\ a/(1-ku)\bigr]$$

If the history contains narrowing, add the absolute allowance $A = k\eta/(1 - ku)$:

$$s \in \bigl[\max(0, (a-A)/(1+\gamma_k)),\ (a+A)/(1-ku)\bigr]$$

Because $k$ counts every occurrence, $A$ covers every narrowing on every branch. A shared-expression counterexample distinguishes this from executed instructions: set $\eta=2^{-149}$ and narrow the binary64 value $\eta/4$ to binary32 zero, then self-double five times in binary32. The stored result stays zero, while the unfolded exact value is $8\eta$. Six executed stages give $A=6\eta/(1-6u)\lt8\eta$ for $u=2^{-24}$; they do not certify that expression. Counting the repeated narrowing occurrences removes the false premise.

*Reason.* For $k$ rounded additions of nonnegative leaves with no overflow, $|a - s| \leq \gamma_k s$. The upper endpoint follows from $(1-u)^k \geq 1 - ku$. Each narrowing into the subnormal range loses at most $\eta$ in absolute terms, and there are at most $k$ narrowings.

**Count evidence is unavailable when:**
- the count is exhausted, or $ku \geq 1$;
- a leaf was negative or nonfinite;
- an unrecognised operation entered the history: an observation mapping that does not declare its rounding, a subtraction, or a multiplication outside a rebuild of every aggregate from represented leaves;
- the history is unknown, as for an image built outside the structure.

Rebuilding the aggregates from finite nonnegative leaves does not reset the count.

**What the certificates establish.** To compare two references, form outward enclosures: $[\text{down}(a - E_a), \text{up}(a + E_a)]$ from a radius certificate, or the count enclosure above.
- Disjoint enclosures prove that the two references differ.
- Overlapping enclosures establish only that the references are compatible within the stated bounds. They establish neither equality nor the absence of corruption.
- Where both certificates apply to the same reference, their enclosures are intersected. An empty intersection is a certificate failure, never a pass.

**Distinctions the structure keeps.**
- A not-a-number stored part, or a stored part outside the declared sign domain, is invalid state.
- An admitted infinity, an infinite result, or an undefined derived expression such as infinity less infinity leaves the relation without a certificate. The relation is then indeterminate, not invalid: numerical uncertainty is never reported as corruption.
- Suppose a signed conservation check has overlapping enclosures, and its summed radius is nonzero and at least the larger magnitude of the two values. Then the check is indeterminate, not within bound, because cancellation has let the bound dominate the result. Disjoint enclosures still prove a mismatch.
- A relation without a valid certificate is indeterminate, even when the two values agree. Indeterminate is never success.

This section states the certificates and these distinctions. It does not list every relation the structure assesses, or every finding it reports.

**Exact represented-leaf keys.** In the finite nonnegative rounded regime, each authoritative V-entry intensity is an exact binary32 or binary64 leaf. Its backing G-node importance agrees with it when the two are stored separately. Let $K(x)$ be the exact sum of the represented entry leaves below $x$; rounded structural caches and the input history are not leaves. Regrouping partitions the same leaves, and a zero heir changes no key. V-I3-K compares $K(c)$ with the largest uncle key in place of comparing rounded structural intensities. This relation governs every topology decision and complete invariant scan; scalar sampling and local fold checks remain separate.

**V-K1 (reference).** Write $n$ for the current entry count and $S$ for the semi-internal count. A comparison refers to current $K$, with copy coherence established before a backing value can be used as its leaf. For $n+S$ possible leaves, decoding binary32 in units of $2^{-149}$ needs $277+\lceil\log_2(n+S)\rceil$ unsigned bits; decoding binary64 in units of $2^{-1074}$ needs $2098+\lceil\log_2(n+S)\rceil$ unsigned bits.

**V-KO (comparison coherence).** Refold changed enclosing aggregates and refresh every dependent scalar, radius and child cache before comparing. Disjoint certified intervals decide strict order. Finite valid zero-radius singletons decide order or equality exactly; equal keys preserve leftmost child order. Every other overlap, equality or unavailable certificate falls back to exact represented-leaf summation. A derived scalar overflow makes its certificate unavailable but does not invalidate finite leaf keys. Thus each governance comparison follows exact $K$ order.

**Comparison cost.** Write $h$ for maximum V height, $Q$ for initial queue size, $k$ for repair primitives, $D$ for the sum of entry depths plus the number of entries, and $B$ for key width in machine words. Streaming an exponent-offset key over $L$ leaves costs $O(L+B)$ word operations per fallback; ordinary separated comparisons add path work, whereas near ties pay for fallbacks. A complete establishment scan and the cost of structural repairs are separate from an ordinary path comparison.

### 6.3 Uncle Constraint Semantics

A node with a grandparent violates exactly when its key exceeds every current uncle key. A ternary grandparent supplies two uncles; a binary one supplies one. Current links decide the comparison, not the G-parent relationship.

Exact nonnegative additive observation updates are monotone in the updated entry, but P1 alone does not constrain an observation projection. Transfer, filtering and topology changes can weaken or replace uncles. The controlling coverage catalogue (§11.1.4) therefore includes the changed path and affected off-path nephews.

There is no minimum fluctuation required: an inner unit in $((1,1),1)$ violates after any positive increment. Satisfaction is a local key relation, not a significance test, rank bound or guarantee that a satisfied entry never moves during another repair.

### 6.4 Definitions

**Uncle.** Given node $c$ with parent $p$ and grandparent $g$, any sibling
of $p$ in $g$ is an uncle of $c$.

**Violation.** Node $c$ is **in violation** if
$c.\text{int} > \max\lbrace u.\text{int} : u \in \text{siblings}(p,\thinspace g)\rbrace$ — it
outranks every uncle. The comparison uses the `Ord` method of the
`Importance` interface.

**Sibling.** $\text{siblings}(c, p) = \lbrace x \in p.\text{children} : x \neq c\rbrace$.

**Sole sibling.** For a 2-node parent $p$:

```
sibling(c, p) → node:
    Precondition: p is a 2-node.
    Return the unique element of p.children \ {c}.
```

**3-node / 2-node.** A structural node $p$ is a 3-node if
$|p.\text{children}| = 3$, a 2-node if $|p.\text{children}| = 2$.

**Heaviest child.**

```
heaviest_child(p) → child:
    Return argmax { c.int : c ∈ p.children }.
    Ties broken by a deterministic implementation-defined rule.
```

Any deterministic tie-breaking rule preserves correctness. The choice
affects which contraction and escalation paths are taken when siblings
have equal importance, potentially producing different (but equally valid)
V-Tree shapes. Implementations requiring reproducible behaviour across
platforms should specify a canonical rule (e.g., first child in list order,
or by backing G-node coordinate for entries).

**V-Tree depth.**

```
depth_V(v) → integer:
    The number of edges on the path from the V-root to v.
    The V-root has depth 0.
```

Computing $\text{depth}\char95 V(v)$ by the parent chain costs $O(h_V)$. A valid cached depth gives an $O(1)$ lookup; invalidation, update and recovery after structural changes must be charged separately. No constant maintenance bound for a relative-depth cache is established here.

### 6.5 Proportional Sampling

For coherent exact nonnegative additive masses of positive total, the mathematical sampler chooses a child in proportion to its subtree mass. Ratios telescope to each entry's mass divided by the root mass. This recipe specialises to zero ground, $\nu=0$. P1 alone is insufficient: under maximum aggregation two unit children have parent value one and the proposed child probabilities would sum to two. A minimum other than zero supplies no probability normalisation.

**Implementation limit.** The selected library sampler converts values to binary64 weights. It is not exact mass sampling for all represented inputs: with adjacent weights $2^{53}$ and one, the cumulative total can round to $2^{53}$ and leave the latter entry no selectable interval. The exact mean-depth theorem does not assign that entry its ideal probability. No distribution-error bound or replacement sampling algorithm is selected here.

**Actual draw law.** For the standard adapter with independent uniform random words, $U=K/2^{53}$ with K uniform on integers from zero through $2^{53}-1$. At a node v let $J_v(k)$ be the child selected by the existing weight conversion, overflow scaling, rounded cumulative scan, strict comparison and last-child fallback. Then
$$q_{v,j}=2^{-53}\lvert\lbrace k:J_v(k)=j\rbrace\rvert.$$
With independent fresh draws, multiply these local probabilities along the path. Custom or deterministic RNGs supply their own law; returning a number in [0,1) alone does not establish uniformity. This defines the implemented distribution, including its rounding, rather than promising ideal normalized mass or positive probability for every positive entry.

**Represented branches.** If r child weights convert to infinity, form the rounded threshold $U r$, scan only those r children with cumulative counts one through r and strict comparison, and fall back to the last infinite child. These are equal-width bins; the finite random-word grid need not give exactly equal probabilities when r is three. Otherwise sum the converted finite weights; if that sum overflows, divide each weight by the maximum before the cumulative scan. Form the rounded threshold from the resulting total, select at the first strict comparison, and fall back to the last child. A zero-weight child can therefore be selected: for binary64 weights $(\eta,0)$, least subnormal $\eta$, rounding gives threshold $\eta$ whenever $U>1/2$, and the scan falls through to zero. On the stated grid its probability is $1/2-2^{-53}$. This is an implementation limit, not ideal mass sampling.

The following pseudocode describes the exact proportional model, not the represented draw law above.

**Preconditions.** V-I0 (non-emptiness): the V-Tree contains at least one
entry. V-I1 (summation): structural nodes' aggregates are current, so that
$\sum c.\text{int} = v.\text{int}$ at every structural node visited during
the walk.

```
function sample(v) → V-Entry | ⊥:
    if v.int = ν and P2 holds: return ⊥   // ground importance → no distribution
    if v is entry: return v
    choose child c with probability c.int / v.int
    return sample(c)
```

Under these premises the ground guard means zero total and returns no distribution. For positive total, the child masses sum to the parent and define probabilities; induction down the finite tree gives the entry law. A nonzero ground, signed mass, non-additive aggregate or native rounding cannot be substituted into that argument merely by asserting P1 or P2. Sampling a biased nonnegative model requires its own zero-total rule and interpretation.

Every entry reached during sampling is guaranteed to be live. No defensive
checks are needed: entries are removed from the V-Tree before their backing
G-nodes are destroyed, and only unprotected G-nodes — which have no
dependents — are ever evicted. This assumes ready ownership; interrupted or partially committed state supplies no query guarantee.

For a finite V-tree satisfying V-I2 and V-I3 with coherent exact nonnegative additive entry masses of positive total, sampling entries by those same masses has expected traversal depth:

$$E[\text{cost}]=\sum_i w_i\cdot\text{depth}_V(v_i)$$

where $w_i=v_i.\text{int}/I_{\text{total}}$ is the mass fraction of entry $v_i$. The sharp mean-depth theorem (§18.2) yields:

$$E[\text{cost}]\leq1+\frac{5H}{3\log_2 3}$$

where $H=\sum_{i:w_i>0}w_i\log_2(1/w_i)$ is the Shannon entropy. This bounds traversed edges under exact mass sampling; rounded sampling requires its own error account. For concentrated distributions — a few dominant hotspots — sampling
is $O(1+H)$; a few large masses give constant mean depth only when the remaining tail keeps entropy bounded.

A V-Tree sample returns a G-node at whatever scale the system has found
significant. Sampling does not just identify a _location_ — it identifies
a location _and a scale_. The returned entry's backing G-node carries an
interval $[l, r)$ whose width reflects the resolution at which the system
confirmed significance. A sampled internal G-node represents "this region
is significant as a whole"; a sampled terminal G-node represents "this
fine-grained cell is significant." This multi-scale property distinguishes
V-Tree sampling from flat proportional sampling over a fixed set of bins.
Sampling preferentially directs attention toward regions that have proven
sustained significance through repeated competitive promotion.

> **No thatching in sampling.** Plateau thatching (§5.6.3)
> multi-counts energy across overlapping plateaus via `g.sum`.
> Sampling uses `g.own` — the V-entry's importance — which the
> V-Tree propagates with clean summation (V-I1). The two mechanisms
> operate on different accumulators: thatching answers "what is the
> total energy in this plateau region?" while sampling answers
> "which contour cell should receive attention?" The returned cell
> is trimmed to the uncovered half for semi-internals (§5.5.1),
> with `intensity = g.own` — no plateau overlap enters the result.

---

## Chapter 7. Creation Admission and Budget Maintenance

The creation gate admits spatial refinement only at V-depths that have earned it. A separate budget-admission test covers every G-node creation. Maintenance removes current non-root terminal G-nodes by value-tree priority until the operating target is met. A depth cannot protect a terminal from maintenance. The hard ceiling bounds structural instants; the derived soft limit is the operating level restored at successful mutation boundaries.

### 7.1 Parameters

The split threshold $\theta$ compares strictly above neutral importance $\nu$, and the independent creation gate $D_{\text{create}}\geq0$ bounds the V-depth of an entry that may split. A positive infinite threshold, where represented, never authorizes a split by threshold eligibility. Neither parameter is an eviction-depth floor.

The host may supply an optional explicit hard limit $E$ and an optional policy limit $Q$. The effective hard limit $H$ and derived soft limit $L$ are defined in §7.4. The active admission ceiling $A$ equals $H$ whether $H$ is explicit or derived. The selected realization measures plain G-node count $n=|G|$; $\Phi=n+S$ remains a distinct mathematical example, where $S$ counts semi-internal G-nodes.

### 7.2 Invariants

$$\textbf{D-I1 (Creation Gate):}\quad \text{split}(g) \implies \text{depth}_V(g.\text{entry}) \leq D_{\text{create}}$$

$$\textbf{D-I4 (Parameter Bounds):}\quad \theta > \nu,\quad D_{\text{create}} \geq 0$$

**The budget problem.** A present effective ceiling $H$ must bound G-node count at every structural instant while refinement, restoration and removal proceed. A G-shape is a finite rooted tree of fanout at most two, with two-way parent links and every node reachable from the root. Its terminals have no children and its semi-internal nodes have one.

A structural step is a split, restoration, eviction, contraction, standard or skip promotion, accumulation, decay value update, or publication of a new limit state. Each is indivisible in the sequential model. A structural instant is a state between steps. G-nodes are created only by splits and restorations and removed only by eviction. Publishing limits is a noncreation step; its separate acceptance condition is LM-I2 (§7.4).

A budget measure $\mu$ maps G-shapes to nonnegative integers. It is admissible when (M1) $n\leq\mu$ on every G-shape, reachable or not; (M2) every noncreation step leaves it unchanged or lowers it; (M3) construction establishes $\mu\leq H$ whenever $H$ is present; and (M4) its value after a creation is determined from the state at that creation boundary. Limit publication is subject to LM-I2 and does not retroactively change the ceiling at an earlier instant. The constant $H$, terminal count and any measure that a noncreation step can raise do not satisfy these conditions in general.

$$\textbf{D-I5 (Creation Admission):}\quad \text{at its creation boundary, a split or restoration is performed only if } \mu\leq H \text{ holds after it}$$

$$\textbf{D-I6 (Budget Ceiling):}\quad n\leq\mu\leq H \text{ at every structural instant with a present committed ceiling}$$

Admission counts earlier creations in the same mutation and the largest measure reached by a primitive unless that primitive is indivisible. A declined split leaves its terminal accumulating; a declined restoration uses skip promotion. A creation that leaves the chosen measure unchanged passes D-I5. These claims concern budget refusal, not threshold or policy eligibility. With no effective ceiling, budget admission makes no comparison, while addressability remains independently required.

An implementation may track the measure incrementally, but an admission result is sound only while that tracked value equals the measure of the current G-shape. An implementation with concurrent structural operations must make each prospective admission check indivisible with the creation it admits; otherwise two separately admissible creations can jointly exceed the ceiling. The sequential rule already treats that check and creation as one structural boundary.

### 7.3 Independent Creation Policy and Retired Depth Rules

**D-I2 — Retired (Eviction Gate).** Depth-gated eviction eligibility is not a live rule. Current non-root terminal eligibility and complete discovery are stated in BM-I1 (§7.5). Internal and semi-internal nodes remain ineligible because they have descendants; their depth gives no immunity when they later become terminal.

**D-I3 — Retired (Buffer Zone).** There is no mandatory gap between creation and eviction depths. The creation gate remains an independent policy. Restoration outside maintenance has no depth-based suppression; during maintenance it is suppressed throughout associated and trailing repair.

The root is never a removal candidate. A nontrivial finite G-tree always has another terminal, so the absence of a depth floor gives maintenance a structural candidate until only the root remains. This fact alone does not establish completion of a failed repair.

### 7.4 Derived Limits and Safe Publication

#### LM-I1 — Current limit derivation

An admission policy supplies an interval-growth allowance `τμ`, the relation

$$
b_\mu(x)=x+\tau_\mu(x),
$$

and a function `fμ(h)` giving the largest admissible integer soft limit at ceiling `h`. The feasible targets must be downward closed above the root minimum: whenever $F_\mu\leq x\leq f_\mu(h)$, require $b_\mu(x)\leq h$. A sufficient premise is that $b_\mu$ is nondecreasing. A largest feasible target alone does not suffice: with $F_\mu=1$, $\tau_\mu(2)=100$ and $\tau_\mu(x)=1$ otherwise, ceiling seven permits target six but not target two. Taking the minimum with a policy limit of two would violate the reserve.

The host-controlled inputs are:

- `E`: an optional explicit hard-limit value;
- `Q`: an optional policy limit.

The **effective hard limit** is `H`. In the selected plain-count realization,

$$
H(E,Q)=
\begin{cases}
E,&E\text{ present},\cr
2Q+1,&E\text{ absent and }Q\text{ present},\cr
\text{absent},&E,Q\text{ absent}.
\end{cases}
$$

Its source is respectively **Explicit**, **DerivedFromPolicy**, or **None**. The admission ceiling `A` is exactly `H`; it is not a different kind of ceiling in the derived mode.

The soft limit is

$$
L(E,Q)=
\begin{cases}
\min(f_\mu(H),Q),&H,Q\text{ present},\cr
f_\mu(H),&H\text{ present and }Q\text{ absent},\cr
\text{absent},&H\text{ absent}.
\end{cases}
$$

For plain node count with unrestricted restoration outside maintenance,

$$
\mu=n,\quad F_\mu=1,\quad
\tau_\mu(L)=L+1,\quad
b_\mu(Q)=2Q+1,\quad
f_\mu(H)=\left\lfloor\frac{H-1}{2}\right\rfloor.
$$

Consequently, when `E` is absent and `Q` is present,

$$
H=2Q+1,\qquad f_\mu(H)=Q,\qquad L=Q.
$$

The same admission test, reserve relation, hard-limit movement rule and capacity requirements apply whether `H` is explicit or derived. A derived `2Q+1` must be representable and addressable. An invalid pair is refused; the derived ceiling is not silently narrowed.

Whenever `L` is present, `Fμ≤L` and `bμ(L)≤H`.

**Argument.** With an explicit hard limit, `L≤fμ(H)` gives the required reserve relation. In the derived mode, `fμ(2Q+1)=Q`, so the same relation holds at equality. With neither input, no budget-based ceiling or eviction is claimed; arena addressability checks remain independent requirements.

The source is part of the current policy state. Changing `Q` recomputes a policy-derived `H`; it does not change an explicit `E`. This distinction is visible rather than hidden behind an admission-only value.

**Falsifiers.** An independently configured soft limit; a derived ceiling omitted from the hard-limit readout; different admission behavior solely because the same ceiling is derived; overflow or silent narrowing of `2Q+1`; treating absent explicit input as absent effective ceiling; or reporting an inactive input as the binding limit.

#### LM-I2 — Safe limit publication

The setting rules below start from a ready graph.

A **meaningful change** changes the complete committed limit state, including the presence and source of a ceiling. Equality of numeric ceilings alone does not make an operation unchanged. This definition is independent of how the API reports a no-op.

A meaningful explicit-hard-limit setting or removal is accepted only when a present policy limit constrains the soft limit both before and after the operation. The test uses the old and prospective **effective** hard limits:

$$
Q\le f_\mu(H_{\mathrm{old}}),
\qquad
Q\le f_\mu(H_{\mathrm{new}}).
$$

Equality counts as constraining.

With no explicit hard limit and a present policy limit, an effective hard limit already exists: `H=2Q+1`. Installing an explicit hard limit is therefore a move from that ceiling, not an exemption from the moving rule.

Removing an explicit hard limit changes its source to derived and sets the prospective effective ceiling to `2Q+1`. Removal is refused if the policy limit does not bind before removal or the resulting pair is invalid. With no policy limit, a meaningful hard-limit removal is refused.

Consequently, an accepted hard-limit move or removal preserves

$$
L_{\mathrm{old}}=Q=L_{\mathrm{new}}.
$$

It requires no eviction.

A policy-limit change is validated and staged. If no explicit hard limit is present, its prospective effective hard limit is derived from the prospective policy limit. For this comparison an absent old soft limit is unbounded: installing the first finite target requires maintenance whenever the current shape exceeds it. If its prospective soft limit is lower, maintenance reaches that target while the old limits remain committed. The new state is published only after maintenance and required repair complete. If the prospective soft limit is higher or absent, the existing shape already satisfies any new bound.

Publishing a new limit state is an indivisible noncreation step in the structural model. It must establish `μ≤Hnew` whenever the new effective hard limit is present. Pending requests are not active limits.

An interruption transfers the stored state to degraded ownership. It does not publish an uncommitted target, restore the ready type, or authorize further limit setting.

**Argument.** Before a hard-limit move, readiness gives `μ≤Lold`. Binding on both sides gives the same soft limit, and LM-I1 gives `Lnew≤Hnew`. Thus the unchanged graph fits the new ceiling. A policy-limit decrease cannot increase `μ` during maintenance and publishes only after reaching `Lnew≤Hnew`. A policy-limit increase either retains an explicit ceiling or raises the derived ceiling. Removing the final policy input when no explicit input remains withdraws a budget promise rather than violating an active one.

Policy-limit setting is the operation that may change the operating target. Recomputing its derived ceiling is part of that same staged operation, not a separate hard-limit move requiring an unchanged `Q`.

These are runtime setting rules. Initial construction may install an explicit hard limit without a policy limit: construction establishes the valid root-state boundary directly and is exempt from the runtime requirement that policy precede hard-limit installation.

**Falsifiers.** Publishing a smaller effective ceiling before contraction; accepting a runtime hard-limit move while the hard-limit relation alone binds; installing an explicit hard limit at runtime without a policy limit; removing an explicit hard limit without applying the binding test; permitting creation during a pending policy-limit contraction; returning a ready graph after interrupted maintenance; or using a requested future ceiling to describe earlier instants.

### 7.5 Maintenance and the Budget Ceiling

#### BM-I1 — Maintenance discipline

During budget maintenance:

1. Candidates are precisely non-root terminal G-nodes.
2. Removal selects a candidate of lowest current value-tree priority: greatest V-depth first, with a fixed tie rule.
3. No G-node creation occurs, including restoration during associated or trailing repair.
4. Discovery includes newly terminal parents.
5. Successful completion finishes the required structural, aggregate, plateau and governance repair.

**Argument.** Every nontrivial finite G-tree has a non-root terminal. Removing it preserves the geometric parent–child model and reduces the number of G-nodes. Suppressing restoration prevents maintenance from replacing removed nodes. Current ranking and rediscovery prevent a stale candidate snapshot from determining selection or completion.

**Falsifiers.** A protected terminal; a restoration during trailing repair; an overlooked newly terminal parent; selection using stale ranks; or successful completion with unresolved repair.

#### BM-I2 — Successful maintenance bound

Let `μ` be an admissible measure, `L` the maintenance target, and `Fμ` an upper bound on the measure of root-only states. Assume `Fμ ≤ L`.

Maintenance continues while `μ > L`. Subject to completion of each required repair, it terminates with `μ ≤ L`, after at most the initial number of non-root G-nodes has been removed.

Ordinary maintenance uses the current derived soft limit. Policy-limit setting may instead use a validated prospective soft limit, without publishing that limit until maintenance completes.

**Argument.** BM-I1 supplies a candidate whenever more than one node remains and strictly reduces node count on each removal. Noncreation steps do not increase an admissible measure. At the root-only state the measure is at most `Fμ ≤ L`. Node count therefore supplies a decreasing termination measure even when an individual removal leaves `μ` unchanged.

For plain node count, `μ=n` and `Fμ=1`. Each removal lowers the measure by one. Starting maintenance at `nentry`, the operation removes exactly `max(0,nentry−L)` nodes when it stops immediately upon satisfying its integer target.

The termination of each repair is a separate premise. This argument supplies no constant-time bound.

**Falsifiers.** Successful return above the target; stopping when an initial candidate vector is exhausted; accepting `Fμ > L`; or treating an unsuccessful repair as completion.

#### BM-I3 — Maintenance interval allowance

Construction establishes `μ ≤ L` whenever an operating limit is present. Each uninterrupted maintenance interval contains at most one split attempt and obeys the realization’s restoration policy.

If its maximum measure growth is `τμ(L)` and

$$
L+\tau_\mu(L)\le A,
$$

where `A` is the active admission ceiling, budget admission refuses no otherwise eligible creation during that interval. Here `A` is the current effective hard limit, whether explicit or derived.

Every restoration-producing drain belongs to the interval. Bulk insertion completes maintenance after each observation. Completing an inner observation establishes the next interval’s size premise without clearing the outer interruption guard.

A successful limit-setting operation also establishes the boundary for its newly committed limits. An interrupted operation establishes no new ordinary interval: its graph becomes degraded, with no restoration operation specified here.

**Argument.** The interval starts at most at `L`; its growth allowance bounds every prospective creation by `A`. This establishes absence of **budget refusal**, not absence of threshold, finality, controller or churn-policy declines.

For plain node count with unrestricted restoration outside maintenance, let `n0` and `S0` be the node and semi-internal counts at the interval’s start. Before maintenance, restoration consumes one semi-internal node and adds one terminal; the single possible split adds two terminals and does not increase the semi-internal population. Other repair primitives do not change the G-shape. Thus

$$
n_t-n_0\le S_0+2\le n_0+1\le L+1.
$$

Once maintenance starts, creation remains suppressed through trailing repair. Newly semi-internal parents produced by removals therefore do not replenish a restoration allowance within that interval.

Limit setting contains no creation. Lowering its target uses BM-I2; raising the target preserves an already established smaller bound. Its maintenance and trailing repair likewise suppress restoration.

**Falsifiers.** Two observations without intervening maintenance; a second split in one interval; restoration after maintenance begins; an uncounted G-creation path; using a requested but uncommitted limit; or resuming ordinary creation from degraded state.

**Proposition.** D-I5 for an admissible measure and LM-I2 for every meaningful limit publication establish D-I6 at every structural instant. Construction gives the base case. Noncreation steps do not raise the measure, admitted creations satisfy the current ceiling, and limit publication proves that the unchanged or already-contracted shape fits the new ceiling. This is an induction over the committed states, not a promise about pending requests.

**OPEN-RETAINED-REFINEMENT.** Maintenance restores the target, but does not guarantee that any particular new split survives it. A terminal at geometric depth $d$ has at least $d+1$ path nodes, so plain-count boundaries give $d\leq L-1$ whenever $L$ is present. An isolated chain can meet this structural equality. A split may survive if another terminal is removed; when its new children are the only eligible candidates and both removals are needed, maintenance removes them in the same observation. This says nothing about workload attainment, churn frequency or accuracy cost. **Question:** under which traffic, creation-gate and budget premises is a specified geometric resolution attained and retained with a bound on repeated creation/removal work?

#### 7.5.1 Semi-Internal Consumption

In a pre-maintenance interval, each legacy promotion creates one missing child and consumes one semi-internal parent. Split does not replenish that population, and other repair primitives change only V-topology. The initial semi-internal count therefore bounds all such promotions across the interval, not separately within each drain. Once maintenance begins, restoration is suppressed, so newly semi-internal parents from removal cannot replenish that allowance.

#### 7.5.2 The Worked Measure

The alternative measure $\Phi=n+S$ is admissible. A split raises it by two; an indivisible restoration adds a node and consumes one semi-internal status, leaving it unchanged; removal leaves it unchanged or lowers it by two. Other steps do not change the G-shape. An intermediate attached-but-unlinked restoration peak needs admission against its peak or an indivisible primitive. For every G-shape, $n\leq\Phi\leq2n-1$. This instance is mathematics, not the selected admission measure.

#### 7.5.3 The Budget Ceiling

The selected plain-count realization checks prospective $n$ against the current effective $H$. Its successful operating boundary is $n\leq L$, not $\Phi\leq L$. The root-only measure is one, but a present maintenance hard limit must be at least three so its derived target admits that root. At $H=3$, a transient split is possible and successful maintenance retains only the root.

#### 7.5.4 Measuring the Worked Example

For $T$ terminals and $I$ internal nodes, $n=T+S+I$ and $n-1=S+2I$. Thus $S=(n-T)-(T-1)$ and $\Phi=2(n-T)+1$, with both subtractions nonnegative. This identity does not require production to store a semi-internal admission counter.

#### 7.5.5 A Conservative Alternative

The proxy $\mu_{\text{static}}=2n-1$ dominates $\Phi$ and is also admissible under M1–M4. A restoration raises the proxy by two while leaving $\Phi$ unchanged, so admission using the proxy can decline a restoration that the worked measure would admit. The selected realization instead uses plain $n$ with the larger interval reserve of §7.4.

#### 7.5.6 Maintenance Accounting

Plain-count maintenance removes exactly the initial excess above its integer target when it stops immediately upon reaching that target; ranking, complete discovery and repair still cost work. A policy-limit decrease can require more removals than an ordinary interval because it starts from the old target. Restoration is suppressed through trailing repair. An unsuccessful repair cannot publish a ready soft-bound result. No independent below-target sweep is implied.

## Chapter 8. Observation Flow

This chapter specifies what happens when an observation arrives. §8.1
defines the input contract. §8.2 presents the algorithm. §8.3 develops
the step-by-step rationale. §8.4 establishes accounting properties
that hold across the entire flow. §8.5 introduces the observation type
($O$ vs $T$). §8.6 defines the accumulation configurations that bridge
ledger values to governance importance. §8.7 specifies how eviction
absorption interacts with each configuration. §8.8 decomposes the ledger
type's capabilities. §8.9 defines the propagation helpers referenced
throughout.

---

### 8.1 Input Contract

**Parameters.**

| Parameter | Type              | Constraint                         |
| --------- | ----------------- | ---------------------------------- |
| $x$       | Coordinate ($C$)  | Must not be NaN; clamped to domain |
| $\Delta$  | Observation ($O$) | Zero is admitted; qualifying prospective totals must be representable |

**Validation rules.**

- **NaN rejection (§3.2.4).** A NaN coordinate is refused before observation writes. The owning interface returns a validation refusal; coordinate NaN is not silently clamped.

- **Domain clamping (§3.2.5).** Coordinates below zero are clamped to
  zero. Coordinates at or above $2^N$ are clamped to $2^N$. Routing
  treats the clamped value correctly: $x = 2^N$ routes rightward at
  every level, landing in the rightmost terminal.

- **Zero delta.** Zero follows the same validation, accumulation, refinement and maintenance path as any other admitted observation. It is not a caller error or an early no-op: a receiver already above the threshold can attempt a previously declined split. A nonzero observation can likewise leave a rounded stored value unchanged; the stored result, not a nonzero-input test, governs its numerical effect.

A-O5 requires any qualifying prospective ledger and importance totals to be representable before the first write. This refusal is decided during validation (M-O1); split admission is decided later at each creation boundary (D-I5).

---

### 8.2 The Algorithm

```
function observe(x, Δ):
    // Step 1: Validate, route, and compute prospective totals.
    reject if x is NaN                          // §8.1
    x ← clamp(x, 0, 2^N)                       // §8.1
    receiver ← route_to_receiver(G_root, x)     // §5.2
    compute qualifying prospective totals; refuse if unrepresentable
    prior_own ← receiver.own
    prior_importance ← receiver.importance

    // Step 2: Begin the commit phase with the ledger write.
    receiver.own ← accumulate_T(prior_own, Δ)   // §8.3.2

    // Step 3: Update importance and V-Tree governance.
    assert receiver.entry ≠ null                // §8.3.3
    receiver.importance ← π(prior_importance, Δ)
    refold V ancestors from current children; refresh child caches
    enumerate changed-key and uncle candidates

    // Step 4: Make G and plateau sums current.
    refold G ancestors from current own values and children
    refresh affected plateau sums

    // Step 5: Attempt contour refinement subject to D-I5.
    attempt_refine(receiver)                    // §10.1

    // Step 6: Restore the applicable governance invariant.
    rebalance()                                 // §11.8

    // Step 6b: Read the committed derived soft limit.
    L ← current_soft_limit()                    // §7.4

    // Step 7: Complete value-ordered budget maintenance.
    maintain_to_target(L)                      // §12.6
```

Each carrier follows the value it actually stored. Under both Exact Realised Addition and Exact Difference a captured prior aggregate may instead receive the stored change from the captured prior part to the new part (A-O2). The requested observation amount is not itself a change to an aggregate when a mapping rounds or saturates. Before publication, all stored folds and caches are current.

---

### 8.3 Step-by-Step Rationale

#### 8.3.1 Step 1: Validation and Routing

Step 1 performs all entry-point validation before any mutation occurs. NaN rejection, domain clamping and admission of zero are specified in §8.1.

After validation, `route_to_receiver(G_root, x)` (§5.2) descends the
G-Tree to the deepest-expanded node whose range contains $x$. This
handles all three G-node states uniformly:

| Receiver state | Behaviour                                                             |
| -------------- | --------------------------------------------------------------------- |
| Terminal       | No children — both branches fall through. Receives all observations.  |
| Semi-internal  | Routes to the surviving child, or falls through for the vacated half. |
| Internal       | Always routes to one of the two children — never the receiver.        |

Cost: $O(d_{\text{geo}})$, at most $O(N)$.

#### 8.3.2 Step 2: Ledger Accumulation

Validation has already checked qualifying prospective totals and captured the receiver's prior own value. The commit phase starts when the receiver stores $\text{accumulate}_T(\text{prior own},\Delta)$ (§8.5). No other G-node receives the observation directly. Aggregates later follow this stored value, including any rounding or saturation; they are not updated by an assumed $\Delta$.

#### 8.3.3 Step 3: Importance Update and Violation Detection

The receiver's importance is updated from its captured prior value through the projection $\pi$. Its V-entry refers to that value (G-I4), or a copy is refreshed to agree with it. Structural V intensities and child caches are refolded upward from current children. The changed entry and affected ancestors, including weakened uncle neighborhoods on a decrease, are examined and candidates queued under V-K3 where that regime applies. This walk costs $O(h_V)$ before any exact-key fallback or structural repair.

**Why the assertion holds.** Every live G-node has a V-entry: construction creates the root entry (§15), splits create child entries (§10), restoration creates its heir entry (§11.6), and eviction removes the G-node with its entry (§12.5). A destroyed node is unreachable by routing and cannot be the receiver. The assertion in Step 3 states this correspondence rather than a conditional branch.

#### 8.3.4 Step 4: G-Tree Sum Propagation

Recompute each G sum from the stored own value and current child sums, beginning at the receiver and walking to the root (G-I1). Refresh affected plateau sums from their current bases. Under both Exact Realised Addition and Exact Difference, applying the captured stored change to an identified prior aggregate is also valid (A-O2). Every fold reads current operands, so A-I1 applies when its carrier premises hold. The path cost is $O(d_{\text{geo}})$ apart from plateau maintenance.

#### 8.3.5 Step 5: Contour Refinement

`attempt_refine(receiver)` (§10.1) checks whether the receiver is
eligible for catalytic split: fully exposed (no dependents),
importance exceeds $\theta$, V-depth at most $D_{\text{create}}$,
and the interval is divisible. If eligible, the receiver is split
into two finer contour cells.

Step 5 retains candidates from preprocessing and the completed split under §11.12. An exact additive zero append creates no new violation (§10.4), but checks may still find pending violations from preprocessing or Step 3. Changed ancestor keys or evidence require the path and off-path nephews, not merely a test of ground idempotence. All pending work survives until the rebalance drain.

#### 8.3.6 Step 6: Rebalancing

`rebalance()` (§11.8) drains the violation queue populated by Steps 3 and 5, using the four primitives and their side-effect candidates. Termination has the exact or selected finite nonnegative rounded premises stated in §11.13; neither P2 alone nor bounded entry creation proves it. After a successful complete drain on a valid tree with complete scheduling, the applicable governance invariant holds everywhere. Structural failure does not certify completion.

#### 8.3.6b Step 6b: Current Target

The observation reads the committed derived soft limit (§7.4). There is no coupled gate adjustment or protected eviction depth. A pending policy request does not become an active limit during this observation.

#### 8.3.7 Step 7: Maintenance

If the current node count exceeds the derived soft target, complete maintenance (§12.6) before ready publication. Current non-root terminals are ranked by V-depth with a fixed geometric tie rule. Each removal completes associated repair, and newly terminal parents join selection. Restorations remain suppressed through trailing repair. A failed drain or interrupted call does not publish a ready soft-bound result.

---

### 8.4 Accounting Properties

#### 8.4.1 Single V-Entry Update

Each observation updates exactly one G-node's importance accumulator —
the receiver's. The G-Tree sum propagation in Step 4 maintains G-I1
for range queries but does not touch importance. This eliminates
double-counting: under the standard configuration, the V-Tree's total
importance equals the G-Tree root's sum; under absolute projection,
it equals the total absolute observation volume $\sum |\Delta_i|$.

#### 8.4.2 Routing as the Freeze Mechanism

When a G-node is internal (both children present), all observations
to its range are intercepted by children via `route_to_receiver`
(§5.2). The node's V-entry never receives $\Delta$. It is frozen at
its current own value — a retained benchmark, not necessarily its children's V-uncle.

When one child is evicted, the parent absorbs the child's sum into
$g.\text{own}$ (§12.5), becomes the receiver for the vacated range,
and its V-entry unfreezes for that range. The G-Tree's routing
topology is the mechanism that freezes and unfreezes V-entries —
no explicit flag or lock is involved.

#### 8.4.3 Transient Invariant Windows

After the commit phase begins, G, V and plateau aggregates may be stale until their affected paths have been refolded. A fold in this window reads only current values or identified prior-state values as A-O2 permits; no part is held at both ends of a transfer when a designated fold runs (A-O1). Governance candidates may remain queued until the complete drain. Under the sequential model (§17.3), no query or sampling draw observes these intermediate states. If the mutation ends during this window, §17.4 governs the interrupted graph; partial writes are not published as a usable state.

---

### 8.5 The Observation Type

The observation delta $\Delta$ need not be of the same type as the
stored accumulator $T$. It may be of a distinct **observation type**
$O$ that carries a mapping contract: given the current stored value
and a delta, produce the updated value. This decouples arithmetic
precision from storage — a tree storing integer counts may accept
floating-point deltas, performing the arithmetic in the wider type
and narrowing back for storage.

#### 8.5.1 Mapping Requirements

The observation type imposes no algebraic axioms of its own. It is a
deterministic mapping, not a monoid:

- $\text{accumulate}_T(v, \delta)$ must be deterministic (same inputs
  produce the same output).
- $\text{accumulate}_T(\text{zero}_T, \delta)$ must produce a
  well-defined $T$ — this serves as the $O \to T$ conversion path.
  An unrepresentable result is refused before writing where A-O5 applies. Aggregates follow the actual stored result under A-O2, so the mapping cannot silently leave them on a requested rather than stored change.

#### 8.5.2 When $O = T$

When the observation type equals the ledger type, the mapping reduces
to ordinary addition — no ceremony required. The `observe()`
pseudocode (§8.2) uses bare `+` as shorthand for this common case.

#### 8.5.3 Independent Multiplicative Mapping

A separate multiplicative mapping $\text{scale}(v, \delta)$ may be
defined independently of the additive path. It is semantically
independent from temporal modulation — "scale during observation"
and "modulate over time" are distinct operations that may have different
implementations. The built-in temporal filter (§14) uses concrete floating-point
parameters ($\text{att}$, $q$) that are properties of the filter, not of the
observation type.

---

### 8.6 Accumulation Configurations

The architecture is parameterised by a value space
$\mathcal{V} = (I, \oplus, \nu, \preceq)$ and a projection function $\pi$.
This section classifies common configurations by their algebraic properties
and operational consequences. The classification is descriptive — the
architecture does not store or branch on a mode parameter. It derives all
behavioral variants from the checkable properties P0–P5 (§2.3).

The observation flow separates two concerns:

- **Ledger accumulation** updates `g.own` and `g.sum` using $T$'s
  additive structure (§8.3.2, §8.3.4).
- **Importance accumulation** updates `g.importance` using the
  projection $\pi : I \times O \to I$ (§8.3.3, §2.6).

The V-Tree never sees $T$. It accesses `g.importance` through the
opaque importance interface (§2.1), using $\preceq$ for governance
and $\oplus$ for structural aggregation. The concrete meaning of
importance is determined entirely by the user's choice of $\pi$.

#### 8.6.1 Configuration Taxonomy

Each configuration is characterised by its value space and projection.
The value space determines which properties P0–P5 hold; the projection
determines how ledger data maps to importance.

| Configuration | Value Space                                                | Projection                                          | Properties     |
| ------------- | ---------------------------------------------------------- | --------------------------------------------------- | -------------- |
| **Standard**  | $(\mathbb{R}_{\geq 0},\mskip 5mu +,\mskip 5mu 0,\mskip 5mu \leq)$                  | Identity: $\pi(i, \delta) = i + \delta$             | P0–P5          |
| **Absolute**  | $(\mathbb{R}_{\geq 0},\mskip 5mu +,\mskip 5mu 0,\mskip 5mu \leq)$                  | Absolute: $\pi(i, \delta) = i + \lvert\delta\rvert$ | P0–P5          |
| **Signed**    | $(\mathbb{R},\mskip 5mu +,\mskip 5mu 0,\mskip 5mu \leq)$                           | Identity: $\pi(i, \delta) = i + \delta$             | P0, P3, P4, P5 |
| **Elevated**  | $(\mathbb{R}_{\geq 0},\mskip 5mu +,\mskip 5mu \nu,\mskip 5mu \leq)$ with $\nu > 0$ | Identity                                            | P0, P1, P5     |

#### 8.6.2 Standard Configuration (Default)

```
T = ℝ≥0,   I = ℝ≥0,   ν = 0,   ⊕ = +
π(current, Δ) = current + Δ
```

_Properties:_ P0–P5 hold in the exact real model (§2.5.1); each operational theorem retains §2.4's premises.

Importance equals `g.own`. The two accumulators are redundant — a
single field suffices. G-I4 holds trivially (the reference points to
the sole accumulator). When all deltas are non-negative (the common
case: counting), closure is satisfied by construction and
$\nu = 0$ is the bottom element.

#### 8.6.3 Absolute Configuration

```
T = ℝ,     I = ℝ≥0,   ν = 0,   ⊕ = +
π(current, Δ) = current + |Δ|
```

_Properties:_ P0–P5 all hold. Same value space as standard; different projection.

The ledger is signed; importance tracks cumulative absolute activity.
`g.importance` diverges from `g.own` as soon as a negative $\Delta$
arrives. Closure is satisfied unconditionally ($|\Delta|$ is
always non-negative) and $\nu = 0$ is the bottom element. This
configuration has nonnegative additive importance despite mixed-sign ledger observations; ledger queries retain their signed qualifications.

#### 8.6.4 Signed Configuration

```
T = ℝ,     I = ℝ,     ν = 0,   ⊕ = +
π(current, Δ) = current + Δ
```

_Properties:_ P0, P3, P4, P5. P1 fails ($\mathbb{R}$ has no minimum).
P2 fails ($0 \not\preceq -1$). P3 holds ($0 + 0 = 0$).
P4 holds ($0 + a = a$). P5 holds for real addition; IEEE floating addition is not exactly associative.
These properties are independent of P1 under the hierarchy
(§2.3.2) — the signed configuration demonstrates their independence.

Both types are signed. P0 supplies comparison and aggregation; no general signed repair stopping theorem is established here. What is unavailable when P1 fails:

- **Sampling** is undefined — no bottom element, so probability ratios
  are meaningless.
- **The Fibonacci depth bound** (§18.1) does not hold. Depth may
  reach $O(L)$ under adversarial sign patterns.
- **Violation-free insertion** is not guaranteed — new entries at
  importance $\nu = 0$ may exceed existing entries with negative
  importance (P2 requires $\nu \preceq a$ for all $a \in I$, which fails since $0 \not\preceq -1$).

What **is** available despite P1 failure:

- **The ghost eviction fast path** (§12.9.3(G.1)) — P4 holds
  ($0 + a = a$), so absorption of a ghost's importance is a no-op.
- **Ground-valued fresh pair** — P3 gives $0+0=0$; a negative uncle can still be exceeded. This is not violation-free insertion.
- **Sum-propagation early termination** — P4 holds, so adding $\nu$
  is a no-op and propagation can stop.

This is a legitimate configuration when the user wants spatial
adaptation driven by net signed value but does not need proportional
sampling.

#### 8.6.5 Elevated Configuration

```
T = ℝ≥0,   I = ℝ≥0,   ν > 0,   ⊕ = +
π(current, Δ) = current + Δ
```

_Properties:_ P0, P1, P5. P2 fails ($\nu > 0$ but $0 \in I$ and $\nu \not\preceq 0$). P3 fails
($\nu + \nu = 2\nu \neq \nu$ for $\nu > 0$). P4 fails
($\nu + a \neq a$ for $\nu > 0$).

A value space may have a known bottom element ($\bot = 0$) while
$\nu$ is strictly above it — e.g., importance in $\mathbb{R}_{\geq 0}$
with $\nu = 1$. The floor exists; new entries start above it.

**Relationship to the signed configuration.** Elevated and Signed have different property profiles. Elevated has nonnegative additive keys, so a coherent governed tree has the additive depth bounds; sampling those keys is a mathematical distribution when their total is positive, but the zero-ground recipe of §6.5 is not its implementation. Signed has zero as an identity but can have negative keys, so fresh zero does not establish neutral insertion. Neither property inclusion nor P1 alone selects the better policy.

**Less capable than standard/absolute.** Catalytic splits and
new-importance insertions are **not** violation-free (the newcomer at
$\nu$ may outrank existing light entries since P2 fails), requiring a
rebalance pass after every split. The ghost eviction fast path is
**unavailable** (P4 fails: $\nu + a \neq a$ for $\nu > 0$, so
absorption of a ghost's importance genuinely changes the parent's
importance — the receiving-importance preparation and deposit in §12.5 cannot be skipped). These are extra repair obligations, not a proof of their cost or of successful termination for every generic carrier.

Standard and Absolute (§2.7) have ground zero, minimal on their nonnegative importance carrier, and satisfy P2. Signed does not: a zero newcomer can exceed a negative uncle. A nonminimum user-supplied ground has the same obligation.

#### 8.6.6 Configuration Comparison

| Property                      | Standard | Absolute |   Signed    | Elevated |
| ----------------------------- | :------: | :------: | :---------: | :------: |
| Properties                    |  P0–P5   |  P0–P5   | P0,P3,P4,P5 | P0,P1,P5 |
| Exact mass sampling (additional premises)                 |    ✓     |    ✓     |      ✗      |    ✓     |
| Additive governed depth bound       |    ✓     |    ✓     |      ✗      |    ✓     |
| Ghost fast path [P4]          |    ✓     |    ✓     |      ✓      |    ✗     |
| Neutral zero append (§10.4) |    ✓     |    ✓     |      ✗      |    ✗     |
| Mixed-sign observations       |    ✗     |    ✓     |      ✓      |    ✗     |
| Importance = own under matching updates | ✓ | ✗ | ✓ | ✗ (initial ground differs) |

The configurations share G-Tree routing and sum propagation. Their importance updates and grounds differ. P0 supplies the V-Tree's comparison and aggregation interface; preservation, coverage and stopping need the additional premises stated for each result.

> _Note (neutral append)._ The row refers to coherent exact nonnegative additive keys with zero ground, after preprocessing (§10.4). P2 and P3 protect the new nodes but do not by themselves preserve old shields. Signed keys do not supply this guarantee; a new zero node can exceed a negative uncle. Rounded carriers retain the coverage and comparison obligations of §11.12.

> _Design note (the separation)._ The ledger type $T$ and the
> importance type are intentionally distinct concerns. The G-Tree
> stores $T$ — signed, complex, or vector-valued, whatever the domain
> needs. The V-Tree sees only importance through the opaque
> interface: ordered, aggregatable, optionally non-negative. The
> projection $\pi$ is the user's declaration of what
> "mattering" means — specifically, how the user projects ledger data
> into the governance signal. Under the standard configuration
> with non-negative deltas, the two types coincide and the distinction
> is invisible. It becomes meaningful when deltas carry mixed signs:
> the user chooses whether to project via absolute value (absolute
> configuration, retaining P0–P5) or identity (signed
> configuration, without the nonnegative additive guarantees). Future
> projections (quadratic, windowed, entropy) are additional maps into
> the non-negative regime — the individual theorems still require their stated mass, arithmetic and governance premises.

---

### 8.7 Eviction Absorption

When a child $g$ is evicted (§12.5), the parent $p$ absorbs the child's
importance. The operation is universal across all configurations.

#### 8.7.1 Universal Absorption Rule

When entry $g$ is evicted with parent $p$, first capture the child's G sum and importance and the parent's prior own and importance. Withdraw the child's own and entry contributions before depositing their captured values in the parent. The parent then receives the child's G sum in its ledger own value and the child's importance in its importance value; affected aggregates are refolded from the resulting stored parts. This order prevents a designated fold from counting the moved value twice (A-O1).

The importance transfer uses the value space's aggregation operation $\oplus$, the same operation used for structural sums (V-I1). Ledger and importance have independent identity tests: a zero ledger sum does not imply ground importance, nor conversely. This transfer preserves the exact additive totals in the common configurations below because:

- The evicted node is terminal (§12.3 condition 2), so $g.\text{importance}$
  is its complete importance.
- $\oplus$ is the architecture's aggregation operator — the same operation
  V-I1 uses to combine child importances.
- Under exact associative, commutative aggregation, regrouping the transferred part preserves the global aggregate. Without those laws, the resulting designated fold is the meaning of the operation; generic conservation does not follow. Rounded IEEE absorption creates a new represented leaf and refolds derived ancestors.

#### 8.7.2 Aliasing Optimisation (Identity Projection)

A single stored part may serve both carriers only when their initial values and realised observation, absorption and temporal updates agree. In the selected single-value implementation, the entry mirrors the G-own value; a terminal has no child contributions. Capture once, compute the receiving part once, and publish that result to both views. Identity projection in exact notation alone does not justify aliasing different rounded updates or different initial grounds.

#### 8.7.3 Verification Under Common Configurations

The following table verifies that the universal absorption rule (§8.7.1)
produces the correct result under each common configuration:

| Configuration                  | Concrete absorption                             | Conservation identity                                                       |
| ------------------------------ | ----------------------------------------------- | --------------------------------------------------------------------------- |
| Standard (identity projection) | `p.importance ← p.own` (after `p.own += g.sum`) | Parent gains `g.sum`; evicted entry (same value) removed. Net: zero.        |
| Absolute (absolute projection) | `p.importance ← p.importance + g.importance`    | Parent gains `g.importance`; evicted entry (same value) removed. Net: zero. |
| Signed (identity projection)   | `p.importance ← p.own` (after `p.own += g.sum`) | Same algebra as standard. Net: zero.                                        |

The table states algebraic identities for exact values. IEEE values
retain the newly represented parent own and refold derived G/V sums;
native scalar totals can change through rounding. Signed domain
selection does not supply the Standard nonnegative governance premise.

#### 8.7.4 Why the Absolute Configuration Uses `g.importance`, Not `|g.sum|`

Under the absolute configuration, the parent absorbs `g.importance`
($= \sum |\Delta_i|$ for the evicted node), _not_ `|g.sum|`
($= |\sum \Delta_i|$). Since $\sum|\Delta_i| \geq |\sum\Delta_i|$
by the triangle inequality, these differ whenever the evicted node
received mixed-sign observations. The universal rule — absorbing
`g.importance` via $\oplus$ — is correct for conservation: the V-Tree
total is algebraically unchanged in exact arithmetic because the parent
gains what the removed entry carried. Rounded stored centers can change.

#### 8.7.5 Structural Role

The value space and projection are structural properties of the graph —
they determine which properties P0–P5 hold, how eviction absorption
works, and which features are available. They are construction-time
parameters, not observation-level concerns.

---

### 8.8 Capability Decomposition

The ledger type $T$ need not support every operation the architecture
can provide. The core structure — observation, split, rebalance,
sum propagation, and violation detection — requires only the minimal
algebraic surface. Additional operations are layered as independent,
opt-in capabilities.

#### 8.8.1 Core Requirements

The core accumulation formulas use zero and addition on $T$; their algebraic and realised-arithmetic laws are separate.

Tracing through the core operations:

| Core operation              | Ledger operations used                                      |
| --------------------------- | ----------------------------------------------------------- |
| Step 2 (accumulate own)     | `+`                                                         |
| Step 4 (propagate sums)     | `+`                                                         |
| Split (initialize children) | `zero` (children start at $\text{zero}_T$)                  |
| Eviction absorption         | `+` ($p.\text{own} \leftarrow p.\text{own} + g.\text{sum}$) |
| Whole-subtree sum or disjoint subtree fold | `+` and `zero`; excludes unselected ancestors' own parts |

No core path requires subtraction, ordering, or scaling on $T$ itself.
Ordering is a property of the `Importance` type (§2.1), not the
ledger type. The architecture never compares two $T$ values in core
operations.

The mathematical ledger contract is a **commutative monoid** $(T,+,\text{zero})$. Realised finite operations follow their checked/exact or rounded contracts; native floating addition is not associative merely because real addition is. This table lists the accumulation operations, not the additional inspection and refusal capabilities required by a concrete implementation.

#### 8.8.2 Extended Capabilities

Each extension is independent and opt-in:

| Capability            | Required operation on $T$                                                                                                            | Enables                                                                                                        |
| --------------------- | ------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------- |
| **Temporal scaling**  | $\text{modulate}(v, f) \to v'$ — multiplicative scaling by a factor $f \geq 0$; must satisfy $\text{modulate}(v, 0) = \text{zero}_T$ | Subband-adaptive temporal filter (§14): attenuation ($f < 1$), amplification ($f > 1$), annihilation ($f = 0$) |
| **Weighted sampling** | $\text{weight}(v) \to w$ — project to a non-negative scalar weight                                                                   | Proportional sampling (§6.5), PEWEI extraction (§PEWEI M-9)                                                      |
| **Range pro-ration**  | $\text{prorate}(v, \text{portion}, \text{total}) \to v'$, $\text{scale}(v, r) \to v'$                                                | Partial-overlap range queries (§5.5.2)                                                                         |
| **Subtraction**       | $a - b$ — additive inverse                                                                                                           | Parent residual ($S-B$, §PEWEI M-2), sliding window decay (§14)                                           |
| **Diagnostics**       | $\text{to\char95 approx}(v) \to w$ — lossy scalar projection                                                                               | Invariant checking, debug output                                                                               |

> _Note (naming)._ The operation is called `modulate` — regime-neutral multiplicative scaling. It encompasses annihilation ($f = 0$), attenuation ($f < 1$), identity ($f = 1$), and amplification ($f > 1$). Pure modulation changes values without adding, removing or reparenting a G-node. A complete public mutation may subsequently perform required budget maintenance (§12), which can remove nodes only when the committed target requires it. The $f=0$ requirement ($\text{modulate}(v,0)=\text{zero}_T$) supports annihilation (§14.3); types that cannot produce zero from multiplication retain other scaling regimes.

#### 8.8.3 Dependency Structure

The five operation capabilities are independent leaves, and properties refine their operations:
- Bounded Share refines range pro-ration and needs Nonnegative Order.
- Exact Realised Addition refines addition; its cancellation and checked refusal laws do not follow from a numerical consistency policy.
- Exact Difference refines a carrier's difference operation.
- Each overlap property names a carrier for the contour quantities.

Standard integer and floating types support all five operation capabilities.

> _Note (subtraction is optional)._ The core never subtracts ledger values. Parent residual $S-B$ (§PEWEI M-2) and sliding-window decay (§14) use the separate Subtraction operation. A ledger without it still supports observation and structural maintenance; a type's additional capabilities are known at construction.

#### 8.8.4 Properties

A **property** is a further assertion a type may make about an operation it already provides, or about one of its carriers. It adds a guarantee. It does not replace the operation, and it does not become a precondition of anything the operation already promises.

A type that asserts no property is a full core realisation. A rule that relies on a property applies only where the property is asserted.

Unless the table says otherwise, a property's laws concern the type's realised operations on represented values (§2.9.1). Each property states what is returned when an exact result is not representable.

| Property | Asserted over | Contract | Premise |
|---|---|---|---|
| **Nonnegative Order** | The ledger | (i) The ledger's mathematical domain $D$ carries a total order $\preceq$ such that $(D, +, \text{zero}, \preceq)$ satisfies P0, P2, P4 and P5. (ii) Every admitted represented value is at least zero. (iii) The realised comparison agrees with $\preceq$ on represented values. The represented set need not be closed under addition. | none |
| **Exact Realised Addition** | The ledger's addition | Mathematical addition is associative, commutative and cancellative, and has $\text{zero}$ as its identity, including for mathematical values outside the represented set. Realised addition gives the exact mathematical result whenever representable; checked addition reports an unrepresentable result instead of rounding, saturating or wrapping. Regrouped finite folds agree when their required intermediates are representable. It does not assert represented closure, nonnegativity, order compatibility, represented differences, exact sharing or aggregate currency; a fallback fold need not succeed. | none |
| **Exact Difference** | A carrier's difference operation: Subtraction for the ledger; for the importance carrier, a difference operation it provides (under the standard configuration, the ledger's) | For represented $a$ and $b$: if some represented $d$ satisfies $a \oplus d = b$ exactly, the realised difference returns that $d$, which is unique. Otherwise it reports that no representable difference exists. | Exact Realised Addition |
| **Bounded Share** | Range pro-ration | For every finite represented part $x$ with $\text{zero} \preceq x$, and every $0 \leq p \leq t$ with $t > 0$: the pro-rated share $s$ satisfies $\text{zero} \preceq s \preceq x$, where $s$ is the type's value for $x \cdot p / t$, rounded as range pro-ration permits. The same holds for scaling by $r \in [0, 1]$. | Nonnegative Order |
| **Exact Overlap Carrier** | Contour-range energy (§CR.10.5) | A provider keyed to the ledger and selected for the query supplies a carrier $E$ with exact realised arithmetic, whose mathematical domain is a commutative group. It also supplies an injective map $\iota$ from represented ledger values into $E$, with $\iota(a + b) = \iota(a) + \iota(b)$ whenever $a + b$ is represented. $E$ represents every plateau energy and cross-plateau energy of every coherent state the type admits. | Realised ledger addition is exact on represented values |
| **Rounded Overlap Carrier** | Contour-range energy (§CR.10.5) | A provider keyed to the ledger and selected for the query supplies a signed binary floating carrier $E$ that holds each represented ledger value exactly. Both quantities are computed in $E$ by rounded arithmetic, and a result may be infinite. Where an operation has no defined result, the quantity has no numeric value. The realisation reports this either as a not-a-number value of $E$ or as an explicit unavailable outcome. A not-a-number value reported this way marks an undefined derived result, not invalid stored state (§6.2.1). | Ledger values are binary floating values |

A consistency policy (§2.9.1) governs comparison and certificates, not arithmetic. It says nothing about which properties a type asserts. A successful captured stored-change computation under both Exact Realised Addition and Exact Difference establishes the mathematical value of the current parts even when another refold order has an unrepresentable intermediate. Otherwise current parts are folded; this fallback can itself refuse. An opaque policy does not exclude a declared property, and an unavailable independent reference leaves the relation indeterminate rather than certifying it.

### 8.9 Propagation Helpers

Two helper functions are referenced throughout the observation flow
and by other chapters. Both walk the V-Tree's parent chain,
recomputing aggregates.

#### 8.9.1 `propagate_v_sums`

Recomputes importance aggregates from the entry's parent to the
V-root. The entry's own importance is current, and each ancestor is recomputed from its current children.

```
function propagate_v_sums(v):
    p ← v.val_parent
    while p ≠ null:
        p.int ← sum of p.children's .int
        p ← p.val_parent
```

Cost: $O(h_V)$ — one addition per structural ancestor. At each
structural node, the sum uses the `Importance` interface's `Add`
method, never inspecting the concrete type.

#### 8.9.2 `propagate_v_sums_from`

Variant that includes the starting node in the recomputation. Used
after structural changes (child removal, collapse) where the
starting node's own importance aggregate is stale.

```
function propagate_v_sums_from(start):
    if start is structural:
        start.int ← sum of start.children's .int
    propagate_v_sums(start)
```

Cost: $O(h_V)$.

---

## Chapter 9. V-Tree Entry Management

### 9.1 New-Importance Insertion

**Purpose.** Add a G-node as a new V-Tree entry with importance $\nu$.

**Precondition.** $g$ has no G-children ($\neg\thinspace\text{has\char95 dependents}(g)$)
and no existing V-entry ($g.\text{entry} = \text{null}$).

> _Design note._ This function specifies the general-purpose insertion
> algorithm. The specialized creation paths — catalytic split (§10.2),
> bootstrap split (§10.3), legacy promote (§11.6), and initialization
> (§15) — each wire the new entry into a context-specific V-Tree
> location with tailored structural bookkeeping. They implement
> equivalent but context-specific logic; this function serves as the
> reference algorithm for insertions without a predetermined target
> position.

```
function vtree_insert(g):
    e ← new V-Entry(int = ν, gnode = g, is_exposed = true, is_evictable = true)
    g.entry ← e

    // Case 1: empty V-Tree
    if V_root = null:
        V_root ← e
        e.val_parent ← null
        return

    // Case 2: V-root is a single entry
    if V_root is entry:
        s ← new V-Structural()
        s.int ← V_root.int + e.int
        s.has_evictable ← V_root.is_evictable or e.is_evictable
        s.children ← [V_root, e]
        V_root.val_parent ← s
        e.val_parent ← s
        s.val_parent ← null
        V_root ← s
        return

    // Case 3: general — descend toward a light entry, buddy-insert
    node ← V_root
    while node is structural:
        node ← argmin { c.int : c ∈ node.children }
    buddy ← node
    p ← buddy.val_parent

    s ← new V-Structural()
    s.int ← buddy.int + e.int
    s.has_evictable ← buddy.is_evictable or e.is_evictable
    s.children ← [buddy, e]
    buddy.val_parent ← s
    e.val_parent ← s
    s.val_parent ← p

    replace buddy with s in p.children
    propagate_v_sums_from(p)           // restore V-I1 at p and ancestors
    propagate_evictable_flags(p)
    enumerate new nodes, changed child groups and path dependencies (§11.12)
```

> _Note (greedy descent)._ The Case 3 descent follows the
> lightest-child path at each structural node. This is a greedy
> heuristic that finds a _light_ entry — not necessarily the globally
> lightest. A structural node with a small aggregate may contain a
> moderately light entry, while a sibling with a larger aggregate may
> contain an even lighter individual entry. The placement does not
> globally minimise sampling cost. The heuristic governs only the V-Tree depth at which the
> new entry initially sits, which affects sampling cost but not
> structural integrity. Under P2 ($\nu \preceq a$ for all $a$), the new entry
> at importance $\nu$ cannot violate V-I3 regardless of where it is
> inserted.

**Invariant preservation.**

- **V-I1:** Case 2: $s.\text{int} = V\char95\text{root}.\text{int} +
  e.\text{int} = V\char95\text{root}.\text{int} + \text{New}()$. $s$ is the
  new V-root (no ancestors); no propagation needed. $\checkmark$
  Case 3: $s.\text{int} = \text{buddy.int} + e.\text{int}$. Replacing
  buddy with $s$ in $p$'s children changes $p$'s sum by $e.\text{int} =
  \nu$. `propagate_v_sums_from(p)` restores V-I1 at $p$ and
  all ancestors. $\checkmark$
  When $\nu$ is the additive identity (P4), $e.\text{int}$ contributes
  zero and the propagation walks to the root rewriting unchanged
  values. An implementation may add a change-detection guard to
  `propagate_v_sums_from` for early termination; the pseudocode in §8.9
  does not include one, so the walk costs $O(h_V)$ unconditionally.

- **V-I2:** $s$ has 2 children. Parent's child count unchanged
  (replacement, not addition). $\checkmark$

- **V-I3 (conditional).** P2 protects the new entry, not existing shields. In an exact nonnegative additive tree with zero ground, replacing the lightest buddy by `[buddy,0]` preserves its key, and the buddy is no heavier than its new uncles (its former siblings). Hence the insertion creates no new violation. Otherwise apply §11.12 to the new group, changed path and nephews and drain before publication. For aggregation by minimum with ground zero, `[2,[2,2]]` becomes `[[2,0],[2,2]]`: the right entries now exceed their zero uncle. P2 alone is insufficient.

- **V-I4:** One new entry for one G-node. $\checkmark$

- **V-I5:** $e$ is an entry (V-leaf). $s$ is structural. $\checkmark$

- **V-I6, V-I6b:** The precondition guarantees $g$ is terminal — no
  dependents and fully exposed. The hardcoded `is_exposed = true` and
  `is_evictable = true` are correct by the precondition. $\checkmark$

- **V-I7:** Propagated upward from insertion point via
  `propagate_evictable_flags(p)`. $\checkmark$

### 9.2 Entry Removal

**Purpose.** Remove a V-Entry from the V-Tree. Used by eviction (§12.6).

**Postconditions.** After `vtree_remove_leaf` returns:

1. The entry $v$ has been detached from the V-Tree and
   $v.\text{gnode}.\text{entry}$ set to null. The entry and its
   backing G-node have **not** been deallocated — the caller is
   responsible for calling `destroy(v)` and `destroy(v.\text{gnode})`
   (§12.5 Step 10).

2. V-I1 is restored at all structural ancestors via
   `propagate_v_sums_from`. V-I2 is maintained (3→2 transition or
   2-node collapse). V-I5 and V-I7 are maintained.

3. V-I3 is **not** guaranteed. The removal decreases ancestor
   importances, potentially weakening uncle shields at every level
   (§11.12 sources 6–9). **The caller must walk the ancestor chain
   after removal, checking siblings' children for violations at each
   level (§11.11.3), and enqueue any newly violated nodes for the
   trailing rebalance.**

4. V-I0 is **not** guarded. If $v$ is the last entry, the V-Tree
   becomes empty. The caller must ensure this does not occur — the
   root exemption (§12.5) is the standard guard.

```
function vtree_remove_leaf(v):
    p ← v.val_parent

    if p = null:
        V_root ← null
        v.gnode.entry ← null
        return

    p.children ← p.children \ {v}
    v.gnode.entry ← null

    if |p.children| ≥ 2:
        propagate_v_sums_from(p)
        propagate_evictable_flags(p)
        return

    // p has 1 child — collapse p into its sole child
    sole ← p.children[0]
    g ← p.val_parent
    sole.val_parent ← g

    if g = null:
        V_root ← sole
    else:
        replace p with sole in g.children
        propagate_v_sums_from(g)
        propagate_evictable_flags(g)

    destroy(p)
```

**Invariant notes.**

- **V-I2:** If $p$ was a 3-node, it becomes a 2-node — valid. If $p$
  was a 2-node, the collapse replaces $p$ with its sole child. The
  structural collapse itself is a single step, but the resulting
  violation propagation may cascade upward (see Postcondition 3).
  $\checkmark$

- **V-I3:** Uncle relationships change at **every ancestor level**,
  not just the immediate neighbourhood. Both sub-cases (3→2 and
  2-node collapse) trigger `propagate_v_sums_from`, which decreases
  the importance of every structural ancestor up to the root. Each
  decreased ancestor serves as uncle to its siblings' children at the
  grandparent level. A node that was safe before the removal may now
  exceed its weakened uncle. See Postcondition 3 — the caller handles
  this.

- **V-I5:** Only entries are removed. Structural nodes may be
  destroyed by collapse. No type transmutation. $\checkmark$

- **V-I7:** Evictable flags propagated after structural changes.
  $\checkmark$

### 9.3 Evictable Flag Propagation

```
function propagate_evictable_flags(v):
    while v ≠ null:
        if v is entry:
            v ← v.val_parent
            continue
        old ← v.has_evictable
        v.has_evictable ← any child c:
            if c is entry: c.is_evictable
            else: c.has_evictable
        if v.has_evictable = old: return   // no change, stop early
        v ← v.val_parent
```

Cost: $O(h_V)$ worst case, but early-termination on unchanged flags makes
this $O(1)$ typical. Piggy-backs on operations that already traverse the
V-Tree for sum propagation.

The early termination is sound: `has_evictable` is a monotone OR over
descendant entries' `is_evictable` flags. If the recomputed value at
node $v$ is unchanged, all ancestors of $v$ — which each compute OR
over $v$'s contribution and other children's contributions (which
haven't changed) — must also be unchanged.

> _Note._ The function handles the case where $v$ is an entry (skip to
> parent). At all current call sites, $v$ is a structural node or the
> V-parent of an entry. The entry-skip path is a defensive guard for
> generality.

---

## Chapter 10. Contour Refinement

**Midpoint convention.** Use $\text{midpoint}(l,d,N)$ from §3.2.3: the cell start and geometric depth determine the dyadic cut, without requiring the right endpoint to be a representable coordinate. A rearranged endpoint average does not make an unrepresentable midpoint exact: in binary32, the midpoint of $[2^{24},2^{24}+2)$ rounds back to its left endpoint. The admitted depth and coordinate representation, not an overflow-avoiding algebraic spelling alone, establish exact cuts.

### 10.1 Attempt Refine

When a fully exposed contour cell has accumulated sufficient importance
($g.\text{importance} > \theta$) and its V-entry holds a shallow enough
competitive position ($\text{depth}_V \leq D_{\text{create}}$), the
cell is refined: its range is subdivided into two finer contour
cells.

```
function attempt_refine(g):
    if has_dependents(g): return          // not fully exposed

    if g.depth = N: return                            // finality (§3.2.1)
    m ← midpoint(g.l, g.depth, N)                     // exact dyadic midpoint

    if g.importance ≤ θ: return
    if g.entry = null: return

    // Bootstrap case: entry is V-root with no parent
    if g.entry.val_parent = null:
        if μ(after bootstrap split) > H: return
        bootstrap_split(g)

        // Check the completed two-level V shape (§11.12).
        schedule_bootstrap_split(V_root)

        update_plateau_map_after_split(g)
        return

    p ← g.entry.val_parent

    // Preprocessing: ensure 2-node parent (always isolate heaviest)
    if |p.children| = 3:
        merged ← contract(p, isolate = heaviest_child(p))
        push_side_effect_violations(p)
        push_side_effect_violations(merged)         // §11.11.1
        // Check all children of p for violations — no skip needed
        // because no node is being promoted in this context (contrast
        // with §11.9 Phase 1, which skips the node under resolution).
        push_promoted_violations(p)                 // §11.11.1
        p ← g.entry.val_parent

    // Depth gate (checked against post-contraction position)
    if depth_V(g.entry) > D_create: return

    if μ(after catalytic split) > H: return
    catalytic_split(g)

    // Check newborns, sibling children and changed path dependencies (§11.12).
    // Only a proved unchanged-key/evidence case permits omitting the path walk.
    schedule_catalytic_split(current parent, existing sibling, newborn group)

    // Update plateau ordered map (§5.6.7 split maintenance)
    update_plateau_map_after_split(g)
```

The guard is "is this node fully exposed?" — no dependents, no uncovered
range ambiguity. Semi-internal nodes are handled exclusively by
legacy promotion in §11.6.

> _Note (preprocessing cost)._ The preprocessing contraction fires
> whenever $p$ is a 3-node, even if the depth gate will subsequently
> reject the split. Since contraction can increase $g.\text{entry}$'s
> depth by at most 1 (if $g.\text{entry}$ is merged rather than
> isolated), a fast pre-check
> `if depth_V(g.entry) > D_create + 1: return` could avoid the
> wasted work. This is an optimisation, not a correctness concern —
> the contraction is structurally valid and its side-effect violations
> are resolved in Step 6's rebalance.

> _Note (violation check cost)._ In exact additive zero-ground arithmetic, the append itself changes no old key; local candidate visits suffice. Preprocessing may already have queued violations, so these checks need not all return false. A carrier whose refolded keys or evidence change also needs the path and nephew walk of §11.11.2. Candidate visits and the numerical cost of each comparison are separate.

### 10.2 Catalytic Split

**Precondition.** D-I5 admits the creation at its boundary. $g$ is a fully exposed G-node (zero children).
$g.\text{entry.val\char95 parent}$ is a 2-node.
$\text{depth}_V(g.\text{entry}) \leq D_{\text{create}}$.

```
function catalytic_split(g):
    m ← midpoint(g.l, g.depth, N)         // exact dyadic midpoint (§3.2.3)

    // G-Tree: create children
    left  ← new G-Node([g.l, m), sum = 0, own = 0, importance = ν)
    right ← new G-Node([m, g.r), sum = 0, own = 0, importance = ν)
    g.left  ← left
    g.right ← right
    left.geo_parent  ← g
    right.geo_parent ← g

    // V-Tree: create entries for children
    le ← new V-Entry(int = ν, gnode = left, is_exposed = true, is_evictable = true)
    re ← new V-Entry(int = ν, gnode = right, is_exposed = true, is_evictable = true)
    left.entry  ← le
    right.entry ← re

    // V-Tree: structural node grouping the children
    s ← new V-Structural()
    s.int ← le.int + re.int              // = ν ⊕ ν; see invariant note
    s.has_evictable ← true
    s.children ← [le, re]
    le.val_parent ← s
    re.val_parent ← s

    // Add s as third child of g.entry's parent
    p ← g.entry.val_parent
    p.children ← p.children ∪ {s}
    s.val_parent ← p

    // Restore V-I1 at p and ancestors.
    // p.int must increase by s.int. When ν is the additive
    // identity (P4), s.int = 0 and the propagation rewrites unchanged
    // values. When P4 fails, s.int > 0 and the
    // propagation makes a real correction.
    propagate_v_sums_from(p)

    // Update flags: g is no longer on the contour and now has dependents
    g.entry.is_exposed ← false
    g.entry.is_evictable ← false             // maintain V-I6b: g now has children
    propagate_evictable_flags(p)
```

**Result.** The G-parent's V-entry becomes uncle to its own G-children's
entries. Shown for the standard modes where $\text{New}() = 0$:

```
p (3-node)
├── g.entry (int = I, exposed = false)    ← uncle, FROZEN, eviction-immune
├── existing_sibling (int = E)             ← also uncle
└── s (structural, int = 0)
    ├── left.entry (int = 0, exposed = true)
    └── right.entry (int = 0, exposed = true)
```

The parent's entry is now frozen: both G-children exist, so all observations
to $[g.l, g.r)$ route to children via `route_to_receiver`. The parent's own
value — and therefore its entry importance — will not change until a child is
evicted. The parent is also eviction-immune: it has dependents.

**Invariant preservation.**

- **G-I1:** $g.\text{sum}$ unchanged. Children start at 0.
  $g.\text{own} = g.\text{sum}$. $\checkmark$
- **G-I4:** Children's entries have $\text{int} = \nu =
  \text{importance}$. Parent's entry unchanged. (§4.2 reference semantics.) $\checkmark$
- **V-I1:** $s.\text{int} = \text{le.int} + \text{re.int} =
  \nu \oplus \nu$. `propagate_v_sums_from(p)` restores
  $p.\text{int}$ and all ancestors. When P4 holds,
  $\nu \oplus \nu = \nu$ and $s$
  contributes zero to $p$'s sum — the propagation rewrites unchanged
  values. $\checkmark$
- **V-I2:** $p$ is now a 3-node. $s$ is a 2-node. $\checkmark$
- **V-I5:** New entries are V-leaves. New structural node is V-internal.
  $\checkmark$
- **V-I6:** $g.\text{entry.is\char95 exposed}$ correctly set to false (now
  has children). New entries correctly set to true (exposed). $\checkmark$
- **V-I6b:** $g.\text{entry.is\char95 evictable}$ correctly set to false (now
  has dependents). New entries correctly set to true (terminal). $\checkmark$
- **V-I7:** Propagated from $p$ upward. $\checkmark$

**V-I3:** The exact additive zero append creates no new violation under §10.4. The complete split retains preprocessing work and schedules every changed dependency (§§10.1, 11.12); P2 alone does not discharge those obligations.

### 10.3 Bootstrap Split

When the V-Tree contains a single entry (the G-root at initialization), the first split is handled specially, and D-I5 is checked before either child is created. A declined split leaves the terminal accumulating.

```
function bootstrap_split(g):
    m ← midpoint(g.l, g.depth, N)         // exact dyadic midpoint (§3.2.3)

    // G-Tree: create children
    left  ← new G-Node([g.l, m), sum = 0, own = 0, importance = ν)
    right ← new G-Node([m, g.r), sum = 0, own = 0, importance = ν)
    g.left ← left;  g.right ← right
    left.geo_parent ← g;  right.geo_parent ← g

    // V-Tree: create entries for children
    le ← new V-Entry(int = ν, gnode = left, is_exposed = true, is_evictable = true)
    re ← new V-Entry(int = ν, gnode = right, is_exposed = true, is_evictable = true)
    left.entry ← le;  right.entry ← re

    // V-Tree: structural node for children
    child_s ← new V-Structural()
    child_s.int ← le.int + re.int        // = ν ⊕ ν
    child_s.has_evictable ← true
    child_s.children ← [le, re]
    le.val_parent ← child_s
    re.val_parent ← child_s

    // V-Tree: structural root holding g.entry and child_s
    root_s ← new V-Structural()
    root_s.int ← g.entry.int + child_s.int
    root_s.has_evictable ← true
    root_s.children ← [g.entry, child_s]
    g.entry.val_parent ← root_s
    child_s.val_parent ← root_s
    root_s.val_parent ← null

    // Update flags: g is no longer on the contour and now has dependents
    g.entry.is_exposed ← false
    g.entry.is_evictable ← false             // maintain V-I6b: g now has children

    V_root ← root_s
```

**Result.** Shown for the standard configuration where $\nu = 0$:

```
root_s (structural, 2-node, int = I)
├── g.entry (int = I, exposed = false)  ← FROZEN, eviction-immune
└── child_s (structural, int = 0)
    ├── le (int = 0, exposed = true)
    └── re (int = 0, exposed = true)
```

In general, $\text{child\char95 s.int} = \nu \oplus \nu$ and
$\text{root\char95 s.int} = I + \nu \oplus \nu$, where $I$ is
$g.\text{entry.int}$ at split time. When P4 holds ($\nu$ is the
identity), $\text{child\char95 s.int} = \nu$ and $\text{root\char95 s.int} = I$.

**Invariant preservation.**

- **G-I1:** $g.\text{sum}$ unchanged. Children start at 0. $\checkmark$
- **G-I4:** Children's entries reference their G-nodes' importance
  accumulators (initialized to $\nu$). Parent's entry unchanged.
  (§4.2 reference semantics.) $\checkmark$
- **V-I1:** $\text{child\char95 s.int} = \text{le.int} + \text{re.int} =
  \nu \oplus \nu$. $\text{root\char95 s.int} =
  g.\text{entry.int} + \text{child\char95 s.int}$. $\text{root\char95 s}$ is the
  V-root (no ancestors). $\checkmark$
- **V-I2:** $\text{root\char95 s}$ is a 2-node. $\text{child\char95 s}$ is a
  2-node. $\checkmark$
- **V-I3 (when P2 holds):** $\text{le}(\nu)$, uncle
  $g.\text{entry}(I)$. Since $\nu \preceq a$ for all $a \in I$:
  $\nu \leq I$. $\checkmark$
  When P2 fails: violations are caught by the
  completed-shape scan `schedule_bootstrap_split(V_root)` in §10.1.
- **V-I5:** New entries are V-leaves. New structural nodes are
  V-internal. $\checkmark$
- **V-I6:** $g.\text{entry.is\char95 exposed}$ correctly set to false.
  New entries correctly set to true. $\checkmark$
- **V-I6b:** $g.\text{entry.is\char95 evictable}$ correctly set to false.
  New entries correctly set to true. $\checkmark$

### 10.4 When the Catalytic Append Is Neutral

**Proposition.** With coherent exact nonnegative additive keys and zero ground, appending the new zero pair to the binary parent creates no new V-I3 violation. This statement concerns the append after preprocessing, not all writes of `attempt_refine`.

**Sketch.** The new group and its two leaves have key zero. Every old key is unchanged, and an existing child of the old sibling gains only an additional zero uncle while retaining the receiving entry as an uncle. All other old predicates have the same inputs. Pending violations from preprocessing or the triggering observation remain pending.

P2 and P3 alone do not suffice. Let aggregation be minimum, with ground zero, and begin with `[[1,1],[1,1]]`. Appending a zero pair inside the left group gives `[[1,1,[0,0]],[1,1]]`; its key falls to zero and the right unit entries become violated. The new nodes are harmless, but an old shield is not. Hence a generic split applies the catalogue of §11.12; it cannot condition its ancestor coverage solely on whether $\nu\oplus\nu=\nu$.

---

## Chapter 11. V-Tree Rebalancing

When an observation causes an entry's importance to exceed every one of its uncles, the V-Tree must restructure to restore V-I3. This chapter specifies the rebalancing machinery: the violation work queue that mediates between detection and resolution (§11.1), the detection function and four resolution primitives (§§11.2–11.6), the dispatch logic that selects and composes them (§§11.7–11.10), and the coverage and conditional stopping arguments (§§11.11–11.13). Closure of the complete implementation under the mathematical repair model remains an explicit proof obligation.

Primitive calls in this chapter include current folds, cached child values and the complete scheduling obligations of §11.12. The displayed rewrites show topology; the listed local push calls do not exempt new or reparented nodes, changed path dependencies or residual targets from that catalogue.

> _Organisational note._ §11.1 defines the **violation work queue** — the graph-level communication channel between violation detection and resolution. §§11.2–11.6 define the **primitives**: what a violation is and the four operations that resolve one. §§11.7–11.10 define the **orchestration**: the decision table, the rebalance loop, the resolve function, and the escalation mechanism that prevents cycles. §§11.11–11.13 establish **correctness**: exhaustive side-effect tracking, the complete catalogue of violation sources, and the conditional termination proof.

---

### 11.1 Violation Work Queue

The **violation work queue** is a graph-level collection of V-node handles suspected of violating V-I3 (the max-uncle constraint). It is the communication channel between violation detection — which discovers potential violations during structural changes and importance updates — and the rebalance loop (§11.8), which resolves them.

#### 11.1.1 Declaration

The queue is a field of the graph object:

| Field             | Type                         | Initial value |
| ----------------- | ---------------------------- | ------------- |
| `violation_queue` | Collection of V-node handles | Empty         |

The element type is a handle (pointer, index, or arena key) to a V-node — either a V-Entry or a V-Structural node. A queued slot is a request to examine its current occupant, not proof that the original node still exists. On pop, an empty slot is discarded; an occupied slot is read afresh and its current predicate checked (§11.8). Occupancy alone does not establish historical identity.

#### 11.1.2 Interface

| Operation                    | Signature          | Semantics                                               |
| ---------------------------- | ------------------ | ------------------------------------------------------- |
| `violation_queue.push(c)`    | V-node handle → () | Add `c` to the collection. Duplicates are permitted.    |
| `violation_queue.pop()`      | () → V-node handle | Remove and return one element. Precondition: non-empty. |
| `violation_queue.is_empty()` | () → bool          | True when no elements remain.                           |

**Duplicate tolerance.** The same V-node may be pushed multiple times — by different push functions, by the same push function in different contexts, or by overlapping ancestor walks. The drain loop (§11.8) filters duplicates and stale entries: `is_violated` (§11.2) is re-checked before acting, so redundant pushes are harmless no-ops at resolution time.

**Pop order.** The conditional stopping model in §11.13 permits any selection of a currently violated candidate. Complete producer coverage and preserved pending work are separate requirements; a recheck alone proves neither. A list with last-in-first-out pop suffices under those premises. Pop order may change the resulting tree and cost.

A deepest-first heuristic resolves violations at greater V-depth before shallower ones; later higher-level restructurings can still disturb lower-level corrections. This can reduce the number of stale queue entries but does not affect correctness. With LIFO pop and the ancestor-walk push order (Step 3 of §8.2, which pushes from entry to root), the shallowest violations are popped first — the opposite of deepest-first. Where ordering matters for performance, an explicit depth-keyed priority queue may be used.

#### 11.1.3 Lifecycle Invariant

**Q-I1 (Boundary Emptiness, nonnegative completed drains).** On a valid tree within the applicable stopping theorem's scope, initialization and a completed drain establish an empty queue, and successful completion of all required drains preserves that boundary. Signed diagnostic completion is a different normal return: the iteration ceiling can leave violated candidates queued, and the owner can still publish ready storage. Q-I1 and governance do not follow from ready ownership in that regime. Structural failure or interruption leaves the guard armed; the selected interface then refuses ordinary mutations (§17.4).

Public mutations include observation (§8.2), decay (§14.4), bulk insertion, limit setting (§7.4) and explicit maintenance (`GraphOwner::maintain`). Q-I1 is maintained by the following protocol:

- **Population.** The queue is populated during the interior of a public operation by the push functions (§11.11) and by ancestor violation walks (§8.2 Step 3, §12.5 Steps 7 and 8), or by the full decay scan (§14.4 Phase 3).
- **Drainage.** The queue is drained by `rebalance()` (§11.8) after observation or decay writes and during every required maintenance removal (§12.6).
- **Transient non-emptiness.** Between population and drainage within the interior of a public operation, the queue may be non-empty. No external operation (query, sample, or concurrent observation) may execute during this window under the sequential model (§17.3).

Q-I1 follows on successful paths from complete scheduling and successful drains at each required boundary. The stopping guarantees have the exact or selected finite nonnegative rounded premises stated in §11.13. Structural validity, the relevant arithmetic premises and complete coverage are required; a failure return with work left is not a successful boundary, and merely discarding work cannot establish Q-I1.

An observation attempts repair of its initial changes before maintenance, and each required removal attempts its associated repair before the next selection. A signed diagnostic stop may preserve pending work across these attempts and across ready boundaries. Explicit maintenance retries repair when a target is present and pending work or excess nodes require it; without a target it returns without such work. An inner observation in bulk insertion establishes its next size boundary without disarming the outer guard. Q-I1 holds only under its nonnegative completed-drain premises.

#### 11.1.4 Population Discipline

§11.12 is the controlling coverage catalogue in every value regime. Ancestor walks include off-path nephews; structural producers retain changed child groups and reparented nodes. The helpers in §11.11 implement portions of this catalogue, not alternative sufficient rules. Preserve existing pending work through a producer and requeue a still-violated live target after resolution (§11.8).

Candidate enumeration follows coherent folds and cached child values. A policy may omit a candidate only when it establishes that candidate's predicate is satisfied or unchanged. The pseudocode predicate `may_need_repair` includes a violation and any comparison whose satisfaction is not yet established; the drain resolves the policy's comparison before choosing a rewrite. A producer lacking the catalogue's coverage requires a complete scan. Finite nonnegative rounded governance additionally uses the state and comparison discipline of §11.1.6.

#### 11.1.5 Notation Convention

Throughout this specification, bare `push c` in pseudocode is shorthand for `violation_queue.push(c)`. The target is always the graph's violation work queue; no other queue exists.

---

#### 11.1.6 Governance Coverage for Rounded Values

**V-K2 (state).** Finite nonnegative rounded governance has an unestablished state, an established state certifying V-I3-K everywhere, a tracked-pending state covering every violation by the queue or one in-flight candidate, and an ineligible state for admitted nonfinite leaves. Before a leaf, cache or topology write, leave established governance and arm the mutation guard of §17.4. A completed producer refreshes caches and candidates before the guard is disarmed. An interrupted mutation leaves certification unestablished; a later mutation first certifies the usable-graph requirements of §17.4 or refuses. A successful certification establishes current G, V and plateau folds, valid thatching, and the full usable-graph requirements of §17.4. Count evidence with lost pending stages is absent after recovery. Partial writes are not rolled back.

**V-K3 (producer coverage).** A key predicate depends on the node key, its uncle keys and uncle identities. For each changed key or adjacency, enqueue the changed node, its old and new nephews, and nodes two child edges below changed child-list owners; retain old adjacency until enumeration is complete. An increasing observation changes keys on one entry-to-root path; a decrease also exposes nephews of that path. Removal covers both the removed and receiving paths, and structural repair covers changed uncle neighborhoods. A producer without this coverage invalidates certification and needs a complete scan.

**V-K4 (queue coverage).** Keep pending candidates across covered mutations. A filter may discard a candidate only on certified satisfaction. A popped live violated candidate must either become satisfied or return to the queue before it loses in-flight ownership. A structural failure or an interrupted drain leaves governance unestablished; logging alone does not establish it. Revalidate identities after slot reuse. An establishment scan supplies the initial coverage, producer enumeration preserves it, and a successful complete drain establishes V-I3-K.

### 11.2 Violation Detection

For finite nonnegative rounded values, the pseudocode below uses K(c) and K(u) in place of `c.int` and `u.int` for ordering, through the certified/exact comparator of §6.2.1; scalar folds and sampling still use stored centers. This substitution applies to every heaviest-child, maximum-uncle, escalation and recheck comparison in this chapter. A conservative producer filter may enqueue an uncertain candidate without summing keys; it may discard only certified satisfaction. Refresh the authoritative pairs and grandparent packed caches before using those certificates.

```
function is_violated(c) → bool:
    p ← c.val_parent
    if p = null: return false
    g ← p.val_parent
    if g = null: return false
    max_uncle ← max { u.int : u ∈ siblings(p, g) }
    return c.int > max_uncle
```

A node violates V-I3 only when it is strictly heavier than **every** uncle:

- **2-node grandparent (one uncle):** $c > u$.
- **3-node grandparent (two uncles):** $c > u_1$ AND $c > u_2$.

Nodes at V-depth 0 or 1 have no grandparent and are unconstrained by V-I3. The null-grandparent guard handles this by returning false. The shallowest entries are free to hold any importance. This does not force the largest entry to depth one: the governed tree $((3,2),(2,2))$ has its unique largest entry at depth two.

A violation requires exceeding every uncle, but there is no minimum relative margin or frequency bound. In the governed tree $((1,1),1)$, increasing one inner unit entry by any $\varepsilon>0$ violates its uncle inequality. The predicate is strict; it is not a statistical significance test.

---

### 11.3 Contraction (3-Node → 2-Node)

**Purpose.** Reduce a 3-node to a 2-node by merging two of its children under a new structural node. Every promotion variant requires its parent (or grandparent) to be a 2-node; contraction is the preparatory step that achieves this.

**Rule.** Always isolate the child with **highest importance**. Merge the other two.

**Precondition.** $p$ is a structural node with $|p.\text{children}| = 3$.

```
function contract(p, isolate) → V-Structural:
    assert |p.children| = 3
    {a, b} ← p.children \ {isolate}

    s ← new V-Structural()
    s.int ← a.int + b.int
    s.children ← [a, b]
    a.val_parent ← s
    b.val_parent ← s
    s.val_parent ← p

    // Evictable flag: read the appropriate flag from each
    // child depending on its type
    if a is entry: fa ← a.is_evictable
    else: fa ← a.has_evictable
    if b is entry: fb ← b.is_evictable
    else: fb ← b.has_evictable
    s.has_evictable ← fa or fb

    p.children ← [isolate, s]
    propagate_evictable_flags(p)

    // V-I1: p.int = isolate.int + a.int + b.int
    //      = isolate.int + s.int — algebraic rearrangement,
    //      numerically unchanged. No propagation needed.
    // P5 required: the regrouping (h ⊕ a) ⊕ b → h ⊕ (a ⊕ b) is exact
    // only under associativity. Without P5, call:
    //   propagate_v_sums_from(p)

    return s   // the merged node
```

**V-I3 analysis.** Contraction changes uncle relationships at two levels. The analysis must be precise about which nodes are genuinely at risk.

_Children of $s$ (the merged pair $a$ and $b$)._ Before contraction their uncles were siblings of $p$; afterward their sole uncle is `isolate`. Since `isolate` was a maximum child of $p$, both $a$ and $b$ satisfy this new comparison. Their own children lose `isolate` from their uncle set: children of $a$ now face only $b$, and children of $b$ only $a$. These children may become violated and require rechecking.

_The merged node $s$ and the isolated node._ Both now face the same siblings of $p$ that the old children of $p$ faced. The isolated node retains its key and uncle set. The new aggregate $s$ can exceed those uncles although its components did not: contracting $[4,4,4]$ beside an uncle of five creates a node of eight. Thus check $s$ as well as the children whose shields changed.

These side effects are bounded in count and caught by the push functions (§11.11).

**V-I1 preservation.** The parent's stored aggregate was computed under the old parenthesisation (e.g., $(h \oplus a) \oplus b$). After contraction, the children are $\lbrace h, s\rbrace$ with $s.\text{int} = a \oplus b$, and the new aggregate should be $h \oplus (a \oplus b)$. Under P5, these are equal and V-I1 holds without propagation. Without P5, the stored aggregate is stale and `propagate_v_sums_from(p)` must be called, at $O(h_V)$ cost.

**Key property.** When contraction is the first phase of `resolve` (§11.9), the merged node's aggregate importance may shield the triggering node, resolving the original violation outright. The dispatcher re-checks after each contraction.

---

### 11.4 Standard Promote (Explode a 2-Child Structural Node)

**Precondition.** $c$ is structural with exactly 2 children $\lbrace c_1, c_2\rbrace$. Parent $p$ is a 2-node.

**Effect.** Destroy $c$. Install $c_1$ and $c_2$ as direct children of $p$. $p$ becomes a 3-node.

```
function standard_promote(c):
    assert c is structural and |c.children| = 2
    p ← c.val_parent
    assert |p.children| = 2
    s ← sibling(c, p)
    {c₁, c₂} ← c.children

    p.children ← [c₁, c₂, s]
    c₁.val_parent ← p
    c₂.val_parent ← p

    destroy(c)
    propagate_evictable_flags(p)

    // V-I1: p.int was c.int + s.int = (c₁.int + c₂.int) + s.int.
    // Now p.int should be c₁.int + c₂.int + s.int — the same value.
    // Algebraic rearrangement; no propagation needed.
    // P5 required: the regrouping (c₁ ⊕ c₂) ⊕ s → c₁ ⊕ c₂ ⊕ s is exact
    // only under associativity. Without P5, call:
    //   propagate_v_sums_from(p)
```

**Why this helps.** $c$ was heavy. After explosion, $c_1$ and $c_2$ are individually lighter. The heavy mass is dispersed across the parent's children.

**V-I1 preservation.** The parent's stored aggregate was $(c_1 \oplus c_2) \oplus s$. After promotion, the children are $\lbrace c_1, c_2, s\rbrace$ and the recomputed aggregate is $c_1 \oplus c_2 \oplus s$ under the realisation's fixed parenthesisation. Under P5, these are equal and V-I1 holds without propagation. Without P5, the stored aggregate is stale and `propagate_v_sums_from(p)` must be called, at $O(h_V)$ cost.

**Side effects.** Children of $s$ previously had uncle $c$ with $c.\text{int} = c_1.\text{int} + c_2.\text{int}$. After promotion, their max uncle is $\max(c_1.\text{int}, c_2.\text{int}) \leq c.\text{int}$ (under non-negative importance). The shield weakened. When P1 fails (signed configuration), the shield may weaken or strengthen depending on the sign of the dispersed values. Caught by §11.11.

**Cycle risk.** Standard promotion can create an oscillation cycle with contraction. See §11.10.

---

### 11.5 Skip Promote (Elevate a Node Intact)

**Precondition.** $c$ is any live child of a binary parent $p$, whose parent $g$ is binary. The primitive preserves $c$ intact, whether it has zero, two or three children. Ordinary dispatch uses it for entries or ternary structural targets; escalation may use it for a binary structural target (§11.10).

**Effect.** Destroy $p$. Install $c$ and its sibling as direct children of $g$. $g$ becomes a 3-node. The parent is gone — scorched earth.

```
function skip_promote(c):
    p ← c.val_parent
    g ← p.val_parent
    assert |p.children| = 2
    assert |g.children| = 2
    s ← sibling(c, p)
    u ← sibling(p, g)

    g.children ← [c, s, u]
    c.val_parent ← g
    s.val_parent ← g

    destroy(p)
    propagate_evictable_flags(g)

    // V-I1: g.int was p.int + u.int = (c.int + s.int) + u.int.
    // Now g.int should be c.int + s.int + u.int — the same value.
    // Algebraic rearrangement; no propagation needed.
    // P5 required: the regrouping (c ⊕ s) ⊕ u → c ⊕ s ⊕ u is exact
    // only under associativity. Without P5, call:
    //   propagate_v_sums_from(g)
```

**Why this resolves the violation.** The violation was $c.\text{int} > u.\text{int}$ where $u$ was $c$'s uncle. After promotion, $c$ and $u$ are siblings under $g$. Siblings face no mutual constraint at their own level — the uncle relationship is dissolved.

**V-I1 preservation.** The grandparent's stored aggregate was $(c \oplus s) \oplus u$ (through the destroyed parent $p$). After promotion, the children are $\lbrace c, s, u\rbrace$ and the recomputed aggregate is $c \oplus s \oplus u$. Under P5, these are equal and V-I1 holds without propagation. Without P5, the stored aggregate is stale and `propagate_v_sums_from(g)` must be called, at $O(h_V)$ cost.

**Side effects.** Children of $u$ previously had uncle $p$ with $p.\text{int} = c.\text{int} + s.\text{int}$. After promotion, their max uncle $= \max(c.\text{int},\thinspace s.\text{int})$. Under non-negative importance, $\max(c, s) \leq c + s = p.\text{int}$, so the shield weakened. When P1 fails (signed configuration), the shield may weaken or strengthen depending on the sign of $s.\text{int}$ — if $s.\text{int} < 0$, then $\max(c, s) = c > c + s = p.\text{int}$, and the shield actually strengthened. Caught by §11.11 regardless of configuration.

---

### 11.6 Legacy Promote (Elevate and Bequeath)

Admission at the restoration boundary is required: if the admissible measure would exceed $H$, use skip promotion instead.

Legacy promotion resolves a semi-internal entry's uncle-constraint violation by creating an heir for its uncovered half. Outside maintenance, its structural and admission preconditions decide whether restoration occurs; there is no eviction-depth test or quota. During maintenance, creation is suppressed and skip promotion resolves the violation without an heir. A declined budget admission also selects skip promotion.

The distinguishing feature is structural: **the promoted node leaves an heir in its vacated seat.** Skip promote destroys the parent — scorched earth, nothing remains. Legacy promote preserves the parent, depositing a new entry at importance $\nu$ in the exact position the promoted node vacated. The promoted node bequeaths its V-Tree seat as a legacy to the newly created G-node.

**Precondition.** $c$ is a V-entry. $c.\text{gnode}$ is semi-internal (exactly one G-child). Parent $p$ is a 2-node. Grandparent $g$ is a 2-node.

**Effect.** Lift $c$ to $g$. Create new G-node $N$ for the uncovered half. Insert $N.\text{entry}$ into $p$ at $c$'s former seat. $p$ survives as a 2-node. $g$ becomes a 3-node. $c.\text{entry}$ freezes.

```
function legacy_promote(c):
    assert c is entry
    assert is_semi_internal(c.gnode)
    p ← c.val_parent
    g ← p.val_parent
    assert |p.children| = 2
    assert |g.children| = 2
    s ← sibling(c, p)
    u ← sibling(p, g)
    gnode ← c.gnode

    // G-Tree: create the missing child
    exposed ← uncovered_range(gnode)
    new_child ← new G-Node(exposed, sum = 0, own = 0, importance = ν)
    if gnode.left = null:
        gnode.left ← new_child
    else:
        gnode.right ← new_child
    new_child.geo_parent ← gnode

    // V-Tree: create entry for new child
    ne ← new V-Entry(int = ν, gnode = new_child, is_exposed = true, is_evictable = true)
    new_child.entry ← ne

    // V-Tree: lift c to g, place ne in c's vacated seat
    replace c with ne in p.children
    ne.val_parent ← p

    g.children ← [c, p, u]
    c.val_parent ← g

    // Freeze: gnode now has 2 G-children, above the contour
    c.is_exposed ← false

    // Update importances. p lost c and gained ne:
    // p.int was c.int + s.int, now ne.int + s.int.
    p.int ← s.int + ne.int
    propagate_v_sums(p)
    propagate_evictable_flags(p)
    propagate_evictable_flags(g)
```

**Result (shown for the standard configuration where $\nu = 0$):**

```
Before:                          After:
    g (2-node)                       g (3-node)
    ├── p (2-node)                   ├── c (int = I, FROZEN)   ← rose
    │   ├── c (int = I)              ├── p (2-node, int = E + ν)
    │   └── s (int = E)              │   ├── s (int = E)       ← stayed
    └── u (int = U)                  │   └── ne (int = ν)      ← legacy: c's heir
                                     └── u (int = U)           ← stayed
```

Under the standard configuration where $\nu = 0$, $p.\text{int} = E$ and the diagram simplifies accordingly.

**Why this resolves the violation.** Identical to skip promote: $c$ and $u$ become siblings, dissolving the uncle relationship.

**Why the legacy creates correct structure.** $c.\text{entry}$ becomes uncle to $ne$ — the same relationship catalytic split (§10.2) produces. $ne$ starts at $\nu$, must earn promotion through competition. $c.\text{entry}$ is frozen because both G-children now intercept all observations. The mechanism is identical to catalytic split; only the trigger differs (competitive promotion vs. threshold + depth gate).

**V-I3 preservation.** P2 makes the new heir $ne$ minimal; without P2 it too may violate. The old sibling $s$ gains the promoted $c$ as an uncle, but **children of $s$ lose uncle $c$ and gain $ne$**. With zero ground this can remove their entire shield. Children of the old uncle $u$ also see changed uncles. Recheck both groups, the retained parent and all reparented nodes (§§11.9, 11.12). For example, an update changes governed $[[2,(1,1)],2]$ to $[[3,(1,1)],2]$; legacy promotion gives $[3,[(1,1),0],2]$, where each one now exceeds its zero uncle. Skip promotion would instead give $[3,(1,1),2]$.

**Invariant preservation:**

- **G-I1:** $\text{gnode.sum}$ unchanged. New child sum $= 0$. $\checkmark$
- **G-I4:** $c.\text{entry.int}$ references $\text{gnode.importance}$ (unchanged). $ne.\text{int}$ references $\text{new\char95 child.importance} = \nu$. (§4.2 reference semantics.) $\checkmark$
- **V-I1:** $p.\text{int} = s.\text{int} + ne.\text{int}$. $g.\text{int}$ recomputed via `propagate_v_sums`. $\checkmark$
- **V-I2:** $p$ is a 2-node. $g$ is a 3-node. $\checkmark$
- **V-I5:** $ne$ is an entry (V-leaf). $c$ remains an entry. $\checkmark$
- **V-I6:** $c.\text{is\char95 exposed}$ correctly set to false (now fully internal). $ne$ correctly set to true (exposed terminal). $\checkmark$
- **V-I6b:** $c.\text{is\char95 evictable}$ was already false (was semi-internal, still has dependents). $ne$ set to true (terminal, no dependents). $\checkmark$

---

### 11.7 Decision Table

| Condition on $c$ | Operation | Rationale |
| --- | --- | --- |
| Structural with two children | Standard promote | Disperse heavy aggregate |
| Entry backing a semi-internal G-node, outside maintenance, with creation admitted | Legacy promote | Create the uncovered heir |
| Entry backing a semi-internal G-node during maintenance or with creation declined | Skip promote | Preserve the noncreation maintenance boundary or D-I5 |
| Entry backing a terminal or internal G-node | Skip promote | No missing half can be restored |
| Structural with three children | Skip promote | Standard promotion would overfill the parent |

> _Note._ Escalation (§11.10) always dispatches to skip promote, even when the heaviest child `h` backs a semi-internal G-node. This breaks the oscillation cycle cleanly without G-Tree side effects. A later ordinary competitive violation may admit legacy promotion; neither traffic nor available budget guarantees one (§12.7).

---

### 11.8 The Rebalance Loop

A mutation that begins to write arms the guard of §17.4. Any interruption leaves later mutations subject to M-I1: a certification of the full usable-graph requirements must succeed before they proceed, or they refuse. No particular certification provision is selected. In finite nonnegative rounded governance, V-K2 to V-K4 also require a complete candidate queue, coherent caches and exact-key comparisons; a failed drain cannot publish governance. A popped live violated candidate is either satisfied or requeued before its in-flight ownership ends. A structural failure leaves certification unavailable until the graph meets §17.4 again. A heuristic iteration ceiling proves neither completion nor queue coverage.

The `rebalance()` function processes the violation work queue (§11.1). Its outcomes distinguish completed drainage, signed diagnostic completion with pending work, and failure. The ceiling is diagnostic only in a supported nonnegative stopping regime; outside it, signed values stop normally and other unsupported nonnegative values refuse.

```
function rebalance():
    while not violation_queue.is_empty():
        c ← violation_queue.peek()
        if not slot_occupied(c) or not is_violated(c):
            violation_queue.pop()
            continue
        if diagnostic_ceiling_reached and not supported_nonnegative_regime:
            if signed_regime: return signed_diagnostic // c stays pending
            return failure                            // no completed drain
        violation_queue.pop()                         // accept in-flight ownership
        generation ← current_generation(c)
        result ← resolve(c)
        if result is structural_failure:
            poison_certification()
            return failure                 // no successful drain or retry
        if same_live_generation(c, generation) and is_violated(c):
            push c                         // required on every normal valid-tree return
```

The pre-resolution slot is interpreted as a fresh candidate. Capture its generation before rewriting; after resolution, a residual check belongs to that same live generation. A replacement node is covered by its creation/reparenting producer, not by inheriting the destroyed node's identity. Duplicates may resolve to an already satisfied current occupant and then append no work. This separates slot lookup from lifetime identity; it is not a proof of complete coverage across every producer.

---

### 11.9 The Resolve Dispatcher

By the time `resolve` is called, the reader has seen all four primitives (§§11.3–11.6). The dispatcher is a two-phase algorithm that normalises the neighbourhood, then selects the appropriate promotion.

```
function resolve(c):
    p ← c.val_parent
    g ← p.val_parent

    // ── Phase 1: Ensure p is a 2-node ──
    if |p.children| = 3:
        merged_p ← contract(p, isolate = heaviest_child(p))
        push_side_effect_violations(p)              // §11.11.1
        push_side_effect_violations(merged_p)
        push_contraction_child_violations(p, skip = c)
        if not is_violated(c): return               // contraction resolved it

    // ── Phase 2: Promote c ──

    // Contraction can have grouped c under a new binary node.
    p ← c.val_parent
    require p ≠ null and |p.children| = 2
    g ← p.val_parent

    if c is structural and |c.children| = 2:
        standard_promote(c)
        push_side_effect_violations(p)              // §11.11.1
        push_promoted_violations(p)
        escalate_after_promote(p)                   // §11.10
    else:
        // Skip or legacy promote: requires g to be a 2-node.
        merged_g ← null
        if |g.children| = 3:
            merged_g ← contract(g, isolate = heaviest_child(g))
            push_side_effect_violations(g)
            push_side_effect_violations(merged_g)
            push_promoted_violations(g)
            if not is_violated(c): return           // contraction resolved it

        // The destination may now be the intermediate node, not the old g.
        require c.val_parent ≠ null and c.val_parent.val_parent ≠ null
        require |c.val_parent.children| = 2 and |c.val_parent.val_parent.children| = 2
        if c is entry and is_semi_internal(c.gnode) and not maintenance_active:
            if μ(after restoration) ≤ H:
                legacy_promote(c)                  // §11.6
                push_side_effect_violations(p)      // children of old sibling lose c
            else: skip_promote(c)                    // D-I5
        else:
            skip_promote(c)                         // §11.5

        // Post-promotion side-effect checks.
        //
        // Check the original destination and any contraction-created
        // destination. Legacy also checked the retained parent p above:
        // its old sibling's children lie one level below this check.
        push_side_effect_violations(g)
        push_promoted_violations(g)

        // General policies can place the destination under merged_g.
        // Keep its changed grandchildren in coverage as well.
        if merged_g ≠ null:
            push_side_effect_violations(merged_g)
```

**Phase 1** leaves the target under a binary parent: either the contracted node if the target was isolated, or the new merged node otherwise. Re-read the links after contraction. The target's own uncle relation may already be satisfied; re-check before Phase 2. A missing required link is structural failure, not successful repair.

**Phase 2** selects the promotion type via the decision table (§11.7). Standard promote disperses a 2-child structural aggregate. Skip and legacy promote both dissolve the uncle relationship by lifting $c$ to the grandparent level; legacy promote additionally bequeaths the vacated seat to a new entry.

**Destination and side-effect coverage.** Re-read the destination after contraction. Under nonnegative additive keys, a still-violated $c$ has $p\geq c>u$ for every old uncle $u$, so $p$ is the unique heaviest child of $g$ and is isolated; promotion still lands at $g$. Without that superadditive comparison, an intermediate destination is possible, and its changed grandchildren remain candidates. Independently of this case distinction, legacy promotion retains $p$ with a new heir: the extra check at $p$ reaches the old sibling's children, which the check at $g$ cannot reach. The full dependency catalogue (§11.12), rather than a fixed depth from the old $g$ alone, controls coverage.

---

### 11.10 Escalation After Standard Promote

Standard promotion makes $p$ a 3-node $\lbrace c_1, c_2, s\rbrace$ by exploding $c$. This disperses heavy importance — but can create a cycle.

**The direct cycle:**

```
1. standard_promote(c) → p becomes 3-node {c₁, c₂, s}
2. c₁ (heaviest) is violated against its uncle at grandparent g
3. resolve(c₁): Phase 1 contracts p → 2-node {c₁, merged}
4. c₁ still violated → standard_promote(c₁) → p becomes 3-node again
5. GOTO 2  ∞
```

**The indirect cycle:** A _child_ of $c_1$ is violated against its uncle (now $c_2$ or $s$, siblings under $p$). Resolving that child's violation contracts $p$, then standard_promote recreates the 3-node — the same oscillation one level deeper.

**The fix.** After standard_promote makes $p$ a 3-node, eagerly detect the cycle condition and take a different path — skip_promote — that advances the heavy node past the problematic parent structure entirely.

```
any_child_violated(h) → bool:
    If h is an entry: return false.
    Return true if any direct child c of h satisfies is_violated(c).
```

```
function escalate_after_promote(p):
    // p is a 3-node after standard_promote
    h ← heaviest_child(p)
    direct ← is_violated(h)
    indirect ← not direct and any_child_violated(h)
    if not direct and not indirect: return

    g ← p.val_parent
    if g = null: return

    // Undo the 3-node: contract p, isolating h
    merged_p ← contract(p, isolate = h)
    push_side_effect_violations(p)
    push_side_effect_violations(merged_p)
    push_contraction_child_violations(p, skip = h)

    // Re-check: contraction alone may resolve the trigger
    if direct:  needs_skip ← is_violated(h)
    else:       needs_skip ← is_violated(merged_p)
    if not needs_skip: return

    // Ensure g is a 2-node
    merged_g ← null
    if |g.children| = 3:
        merged_g ← contract(g, isolate = heaviest_child(g))
        push_side_effect_violations(g)
        push_side_effect_violations(merged_g)
        push_promoted_violations(g)
        // Re-check after g's contraction
        if direct:  needs_skip ← is_violated(h)
        else:       needs_skip ← is_violated(h) or is_violated(merged_p)
        if not needs_skip: return

    // Skip h past p to g, breaking the cycle
    skip_promote(h)
    push_side_effect_violations(g)
    push_promoted_violations(g)

    // Coverage for g-contraction intermediate level (§11.9 rationale)
    if merged_g ≠ null:
        push_side_effect_violations(merged_g)
```

The merged-node recheck is essential: after contraction, an indirect trigger is handled by testing the merged aggregate against its own uncles; after grandparent contraction, either it or the isolated child may require the skip. The exact nonnegative termination proof (§11.13) accounts for contraction-only returns, neutral standard promotions and these escalation rechecks; advancing one node alone is not a bound on all future repairs.

> _Note._ Escalation always dispatches to skip promote, even when `h` backs a semi-internal G-node. Legacy promotion is deliberately suppressed in the escalation path: the cycle-breaking logic must be simple and side-effect-free with respect to the G-Tree. A future ordinary violation may admit legacy promotion; its eventual occurrence is not guaranteed (§12.7).

---

### 11.11 Side-Effect Violations

Restructuring changes uncle relationships at multiple levels. The following helpers serve the catalogue of §11.12; a helper alone is not the whole producer. Each primitive also checks newly created and reparented nodes and, when its keys or evidence change, the refolded path and its off-path nephews. The complete primitive schedules these candidates before another topology decision.

#### 11.11.1 Rebalancing-Triggered Side Effects

Three push functions cover violations created by contraction and promotion.

**Grandchild-level** (`push_side_effect_violations`). After contraction or promotion changes a node's children, grandchildren face new uncle contexts. Called on the restructured node.

```
function push_side_effect_violations(node):
    for each child c of node:
        if c is structural:
            for each child gc of c:
                if may_need_repair(gc): push gc
```

After contraction at $p$ creating merged node $s$: call on both $p$ and $s$. Grandchildren of $s$ — children of the merged pair — had their uncle reduced from isolate's importance to the other merged child's. After skip/legacy promote at $g$: call on $g$, and on the intermediate node if g-contraction occurred (§11.9). After legacy promotion also call on the retained parent $p$ to check children of the old sibling.

**Child-level** (`push_promoted_violations`). After any operation that changes a node's children, the children themselves move into a new uncle context at the grandparent level. Distinct from the grandchild check — this looks one level down, not two.

```
function push_promoted_violations(node):
    for each child c of node:
        if may_need_repair(c): push c
```

**Contraction excluding target** (`push_contraction_child_violations`). During `resolve(c)`, Phase 1 contracts parent $p$. All of $p$'s children enter a new uncle context, but $c$ itself is about to be handled by Phase 2 — re-enqueuing it would cause duplicate processing. This variant skips $c$.

```
function push_contraction_child_violations(p, skip):
    for each child c of p:
        if c ≠ skip and may_need_repair(c): push c
```

#### 11.11.2 Observation-Triggered Side Effects

After propagation, check both the changed entry-to-root path and its off-path nephews, regardless of update direction:

```
function push_refolded_path_violations(start):
    a ← start
    while a ≠ null:
        if may_need_repair(a): push a
        p ← a.val_parent
        if p ≠ null:
            for each sibling s of a under p:
                for each child c of s:
                    if may_need_repair(c): push c
        a ← p
```

Every changed self key lies on the path; every candidate using a path key as an uncle is an enumerated nephew. All other value-only predicates are unchanged. This costs $O(h_V)$ candidate visits, apart from the numerical cost of each policy comparison. In $[[2,1],2]$, lowering the right entry from two to one leaves the off-path entry two violated; a path-only walk would miss it.

#### 11.11.3 Leaf-Removal-Triggered Side Effects

Removing a V-entry (§9.2) changes path keys and uncle identities. Exact nonnegative withdrawal can weaken shields; signed withdrawal can instead raise a path key. Use `push_refolded_path_violations` on the removal change-point path as well as the receiving path. The four helpers below describe the additional or overlapping neighborhood checks.

**Ancestor walk** (`push_leaf_removal_violations`). At each ancestor level, the decreased node may be a weaker uncle to its siblings' children. Walk from the structural change point to the root:

```
function push_leaf_removal_violations(start):
    a ← start
    while a ≠ null:
        p ← a.val_parent
        if p = null: break
        for each sibling s of a under p:
            for each child c of s:
                if may_need_repair(c): push c
        a ← p
```

This helper checks only off-path nephews. It is the removal-path portion of `push_refolded_path_violations`, which also checks each path node itself; the full producer uses both. Each level contributes at most six nephews and one path candidate. Changed child lists additionally require the collapse and 3→2 checks below.

**Collapse: promoted node's children** (`push_collapse_violations`). When a 2-node collapses, the surviving sibling (`sole`) is re-parented to the grandparent. Children of `sole` now see entirely different uncles — the grandparent's other children, rather than the removed entry.

```
function push_collapse_violations(sole):
    for each child c of sole:
        if may_need_repair(c): push c
```

**3→2 transition: remaining siblings' children** (`push_remaining_sibling_violations`). When an entry is removed from a 3-node parent (making it a 2-node), the remaining siblings' children lose the removed entry as a potential uncle. If the removed entry was the heaviest uncle, `max_uncle` decreases.

```
function push_remaining_sibling_violations(parent, removed_id):
    for each child s of parent where s ≠ removed_id:
        for each child c of s:
            if may_need_repair(c): push c
```

> _Note._ At the §12.5 Step 8 candidate-enumeration site, structural removal in Step 3 has already removed the evicted entry from `v_parent.children`, making the `removed_id` exclusion vacuous. That site can use an inline loop with the stronger precondition that the removed entry is already absent from the children list. The general-purpose definition with the explicit exclusion parameter is retained for other call sites.

**Collapse: cousins' children** (`push_cousin_violations`). When a 2-node collapses, the grandparent's other children ("cousins") see `sole` replace the collapsed parent as uncle. For nonnegative exact importance, $\text{sole.int} \leq \text{parent.int}$; removing zero need not weaken the scalar shield. The uncle identity changes regardless of sign or scalar equality.

```
function push_cousin_violations(sole, grandparent):
    for each child cousin of grandparent where cousin ≠ sole:
        for each child c of cousin:
            if may_need_repair(c): push c
```

#### 11.11.4 Cost Summary

| Context      | Functions                                                                                                                 | Per-event cost |
| ------------ | ------------------------------------------------------------------------------------------------------------------------- | -------------- |
| Rebalancing  | `push_side_effect_violations`, `push_promoted_violations`, `push_contraction_child_violations`                            | $O(1)$         |
| Observation  | Ancestor walk (§11.11.2)                                                                                                  | $O(h_V)$       |
| Leaf removal | `push_leaf_removal_violations`, `push_collapse_violations`, `push_remaining_sibling_violations`, `push_cousin_violations` | $O(h_V)$       |

The $O(h_V)$ costs match `propagate_v_sums` — the violation checks piggyback on propagation already being performed.

The $O(1)$ bound for rebalancing-triggered side effects counts as follows. After contraction at $p$ creating merged node $s$: `push_side_effect_violations` on $p$ checks at most $2 \times 3 = 6$ grandchildren; on $s$ checks at most $2 \times 3 = 6$ grandchildren. `push_contraction_child_violations(p, skip)` checks at most two children: when the target is merged it is no longer a direct child of $p$. `push_promoted_violations` checks at most 3 children. This is a bounded count of candidate visits per local restructuring. The policy's comparison cost, refolded-path work and subsequent repair are additional; an exact-key fallback need not cost $O(1)$.

---

### 11.12 Violation Sources

**Controlling catalogue.** In every regime a predicate reads a candidate key, its parent/grandparent relation and its uncle keys and identities. Enumerate new and reparented nodes, changed keys and their old/new nephews, and nodes one and two child edges below each changed child-list owner. Retain the old adjacency until enumeration is complete. Refolded evidence may require a fresh comparison even when scalar bits agree. The table names these obligations by producer; no path-only or increase-only exception overrides them.

**Coverage sketch.** Outside this envelope both the candidate key and every input of its uncle predicate are unchanged. Thus a previously satisfied predicate cannot become violated there. This is a dependency proof, conditional on coherent keys and complete enumeration, not a proof of termination. Preserve pending work; uncertainty is not satisfaction, and every live residual target remains pending (§11.8).

| #   | Source                                                        | Mechanism                                                                  | Detection                                                                                                                     |
| --- | ------------------------------------------------------------- | -------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------- |
| 1   | The observed entry                                            | Entry key changed relative to max uncle                                       | Path and off-path nephews (§11.11.2)                                                                                                |
| 2   | Structural ancestors of the entry                             | Refolded ancestor key or evidence changed                       | Path and off-path nephews (§11.11.2)                                                                                                |
| 3   | Contraction side effects (merged-node grandchildren)          | Merged-node grandchildren face weaker uncle                                | `push_side_effect_violations` on merged node (§11.11.1)                                                                       |
| 4   | Promotion side effects (restructured node's grandchildren)    | Children of restructured node face new uncle context                       | `push_side_effect_violations` and `push_promoted_violations` (§11.11.1)                                                       |
| 5   | Split preprocessing (§10.1)                                   | Contraction during split creates effects of sources 3–4                    | Same as sources 3–4                                                                                                           |
| 5b  | Post-split violations (§10.1, catalytic and bootstrap splits) | New nodes or changed ancestor keys may violate   | New nodes, changed child groups, refolded path and nephews (§10.1) |
| 6   | V-Tree leaf removal (ancestor walk)                           | Changed path keys alter self and nephew predicates                       | `push_refolded_path_violations` plus topology checks (§11.11.3)                                                                                     |
| 7   | 2-node collapse: sole's children                              | Children of surviving sibling face entirely new uncles                     | `push_collapse_violations` (§11.11.3)                                                                                         |
| 8   | 3→2 transition: remaining siblings' children                  | Remaining children lose removed entry as uncle                             | `push_remaining_sibling_violations` (§11.11.3)                                                                                |
| 9   | 2-node collapse: cousins' children                            | Cousins' children see weaker replacement uncle                             | `push_cousin_violations` (§11.11.3)                                                                                           |
| 10  | g-contraction + promotion: intermediate-level grandchildren   | Promotion disperses uncle aggregate below the intermediate structural node | `push_side_effect_violations(merged_g)` in §11.9 and §11.10                                                                   |
| 11  | Changed-uncle dependencies                                    | A changed uncle key, identity or context can expose a surviving candidate | Primitive-specific child groups, reparented nodes and changed-key nephews                                                      |

For exact nonnegative additive keys, the zero append in a catalytic split creates no new violation (§10.4). Preprocessing and earlier observations can already have pending work. For other carriers, unchanged ground aggregation alone does not establish unchanged ancestor keys; the complete catalogue applies.

---

### 11.13 Termination

**Conditional model.** Fix finite ordered G/V trees, exact nonnegative additive entry keys, coherent folds/caches and finitely many external mutations. During a drain, only legacy restoration creates entries, each with key zero and consuming one initially missing G half. Assume each resolver call is a finite legal composition of the displayed primitives; every topology-dependent test is repeated on current links; standard promotion immediately performs the displayed direct/indirect escalation checks. Those rechecks give every skip a strictly heavier promoted or merged side than its current uncle. Ties follow current child order. These are hypotheses of the theorem, not consequences of P0.

**OPEN-REPAIR-REFINEMENT.** Prove that every branch of the full dispatcher, helpers and admission/failure paths refines this ordered rewrite model, including intermediate links after contraction. Prove complete finite producer coverage and current-slot/generation semantics for the concrete queue. The local rewrite identities and dependency catalogue establish parts of these obligations; they are not a complete implementation-refinement proof. A failed precondition or unfinished repair cannot establish a completed drain's governance postcondition; signed diagnostic completion remains a distinct normal outcome.

For a finite valid V-tree with exact nonnegative importance, current subtree sums and child caches, and the complete repair dispatch of this section, repair has a finite stopping argument. Expand each ternary V-node into a binary node isolating its heaviest child and a binary node joining the other two. The exact weighted path length $F$ of this expansion has finitely many attainable values while entry weights are fixed. Contraction preserves $F$; standard promotion does not raise it; skip promotion after a strict recheck lowers it. At most the initial number $S$ of semi-internal G-nodes can be consumed by legacy promotion. An infinite neutral interval is impossible: choose its shallowest child list changed infinitely often; a neutral promotion followed by contraction at that list would force either a change above it or a strict-decrease skip. Hence a complete queue drains and establishes V-I3, provided each primitive appends only finitely many candidates, each productive return adds at most one residual target, and satisfied/empty pops append none. The ordinary weighted leaf-depth sum is not a descent potential: resolving weights $8,7,6$ under a sibling of weight $5$ can raise it from $47$ to $60$.

For finite nonnegative rounded values, V-K1 and V-KO make every topology decision agree with an exact shadow tree over fixed represented leaves. V-K2 to V-K4 provide current caches, producer coverage and queue ownership. After finitely many external mutations, a drain follows the same finite repair argument and establishes V-I3-K. Refolding rounded scalars without exact-key decisions does not provide this correspondence. A nonminimum newcomer, signed or nonfinite values, and other regimes outside the premises have no stopping theorem here; a heuristic iteration ceiling proves neither completion nor governance.

For $k$ regroupings at heights $h_i$, refold and complete local rechecks add $O(\sum_i h_i)$ arithmetic, cache and candidate work. The initial queue adds its candidate pops; each primitive adds local candidates and any charged ancestor-walk candidates. This count assumes bounded producer enumeration and no uncharged self-replenishment. With $h$ the maximum height and $Q$ initial candidates, this gives $O(Q+kh)$ apart from exact-key fallbacks. A fallback over $L$ leaves costs $O(L+B)$ word operations, with $B$ key words (§6.2.1). Repeated fallback and establishment scans may dominate. This is a finite cost account, not a universal height-only latency bound.

**Queue exhaustion (Q-I1).** A complete drain under the relevant premises empties the queue and establishes governance. A signed diagnostic stop is a normal return retaining pending work, not queue exhaustion; a failed drain or abandoned candidate establishes neither.

## Chapter 12. Contour Simplification

Contour refinement (§10) adds resolution. This chapter specifies the dual operation: how the contour loses resolution, and why this loss is controlled, conservative, and convergent. The mechanism is **eviction** — removal of current non-root terminal contour cells in V-depth priority when maintenance requires a lower node count. The effect is **simplification** — the contour coarsens from its tips inward, absorbing fine-scale energy into coarser cells, preserving exact represented magnitude under exact arithmetic while surrendering spatial detail. Rounded regrouping can change scalar bits.

The chapter is organised in four parts. §§12.1–12.2 establish **measures and targeting**: a node-count measure with a plateau bound, and a design-case analysis of which nodes maintenance reaches first. §§12.3–12.6 specify **the machinery**: terminal eligibility, absorption, current-candidate selection and complete maintenance. §§12.7–12.8 describe **the dynamics**: contraction to a requested target and the distinct effects of removal and depth variation. §§12.9–12.10 establish **correctness and cost**: structural invariant preservation, conditional contraction estimates and semi-internal-chain overhead.

### 12.1 Node-Count Measure and Plateau Bound

The natural measure of the G-Tree's size is its node count:

$$\boxed{A = |G|}$$

where $|G|$ is the number of live G-nodes.

$$\textbf{Lemma 12.1 (Unit Decrease).}\quad \text{Every eviction decreases } |G| \text{ by exactly } 1.$$

**Proof.** Eviction destroys one G-node (§12.5). The root is permanently
exempt, so every eviction removes exactly one non-root node. $\square$

#### 12.1.1 Plateau–Node-Count Bound

$$\textbf{Proposition.}\quad P \leq |G|$$

**Proof.** Every plateau contains at least one contour cell (non-empty by
definition). Each contour cell corresponds to a unique G-node — the
receiver at that position. Distinct plateaus have disjoint contour cells
(P-I1, P-I3). Therefore $P \leq L \leq |G|$ where $L$ is the contour cell
count. (This result also appears in §5.6.6 via the contour-cell argument;
the proof here is restated for self-containment.) $\square$

The admitted ceiling D-I6 gives an immediate corollary:

$$P \leq |G| \leq \mu \leq H$$

No minimum-plateau-width dependence. No loose ratio. The bound is tight on a one-child G-chain: its terminal and each ancestor's missing half have distinct receiver depths, so $P=L=|G|$. A nontrivial connected tree cannot have every node terminal.

**Dynamic direction.** Under pure contraction (sustained decay, no new
splits), $|G|$ decreases by 1 per eviction. The ceiling on $P$ tightens
monotonically and unconditionally. Fewer nodes means fewer possible
plateaus — there is simply less material with which to be complex.

#### 12.1.2 Structural Cost of Deep Nodes

The following is a design observation, not a structural result.

Although every eviction costs exactly 1 node, not all nodes are equal in
their contribution to the G-Tree's structural footprint. A single terminal
at G-depth $d$ requires $d$ ancestor nodes on its root-to-leaf path. If
that terminal is the sole occupant of its branch at depths $> k$, its
removal lets the entire branch retract to depth $k$. The **structural
cost** of deep nodes lies not in their individual count (always 1) but in
the chain of ancestors they force the tree to maintain.

---

### 12.2 Why Maintenance Ranks Current Contour Tips

Budget maintenance removes only non-root terminals, because an internal or semi-internal G-node supports descendants. Among current eligible terminals it chooses greatest V-depth first, with a fixed geometric tie rule. The V-tree ranks competitive significance, but depth is a priority, not an eligibility threshold: even a hot terminal can be removed when the target requires it. A newly terminal parent joins the candidate population immediately. No claim that V-depth strictly orders values, or that the choice minimizes churn, follows.

### 12.3 Eligibility and Stopping

$$\textbf{Eligibility:}\quad \text{terminal}(g)\mathbin{\wedge}g\ne G_{\text{root}}.$$

The root is permanently excluded. Every finite nontrivial G-tree has a non-root terminal, so maintenance cannot be blocked by a depth floor. The current node count, not exhaustion of a snapshot of candidates, determines stopping. Successful completion at target $L$ requires $n\leq L$ and completed structural, aggregate, plateau and governance repair (BM-I1–BM-I2, §7.5). A failed repair or interrupted mutation publishes no ready bound.

A semi-internal G-node is exposed in its uncovered half but is not a removal candidate while its other child survives. On the hot path, observations in the uncovered half can raise the parent's entry and trigger legacy promotion, restoring a child and refining the contour. On the cold path, maintenance can remove the surviving subtree from its terminal tips inward; once the last child is removed, the parent becomes terminal and joins current selection. These paths preserve the distinction between `is_exposed` for routing and `is_evictable` for terminal discovery. Neither path assumes that a frozen ancestor is harmless for the node budget merely because its own storage is constant.

### 12.4 Absorption Semantics

Removing a terminal transfers its represented own value into its G-parent. The parent becomes semi-internal after losing one of two children, or terminal after losing its last child. A surviving child keeps its own detail; the vacated region is represented at the coarser parent. Exact associative arithmetic conserves the represented total, while rounded regrouping can change scalar bits and requires refolding and evidence maintenance.

For example, let a parent cover $[0,4)$ with own value 10 and sum 40. Its terminal children cover $[0,2)$ with own and sum 18 and $[2,4)$ with own and sum 12. Removing the left child changes the parent to own 28, sum 40 and leaves the right child intact; removing the right child next makes the parent terminal with own and sum 40. The plateau projection can double-count thatched regions by design (§5.6.3), so this conservation statement concerns the G-root and corresponding V total, not the sum of plateau rows.

| Query | Before | After left removal | After both removals |
| --- | --- | --- | --- |
| Stored root total on $[0,4)$ | 40 | 40 | 40 |
| Stored left terminal own | 18 | No such terminal | No such terminal |
| Stored right terminal own | 12 | 12 | No such terminal |
| Uniform `range_sum` on $[0,2)$ | $10/2+18=23$ | $28/2=14$ | $40/2=20$ |
| Uniform `range_sum` on $[2,4)$ | $10/2+12=17$ | $28/2+12=26$ | $40/2=20$ |

The two live terminal owns initially sum to thirty; the parent's ten has no retained attribution to either half. Uniform range answers total forty at each state in this exact example but change their spatial allocation. Removing a child discards finer attribution, not represented magnitude. Fresh traffic may raise the parent's importance; it does not ensure restoration of a repeatedly observed missing half (§12.7). Any actual restoration and subsequent refinement face the hardened benchmark of §13.5.

The transfer validates membership and captures receiving and removed values, old adjacency and required identities before commit. It computes the receiving value before overwriting either source. The child’s V-leaf is withdrawn before the parent’s V-entry rises. G withdrawal, unlink and absorption form one primary transfer block: no designated fold counts both old source and replacement. Storage retained solely to unlink a node is not a second live part. The parent’s V-entry is raised in the resulting topology, with current caches and all affected G, V, flag, count and plateau work completed before publication.

For qualifying nonnegative exact values, withdrawal lowers the intermediate total and deposit restores it. That monotonicity can rule out a new off-path violation from the receiving increase, but it does not discharge the removal path. The zero-identity numerical shortcut skips an unchanged numerical update, not topology or bookkeeping. Rounded values retain exact represented-leaf comparison, radius coupling and fresh-fold requirements; conservation of a mathematical reference is not bitwise conservation of a rounded center.

### 12.5 The Removal Operation

A removal first captures context and checks that the selected G-node is a non-root terminal with a matching V-entry. It physically removes the V-leaf and refolds its old path before transferring the G contribution and unlinking the G-node; the receiving entry is then updated in the resulting topology. It refreshes caches and flags, enumerates changed-uncle candidates and updates affected plateaus. Destruction follows once no live link needs the removed slot. The receiving parent was nonterminal when the child was selected, so it is not an eligible removal candidate until the unlink changes its state. Current candidate selection then considers it for a later removal in the same maintenance call.

1. Validate terminal membership, root exclusion and the matching V-entry; capture old adjacency and identities.
2. Compute the receiving value and any required checked arithmetic before overwriting either source; recognize an exact-zero child for the numerical shortcut.
3. Physically remove the child's V-leaf so an intermediate V fold does not count both source and replacement.
4. Refold the removal path and retain its old and new ordering candidates.
5. Transfer the child's G contribution, unlink its G-node and absorb into the parent as one primary block.
6. Account for the V-parent collapse or reparenting caused by removal without discarding pending candidates.
7. Update the parent's V-entry from its independently prepared importance in the resulting topology and refold its receiving path.
8. Refresh structural eligibility, changed-uncle neighborhoods, V caches, G/V folds and count evidence.
9. Rebuild or update affected plateau bases, sums and radius references under their arithmetic policy.
10. Deallocate removed storage only after no live link or candidate needs its identity; attempt the applicable repair before ready publication; signed diagnostic completion can retain pending candidates (§11.1.3).

The ordered transfer can be written more explicitly without prescribing an arena layout:

```text
function remove_terminal(v):
    g ← backing_G_node(v)
    require terminal(g) and g ≠ G_root and matching_entry(g, v)
    p ← parent(g)
    ledger_part ← g.sum; importance_part ← g.importance
    capture p.own, p.importance
    capture old V parent, sibling, grandparent, uncles and candidate identities
    ledger_identity ← ledger_part is a proven realised additive identity
    importance_identity ← importance_part is a proven realised identity for ⊕
    receiving_own ← if ledger_identity then p.own else checked_add(p.own, ledger_part)
    receiving_importance ← if importance_identity then p.importance
                           else checked_aggregate(p.importance, importance_part)
    // In a coherent aliased realisation, compute the common result once (§8.7.2).

    // Withdrawal precedes the receiving increase. The old leaf is no
    // longer a live part of any designated V fold after this point.
    remove_v_leaf(v)  // shrink a ternary parent or collapse a binary one
    refold_removal_path(); retain_changed_old_and_new_candidates()

    // Primary G transfer: unlinking storage is not a second live part.
    withdraw_g_child_part(g)
    unlink_child(p, g)
    p.own ← receiving_own
    refold_g_ancestors()

    if not importance_identity:
        p.importance ← receiving_importance
        publish_parent_v_entry_in_resulting_topology(p)
        refold_receiving_path()
        enqueue_receiving_path_violations()  // self path and off-path nephews

    refresh_exposure_and_terminal_flags(p)
    enqueue_old_and_new_uncles_after_removal()
    refresh_v_caches_and_count_evidence()
    deallocate_unlinked_g_node(g)
    rebuild_affected_plateau_bases_and_sums()
    reconcile_unchanged_affected_plateau_references()
    repair_queued_candidates_before_ready_publication()
```

The two identity branches skip only their own receiving arithmetic and unchanged numerical propagation; withdrawal, unlink, candidate and plateau work remain. In the Absolute configuration, child observations $+2,-2$ give ledger zero and importance four: a parent with ledger and importance ten retains ledger ten but receives importance fourteen. Testing ledger zero for both transfers would lose four. Conversely, zero importance cannot suppress a nonzero ledger transfer. In exact nonnegative importance, withdrawal first lowers the intermediate V total, then deposit restores it; signed arithmetic may require different intermediate headroom.

The importance shortcut requires a realised identity, such as P4's $a\oplus\nu=a$ with removed importance equal to $\nu$; the ledger shortcut independently requires its realised additive identity. P2 alone orders the ground but supplies neither identity. The shortcut therefore saves redundant numerical walks, not a proved factor of total removal work. The child's withdrawal and V-leaf removal can weaken old uncle shields (source 6); a binary V-parent collapse changes the sole survivor and cousins (sources 7 and 9); a ternary-to-binary shrink changes the remaining siblings' children (source 8). The receiving increase can create a self-path violation (sources 1–2). The old and new neighborhoods are captured before deallocation and checked after their current folds are refreshed.

Flag refresh follows the numerical change because the value predicate reads current keys and uncle identities, not `is_exposed` or `is_evictable`. Current flags are nevertheless required before the next candidate selection and at publication. In a binary collapse, the sole survivor is reparented to the old grandparent; if the old parent was the V-root, the survivor becomes the V-root and has no grandparent violation. A ternary parent instead remains with two children. Both cases retain a removal-path walk and their changed uncle neighborhoods; a later repair rechecks queued identities and may discard stale duplicates.

> **Design note (transfer invariant).** Immediately before removal, the parent's exact sum is $p.\text{own}+g.\text{sum}+s.\text{sum}$, where $s$ is the optional surviving sibling. After withdrawal and deposit it is $(p.\text{own}+g.\text{sum})+s.\text{sum}$. These expressions are algebraically equal for exact associative addition. No designated intermediate fold includes both $g.\text{sum}$ as a child part and as part of the new parent own. Rounded carriers refold from current parts, so the final scalar bits can differ. The sequential mutation boundary hides the intermediate transfer from ordinary queries; a concurrent realization would need one lock or transaction covering the parent and removed child, and a complete write-set analysis for concurrent removal.

> **Lemma 12.3 (Collapse Safety).** Assume the former V-parent is governed before removal. If removal destroys a binary V-parent, the surviving sibling is reparented to the old grandparent. Its new uncle set is the same one its former V-parent faced before removal. Under exact nonnegative additive importance, the sibling's key was no greater than the former parent's and the former parent's key was no greater than the strongest old uncle. If the receiving path raises an uncle, that shield only strengthens. The sibling therefore cannot acquire a new max-uncle violation from this reparenting alone. The conclusion does not excuse changed-nephew checks elsewhere, or uncertain rounded comparisons, which remain queued. $\square$

The V-parent may collapse from two children or shrink from three to two. Capture its old adjacency before deallocation. A collapse reparents the surviving child; both cases can change uncle identities and shields. Changed G and V paths are refolded from authoritative current parts before dependent comparisons. Repair after a removal uses the current topology and is not allowed to recreate a G-node during maintenance.

#### 12.5.1 Transfer and Topology Coverage

**Lemma.** Starting with covered pending work, removal preserves coverage by applying §11.12 to both refolded paths, their old/new nephews, reparented nodes and changed child-list owners through two descendant levels. A later drain rechecks these candidates; signed changes and uncertain comparisons receive the same dependency coverage.

**Sketch.** A new violation requires a changed candidate key, uncle key or uncle identity. Outside the catalogue all inputs are unchanged. A 3→2 shrink must check the remaining siblings' children even when the changed parent is the V-root and an ancestor walk has no nephews to visit. A binary collapse must check the surviving node, its children and the former parent's other nephews.

For example, removing four from `[4,[3,1],[1,1]]` and transferring it to the paired unit entry yields `[[3,5],[1,1]]`. The off-path three now exceeds uncle two. Its own key is unchanged, and the receiving increase alone would strengthen shields; the lost uncle four is the cause. The remaining-siblings' children check finds it.

### 12.6 Complete Maintenance Selection

Maintenance repeatedly finds the deepest current eligible terminal, breaking equal-depth ties by the fixed geometric order, removes it and completes the associated repair. It then refreshes candidate ranking and discovery before another selection. A correct optimized candidate structure may replace a full rescan only if it preserves current ranking, validates identities after slot reuse and discovers newly terminal parents. Restoration is suppressed through each removal and trailing repair; skip promotion handles a declined missing-half restoration.

For plain node count, each removal lowers $n$ by one. Starting at $n_{\text{entry}}$, a call that stops as soon as the target is satisfied removes exactly $\max(0,n_{\text{entry}}-L)$ nodes, subject to successful repair. Selection, refolding and repair add work; the count equality is not an $O(\text{excess})$ total-work guarantee. A full rescan can cost $O(|V|)$ per selection, and there is no universal constant latency bound.

### 12.7 Bottom-Up Contraction

A removal can expose its parent as a new terminal; repeated selections therefore can contract a chain toward the root within one maintenance call. Contraction stops at the current target, not at a separate fixed point of a depth sweep. There are no automatic quiescent tides or below-target removals merely because values cooled. A host requesting additional contraction lowers the policy limit; that setting validates a prospective target, performs removal-only maintenance under old committed limits, and publishes the new limits after repair.

An observation or decay that cannot raise count from an already bounded state may perform no removals. A lower policy target can require more removals than an ordinary interval because its starting count belongs to the old target. An interruption leaves degraded ownership and does not complete the request.

**Re-expansion after absorption.** Removal transfers the child's value into the parent's stored benchmark. A semi-internal parent cannot split; only eligible competitive legacy promotion can restore its missing half. Repeated traffic there need not trigger such a promotion: a root entry at V-depth one has no grandparent violation, even while its own value grows. The half may therefore remain coarse indefinitely, with free budget and arbitrarily many observations. There is no separate restoration trigger. Attenuation can change competitive ordering but supplies no restoration guarantee or automatic below-target removal. Every proposed creation still passes admission.

### 12.8 Two Simplifications

Direct node removal reduces logical G-node count by one and can reduce the number of contour cells and plateaus. It also loses spatial detail: the parent represents a vacated region coarsely, while surviving descendants retain their detail. These are distinct effects. Compression of storage or a narrow value representation does not remove a logical node from the budget; arbitrary values along a retained chain cannot be assumed to occupy constant storage.

| Effect | What changes | Mechanism | Visible in |
| --- | --- | --- | --- |
| Direct | Live node count | One terminal is removed and its parent covers the gap | $|G|$ |
| Implicit | Supported depth variation | Repeated removals leave fewer nodes to support fine branches | Plateau count $P$ and depth profile |

> **Lemma 12.2 (Bounded plateau change).** A single terminal removal changes plateau count by $\Delta P\in\lbrace-2,-1,0,+1,+2\rbrace$.
>
> **Proof.** Let the removed cell have receiver depth $d$ and two boundary coordinates $l$ and $r$. Its vacated region becomes covered at parent depth $d-1$. At either boundary the far-side depth $\delta$ is unchanged. If $\delta=d$, an equal-depth join becomes a transition, contributing $+1$; if $\delta=d-1$, a transition disappears, contributing $-1$; otherwise a transition remains, contributing $0$. Each of at most two boundaries contributes one of $-1,0,+1$, giving the stated set. A domain-edge boundary contributes zero because it has no far-side cell. $\square$

| Far-side depth | Transition before | Transition after | Change |
| --- | --- | --- | --- |
| $\delta=d$ | No | Yes | $+1$ |
| $\delta=d-1$ | Yes | No | $-1$ |
| Other | Yes | Yes | $0$ |

The two boundary contributions combine as $(-1,-1)\mapsto-2$, one $-1$ and one zero $\mapsto-1$, opposite signs or two zeros $\mapsto0$, one $+1$ and one zero $\mapsto+1$, and $(+1,+1)\mapsto+2$. This enumeration supplies every possible change without assuming that plateau count decreases per removal.

For an edge-adjacent removal, $\Delta P\in\lbrace-1,0,+1\rbrace$. Both extremes of the interior bound occur. Start with a depth-three run $[0,1),[1,2),[2,3),[3,4)$: removing interior $[1,2)$ makes its parent cover that interval at depth two, splitting one depth-three plateau into three runs (depths 3, 2, 3), so $\Delta P=+2$. Conversely, if $[0,2)$ is semi-internal and covers $[0,1)$ at depth two, its sole child $[1,2)$ is at depth three, and $[2,4)$ is at depth two, the three runs have depths 2, 3, 2. Removing $[1,2)$ makes $[0,2)$ terminal at depth two, joining $[2,4)$ into one run; $\Delta P=-2$.

The structural chain is therefore: each removal lowers $|G|$ by one (Lemma 12.1), and $P\leq|G|$ bounds the capacity for plateau complexity (§12.1.1), while which terminal is removed first depends on current V-depth priority and the fixed geometric tie rule (§12.2). The first two links are unconditional; a correlation between V-depth and geometric depth is workload-dependent. Under diffuse traffic, new creation can offset direct removals, while the depth profile may regularize as extreme branches disappear. No monotone decrease of $P$ follows: the $+2$ case is a constructive counterexample. No tendency toward longer uniform-depth runs is established here without a workload model.

Under sustained diffuse spray, node count can remain roughly steady because admitted creation replaces removed tips. The distribution of depth can still shift: isolated deep branches may be removed while new moderate-depth branches appear. Adjacent ranges with similar activity can then share a depth and form longer plateau runs. This is regularization of a workload's shape, not a theorem that every maintenance call lowers plateau count or that a deepest geometric tip is selected. The plateau bound constrains possible complexity after contraction; the actual trajectory depends on V-rank, creation and incoming observations.

### 12.9 Correctness and Limits

#### 12.9.1 Structural Invariants

Only a non-root terminal is removed. Its parent links and the corresponding V-entry are updated together with required flags, aggregates and plateau bases. At successful publication, G/V correspondence, reachability, current folds and candidate coverage hold. A skipped numerical update for zero absorption does not skip structural work. The root remains and supplies the nonempty-tree basis for sampling when total importance is positive.

**No orphans and exact tiling.** A terminal has no G-children to strand. Before removal the contour covers the domain without overlap or gaps. Its parent covers the vacated half after unlinking; if the parent loses its last child, it covers both halves. Every coordinate therefore remains in exactly one contour cell. The root is never removed, each remaining non-root node retains its parent, and every V-entry continues to back a live G-node. This connectedness and correspondence make sampling structurally safe at the ready boundary, subject to its value preconditions.

#### 12.9.2 Maintenance Termination

BM-I1 guarantees a non-root terminal whenever more than one node remains. Every removal strictly lowers node count, and restoration is suppressed throughout maintenance. If the root-only measure fits the target and each required repair completes, BM-I2 stops after no more than the initial non-root population is removed. This is a successful-return theorem, not a guarantee that every arithmetic or repair attempt succeeds.

#### 12.9.3 Conditional Contraction Estimates

A static candidate policy with ghost-inert zero removals, no external mutations and successful repair can support a separate finite-event argument. It is not the selected maintenance operation and does not prove a height-only work bound for it. Net V-height decrease cannot pay for legacy creation, as the counterexample below shows; a different charge requires a separate definition and proof. Actual refolds, comparisons, selection and repair must be charged separately.

**Counterexample (net height does not charge legacy creation).** Give G-root $G_0$ own one and children A (own one), B (zero), with A's children $A_1$ (one), $A_2$ (zero). The governed V-tree $[[G_0,A_1],[A,[A_2,B]]]$ has height three. Evict $A_1$, depositing its one into A: $[G_0,[A,[A_2,B]]]$ now has A of weight two above uncle one. Legacy promotion yields $[A,[\text{heir},[A_2,B]],G_0]$, with heir zero and height still three. All resulting comparisons hold. Thus even one legacy event need not decrease net height; no constant times net height decrease bounds the event count. This is a static governed-state counterexample, not a reachability claim. A different amortized charge would need its own definition and proof.

##### 12.9.3(G.1) Ghost Numerical Fast Path

A child is numerically inert for the whole transfer only when both captured parts satisfy their respective realised identity tests (§12.5). If only one does, skip only that carrier's receiving update. A coherent single-value realisation can establish both together. Unlinking, V-entry removal, structural candidate coverage, flags, counts and plateau work still complete. Retaining an unchanged value preserves its scalar bits; this supplies neither a conditional contraction estimate nor a constant-time eviction guarantee. Approximate zero is insufficient.

#### 12.9.4 Full Contraction to the Root

With a valid policy target of one, successful maintenance leaves only the root. Without such a request, attenuation or annihilation alone does not force any below-target removal. An all-zero graph can have no governance violations, so zero values by themselves do not establish maximum V-depth, a constant-time contraction or restoration of earlier spatial detail.

### 12.10 Semi-Internal Chain Overhead

A terminal at geometric depth $d$ requires $d+1$ distinct path nodes, regardless of compressed physical representation. At a successful plain-count boundary with target $L$, $d\leq L-1$. Along a chain, earlier frozen values may remain significant even when later traffic moves; V-depth and G-depth need not be monotone together. Maintenance still sees only current terminals and may remove an exposed child before its parent. Retained refinement and churn are separate from the hard ceiling and require workload evidence.

For a full binary G-tree with $C$ contour leaves, at most $C-1$ interior nodes are needed, so total nodes are at most $2C-1$. One-child chains break that leaf-only estimate: each semi-internal ancestor consumes a node while supporting a single live descendant. A single terminal at depth $d$ can therefore be supported by $d+1$ G-nodes even though the contour has one cell at its tip. The node-count admission measure charges every one of them.

| Shape | Contour cells | G-node overhead |
| --- | --- | --- |
| Full balanced binary tree of depth $d$ | $2^d$ | $2^{d+1}-1$, below twice the leaf count |
| Full binary tree with mixed leaf depths | $C$ | At most $2C-1$ nodes |
| Asymmetric tree with one-child chains | $C$ | Can scale with the total supported path lengths rather than $C$ alone |
| One-child chain of length $k$ | One terminal tip plus exposed parent regions | $k+1$ path nodes |

If a V-subtree contains a chain of $k$ additional levels and has sampling weight fraction $w_{\text{subtree}}$, any sample through it pays at most $k$ extra steps. The expected additional path cost is bounded by $\Delta E[\text{cost}]\leq k\thinspace w_{\text{subtree}}$ in the same comparison model. A cold chain often has small weight, but an adversarial V-placement can put a hot entry in that subtree; the bound uses the actual subtree fraction rather than assuming it is small. This sampling statement depends on V-parentage and does not by itself bound G-chain erosion time.

## Chapter 13. Governance: Dual Shielding

This chapter is the formal treatment of the governance mechanisms introduced in §1.5. Where §1.5 gives an intuitive overview, this chapter provides the precise definitions, state-machine semantics, and invariant proofs.

The section is organised in three parts. §§13.1–13.2 define **the protection mechanisms**: the three shields and the concrete state machine they produce. §§13.3–13.4 describe **the operational dynamics**: how observations flow through the dual-tree structure and what each tree contributes. §13.5 states the **long-term premises**: additive benchmark growth and the separate assumptions needed for stronger compounding claims.

---

### 13.1 The Three Shields

The two trees govern each other through three complementary protection mechanisms.

| Direction           | Shield                                                      | What it protects                                                                                                 | Mechanism            |
| ------------------- | ----------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- | -------------------- |
| V-Tree → downward | Current maximum uncle bounds a node | Satisfaction while the keys and links stay fixed; no minimum noise margin | Max-uncle constraint |
| G-Tree → upward | Both G-children intercept direct observations | Parent own is fixed against that traffic, not against transfer or filtering | Observation routing |
| G-Tree → structural | Only unprotected G-nodes (0 children) are eviction-eligible | Protected G-nodes from premature removal — they cannot be evicted while structurally load-bearing                | Dependents check     |

The root exemption (§12.3, §12.5) is not a fourth shield — it is a policy override that prevents the G-root from being destroyed regardless of eligibility. The three shields are mutual protection _mechanisms_; the root exemption is a _boundary condition_ that guarantees V-I0 (the V-Tree always contains at least one entry).

**Without the upward shield (routing interception):** Copying each child's nonnegative accumulation into parent own would make that benchmark grow too. When it also serves as a V-uncle, this can prevent the child from outgrowing it. The G-parent is not necessarily a current V-uncle.

**The downward shield (uncle constraint)** supplies the local satisfaction relation of §6.3. It does not impose a positive dominance margin or prove noise resistance.

**Without the structural shield (unprotected-only eviction):** Evicting an entry could destroy a G-node that supports other contour cells. The contour would tear — creating orphaned cells with no backing G-node. Instead, only unprotected G-nodes (zero children, no dependents) can be evicted. The contour contracts smoothly from the tips inward.

The three shields breathe in counterpoint — a rhythm made concrete by the G-node lifecycle that follows.

---

### 13.2 The G-Node Lifecycle

A G-node breathes through a full cycle. The three shields govern every transition.

```
    ON THE CONTOUR — fully exposed (no dependents)
        │                                                   ┄┄┄► DESTROYED
        │ catalytic split → 2 children created              (evicted: V-deep,
        ▼                                                    unprotected, §§12.3–12.5)
    ABOVE THE CONTOUR (not exposed, has dependents, frozen benchmark)
        │                              ↑
        │ one child evicted            │
        │ (absorb, partially exposed)  │
        ▼                              │
    ON THE CONTOUR — partially exposed (has one dependent)
        │                              │
        ├─── other child evicted ──► ON THE CONTOUR — fully exposed
        │         (absorb,                 (no dependents, cycle restarts
        │          no dependents)           — or selected by maintenance)
        │
        └─── legacy promotion ─────► ABOVE THE CONTOUR
               (entry outgrew              (not exposed, has dependents,
                all uncles)                 frozen benchmark, cycle continues)
```

The dashed exit arrow represents removal when budget maintenance selects a non-root terminal. Its G-node and V-entry are deallocated after transfer and repair. The lifecycle can continue through later observations, but a node need not be cold to be selected when the target requires removal.

**Compound transitions within maintenance.** If both siblings are removed in one maintenance call, their parent passes through Internal → Semi-internal → Terminal. The second state change can make it a new candidate before the call ends; the current-candidate rule (§12.6) therefore cannot rely on a frozen initial vector.

**When children are created** (by refinement): the parent leaves the contour. The upward shield activates — children intercept all observations in the parent's range. The parent's V-entry freezes at its pre-split value. Children join the contour at zero importance and must earn their way up against a fixed bar. The structural shield activates — the parent now has dependents and cannot be evicted.

**When a child is evicted (§12.5, §12.6):** the parent absorbs that child's accumulated value, partially re-joins the contour for the vacated range, and starts receiving observations there again. Its V-entry strengthens under exact nonnegative additive importance; whether it is an uncle of a surviving descendant depends on current V-topology.

**When the parent earns legacy promotion:** the parent's V-entry exceeds all current uncles, possibly after its own growth, an uncle decrease or a topology change. Legacy promotion (§11.6) bequeaths the vacated V-seat to a newly created G-node for the missing half. The parent goes back above the contour. The upward shield reactivates — both children now intercept all traffic. The entry freezes as a benchmark. The cycle continues.

**When both children are evicted (§§12.5–12.6):** the parent absorbs both values, fully re-joins the contour, and has no dependents. It can refine again, or be selected itself if maintenance still needs removal.

The key arrow: a partially exposed node can create its missing child through an eligible promotion, subject to D-I5 and restoration being enabled outside maintenance. This transition need never occur: a root entry at V-depth one has no uncles, regardless of repeated traffic in its missing half (§12.7).

---

### 13.3 The Governance Flow

```
Observation arrives at coordinate x               [G-Tree routes to contour cell]
    → receiver.own and entry update                [configured projection]
    → V-I3 may be violated                         [current key/neighborhood changes]
    → rebalance: promotion                         [V-Tree restructures]
        → if eligible semi-internal: legacy or skip [creation admission applies]
        → else: standard or skip promote           [V-Tree only]

V-Tree identifies eviction candidate               [V-Tree ranks; G-Tree confirms]
    (terminal + not root; V-depth ranks candidates)
    → unprotected entry evicted                    [atomic removal]
    → backing G-node destroyed                     [contour coarsens]
    → parent absorbs value, may join contour       [absorption strengthens parent]
    → changed paths and nephews scheduled          [both transfer/removal neighborhoods]
    → trailing repair suppresses restoration      [no creation in maintenance]
    → parent may lose last dependent               [current candidate]
    → parent may earn legacy promotion later       [contour may regrow outside maintenance]
```

The maintenance path involves both trees: current V-depth ranks candidates, G-terminal status and root exclusion determine eligibility, and G-geometry determines the receiving parent and coarse region. The operating target determines when selection stops. The result is current-value-ordered contraction rather than a depth-gated sweep.

The flow has a natural rhythm. Observations update the ledger. Competitive depth, local thresholds and admission select possible refinement; maintenance selects current eligible terminals until the target is met. Arithmetic or structural failure interrupts publication rather than establishing a ready boundary.

---

### 13.4 The Complementary Questions

The two rankings answer dual questions about the same underlying signal:

|                     | G-Tree (by $g.\text{sum}$)                                            | V-Tree (by $g.\text{importance}$)                                                    |
| ------------------- | --------------------------------------------------------------------- | ------------------------------------------------------------------------------------ |
| **Question**        | Where is activity concentrated **spatially**?                         | Where is importance concentrated — **and at what scale**?                            |
| **Direction** | Subtree containment | Competitive V-topology, independent of G-depth order |
| **Parent vs child** | Parent sum ≥ child sum under exact nonnegative parts | No eventual importance ordering; summable traffic can leave the child below |
| **Root** | Maximum subtree sum under exact nonnegative parts | No age-based minimum claim |
| **Leaves** | No descendants; terminal total equals own under exact coherence | Current importance need not exceed older internal own |

> _Note (Root importance)._ An early freeze does not imply an eventual minimum. A positive root and an untouched zero descendant refute that ordering; a descendant need not confront its G-parent as a V-uncle. Exact common positive scaling preserves all pairwise importance orders; selective scaling need not.

> _Note (Regime dependence of the V-Tree's question)._ Under user-applied attenuation ($\text{att} < 1$, §14.3), the V-Tree's ranking reflects recency — "what matters now." Under user-applied amplification ($\text{att} > 1$) with depth selectivity ($q > 0$), the ranking reflects _reinforced_ fine-scale significance — entries at deeper G-depths grow faster, sharpening the importance landscape. At zero base, positive-exponent parts vanish, while a zero-exponent target root remains; subsequent repair can change V-order (§14.3). Under raw accumulation (the default), the ranking reflects scale-specific historical significance — "what mattered most at each level of refinement." The framing "where is importance concentrated, and at what scale" is regime-independent; the temporal character of the concentration depends on the user's choice of filter.

**G-Tree alone:** spatial queries work, but subtree containment is not the selected importance ordering. Under exact nonnegative parts every parent sum dominates each child sum, irrespective of how much current own each holds.

**V-Tree alone:** governance and proportional sampling work, but "how important is this general area" requires aggregating scattered entries across an unrelated tournament structure. The V-Tree has no spatial awareness.

**Together:** the V-Tree governs and the G-Tree accounts. V-order uses current importance under the selected observation and temporal policy; G-sums fold current subtree ledger parts. Rate and integral are analogies, not a time-derivative identity or an inverse ordering theorem.

**Two concrete projections** make these dual questions queryable. The G-Tree projects to the plateau ordered map (§5.6.7): a spatially-ordered step function of thatched energy — the graph's learned shape. The V-Tree projects to the PEWEI (Progressive Entropic-Wavelet Exposure Image, §§PEWEI M-1–13 below): a V-depth layer sequence — the graph's learned competitive ordering. They order the same dual-tree state differently: a complete image containing every G-region and own value determines the plateau map, while an incomplete prefix need not.

---

### 13.5 Benchmark Compounding

Exact nonnegative absorption changes a fixed node's own by $B_{k+1}=B_k+C_k$, where $C_k\geq0$ is the total transferred in that cycle. Thus own cannot decrease from absorption alone. Exact geometric growth requires the additional hypothesis $C_k=\alpha B_k$ for fixed $\alpha>0$; neither the split gate nor maintenance supplies it. With zero children removed, $C_k=0$ indefinitely. With a fixed positive addition per cycle, growth is linear, not geometric.

A G-parent is not necessarily a child's V-uncle. Re-splitting requires the current threshold, creation-depth and admission gates; it does not intrinsically require overtaking that parent's benchmark. Consequently no quadratic observation lower bound in geometric depth follows. With permissive creation depth and budget, a contracted path can be refined again by threshold-exceeding observations at successive terminals, using total mass proportional to its length. Conversely, restrictive gates can prevent re-expansion altogether.

If one separately assumes $B_d=(d+1)\theta$, then $\sum_{d=0}^{D}B_d=(D+1)(D+2)\theta/2$ is an arithmetic identity, not a theorem about the policy. Multiplying it by a fixed cycle-dependent factor still leaves it quadratic in D. No asserted upper bound under attenuation follows from that hypothetical sequence.

Temporal scaling acts on current stored contributions. Exact uniform factors multiply benchmark and children equally; selective factors can change relative values. Absorption destroys original depth provenance. A later filter scales transferred mass at its current owner's depth. Zero-exponent roots survive detail flush when the target has positive materialized depth; zero-range targets use uniform scaling (§14.3).

**This is the intended resource allocation.** A cell at depth D requires D logical ancestors even if a physical representation compresses its path (§5.7). Admission charges those nodes. Retained refinement, repeated split cost and churn depend on traffic and policy gates; they have no workload-free growth law here.

---


## Chapter 14. Temporal Semantics

The architecture stores accumulated values under the selected carrier's arithmetic. It imposes no
temporal model, runs no automatic decay, and dictates no filter. A user who
wants "what matters now" applies a temporal filter. A user who wants "most
significant ever" does nothing. The architecture adapts to whatever the
numbers say.

This chapter defines the **temporal filter contract** — the invariants any
filter must restore after modifying values (§14.1) — and provides one
**built-in implementation**: the three-parameter log-linear decay function
(§14.3) with its algorithm (§14.4). The built-in function supports
attenuation ($\text{att} < 1$), amplification ($\text{att} > 1$), and
annihilation ($\text{att} = 0$), enabling smoothing, sharpening, selective
boosting, and hard resets of the importance landscape. The contract is the
architecture's concern. The choice of filter — including the choice to
apply none — is the user's concern. The built-in decay is a provided
default with proven composability properties, not a mandatory component.

### 14.1 Temporal Filter Contract

A **temporal filter** is any operation that modifies the importance and
ledger accumulators of one or more G-nodes. The architecture requires that
after the filter completes, the following invariants have been restored:

| Invariant             | Restoration mechanism                                                                                                                                                                |
| --------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| G-I1 (Summation)      | Recompute `g.sum` bottom-up from modified `g.own` values and children's sums                                                                                                         |
| V-I1 (V-Sums) | For bulk decay, refold the entire V tree bottom-up and refresh cache pairs before the complete scan (§14.4) |
| V-I3 (Uncle)          | Detect violations, call `rebalance()`                                                                                                                                                |
| G-I4 (Importance Ref) | Modify importance accumulators in place — do not replace the referenced object. The V-entry holds a reference to `g.importance`; replacing the object breaks the reference silently. |
| V-I7 (Flags)          | If required maintenance removes a node, its structural updates refresh flags                                                                                                                               |
| Plateau map           | Recompute affected plateau sums and basis edges                                                                                                                                      |

V-I6 (`is_exposed`) and V-I6b (`is_evictable`) are unaffected by value
scaling — the filter does not add or remove G-children. More broadly,
`modulate` (§8.8.2) is a pure value operation: it preserves the entire
G-Tree topology, contour structure, and plateau map. No G-node is created,
destroyed, or reparented. Even under annihilation ($\lambda = 0$), all
nodes persist with zeroed accumulators — the contour still tiles the full
domain. If the complete mutation requires budget maintenance, its later removals alter topology and refresh flags as in §12.5. Scaling alone does not.

A filter that modifies values but does not restore these invariants leaves
the structure in a corrupt state. The filter need not restore invariants
incrementally at each node — it may modify all values first and then
restore invariants in a single batch pass. The sequential model (§17.3)
requires that no external operation (query, sample, observation) occur
between the start of the filter and the completion of invariant
restoration.

The architecture provides the incremental machinery — `propagate_v_sums`,
`is_violated`, `rebalance`, budget maintenance and plateau map updates — as
composable building blocks. The filter is responsible for invoking them
in the correct order. §14.4 specifies the complete invocation sequence
for the built-in decay; other filters must follow an equivalent sequence.

> _Note (G-I4 and scaling)._ Stage each logical accumulator's scaled value from its pre-mutation value exactly once. A shared own/importance accumulator receives one write; coherent copies receive the same staged result (§8.6.2). Independent carriers are each scaled from their own pre-mutation value, then every entry is made current with its authoritative importance. Replacing an object without refreshing its entry reference violates G-I4; replacing a value and synchronizing the entry does not. Sequentially scaling two aliases would turn eight into two at factor one half, rather than four.

### 14.2 Uniform Exponential Decay

**IEEE bulk protocol.** The selected finite nonnegative rounded protocol in §6.2.1 and §11.13 is implemented by this chapter’s Phase 3 scan and Phase 4 drain: after every non-no-op bulk decay, refresh all V pairs, update/recount eligibility, perform the key scan and drain. Uniformity, annihilation or an empty native queue never bypasses that protocol. The following exact-arithmetic preservation arguments do not remove this IEEE obligation.

The simplest temporal filter multiplies all accumulators by a constant
factor $\lambda \geq 0$:

- When $\lambda = 0$, values are annihilated (hard reset to zero).
- When $\lambda \in (0, 1)$, values attenuate (decay).
- When $\lambda = 1$, the operation is an identity.
- When $\lambda > 1$, values amplify.

$$g.\text{own} \leftarrow \text{modulate}(g.\text{own},\thinspace \lambda)$$
$$g.\text{importance} \leftarrow \text{modulate}(g.\text{importance},\thinspace \lambda)$$

for every G-node $g$ in the target subtree, with both right-hand sides evaluated from the pre-mutation values and a shared accumulator evaluated and stored only once. The `modulate` operation is
the Temporal scaling capability of §8.8.2 — defined as multiplicative scaling
by a factor, which encompasses annihilation, attenuation, and amplification.
`modulate` is a pure value operation: it scales accumulators but does not
add, remove, or restructure any G-node. After modulation — even at
$\lambda = 0$ — every G-node, contour cell, and plateau boundary remains
in place. The G-Tree's spatial topology is invariant under modulation.
Node removal, if it occurs, is a downstream consequence of eviction
(§12.5), which removes current terminals only when count exceeds the committed target.
For $\lambda = 0$, `modulate(v, 0)` must produce the
zero element of the type ($v \times 0 = \text{zero}_T$); this is a
natural requirement for any type that supports multiplicative scaling.

**G-sum restoration.** After scaling `g.own` at every node, `g.sum` must be
recomputed bottom-up (post-order traversal):

$$g.\text{sum} \leftarrow g.\text{own} + \sum_{c\thinspace \in\thinspace \text{children}(g)} c.\text{sum}$$

Direct scaling of `g.sum` does not in general produce the required fresh fold, even for floating-point values: IEEE rounding is sensitive to grouping, and integer pro-rating truncates. Refold from the stored own and current child sums. The same rule applies at zero attenuation; a coincidentally equal scalar does not replace the currency obligation.

**V-I3-K under uniform IEEE decay.** Exact common scaling preserves key order, but separately rounded represented leaves need not have exact common scale. Finite nonnegative rounded decay therefore stages and validates prospective own/entry values, updates the nonfinite count, refolds all V pairs, scans with the key predicate and drains (§6.2.1 and §11.13). This applies to uniform and selective/subtree decay; identity is a no-op. Built-in zero attenuation returns zero before multiplication even for infinite own, permitting re-entry into finite governance. An actual NaN prospective own is rejected before the staged commit, not treated as an admitted nonfinite leaf.

**V-I3 under uniform scaling (integer types).** Per-entry scaling preserves
ordering: $a \geq b \implies \lfloor a \cdot \lambda \rfloor \geq
\lfloor b \cdot \lambda \rfloor$ (floor is monotone). However, V-I3
compares **structural aggregates**, not individual entries. After integer
truncation, a structural node's recomputed importance $\sum \lfloor
c_i.\text{int} \cdot \lambda \rfloor$ may differ from
$\lfloor (\sum c_i.\text{int}) \cdot \lambda \rfloor$. Two structural
siblings with equal pre-scaling importance may have different post-scaling
importances due to different truncation patterns in their subtrees.

> _Example (attenuation)._ Uncle (structural): 2 entries with importance
> 5 and 4. Aggregate $= 9$. Nephew (structural): 3 entries with importance
> 3, 3, 3. Aggregate $= 9$. V-I3 satisfied: $9 \leq 9$.
> After scaling by $\lambda = 0.7$: Uncle $= \lfloor 3.5 \rfloor +
> \lfloor 2.8 \rfloor = 3 + 2 = 5$. Nephew $= 3 \times \lfloor 2.1
> \rfloor = 3 \times 2 = 6$. Nephew $6 > 5$ uncle. **V-I3 violated.**

> _Example (amplification)._ Uncle (structural): 2 entries with importance
> 10 and 11. Aggregate $= 21$. Nephew (structural): 3 entries with
> importance 7, 7, 7. Aggregate $= 21$. V-I3 satisfied: $21 \leq 21$.
> After scaling by $\lambda = 10/7 \approx 1.43$: Uncle
> $= \lfloor 14.3 \rfloor + \lfloor 15.7 \rfloor = 14 + 15 = 29$.
> Nephew $= 3 \times \lfloor 10.0 \rfloor = 30$. Nephew $30 > 29$ uncle.
> **V-I3 violated.**

For $\lambda = 0$ with integer types: $\lfloor v \cdot 0 \rfloor = 0$ for
all $v$. All entries and aggregates become zero. $0 \leq 0$ everywhere.
**V-I3 trivially preserved.** The truncation issue does not arise at
$\lambda = 0$ — there is nothing to truncate.

**Integer full-tree uniform scaling.** At $\lambda=0$ all entries become zero, so restored folds satisfy governance; at $\lambda=1$ identity creates no new violations. The protocol nevertheless refolds, scans and drains after non-no-op annihilation; identity alone is a no-op that preserves any existing pending work. For other factors, differing truncation patterns can create violations, so preservation cannot be assumed.

**P1 (bounded below) is preserved** when $\lambda \geq 0$: the bottom
element (typically 0) scales to itself ($\lambda \cdot 0 = 0$), remaining
the minimum of the scaled values. This holds for annihilation, attenuation,
and amplification.

**Sampling after annihilation.** Under full-tree uniform $\lambda = 0$, all
standard additive entry importances become zero. The statement concerns zero-ground scaling, not P2 alone. The
V-root's aggregate equals the ground, and sampling (§6.5) returns $\perp$
— the honest answer that zero total importance means no distribution to
sample from. Sampling becomes defined again after a later observation establishes a positive admissible total. Under subtree annihilation, entries outside the targeted subtree retain their importance. Exact proportional sampling draws only from those positive masses until the region re-accumulates; the represented draw law can still return a zero entry through its fallback (§6.5).

**Representability and limits.** Exact multiplication by a fixed factor greater than one makes a positive value diverge; zero does not grow. Rounded or truncated scaling can stall: integer one scaled by 1.1 remains one under truncation. For a minimum positive binary subnormal $\eta$, nearest-even scaling by one half yields zero, while scaling by three quarters can round back to $\eta$. Thus floating attenuation need neither stay positive nor converge to zero under repeated rounding. Exact attenuation tends to zero only for an exponent strictly above zero.

Prospective-value and whole-total checks precede commit under the carrier policy. An unsupported or unrepresentable result refuses there; an admitted infinity is not an exact finite value. Built-in zero attenuation returns zero directly, including from infinite own. It still owes the normal refold, governance and maintenance phases; representable zero alone does not certify their completion.


### 14.3 Three-Parameter Built-In Decay

The built-in decay function extends uniform exponential decay with
depth-selective scaling. It is fully characterised by three parameters:

| Parameter    | Symbol       | Constraint          | Role                                      |
| :----------- | :----------- | :------------------ | :---------------------------------------- |
| Root         | `root`       |                     | Which G-subtree to scale (spatial target) |
| Scale factor | $\text{att}$ | $\text{att}\in[0,+\infty]$; NaN refused | Base scaling factor at the midpoint depth |
| Selectivity  | $q$          | $q \in [0, 1]$      | Depth-selectivity                         |

Positive infinity is admitted as a scale factor: $\infty^0=1$, and $\infty^e=\infty$ for positive e. For zero materialized depth range the factor is att itself. The carrier's prospective-value checks can still refuse the resulting values; parameter admission does not certify their arithmetic.

**Four regimes.** The $\text{att}$ parameter determines the direction of
temporal scaling:

| $\text{att}$ range     | Effect                                          | Use case                                |
| :--------------------- | :---------------------------------------------- | :-------------------------------------- |
| $\text{att} = 0$       | Annihilation — values reset to zero             | Hard reset, detail flush (with $q = 1$) |
| $\text{att} \in (0,1)$ | Attenuation — values shrink                     | Temporal decay: "forget old data"       |
| $\text{att} = 1$       | Identity — no effect (regardless of $q$; §14.4) | No-op; useful as a sentinel             |
| $\text{att} > 1$       | Amplification — values grow                     | Temporal boost, selective sharpening    |

The per-depth scaling factor within the target subtree is:

$$\lambda(d) \mskip 5mu=\mskip 5mu \text{att}^{\thinspace 1 \thinspace+\thinspace q\thinspace \cdot\thinspace (2\thinspace d_{\text{local}}\thinspace/\thinspace D \mskip 5mu-\mskip 5mu 1)}$$

where $d_{\text{local}} = d_{\text{global}} - d_{\text{root}}$ is the depth
relative to the subtree root and $D=\max_{g\text{ in target}}d(g)-d_{\text{root}}$ is the materialized depth range captured before mutation. It is not the remaining coordinate depth $N-d_{\text{root}}$. The following tables use $D>0$; for a single-node target ($D=0$), use $\lambda=\text{att}$ at every q. The exponent is log-linear in local depth:

| Depth within subtree                | Factor             |
| :---------------------------------- | :----------------- |
| Root ($d_{\text{local}} = 0$)       | $\text{att}^{1-q}$ |
| Midpoint ($d_{\text{local}} = D/2$) | $\text{att}$       |
| Deepest ($d_{\text{local}} = D$)    | $\text{att}^{1+q}$ |

At $q = 0$ all subbands scale at the same rate (uniform exponential
scaling, §14.2). At $q > 0$, coarse and fine subbands scale at different
rates. At $q = 1$, the subtree root is unscaled ($\text{att}^0 = 1$) and
the deepest terminals scale at $\text{att}^2$.

**The $0^0$ convention.** When $\text{att} = 0$ and $q = 1$, the subtree
root's exponent is $1 - q = 0$, producing $0^0$. This document adopts
the standard convention $0^0 = 1$ — the subtree root is preserved while
all descendants are annihilated. This convention is consistent with IEEE
754 (`pow(0.0, 0.0) = 1.0`) and with the mathematical limit
$\lim_{x \to 0^+} x^0 = 1$. Implementations that cannot guarantee this
behaviour from their power function must special-case the exponent-zero
branch (see §14.4, `scale_subtree`).

For $\text{att} = 0$ with exponent $> 0$: $0^{(\text{positive})} = 0$ —
the node is annihilated. The exponent $1 + q \cdot (2d_{\text{local}}/D -
1)$ equals zero only when $q = 1$ and $d_{\text{local}} = 0$.
Consequently:

| $\text{att}$ | $q$      | Root factor | All other depths | Character                                             |
| :----------- | :------- | :---------- | :--------------- | :---------------------------------------------------- |
| $0$          | $0$      | $0$         | $0$              | **Hard reset** — entire subtree zeroed                |
| $0$          | $(0, 1)$ | $0$         | $0$              | **Hard reset** — entire subtree zeroed                |
| $0$          | $1$      | $1$         | $0$              | **Detail flush** — root preserved, descendants zeroed |

The detail flush ($\text{att} = 0$, $q = 1$) is a structurally significant
operation: it preserves the subtree root's coarse-scale energy ($g.\text{own}$
and $g.\text{importance}$ unchanged) while zeroing all confirmed fine-scale
structure. The tree retains its spatial topology — all G-nodes, children,
and V-entries persist — but every descendant's accumulator is reset. Future
observations must re-earn every refinement from scratch against the
preserved coarse baseline. Required maintenance may remove nodes if repair leaves count above the current target; a host may separately lower the policy limit to request more contraction. Detail flush alone does not strip the subtree to its root.

**Depth-selective regimes.** The combination of $\text{att}$ and $q$
produces qualitatively different operations:

| $\text{att}$ | $q$ | Root factor  | Deepest factor | Character                                            |
| :----------- | :-- | :----------- | :------------- | :--------------------------------------------------- |
| $0$          | $0$ | $0$          | $0$            | Hard reset                                           |
| $0$          | $1$ | $1$          | $0$            | Detail flush — root preserved, descendants zeroed    |
| $< 1$        | $0$ | $\text{att}$ | $\text{att}$   | Uniform decay                                        |
| $< 1$        | $1$ | $1$          | $\text{att}^2$ | Smoothing — fine detail fades, coarse persists       |
| $> 1$        | $0$ | $\text{att}$ | $\text{att}$   | Uniform boost                                        |
| $> 1$        | $1$ | $1$          | $\text{att}^2$ | Sharpening — fine detail amplified, coarse untouched |

**No mixing within a single call.** The exponent $1 + q \cdot
(2d_{\text{local}}/D - 1)$ ranges over $[1 - q,\mskip 5mu 1 + q] \subseteq [0, 2]$
for $q \in [0, 1]$. Since the exponent is always non-negative:

- $\text{att} = 0$: all $\lambda(d) \in \lbrace 0, 1\rbrace$ — annihilation (with
  at most one preserved node when $q = 1$).
- $\text{att} \in (0, 1)$: all $\lambda(d) = \text{att}^{(\text{non-negative})}
  \in (0, 1]$ — pure attenuation across the subtree.
- $\text{att} > 1$: all $\lambda(d) = \text{att}^{(\text{non-negative})}
  \in [1, \infty)$ — pure amplification across the subtree.

No node is attenuated while another is amplified within the same call. This
separation enables the direction-dependent violation analysis in the
invariant restoration summary below.

When the target subtree is a single node ($D = 0$), the depth-selectivity
term is undefined. The convention is $\lambda = \text{att}$ (the midpoint
rate) — uniform scaling of the sole node. For $\text{att} = 0$, $D = 0$:
the sole node is annihilated.

**Q-invariance of the exact profile.** On fixed nodes and fixed exponents $e_d=1+q(2d/D-1)$, positive finite bases satisfy $a^{e_d}b^{e_d}=(ab)^{e_d}$ and $(a^{e_d})^k=(a^k)^{e_d}$. The case D=0 uses exponent one. This identity holds for any fixed exponent profile, not uniquely the affine one. At base zero, positive exponents annihilate while exponent zero preserves the value under the convention $0^0=1$.

This is not composition of complete public mutations. Repair, absorption or removal can change current owners and the materialized D before the next call. Even with fixed geometry, rounded multiplications and integer truncations need not compose. For integer own two and factor $3/4$, two truncating ticks give zero, whereas a single tick at $9/16$ gives one. Floating multiplication also rounds; no exact floating composition theorem is claimed. Exact idempotence of zeroing values does not imply idempotence of the whole repair/maintenance operation.


**Subtree targeting.** The G walk changes own/importance values only inside the targeted spatial subtree. Its V entries can be scattered throughout V because G and V parentage are independent. Bulk decay then refolds and scans the entire V tree, including unaffected outside entries whose uncle predicates may change, and drains. Outside represented leaves retain their values, but repair may change their V positions; targeting does not make the governance work path-local.

**Carrier preservation.** Temporal modulation must preserve the carrier:
$\text{modulate}(i, \lambda) \in I$ for all $i \in I$. Under the standard
configuration, multiplicative scaling by $\lambda \in [0, 1]$ preserves
$\mathbb{R}_{\geq 0}$. Under the signed configuration, any real $\lambda$
preserves $\mathbb{R}$. If modulation is applied to a value at $\bot$,
the result should be $\bot$ (scaling zero by anything gives zero). When P4
holds, this is consistent with the ghost eviction fast path (§12.9.3(G.1)):
a ghost whose importance remains $\nu$ after modulation is still inert
under absorption.

> _Note (absorbed energy and depth-selective scaling)._ The `scale_subtree`
> function applies $\lambda(d)$ to `g.own` based on the node's _current_
> G-depth. For semi-internal nodes, `g.own` includes energy absorbed from
> evicted children (§12.5 Step 5) — energy that originally accumulated at
> a deeper G-depth. With $q > 0$, this absorbed energy is scaled at the
> parent's shallower depth (milder factor under attenuation, weaker
> amplification under boost) rather than its original deeper depth. This
> is an inherent consequence of absorption destroying depth context — once
> energy is folded into the parent, its original depth is lost. Under
> attenuation with $q > 0$, absorbed benchmarks are stickier (decay less
> than they "would have" at their original depth). Under amplification
> with $q > 0$, they are less responsive (amplify less than they "would
> have"). Under annihilation ($\text{att} = 0$) with $q < 1$, the issue
> does not arise — all nodes are zeroed regardless of depth. Under detail
> flush ($\text{att} = 0$, $q = 1$), only the subtree root is preserved;
> semi-internal nodes at deeper depths are zeroed, so the absorbed-energy
> bias affects only the root node's accumulator. For the noise-floor
> interpretation (§PEWEI M-6), this means the baseline is biased relative to
> what depth-proportional scaling would produce. The bias is conservative
> in both directions: under attenuation, baselines persist longer; under
> amplification, baselines grow more slowly than the fine-scale detail
> they calibrate.

**Non-uniform scaling and V-I3.** For $q > 0$, the per-depth scaling factor
varies with G-depth. Since V-Tree siblings and uncle–nephew pairs may back
G-nodes at different G-depths, they receive different scaling factors. The
uniform-scaling V-I3 preservation argument (§14.2) does not apply. The
direction of scaling determines which class of violations can arise:

> _Example (attenuation, $q > 0$)._ Uncle backs a G-node at G-depth 5:
> importance 80, strong depth-selective attenuation. Nephew backs a G-node
> at G-depth 2: importance 70, mild attenuation. Before decay:
> $70 \leq 80$, V-I3 satisfied. After decay: uncle $\to 56$,
> nephew $\to 63$. Now $63 > 56$: **V-I3 violated.** The uncle weakened
> more than the nephew because the uncle sits at a deeper G-depth with a
> stronger attenuation factor.

> _Example (amplification, $q > 0$)._ Entry backs a G-node at G-depth 5:
> importance 40, strong depth-selective amplification. Uncle backs a G-node
> at G-depth 1: importance 50, mild amplification. Before boost:
> $40 \leq 50$, V-I3 satisfied. After boost: entry $\to 72$,
> uncle $\to 55$. Now $72 > 55$: **V-I3 violated.** The entry amplified
> more than the uncle because the entry sits at a deeper G-depth with a
> stronger amplification factor.

> _Example (detail flush, subtree)._ Before: uncle inside subtree with
> importance 80. Nephew outside subtree with importance 70.
> $70 \leq 80$, V-I3 satisfied. After detail flush: uncle $\to 0$.
> $70 > 0$: **V-I3 violated.** Annihilation is the extreme case of
> attenuation-induced uncle weakening.

**Invariant restoration summary.** Both uniform and selective decay paths refold the V tree, scan the whole tree and drain after every non-no-op decay. The selected IEEE branch follows §14.2 with count maintenance and the applicable governance predicate; the finite nonnegative rounded regime uses V-I3-K. The table distinguishes mathematical preservation from the restoration work actually required by this protocol.

| Configuration | Governance status | Restoration |
| --- | --- | --- |
| Identity ($\text{att}=1$) | No mutation | No-op; preserve existing state and pending work |
| Float, $q=0$, full-tree, nonidentity | Separate rounding need not preserve exact key order | Bulk refold, applicable full scan and drain |
| Integer full-tree annihilation, every entry actually zero | V-I3 holds trivially after folds are restored | Full refold, scan and drain; no special skip |
| Detail flush, subtree annihilation and all other non-no-op configurations | Violations possible | Full refold, applicable scan and drain |

> _Note (annihilation and detail flush)._ The all-zero preservation argument for full-tree annihilation applies only when every entry becomes zero. With $\text{att}=0$, $q=1$ and positive depth range, detail flush preserves the targeted G-root own while zeroing descendants. That G-node's V entry may lie below V-depth 1 and have uncles: zeroing its uncles can violate governance even for a full-tree flush. Subtree annihilation can also weaken uncles of unaffected nephews. Neither case permits a skip; $0\leq0$ proves only the all-zero case, and the protocol still scans and drains that case.

_Dependency analysis for violation detection:_

The full scan used in Phase 3 covers both self and nephew violations. The following distinctions explain why an affected-entry ancestor walk alone would be insufficient; they do not authorize replacing the bulk scan or skipping the drain.

Under **amplification** ($\text{att} > 1$) with non-negative importance
(P1 holds), every affected entry's importance is non-decreased ($\lambda \geq
1$ and $v.\text{int} \geq 0$ imply $\lambda \cdot v.\text{int} \geq
v.\text{int}$). Every structural aggregate on affected V-ancestor paths
is also non-decreased (sums of non-decreased terms). An uncle whose
importance increased or stayed the same cannot cause a nephew violation —
a stronger uncle makes V-I3 _easier_ to satisfy, not harder. The only
violation source is an entry growing past its uncle — a **self-violation**,
caught by the standard ancestor walk.

Under **attenuation or annihilation** ($\text{att} < 1$ or $\text{att} = 0$)
with subtree targeting, affected entries' importances decrease (or reach
zero). An affected entry that serves as uncle to a node _outside_ the
targeted G-subtree may weaken below that node's importance, creating a
**nephew violation**. The outside nephew is not on any affected entry's
ancestor walk path; the standard self-violation walk does not visit it.

Under **full-tree scaling** (any direction, any type), every entry is
affected and walked. The self-violation walk from each entry checks
`is_violated` at that entry's position, catching any violation regardless
of whether it was caused by the entry itself growing (amplification) or
its uncle weakening (attenuation). Nephew violations are subsumed by the
universal coverage of the self-walk.

Under **signed importance** with amplification, negative
importance values become more negative — effectively _decreasing_ — which
can weaken uncles even under amplification. Nephew checks are required for
subtree scaling in this configuration.

| Scope | Direction | Nonnegative float | Signed float | Nonnegative integer |
| :-------- | :---------------------- | :---------------- | :------------------------- | :---------------- |
| Full-tree | Any                     | Self-checks only  | Self-checks only           | Self-checks only  |
| Subtree   | $\text{att} > 1$        | Self-checks only  | **Nephew checks required** | Self-checks only  |
| Subtree   | $\text{att} \in (0, 1)$ | **Nephew checks** | **Nephew checks required** | **Nephew checks** |
| Subtree   | $\text{att} = 0$        | **Nephew checks** | **Nephew checks required** | **Nephew checks** |

Signed integers require the same nephew coverage as signed floats: doubling an inside uncle from minus one to minus two weakens its shield against an unchanged outside nephew of minus one. The final column therefore applies only to nonnegative integers.

> _Note (integer subtree amplification)._ Under non-negative integer
> arithmetic with $\lambda \geq 1$, each entry's importance satisfies
> $\lfloor v.\text{int} \cdot \lambda \rfloor \geq v.\text{int}$ (since
> $v.\text{int} \cdot \lambda \geq v.\text{int}$ for $v.\text{int} \geq 0$
> and $\lambda \geq 1$). Structural aggregates — sums of non-decreased
> values — are non-decreased. Inside uncles cannot weaken. Nephew
> violations from outside nephews are impossible. Self-checks suffice,
> matching the float P1-holds case. Integer truncation can still cause
> **self-violations** (different truncation patterns across same-level
> entries), which the self-walk catches.

> _Note (subtree annihilation coverage)._ Zeroed entries do not imply that the surrounding V topology is governed: nonzero outside nephews can lose their strong inside uncles. Phase 3’s complete applicable scan (§14.4) detects these boundary violations without a separate nephew-check loop. After full-tree annihilation with all entries actually zero there are no such violations, but the scan and drain still run.

### 14.4 The Decay Algorithm

Decay is a bulk value mutation. It stages affected own and importance values once, validates each value and the prospective whole totals under the applicable carrier premises, then commits. A subtree total alone cannot prove that the whole graph's total is representable. A detectable refusal before the first commit write leaves ready ownership unchanged; interruption after arming leaves degraded ownership (§17.4).

After storing values, decay refolds G and V aggregates from authoritative parts, refreshes packed caches and numerical evidence, and rebuilds affected plateau sums from their current bases where incremental equivalence is unproved. It enumerates changed candidates, scans when the governance policy requires a complete establishment pass, and drains repair to completion. The restoration rule outside maintenance remains subject to structural and admission preconditions. Under finite nonnegative rounded governance, comparisons use represented-leaf keys and current certificates (§6.2.1); uncertainty remains scheduled.

The G-value phase has a post-order form. The identity factor returns before arming or changing values. The $D=0$ branch makes a single-node target uniform, and the explicit zero-base branch gives $0^0=1$ its stated convention (§14.3):

```text
function decay_values(root, att, q):
    if att = 1: return unchanged
    D ← maximum materialized G-depth in target − root.depth
    old_root_sum ← root.sum
    scale_subtree(root, att, q, D, root.depth)
    refold every G ancestor above root from its current own and child sums
    return old_root_sum, root.sum

function scale_subtree(g, att, q, D, d_root):
    if g.left exists:  scale_subtree(g.left, att, q, D, d_root)
    if g.right exists: scale_subtree(g.right, att, q, D, d_root)
    d_local ← g.depth − d_root
    if D = 0: λ ← att
    else:
        exponent ← 1 + q × (2 × d_local / D − 1)
        if att = 0 and exponent = 0: λ ← 1
        else if att = 0: λ ← 0
        else: λ ← att ^ exponent
    if own and importance have the same realised scaling law and old value:
        scaled ← modulate(old own, λ)  // evaluate once during staging
        commit scaled to own and its coherent importance representation
    else:
        commit staged modulate(old own, λ), staged modulate(old importance, λ)
    make the V-entry current with the committed importance
    g.sum ← fold(g.own, current child sums)
```

Post-order traversal makes each child sum current before its parent's fold. The targeted subtree is coherent after this phase, while G ancestors above it can still hold stale sums. A separate ancestor refold restores G-I1 globally; a full-tree target has no such ancestors. This transient window admits no external query under the mutation boundary (§17.4). Under annihilation, the difference can be as large as the entire old subtree total. V folds, caches, plateau sums and candidate coverage remain pending until the later bulk phases complete. The cost of the G pass is proportional to the targeted subtree, plus the ancestor path; the complete mutation also pays for global V work, selection and repair.

For references to the bulk sequence, **Phase 1** is the post-order G value pass, **Phase 2** the G-ancestor refold, **Phase 3** the complete V refold, cache refresh and applicable candidate scan, and **Phase 4** the drain. **Phase 5** is required budget maintenance against the committed target; **Phase 6** rebuilds remaining affected plateau aggregates before ready publication. The selected sequence has no separate depth-gate phase or independent below-target sweep. The phase names identify obligations, not permission to expose intermediate states.

The mutation then completes required budget maintenance against the committed derived soft limit (§§7.4–7.5, §12.6). Decay itself does not create nodes by scaling, but repair outside maintenance may restore a missing half. Maintenance suppresses further restoration through its trailing repair. A decay that starts bounded and does not increase node count can have no removal work. Altering relative values or zeroing a region does not trigger below-target contraction; a host seeking further contraction lowers the policy limit.

**OPEN-DECAY-COMPOSITION — Resolved.** Decay completes every required maintenance removal and associated repair before successful ready publication. It runs no independent below-target sweep. A host policy-limit request is a separate mutation with its own staged publication boundary.

The value refold, comparison and candidate scan, plateau rebuild, selection, removals and repair have separate costs. A full G/V refold is linear in live nodes before numerical fallback; a key scan costs its chosen exact-summation work; a plateau rebuild costs the basis elements visited. Maintenance removes no more than the initial non-root population, but candidate discovery and each repair add work. No universal $O(h_V)$ or constant latency bound follows.

At a successful boundary, G sums, V intensities and caches, flags and plateau bases are current, and a present soft limit is met. Governance and queue emptiness additionally require a completed drain in the applicable nonnegative regime; signed diagnostic completion can retain pending candidates (§11.1.3). An arithmetic failure after commit or unwind interrupts ownership. Existing own-value changes are not rolled back by interruption.

### 14.5 The G-V Graph as a Spatiotemporal Filter Bank

When decay is applied, the G-V Graph's state can be understood as a
three-stage spatiotemporal filter bank:

1. **Analysis.** The G-Tree's depth structure defines spatial subbands:
   each receiver depth level corresponds to a spatial resolution.
   Observations route to individual cells via `route_to_receiver` (§5.2);
   G-sum propagation (§8.3.4) accounts for each observation at every coarser
   scale.

2. **Processing.** The V-Tree ranks entries within and across subbands by
   competitive importance. Temporal scaling adjusts subbands at
   depth-dependent rates (§14.3): under attenuation ($\text{att} < 1$),
   selected depth bands are suppressed, without identifying coldness; a hot fine band can decay faster than a cold coarse band. Under
   amplification ($\text{att} > 1$) with $q > 0$, fine-scale subbands are
   selectively boosted relative to coarse (sharpening); under annihilation
   ($\text{att} = 0$), subbands are hard-reset, and the detail flush
   variant ($q = 1$) selectively zeroes fine-scale structure while
   preserving the coarsest approximation. Together they implement a
   time-varying gain schedule per subband.

3. **Synthesis.** PEWEI reconstruction (§§PEWEI M-9–10 below) reassembles the filtered subbands into a spatial intensity function, producing the system's output at the caller's chosen resolution.

### 14.6 Sliding Window

An alternative to exponential decay is a **sliding window** that subtracts
expired observations from accumulators, maintaining a running total over
the most recent $W$ time units. The sliding window interacts non-trivially
with the architecture. This section enumerates the challenges; a complete
specification is out of scope.

**Per-observation storage.** The window requires a time-ordered log of
observations $(x, \Delta, t)$. When an observation expires at time $t + W$,
its contribution must be reversed. Storage cost: $O(W \times R)$ where $R$
is the observation rate.

**Capability requirement.** Subtracting expired observations requires the
Subtraction capability on $T$ (§8.8.2). Integer types without general
subtraction (e.g., saturating unsigned integers) cannot support sliding
window decay.

**Routing expired observations.** Reversal must debit the current owner of the old contribution, not necessarily today's receiver at x. Observe five at a root and split it; the contribution remains in the root own while the new child starts at zero. Sending minus five to that child corrupts the per-owner ledger and can create a negative own. Coordinates and timestamps alone do not identify the correct debit after absorption or other transfers.


**Evicted-node absorption chains.** If the original receiver has been
evicted since the observation, its value was absorbed by an ancestor
(§12.5). The expired observation's contribution now resides in the
absorbing ancestor's `own` — which may itself be frozen (if the ancestor
split again after absorbing). Reversing the contribution requires tracking
which ancestor currently holds each observation's energy. This bookkeeping
is non-trivial and application-specific; the architecture does not provide
it.

**Importance invertibility.** Under the standard configuration (identity
projection), aggregation is addition; reversal is subtraction. Under
absolute projection, $\pi(i,\Delta)=i+\lvert\Delta\rvert$, so aggregation is
$\text{current} + |\Delta|$; reversal requires subtracting the original
$|\Delta|$ (not $|\Delta|$ of the current value), so the original absolute
increment must be stored alongside the observation in the log.

**V-I3 violations.** Subtracting expired observations is non-uniform — each
node loses a different expired delta. V-I3 violations are expected and
require trailing `rebalance()`.

**Interaction with frozen entries.** An internal node's frozen `own` may
include observations that are now expiring. Subtracting them weakens the
frozen benchmark, potentially allowing children to outgrow the weakened
uncle and triggering competitive promotion. This is correct behavior: the
benchmark should soften as the evidence that created it ages out.

> _Alternative._ Exponential forgetting is a different temporal measure from a hard window. A half-life W leaves one quarter of a contribution at age 2W, where a W-window leaves zero; shrinking the tick interval does not remove that difference. A spatial hard reset also erases recent contributions in that region, so it is not age-selective expiry. Exact windows need provenance/reversal semantics and storage beyond this structure's present contract.


### 14.7 No Filter

Raw accumulation retains lifetime importance at each scale. Frozen benchmarks can harden, so later re-expansion may require stronger traffic. The budget policy still performs required maintenance when count exceeds its current target; the host can request further contraction by lowering the policy limit. Neither raw accumulation nor absence of decay creates automatic below-target tides.

Uniform amplification can make the split threshold easier to cross relative to stored values, while depth-selective amplification can sharpen fine-scale importance. The prospective-total check refuses unrepresentable authoritative results before commit under the applicable carrier premises. Admission bounds G-node count when an effective hard limit is present; it does not bound value magnitude. A host chooses attenuation, amplification or their combination for its temporal semantics.

Annihilation can zero a region without changing its topology by the scaling operation itself. A complete public mutation may still remove nodes if required maintenance follows repair. Zeroing alone does not lower a policy target, force maximum V-depth or guarantee contraction to the root. Detail flush retains a coarse baseline while zeroing finer values; retained refinement must be earned again through later observations, subject to creation admission and maintenance.

---

## Chapter 15. Initialization

Initialization builds one G-root covering the complete dyadic domain, one corresponding V-entry serving as V-root, an empty violation queue and one plateau whose sole basis element is the root. Both trees begin in a coherent, ready state. The V-root may later become structural and can become an entry again if structural removal contracts it to one entry.

### 15.1 Construction-Time Validation

The host supplies a representable coordinate domain, a threshold strictly above neutral importance, an independent nonnegative creation-depth policy, and optional explicit hard-limit and policy-limit inputs. Each value is validated before installation. Cross-parameter validation computes the effective hard limit, its source and derived soft limit (§7.4), checks the reserve relation, and verifies that the initial root fits every present limit. An explicit hard limit must be at least three, and a policy limit at least one. If policy alone supplies the ceiling, the exact derived value $2Q+1$ must be representable and addressable; it is not silently clamped.

An oversized explicit request may be reduced only with a visible construction result that names the effective ceiling and limiting capacity. Capacity checks cover G slots, up to $2n-1$ V nodes in a coherent tree, live-count representation and temporary primitive peaks. These are addressability guarantees, not reservations of physical memory. The split threshold rejects zero, negative and unordered values; a represented positive infinity is a valid threshold that no finite importance can cross. No eviction-depth, buffer or hysteresis relation is validated.

For floating coordinates, the ordered plateau map uses the coordinate's total order and all entry points reject NaN. Domain and midpoint representability remain independent conditions (§3). A degraded archive's recorded fields are not a constructed ready configuration.

### 15.2 Construction

```
validate geometry, value parameters and creation policy
validate optional E and Q; derive H, source and L
root ← terminal G-node covering the domain, own = sum = 0, importance = ν
entry ← V-entry backing root, with current exposure and terminal flags
root.entry ← entry; V_root ← entry; G_root ← root
node_count ← 1; violation_queue ← empty
plateaus ← one basis {root}, depth 0, sum 0, full-domain run
publish ready graph and its committed limit state
```

The root is exempt from budget removal although its terminal flag reflects zero dependents. Its V-entry is the only V-node, so the uncle relation is vacuous. The first eligible bootstrap split creates two G-children and corresponding V structure, subject to creation admission at every structural peak. Construction establishes $n=1\leq L$ whenever an operating target is present and $n\leq H$ whenever a ceiling is present.

The V-entry's `int` denotes the root importance through the reference semantics of §4.2, not an independently chosen observation. The value space and projection are fixed construction parameters; changing either after observations would invalidate the relationship between stored ledger values and importance. The sole plateau begins at depth zero with a full-domain run and root basis, and the violation queue is empty. The V-root begins as an entry and may become structural on a split; structural contraction can later restore a single-entry root.

### 15.3 Invariant Verification

The root's dyadic span and empty child set satisfy G-shape and geometric invariants. Its own and sum are zero, its V-entry backs it uniquely, and the V-root has no structural children or uncle violations. Exposure and terminal flags agree with the root. The empty queue has no in-flight candidate. The one full-domain plateau tiles the domain, has a minimal one-node basis and has no overlapping thatch. Thus the usable-graph requirements of §17.4 hold at publication.

No creation has occurred, so D-I1 and D-I5 hold; D-I4 follows from validated threshold and creation depth. D-I6 holds at the initial committed effective ceiling by M3 and LM-I1. Retired D-I2 and D-I3 impose no initialization condition. A present plain-count soft target is at least one; if neither limit input is present, no budget ceiling or maintenance target is claimed.

The checks can be read individually. G-I1 holds because root own, sum and child sum are zero; G-I2 has fanout zero; G-I3 has the full dyadic domain; G-I4 relates the only V-entry to root importance. V-I0 holds with one entry; V-I1 and V-I2 are vacuous without structural V-nodes; V-I3 has no grandparent or uncles; V-I4 and V-I5 hold by the unique leaf backing; V-I6 and V-I6b match the exposed terminal root; V-I7 is vacuous without structural nodes. P-I1 holds with one full-domain step and root tile; P-I2 has one maximal basis element; P-I3 has no second tile to overlap; P-I4 has no thatch; P-I5 has thatch depth one. The node counter is one, the semi-internal count is zero, and no queued violation exists.

| Invariant | Initial witness |
| --- | --- |
| G-I1 | $root.sum=root.own+0=0$ |
| G-I2 and G-I3 | Zero children; the full domain is one dyadic cell |
| G-I4 | The sole V-entry refers to root importance |
| V-I0 and V-I5 | One V-entry exists and is a leaf |
| V-I1 and V-I2 | No structural V-node needs a sum or branching check |
| V-I3 | The V-root has no grandparent or uncles |
| V-I4 | One entry backs exactly one G-node and conversely |
| V-I6 and V-I6b | The root is exposed and has no dependents, while its root identity still excludes removal |
| V-I7 | There is no structural V-node to carry a subtree flag |
| P-I1 and P-I2 | One full-domain depth-zero run has root as its sole minimal basis |
| P-I3 and P-I4 | No second tile overlaps and no thatch exists |
| P-I5 | The only plateau contributes thatch depth one, within its depth-zero bound |
| Counters and queue | One G-node, zero semi-internal nodes, no pending candidate |

The hard ceiling counts G-nodes under the worked node-count measure, not both arenas' nodes. V-structural nodes are separately addressability-checked; a coherent V-tree with $n$ entries has at most $n-1$ structural nodes, so up to $2n-1$ V-nodes may need addresses. The first split allocates V structure as well as G children; its G admission and arena capacity checks serve different obligations.

### 15.4 Initial State Properties

The root receives every valid coordinate until a split. Its importance starts at the configured neutral value. A threshold above that value requires an observation before threshold eligibility can authorize bootstrap refinement. Sampling from a single entry follows the value space's sampling preconditions: a zero total supplies no proportional distribution, while a nonzero admissible total returns the root's region. A plateau floor-key query returns the sole plateau.

For the exact nonnegative zero-ground recipe of §6.5, the initial zero total has no distribution. A positive biased initial mass instead defines a distribution on pre-observational state, if a sampler for that model is supplied. P1 or P2 alone does not establish either sampling rule.

Maintenance cannot remove the root. With $H=3$, a transient split is admissible but the derived target is one, so successful maintenance removes both new terminal children and retains only the root at the boundary. With a larger target, eligible detail may persist. In either case, the V-root's structural form can later contract back to an entry; no permanent structural-root promise is made.

## Chapter 16. Worked Example

### 16.1 Configuration and Setup

> _Configuration._ This example uses the **standard configuration**:
> $\mathcal{V} = (\mathbb{R}_{\geq 0},\mskip 5mu +,\mskip 5mu 0,\mskip 5mu \leq)$ with identity
> projection $\pi(i,\Delta)=i+\Delta$. All properties P0–P5 hold. Ground
> is zero, aggregation is ordinary addition, and importance equals the
> raw observation value. Feature annotations [P$k$] mark the enabling
> property when a feature is invoked.

**Parameters.** $N=3$, domain $[0,8)$, split threshold $\theta=5$, independent creation gate $D_{\text{create}}=3$, explicit hard limit $E=15$, and policy limit $Q=7$. Thus the effective ceiling is $H=15$ with source Explicit, and the soft limit is $L=\min(\lfloor(15-1)/2\rfloor,7)=7$. The reserve relation is $2L+1=15=H$.

---

### 16.2 Initialization

Single G-node covering $[0, 8)$, entry with importance 0, fully exposed,
serving as V-root.

```
G-Tree:  [0,8) sum=0, own=0      V-Tree:  root.entry(0, exposed=true)
```

---

### 16.3 Observation Phase

#### 16.3.1 Overview

Three observations exercise three distinct architectural mechanisms:

| Step | Observation    | Mechanism exercised                                |
| ---- | -------------- | -------------------------------------------------- |
| 1    | observe(3, 10) | Bootstrap split (§10.3)                            |
| 2    | observe(3, 15) | Catalytic split + competitive promotion            |
| 3    | observe(6, 8)  | Uncle shield — significant injection, no violation |

**Contour trajectory:**

| Step   | Event                | Contour state                                      | $P$ |
| ------ | -------------------- | -------------------------------------------------- | --- |
| Init   | —                    | 1 plateau, depth 0: `[0,8)`                        | 1   |
| Step 1 | Bootstrap split      | 1 plateau, depth 1: `[0,4) [4,8)`                  | 1   |
| Step 2 | Catalytic split of L | 2 plateaus: depth 2 `[0,2) [2,4)`, depth 1 `[4,8)` | 2   |
| Step 3 | Catalytic split of R | 1 plateau, depth 2: `[0,2) [2,4) [4,6) [6,8)`      | 1   |

---

#### 16.3.2 observe(3, 10) — Bootstrap Split

**Route:** G-root is terminal. Receiver $= [0, 8)$.

**Accumulate:** $[0,8).\text{own} = 10$. $\text{root.entry.int} = 10$.

**G-propagation:** $[0,8).\text{sum} = 10$.

**Split check:** $10 > \theta = 5$, range $8 > 1$, entry is V-root.
**Bootstrap split** (§10.3).

**Resulting V-Tree neighbourhood:**

```
SR (2-node, int=10)
├── root.entry (int=10, exposed=F) ← FROZEN
└── cs (2-node, int=0)
    ├── L.entry (int=0, exposed=T) [0,4)
    └── R.entry (int=0, exposed=T) [4,8)
```

root.entry is now **frozen** at 10: both G-children exist, so all future
observations to $[0, 8)$ route to children. Its exposed flag is false —
eviction-immune.

**V-I3 spot-check:** $L(0)$ uncle $\text{root}(10)$: $0 \leq 10$. $\checkmark$.
$R(0)$ uncle $\text{root}(10)$: $0 \leq 10$. $\checkmark$. No violations.
[P2: violation-free insertion — new entries at $\nu$ cannot exceed any uncle,
since $\nu \preceq a$ for all $a$.]

---

#### 16.3.3 observe(3, 15) — Catalytic Split and Promotion

**Route:** $[0,8) \to [0,4) = L$ (terminal). Receiver $= L$.

**Accumulate:** $L.\text{own} = 15$. $L.\text{entry.int} = 15$.

**V-sums:** $\text{cs.int} = 15 + 0 = 15$. $SR.\text{int} = 10 + 15 = 25$.
[P5: associativity — multi-level structural aggregation is correct regardless
of parenthesisation.]

**G-propagation:** $[0,4).\text{sum} = 15$. $[0,8).\text{sum} = 25$.

**Split check for $L$:** $15 > 5$, range $[0,4)$ width $= 4 > 1$. Parent cs
is 2-node. $\text{depth}_V(L.\text{entry}) = 2 \leq D_{\text{create}} = 3$.
$\checkmark$. **Catalytic split** (§10.2).

Create $\text{LL} = [0, 2)$ sum=0, $\text{LR} = [2, 4)$ sum=0. Create
structural $s_1$ holding LL.entry and LR.entry. Add $s_1$ as third child of
cs. $L$'s exposed flag flips to false.
[P3: $\nu \oplus \nu = \nu$ — new structural node's importance equals ground;
P2: new entries at importance $\nu \preceq$ all existing — catalytic split is
violation-free.]

**Post-split neighbourhood:**

```
cs (3-node, int=15)
├── L.entry (int=15, exposed=F)   ← FROZEN, eviction-immune
├── R.entry (int=0, exposed=T)
└── s₁ (2-node, int=0)
    ├── LL.entry (int=0, exposed=T)
    └── LR.entry (int=0, exposed=T)
```

**Violation detected:** $L(15)$ has parent cs, grandparent SR. Uncle $=
\text{root.entry}(10)$. $15 > 10$ → **VIOLATION.**

> _Timing note._ This violation is first detected during **Step 3 of §8.2**
> (the ancestor violation walk after V-sum propagation), _before_ the
> catalytic split in Step 5. The post-split checks in §10.1
> (`push_promoted_violations`) would also find it, producing a duplicate
> entry in the violation queue (harmless per §11.1.2's idempotent
> dequeue). The consolidated presentation below resolves it after the
> split for narrative clarity.

This is the competitive mechanism at work: $L$ has accumulated more than the
frozen benchmark set by the root at split time.

**resolve($L$):**

_Phase 1:_ $p = \text{cs}$ is a 3-node. Contract cs, isolate heaviest child
$L(15)$. Merge $R(0)$ and $s_1(0)$ into $m_1(0)$.

```
cs (2-node, int=15)
├── L.entry (int=15, exposed=F)
└── m₁ (2-node, int=0, has_evictable=T)
    ├── R.entry (int=0, exposed=T)
    └── s₁ (2-node, int=0, has_evictable=T)
        ├── LL.entry (int=0, exposed=T)
        └── LR.entry (int=0, exposed=T)
```

Side-effect check: children of $m_1 = \lbrace R(0), s_1(0)\rbrace$, uncle $= L(15)$.
$0 \leq 15$. $\checkmark$. Grandchildren of $m_1$: children of $s_1 =
\lbrace LL(0), LR(0)\rbrace$, uncle $= R(0)$. $0 \leq 0$. $\checkmark$.

Still violated: $L(15) > \text{root}(10)$.

_Phase 2:_ $L$ is an entry (0 V-children). $g = SR$ is a 2-node.
**skip_promote($L$)** (§11.5). Destroy cs. SR becomes a 3-node.

**Post-promote neighbourhood:**

```
SR (3-node, int=25, has_evictable=T)
├── L.entry (int=15, exposed=F)
├── m₁ (2-node, int=0, has_evictable=T)
│   ├── R.entry (int=0, exposed=T)
│   └── s₁ (2-node, int=0, has_evictable=T)
│       ├── LL.entry (int=0, exposed=T)
│       └── LR.entry (int=0, exposed=T)
└── root.entry (int=10, exposed=F)
```

Side-effect check: children of $m_1$ and $\text{root.entry}$ — all have
uncles $\lbrace L(15), \text{root}(10)\rbrace$ or $\lbrace L(15), m_1(0)\rbrace$. All shielded by
$L(15)$. $\checkmark$. $L$ now at depth 1 with no grandparent — no
violation possible.

**No more violations.** One skip-promote resolved the violation. $L$ rose
from depth 2 to depth 1 by outgrowing the frozen root benchmark.

**State after §16.3.3:**

```
G-Tree:                              V-Tree:
    [0,8) sum=25, own=10                 SR (3-node, int=25, has_evictable=T)
    /            \                       ├── L.entry (15, exposed=F) d=1 — frozen
[0,4) s=15    [4,8) s=0                 ├── m₁ (2-node, int=0, has_evictable=T)
 own=15         own=0                    │   ├── R.entry (0, exposed=T) d=2
 /     \                                 │   └── s₁ (2-node, int=0, has_evictable=T)
[0,2) [2,4)                              │       ├── LL.entry (0, exposed=T) d=3
 s=0   s=0                               │       └── LR.entry (0, exposed=T) d=3
 own=0 own=0                             └── root.entry (10, exposed=F) d=1 — frozen
```

---

#### 16.3.4 observe(6, 8) — Uncle Shield

**Route:** $[0,8) \to [4,8) = R$ (terminal). Receiver $= R$.

**Accumulate:** $R.\text{own} = 8$. $R.\text{entry.int} = 8$.

**V-sums:** $m_1.\text{int} = 8 + 0 = 8$. $SR.\text{int} = 15 + 8 + 10 = 33$.

**G-propagation:** $[4,8).\text{sum} = 8$. $[0,8).\text{sum} = 33$.

**Split check for $R$:** $8 > 5$, range $[4,8)$ width $= 4 > 1$. Parent
$m_1$ is a 2-node. $\text{depth}_V(R.\text{entry}) = 2 \leq D_{\text{create}} = 3$.
$\checkmark$. **Catalytic split** (§10.2).

Create $\text{RL} = [4, 6)$ sum=0, $\text{RR} = [6, 8)$ sum=0. Create $s_2$
holding RL.entry and RR.entry. Add $s_2$ as third child of $m_1$. $R$'s
exposed flag flips to false.

**Post-split neighbourhood:**

```
m₁ (3-node, int=8, has_evictable=T)
├── R.entry (int=8, exposed=F)    ← FROZEN, eviction-immune
├── s₁ (2-node, int=0, has_evictable=T)
│   ├── LL.entry (int=0, exposed=T)
│   └── LR.entry (int=0, exposed=T)
└── s₂ (2-node, int=0, has_evictable=T)
    ├── RL.entry (int=0, exposed=T)
    └── RR.entry (int=0, exposed=T)
```

**V-I3 spot-check:** $R(8)$ has parent $m_1$, grandparent SR. Uncles $= \lbrace L(15),
\text{root}(10)\rbrace$. Max uncle $= 15$. $8 \leq 15$. $\checkmark$.
**No violation.** $R$ is shielded by uncle $L(15)$.

**The uncle shield in action.** $L(15)$ protects $R(8)$ from triggering a
violation; eight is below both fifteen and ten. The max-uncle
formulation means a single strong uncle is sufficient.

---

#### 16.3.5 Resulting State

```
G-Tree:                                  V-Tree:
    [0,8) sum=33, own=10                     SR (3-node, int=33, has_evictable=T)
    /            \                           ├── L.entry (15, exposed=F) d=1 — frozen
[0,4) s=15    [4,8) s=8                     ├── m₁ (3-node, int=8, has_evictable=T)
 own=15         own=8                        │   ├── R.entry (8, exposed=F) d=2 — frozen
 /     \        /     \                      │   ├── s₁ (2-node, int=0, has_evictable=T)
[0,2) [2,4)  [4,6) [6,8)                    │   │   ├── LL.entry (0, exposed=T) d=3
 s=0   s=0    s=0   s=0                     │   │   └── LR.entry (0, exposed=T) d=3
 own=0 own=0  own=0 own=0                   │   └── s₂ (2-node, int=0, has_evictable=T)
                                             │       ├── RL.entry (0, exposed=T) d=3
                                             │       └── RR.entry (0, exposed=T) d=3
                                             └── root.entry (10, exposed=F) d=1 — frozen
```

---

#### 16.3.6 Invariant Verification

_G-I1:_ $[0,8).\text{sum} = 10 + 15 + 8 = 33$. $[0,4).\text{sum} = 15 + 0 + 0 = 15$. $[4,8).\text{sum} = 8 + 0 + 0 = 8$. $\checkmark$

_G-I4:_ root.entry.int $= 10 = [0,8).\text{own}$. L.entry.int $= 15 =
[0,4).\text{own}$. R.entry.int $= 8 = [4,8).\text{own}$. All zero entries
match. $\checkmark$ (Standard configuration [P0–P5]; under absolute
projection, `entry.int` tracks absolute accumulation — see §8.6.)

_V-I1:_ $s_1.\text{int} = 0 + 0 = 0$. $s_2.\text{int} = 0 + 0 = 0$. $m_1.\text{int} = 8 + 0 + 0 = 8$. $SR.\text{int} = 15 + 8 + 10 = 33$. $\checkmark$

_V-I3:_

| Node     | Depth | Parent | Grandparent | Uncles            | Max Uncle | Satisfied? |
| -------- | ----- | ------ | ----------- | ----------------- | --------- | ---------- |
| L(15)    | 1     | SR     | —           | —                 | —         | No check   |
| m₁(8)    | 1     | SR     | —           | —                 | —         | No check   |
| root(10) | 1     | SR     | —           | —                 | —         | No check   |
| R(8)     | 2     | m₁     | SR          | {L(15), root(10)} | 15        | 8 ≤ 15 ✓   |
| s₁(0)    | 2     | m₁     | SR          | {L(15), root(10)} | 15        | 0 ≤ 15 ✓   |
| s₂(0)    | 2     | m₁     | SR          | {L(15), root(10)} | 15        | 0 ≤ 15 ✓   |
| LL(0)    | 3     | s₁     | m₁          | {R(8), s₂(0)}     | 8         | 0 ≤ 8 ✓    |
| LR(0)    | 3     | s₁     | m₁          | {R(8), s₂(0)}     | 8         | 0 ≤ 8 ✓    |
| RL(0)    | 3     | s₂     | m₁          | {R(8), s₁(0)}     | 8         | 0 ≤ 8 ✓    |
| RR(0)    | 3     | s₂     | m₁          | {R(8), s₁(0)}     | 8         | 0 ≤ 8 ✓    |

All V-I3 satisfied. $\checkmark$

_V-I6:_ Exposed flags: root.entry(F, has 2 G-children), L.entry(F, has 2
G-children), R.entry(F, has 2 G-children), LL(T), LR(T), RL(T), RR(T).
$\checkmark$

_V-I7:_ SR.has_evictable = T. m₁.has_evictable = T. s₁.has_evictable = T.
s₂.has_evictable = T. $\checkmark$

_Conservation:_ V-entry sum $= 15 + 8 + 0 + 0 + 0 + 0 + 10 = 33 = \text{G-root sum}$.
$\checkmark$ — clean accounting, no double-counting (standard configuration
identity; under absolute projection, the total equals $\sum |\Delta_i|$).

---

#### 16.3.7 Remarks

**Remark 3.1 — Competitive mechanism fired.** In §16.3.3, $L(15)$ outgrew
the frozen root.entry$(10)$ and was promoted from depth 2 to depth 1 via
skip-promote. The child proved more significant than the parent's pre-split
benchmark.

**Remark 3.2 — Uncle shield held.** In §16.3.4, $R(8)$ injected significant
intensity but caused no violation because uncle $L(15)$ is stronger. The
V-Tree remained stable despite the injection — the tested node is satisfied while it does not exceed every current uncle. Another repair may still move it.

**Remark 3.3 — Current internal entries intercept no observations.**
root.entry$(10)$, L.entry$(15)$, and R.entry$(8)$ are frozen at their
pre-split values. Direct observations cannot change those own values while both G-children remain. Later absorption or filtering can change them. Their exposed flags are false — they
cannot be evicted while they have dependents.

**Remark 3.4 — Current terminals are maintenance candidates.** LL, LR, RL and RR are the four non-root terminals. The parent entries have dependents and are not candidates. The committed target is seven, so no removal is required at this boundary.

**Remark 3.5 — Total preserved.** $[0,8).\text{sum} = 33$ reflects all
observations. Pre-split history lives in $g.\text{own}$ at each level.

**Remark 3.6 — Rebalancing economy.** Across three steps with one bootstrap
split and two catalytic splits, only §16.3.3 triggered rebalancing. Steps
§16.3.2 and §16.3.4 were absorbed by the uncle shield without any
restructuring.

**Remark 3.7 — Proportional sampling.** At $SR(33)$: choose $L(15)$ with
$p = 15/33 \approx 0.45$, $m_1(8)$ with $p \approx 0.24$, root$(10)$ with
$p \approx 0.30$. [Coherent exact nonnegative additive masses give proportional sampling;
non-negative ratios are meaningful.] The top two entries ($L$ and root,
total $25/33 \approx 0.76$) are both at depth 1, reached in one step. If
$m_1$ is chosen, one more step reaches $R(8)$ at depth 2. Expected cost
$41/33\approx1.24$ steps. This is the exact ideal walk; the native draw law is separate. Every entry reached is guaranteed live — no ghost
checks needed.

**Remark 3.8 — Maintenance boundaries.** The three observations leave respectively three, five and seven G-nodes. Each is at or below the committed target $L=7$, so each required maintenance check removes none. The graph stays ready after each complete repair.

---

### 16.4 Explicit Policy Contraction

#### 16.4.1 Request and Target

Starting from the seven-node state of §16.3.5, the host requests policy limit $Q=3$ while retaining explicit hard limit $E=15$. The prospective effective hard limit remains $H=15$ (source Explicit); the prospective soft limit is $L=\min(7,3)=3$. The request is a policy-limit change, not a depth-gate adjustment or independent sweep. Its new target is staged while the old committed pair remains active.

#### 16.4.2 Current Candidate Selection and Trajectory

At entry, LL, LR, RL and RR are the non-root terminals; L, R and the root have dependents. This worked instance uses increasing geometric start coordinate to break equal V-depth ties; another fixed geometric rule can produce a different trace. All four terminal V-entries have depth three, so LL is selected. After that collapse, LR moves to depth two while RL and RR remain at depth three; RL is next. After the second collapse, LR and RR both have depth two, so LR is selected before RR. This is a current-rank sequence, not a frozen vector: LL, RL, LR, RR. Each removal refolds affected G and V paths, refreshes the terminal flags, retains changed-uncle candidates and repairs under suppression of restoration before another selection.

| Removal | Count | V-parent event | Contour depths from left to right | Plateau count |
| --- | --- | --- | --- | --- |
| None | 7 | $s_1$ and $s_2$ binary below ternary $m_1$ | $2,2,2,2$ on the four width-two cells | 1 |
| LL | 6 | $s_1$ collapses; LR becomes a child of $m_1$ | $1$ on $[0,2)$, then $2$ on $[2,8)$ | 2 |
| RL | 5 | $s_2$ collapses; RR becomes a child of $m_1$ | $1,2,1,2$ on successive width-two regions | 4 |
| LR | 4 | $m_1$ shrinks from three children to two | $1$ on $[0,6)$, then $2$ on $[6,8)$ | 2 |
| RR | 3 | $m_1$ collapses; R becomes a child of $SR$ | $1$ on $[0,8)$ | 1 |

The middle rows show why a snapshot order would be wrong: after LL, LR is no longer deepest. The first removal demonstrates a binary V-parent collapse; the third demonstrates a ternary-to-binary removal. Each removed child is an exact-zero terminal, so its parent's own value stays unchanged while its G adjacency and V context change. The numerical shortcut does not skip the following topology and plateau checks.

#### 16.4.3 LL Collapse and RL Collapse

Before LL, $s_1$ has children LL and LR. Capture $m_1$, LR and the old uncle neighborhoods; remove LL's zero V-leaf and refold its old path before unlinking $[0,2)$ from L. The binary $s_1$ disappears and LR becomes a direct child of $m_1$. L is now semi-internal, exposed on $[0,2)$ and not evictable while LR survives. The V neighborhood is $SR=(L(15),m_1(8),root(10))$ and $m_1=(R(8),LR(0),s_2(0))$, with $s_2=(RL(0),RR(0))$. The G sums remain $L=15$, $R=8$, root $=10+15+8=33$; the V-root also folds to 33. At $m_1$'s children, the strongest uncle is $L(15)$, so $R(8)$, LR(0) and $s_2(0)$ satisfy V-I3. RL and RR have uncles $R(8)$ and LR(0), so both zero entries satisfy V-I3. The flags identify LR, RL and RR as current terminals; L and R still have dependents.

The contour after LL has plateau $P_1=[0,2)$ at depth one with basis L and structural sum 15, and $P_2=[2,8)$ at depth two with basis LR and R and structural sum $0+8=8$. L's span reaches into the second run, a one-hop thatch. The plateau sums add to 23, not the G-root sum 33, because root own 10 is not a basis contribution to either plateau; P-I1–P-I4 concern tiling, basis minimality and thatch, not equality of plateau sums with total energy. The contour steps at 0 and 2, the two runs are disjoint, and the sole thatch is permitted. P-I5's depth bound remains one hop.

RL and RR are now deepest, so geometric order selects RL. Capture RR as the binary $s_2$ sibling; remove RL and collapse $s_2$, reparenting RR directly to $m_1$. R becomes semi-internal and exposed on $[4,6)$ while RR survives. The resulting $m_1=(R(8),LR(0),RR(0))$ still has intensity 8; $SR$ retains 33. All three $m_1$ children have uncle $L(15)$ or root(10) at the grandparent and satisfy V-I3. The contour has four plateaus with depths $1,2,1,2$ and sums $15,0,8,0$. L and R each thatch one adjacent deeper plateau; the contour tiles are disjoint, while the basis spans and their run hulls overlap. The step keys are $0,2,4,6$. This realizes Lemma 12.2's local plateau increase without creating a G-node.

#### 16.4.4 LR Three-to-Two Removal and Completion

LR and RR now have V-depth two. Geometric order selects LR. Its V-parent $m_1$ has three children, so removing LR leaves the binary $m_1=(R(8),RR(0))$ rather than destroying it. L loses its last G-child and becomes a terminal with own and sum 15; R still has RR and remains semi-internal with own and sum 8. The G-root sum is $10+15+8=33$ and V-root intensity is $15+8+10=33$. R(8) and RR(0) have strongest grandparent uncle L(15), so V-I3 holds; root and L have no grandparent. L is exposed and evictable, R is exposed but not evictable, and RR is terminal. The contour has depth one on $[0,6)$ and depth two on $[6,8)$: its first plateau has basis L and R with sum 23, and the second has basis RR with sum zero. R's span thatches the second plateau by one hop; P-I1–P-I5 remain satisfied.

RR is the remaining deepest current terminal. Its removal makes R terminal with own and sum 8 and collapses binary $m_1$, reparenting R's V-entry under $SR$. The three V-root children are L(15), R(8) and root(10), with total 33 and no grandparent-level V-I3 check. The G-tree has root and its two terminal children, so node count is three. The contour is a single depth-one plateau on $[0,8)$ with root as its minimal structural basis and sum 33. It tiles the domain, has no thatch or overlap, and its flags match terminal G-nodes. G-I1, G-I4, V-I1, V-I3 and P-I1–P-I5 hold at the final ready boundary.

#### 16.4.5 Publication and Limits

The policy request removes four nodes and passes through counts six, five and four before reaching three. This equality follows from plain node count and unit removal, not from a fixed order of V restructures in every graph. The hard ceiling $H=15$ bounds every structural instant during the request; the lower target is not applied retroactively. Only after repair and plateau verification are $Q=3$ and $L=3$ published together. A later request for $Q=1$ can, on successful completion, retain only the root. Without a lower policy request, value attenuation or annihilation alone does not remove below-target candidates. If a removal or repair is interrupted after commit begins, the owner retains degraded state and the new limit state is not promised until publication.

Each removed terminal loses spatial detail but its represented value is absorbed inward. Exact associative arithmetic conserves the represented total; rounded carriers refold current parts and can change scalar bits. V-depth is a priority among current terminals, while geometric depth determines which region becomes coarser. Neither order yields a constant-time contraction bound.

## Chapter 17. Properties

### 17.1 Invariant Preservation Summary

| Operation                       | V-I3 (Uncle)                                                                                                                                                                                                                                                             | V-I5 (Entry-Leaf) | V-I6/7 (`is_exposed`/`has_evictable`) | G-I1 (Sums)  | G-I4 (Consistency) | A-I1 (bounded parts) | D-I6 (ceiling) |
| ------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ----------------- | ------------------------------------- | ------------ | ------------------ | --- | --- |
| Observation (importance update) | May violate entry AND structural ancestors (§11.11.2)                                                                                                                                                                                                                    | $\checkmark$      | $\checkmark$                          | $\checkmark$ | $\checkmark$       | Under premises | Preserved |
| V-Tree insertion                | Exact additive zero append after topology checks; general effects use complete coverage | $\checkmark$      | $\checkmark$                          | —            | $\checkmark$       | Under premises | Preserved |
| V-Tree leaf removal             | Importance decrease propagates to all ancestors, weakening uncle coverage at every level. Ancestor walk checks siblings' children (§11.11.3, source 6). Collapse and 3→2 transitions require additional checks (sources 7–9, §11.11.3).                                  | $\checkmark$      | $\checkmark$                          | —            | $\checkmark$       | Under premises | Preserved |
| Bootstrap split                 | Exact additive zero append after topology checks; general effects use complete coverage | $\checkmark$      | $\checkmark$                          | $\checkmark$ | $\checkmark$       | Under premises | Admit creation |
| Catalytic split                 | No new violation from the exact additive zero append; preprocessing and general-carrier dependencies queued by §10.1                                                                                                                                                                                                          | $\checkmark$      | $\checkmark$                          | $\checkmark$ | $\checkmark$       | Under premises | Admit creation |
| Standard promote                | May create side-effects at grandchildren (§11.11.1) and children (§11.11.1); may require escalation (§11.10)                                                                                                                                                             | $\checkmark$      | $\checkmark$                          | —            | —                  | Under premises | Preserved |
| Skip promote                    | Resolves trigger; may create side-effects at grandchildren (§11.11.1) and children (§11.11.1)                                                                                                                                                                            | $\checkmark$      | $\checkmark$                          | —            | —                  | Under premises | Preserved |
| Legacy promote                  | Side effects at children of both old sibling $s$ and uncle $u$; check retained parent $p$ as well as destination (§11.11.1).                                                                                                                                                                                                   | $\checkmark$      | $\checkmark$                          | $\checkmark$ | $\checkmark$       | Under premises | Admit creation |
| Contraction                     | May create violations at merged-node grandchildren (§11.11.1), children (§11.11.1), and siblings of target (§11.11.1)                                                                                                                                                    | $\checkmark$      | $\checkmark$                          | —            | —                  | Under premises | Preserved |
| Eviction                        | Importance update may violate ancestors (source 1–2); leaf removal weakens uncle coverage at all ancestor levels (source 6, §11.11.3); collapse changes uncle context (sources 7, 9, §11.11.3); 3→2 reduces uncle set (source 8, §11.11.3). Trailing rebalance required. | $\checkmark$      | $\checkmark$                          | $\checkmark$ | $\checkmark$       | Under premises | Preserved |

> _Note._ G-I4 is a structural reference: the V-entry's importance is the
> G-node's importance accumulator, accessed through the opaque `Importance`
> interface. The invariant is maintained by updating `g.importance` at the
> single mutation site (`accumulate_importance` during observation,
> `accumulate_eviction` during eviction absorption). See §8.6, §8.7.

**Exact additive zero append creates no new key violation** after its topology checks; preprocessing and general-carrier effects still require the coverage of §10.1.
Observations can create violations directly when an entry exceeds its uncles and indirectly when an ancestor's refolded importance does. Eviction and repair can also change the uncle relation; the table identifies their coverage obligations.

### 17.2 V-Tree Height

A governed tree can have height linear in its entry count while its mass entropy stays bounded: the Fibonacci spine of §18.3 is such a family. Bounded mean sampling depth does not bound maximum depth.

For L equal positive entries and no zero entries, §18.1 bounds every depth by $O(\log L)$, while at most three children per node and §18.5 give mean depth $\Omega(\log L)$. Thus both height and mean depth are $\Theta(\log L)$, not linear height with constant mean. Zero entries do not satisfy the positive-mass pointwise bound. Concentration alone supplies neither a logarithmic height theorem nor bounded entropy without tail assumptions (§18.6).

### 17.3 Write-Set Locality

An observation's write set includes its receiving G-node, affected G and V ancestors, nearby uncle neighborhoods, plateau bases that change, and any split or eviction it induces. The sequential model has one mutation at a time and no observer of intermediate states. Aggregates follow the actual stored values (A-O2); qualifying prospective totals and creation measures are checked before their guarded writes (A-O5, D-I5).

**Shared aggregate paths.** Two observations may touch the same G or V ancestors. Exact addition is commutative, but a stored change still has to be derived from captured prior and new parts under both Exact Realised Addition and Exact Difference; rounded refolds must use current children. A concurrent realisation makes each prospective check indivisible with its commit and publishes a coherent snapshot for queries and sampling, including current aggregate and cache values. Atomic addition by itself does not establish those obligations.

**Local structural paths.** Violation detection reads a node, its parent and grandparent, and the grandparent's children (§11.2). A primitive changes a bounded neighborhood around that relationship (§§11.3–11.6). Splits and evictions additionally touch the corresponding G-parent, V-parent, flags and plateau bases. Repairs of a violation at V-depth $d$ affect the levels $d$, $d-1$ and $d-2$ locally; a later side effect can schedule another repair elsewhere.

The rebalance loop rechecks a popped candidate before acting, so stale candidates do not make a particular pop order mandatory (§11.8). Complete producer coverage and the successful drain remain required (§11.1.6). A deepest-first order may reduce interference among pending repairs. Resolutions whose structural neighborhoods are disjoint may proceed together only if their shared aggregates, candidate ownership and publication obligations are also coordinated.

**Contention points under concurrent operation:**

| Source | Region | Required coordination |
| --- | --- | --- |
| G sums and plateau bases | Shared ancestors and basis elements | Coherent refold or stored-change transaction |
| V sums and packed caches | Shared ancestors and child lists | Coherent refold or stored-change transaction |
| Nearby structural repairs | Grandparent and descendants | Local lock or retry with candidate ownership |
| Split or eviction overlapping repair | G/V neighborhood and admission measure | Indivisible admission and structural commit |

For independent random entry targets in a tree whose local neighborhoods contain a bounded number of its $L$ entries, the chance that two immediate structural repairs overlap can scale as $O(1/L)$. This estimates local structural contention only; shared ancestor paths, plateau bases and certification can still require coordination. No concurrency implementation or throughput guarantee follows from the estimate.

A concurrent realisation also keeps the mutation guard's status meaningful across calls (§17.4). Commutativity of mathematical addition alone does not make rounded refolds, storage transfer or budget admission atomic.

---

### 17.4 Mutation Phases and Interruption

#### 17.4.1 Mutations and Phases

A **public mutation** is an operation invoked from outside the structure that may change the graph: an observation, decay, bulk insertion, limit setting or explicit maintenance. An operation performed by another as part of its work belongs to it; the outermost call is the **mutation**.

**Selected ownership contract.** An interrupted graph becomes degraded. Ordinary mutations refuse; only the restricted degraded inspection/archive surface remains. No certification-to-ready transition is provided. The conditional certification discussion below describes a possible extension, not an available recovery operation or an exactly-once ingestion guarantee.

An outer mutation runs in up to three phases:
1. **Aftermath**, only on an interrupted graph: a certification is attempted, or the mutation refuses.
2. **Validation**, before its first write: the mutation reads and may refuse, and writes nothing.
3. **Commit**, from its first write to successful completion. Bulk insertion validates each observation before that observation's writes, but after an earlier observation commits these later validations occur inside the outer commit phase (M-O1).

#### 17.4.2 The Mutation Guard, Interruption and Copies

The **mutation guard** is part of the graph's state. The outermost mutation arms it when its commit phase begins, and disarms it on successful completion. After interruption, disarming requires successful certification followed by any required maintenance before ordinary reuse; a realisation may offer no such transition.

An **interruption** is the end of an outer commit phase before completion, with the graph still held — for example, a failure that unwinds to the caller. A refusal before the outer first write is not an interruption; a later inner observation's refusal ends an already-started bulk commit and is an interruption. A failure that ends the process leaves no graph.

**Status at a call boundary.** When no public mutation is running, a graph is **interrupted** if its guard is armed, and **usable** otherwise. A mutation that begins on an interrupted graph treats it as interrupted throughout its aftermath phase.

A **copy** is an independent graph whose state, guard included, equals its source's at the moment of copying. Later operations on either do not affect the other.

Ordinary usable state and degraded retained state are distinct. An interruption after commit begins removes ordinary mutation capability and gives no guarantee for graph reads; a realisation may offer none. Deliberate degradation likewise withdraws ordinary mutation capability. Serialization of retained degraded records is not certification, and successful completion of work still in progress is not restoration after interruption.

#### 17.4.3 Usable-Graph Requirements and Certification

The usable-graph requirements $U$ include current aggregates. An enclosing aggregate over unchanged represented parts may retain its current value under declared exact addition; replacing a captured part through stored arithmetic instead requires both exact declarations. A new or changed aggregate requires its designated fold, and retention does not promise that every alternative fold order is executable.
- **(U1) Topology.** The G-Tree is a G-shape (§7.2) satisfying G-I3. The V-Tree satisfies V-I0, V-I2 and V-I5, with two-way links and every V-node reachable. Entries and G-nodes correspond both ways (V-I4, and G-I4 or copy coherence).
- **(U2) Flags.** V-I6, V-I6b and V-I7.
- **(U3) Current aggregates and policy certificates.** A permitted stored-change computation under both exact declarations establishes the mathematical current value without asserting that every realised refold is available. The consistency policy determines whether that value can be certified. A required fold that cannot complete does not publish an aggregate.
  - *Exact:* every stored aggregate is current and, under A-I1's premises, representable.
  - *Rounded:* every stored aggregate is a fresh fold of the stored parts, and each certificate (§6.2.1) is valid or marked unavailable.
  - *Opaque:* every stored aggregate is a current fold of the stored parts or is retained under the declared exact-addition premise above, with no numerical certification claimed.
- **(U4) Governance, by policy.** A completed nonnegative drain establishes the applicable V-I3 or V-I3-K relation under the closed-model, coverage and stopping premises. Signed repair may instead stop at its diagnostic iteration ceiling and return normally with live violated candidates still queued. Such a ready graph has coherent storage, not certified governance. The signed branch therefore imposes no global V-I3 postcondition.
- **(U5) Plateaus.** P-I1 to P-I5 hold for the current G-Tree.
- **(U6) Queue.** No candidate is in flight at publication. A completed nonnegative drain leaves the queue empty; signed diagnostic completion retains pending candidates for later repair attempts.

A **certification** of an interrupted graph either establishes $U$ or fails and leaves the guard armed. A successful certification does not itself publish ordinary reuse: any required maintenance must complete before the guard is disarmed. A realisation may offer no certification transition.

Certification does not undo committed writes. A realisation may provide certification for every graph, for some, or for none.

$$\textbf{M-I1 (Defined Aftermath):}\quad \text{a mutation proceeds on an interrupted graph only after a certification of it succeeds; otherwise it refuses, and the graph stays interrupted}$$

#### 17.4.4 Producer Contracts

- **M-O1 (Refusal before the first commit write).** A refusal that validation can decide for an observation — invalid input, or an unrepresentable prospective total (A-O5) — precedes that observation's first commit write. In bulk insertion, a refusal before any inner observation commits leaves ready ownership unchanged; a later inner refusal after an earlier observation commits interrupts the outer operation and leaves the graph degraded. The bulk operation need not validate all observations before its first commit. Creation admission (D-I5) is decided at each creation's boundary, and a declined creation does not refuse the mutation.
- **M-O2 (Outermost guard).** Only the outermost mutation arms and disarms the guard. After interruption, disarming requires successful certification followed by any required maintenance before ordinary reuse; a realisation may offer no such transition.

#### 17.4.5 Properties

These properties assume that construction yields $U$, and that every successfully completed mutation preserves $U$ (Chapters 8–14).

1. A refusal before the outer mutation's first commit write leaves a usable graph unchanged and usable. For bulk input, an accepted first observation followed by an invalid second one instead retains the committed prefix in degraded ownership; there is no batch rollback.
2. Inner mutations do not disarm the outer guard. An inner failure after any outer commit write interrupts the outer operation.
3. A copy made before an interruption is usable; a copy of an interrupted graph is interrupted.
4. Checking the guard and attempting certification read the graph; M-I1 governs proceeding, not reading.
5. Outer validation starts on a graph satisfying $U$. Sequential bulk insertion completes each accepted observation's repair and maintenance before validating the next; the outer guard remains armed throughout.
6. Certification establishes usability, not completion. Take an observation interrupted after storing its own value but before its split. After certification and required maintenance, its state may match that of a completed observation whose split the creation gate declined.
7. Queries on an interrupted graph carry none of this document's guarantees until certification and required maintenance succeed, and a realisation may refuse them. An image extracted earlier is a separate value.

These statements hold for the sequential execution model (§17.3).

## Chapter 18. Complexity Analysis

### 18.1 The Main Theorem: Fibonacci Depth Bound

> _Precondition._ The V-tree is finite and satisfies V-I2 and V-I3 with coherent exact nonnegative additive entry masses and positive total. The pointwise bound concerns positive entries; zero entries have no finite logarithmic bound here, and a single root entry has depth zero. P1 and P5 alone are insufficient. Mean sampling bounds additionally require sampling these same masses.

**Theorem.** In any V-Tree satisfying V-I3 and V-I2, an entry $v_i$ with
weight fraction $w_i = v_i.\text{int}\thinspace/\thinspace I_{\text{total}}$ has depth

$$d_i \mskip 5mu\leq\mskip 5mu \log_\phi\negthinspace\left(\frac{1}{w_i}\right) + 1$$

where $\phi = \frac{1+\sqrt{5}}{2} \approx 1.618$ is the golden ratio.

**Proof.** Let $v$ be a node at depth $d$. Denote the path from root to $v$
as $v_0, v_1, \ldots, v_d = v$ where $v_0$ is the V-Tree root and
$v_{k+1}$ is a child of $v_k$. Write $I_k = v_k.\text{int}$.

**Step 1: The Fibonacci recurrence.** For any $k \geq 2$, the triple
$(v_k,\thinspace v_{k-1},\thinspace v_{k-2})$ is child–parent–grandparent. V-I3 states
$v_k.\text{int} \leq \max\lbrace u.\text{int} : u \in \text{siblings}(v_{k-1},\thinspace
v_{k-2})\rbrace$. If $v_k$ is not in violation, some uncle $u$ satisfies
$u.\text{int} \geq I_k$. Since $v_{k-2}$ has at least 2 children (V-I2),
$v_{k-1}$ has at least one sibling $u$ under $v_{k-2}$:

$$I_{k-2} \mskip 5mu=\mskip 5mu I_{k-1} \mskip 5mu+\mskip 5mu \sum_{\text{siblings}} u.\text{int} \mskip 5mu\geq\mskip 5mu I_{k-1} + I_k$$

The inequality uses coherent additive sums and nonnegative masses, so additional siblings cannot decrease the sum. This step does not follow from P1 alone in the general algebraic framework.

This gives $I_{k-2} \geq I_{k-1} + I_k$ for all $k \geq 2$ — **the
Fibonacci recurrence** running backward from the leaf.

**Step 2: Unwinding the recurrence.** Define
$\alpha_k = I_k / I_d$ (normalised so $\alpha_d = 1$). Then:

- $\alpha_d = 1$
- $\alpha_{d-1} \geq 1$
- $\alpha_{k-2} \geq \alpha_{k-1} + \alpha_k$ for all $k \geq 2$

By induction, $\alpha_{d-j} \geq F_{j+1}$ where $F_n$ is the $n$-th
Fibonacci number ($F_1 = F_2 = 1$).

At the root: $\alpha_0 = I_0/I_d = I_{\text{total}}/v.\text{int} = 1/w_i$,
so:

$$\frac{1}{w_i} \mskip 5mu\geq\mskip 5mu F_{d+1}$$

**Step 3: Inverting the Fibonacci bound.** The standard bound $F_n \geq
\phi^{n-2}$ holds for all $n \geq 1$ (induction using $\phi^2 = \phi + 1$):

$$\frac{1}{w_i} \mskip 5mu\geq\mskip 5mu F_{d+1} \mskip 5mu\geq\mskip 5mu \phi^{d-1}$$

$$\boxed{\mskip 5mu d_i \mskip 5mu\leq\mskip 5mu \log_\phi\negthinspace\left(\frac{1}{w_i}\right) + 1\mskip 5mu}$$

$\blacksquare$

> _Remark (asymptotic offset)._ Binet's formula gives offset $\log_\phi\sqrt5-1$ along the zero-bearing Fibonacci comb, asymptotically about 0.67. It cannot replace the universal additive one: $(1,0)$ has entropy zero and sampled depth one; $(1,\varepsilon)$ approaches the same obstruction with positive masses.

### 18.2 Expected Sampling Cost

**Theorem.** Under §18.1's premises, sample entry i with probability $w_i$ equal to its mass fraction, and let $H=\sum_{i:w_i>0}w_i\log_2(1/w_i)$. Expected traversal depth satisfies the sharp inequality

$$E[d]\leq1+\frac{5H}{3\log_2 3}.$$

Averaging the pointwise Fibonacci inequality also gives $E[d]\leq1+H/\log_2\phi$, but that mean bound is not sharp. These statements concern governed trees and exact mass sampling; dynamic reachability and native rounded sampling need separate arguments.

**Proof sketch.** Normalize total mass to one. At each positive internal node let m be mass, h child entropy, and p the largest child share. Put $c=3\log_2(3)/5$. Then $\sum m=E[d]$ and $\sum mh=H$. A positive deficit $m(c-h)$ requires $p>5/8$, since $h\geq1$ for $p\leq1/2$ and $h\geq h_2(p)\geq h_2(5/8)>c$ for $1/2\lt p\leq5/8$. Here $h_2$ is binary entropy, and the final inequality is equivalent to $2^{120}>5^{25}\cdot3^{39}$.

If the heaviest child is a leaf, $h\geq1-p$ gives deficit at most $mpc$. Otherwise expand that child, of entropy $h'$. V-I3 bounds every expanded component by $r=1-p$ and gives $p\leq3/4$. Filling components to this cap minimizes entropy, giving $(r,r,2p-1)$ for $5/8\leq p\leq2/3$, and $(r,r,r,3p-2)$ for $2/3\leq p\leq3/4$. Their entropy minus $c(1+p)$ is concave on each interval. At $5/8$ the entropy is $h_2(5/8)+(5/8)h_2(3/5)>c(1+p)$, since $h_2(3/5)>h_2(5/8)>c$; at $2/3$ it is $\log_2 3=c(1+p)$; at $3/4$ it is $2>c(1+p)$. Hence the deficit is at most the child's surplus $mp(h'-c)$. Each surplus has only one parent and cannot itself be a deficit; leaf charges total at most c. Summing yields $cE[d]-H\leq c$. $\square$

The V-Tree is a **probability routing structure**. At each node, a child is chosen with probability proportional to its intensity. Its fixed child-index paths form a prefix-free code, but sampling selects a path probabilistically rather than decoding coordinate bits. Exact child-mass ratios telescope to the sampling probabilities above. The theorem measures expected edges, not random-number generation, arithmetic or repair work. An individual edge need not yield any fixed minimum information.

### 18.3 Distinct Pointwise and Mean Tightness

For individual depth, start with marked unit leaf $T_0$ and $T_1=(1,0)$. At depth $d\geq2$, place $T_{d-1}$ beside a leaf whose mass is the total of $T_{d-2}$ under a new root. Each new uncle covers the old root's heaviest child. The marked leaf has depth d and total mass is $F_{d+1}$, proving the sharp pointwise leading coefficient $1/\log_2\phi$. Starting with $(1,1)$ instead gives positive masses and total $F_{d+2}$. The finite geometric-chain argument does not give equality at every level.

For mean depth, replace every positive leaf of mass a by $((a/3,a/3),a/3)$ in each of k rounds. Old subtree masses are unchanged and each output has a sibling at least as heavy, preserving governance under later expansions. There are $3^k$ equal positive leaves with entropy $k\log_2 3$ and mean depth $5k/3$. Pairing each with a zero preserves governance and adds one to every sampled depth:

$$H=k\log_2 3,\qquad E[d]=1+\frac{5k}{3}=1+\frac{5H}{3\log_2 3}.$$

Thus the mean bound is attained for every nonnegative integer k. Without zero padding, the positive family still proves its leading coefficient sharp. The Fibonacci coefficient is sharp for an individual entry, not for the mean. These are static witnesses; no reachability claim under the update algorithm is made.

### 18.4 The AVL Parallel

|                         | AVL Tree                                              | V-Tree                                            |
| ----------------------- | ----------------------------------------------------- | ------------------------------------------------- |
| **Balance constraint**  | Height-balance: children's heights differ by $\leq 1$ | Max-uncle: no grandchild outweighs heaviest uncle |
| **Nature**              | Local, structural                                     | Local, value-based                                |
| **Produces recurrence** | $N_h \geq N_{h-1} + N_{h-2} + 1$                      | $I_{k-2} \geq I_{k-1} + I_k$                      |
| **Growth rate**         | $\phi^h$                                              | $\phi^d$                                          |
| **Bound**               | Height $\leq \log_\phi n + O(1)$                      | Depth $\leq \log_\phi(1/w_i) + O(1)$              |
| **Pointwise coefficient** | $1/\log_2\phi \approx 1.44$                           | $1/\log_2\phi \approx 1.44$                       |

The pointwise bounds share the Fibonacci coefficient: AVL height versus node count, and individual V-entry depth versus inverse mass fraction. This does not equate their approximation ratios or their mean costs. The sharp mean V-depth coefficient is $5/(3\log_2 3)$ (§18.2).

The parallel is structural, not superficial: local constraints produce Fibonacci growth for different quantities (AVL node count versus V-subtree weight). The V-tree's leaf code uses child indices, not a base-phi alphabet. For a full binary/ternary V-tree with a nonleaf root, replacing one leaf by at least two children multiplies its phi-weight contribution by at least $2/\phi>1$, so $\sum_i\phi^{-d_i}>1$. AVL keys need not form a leaf code and AVL internal nodes need not have two children; its recurrence does not establish a base-phi Kraft statement.

### 18.5 Information-Theoretic Framing

The V-Tree is a probability routing structure. Each step selects a child
with probability proportional to intensity. The efficiency question is:
how many steps are needed to identify the target entry?

**Lower bound.** Conditional mean information per step is at most $\log_2 3\approx1.585$ bits, since there are at most three children. To identify an entry from a
distribution with entropy $H$:

$$E[\text{sampling}] \mskip 5mu\geq\mskip 5mu \frac{H}{\log_2 3} \mskip 5mu\approx\mskip 5mu 0.631\thinspace H$$

**Upper bound** (§18.2): $E[d]\leq1+5H/(3\log_2 3)$.

**Affine comparison.** Let OPT be the least expected depth among decision trees with at most three children per node for these sampling weights. Its entropy lower bound and §18.2 give

$$E[d]\leq1+\frac53\mathrm{OPT}.$$

The unpadded family of §18.3 has OPT=k via a balanced ternary tree and mean V-depth $5k/3$, so no smaller leading multiplier works with a fixed additive constant over all governed trees. This is not a necessary price of locality or a dynamic update bound. The additive one remains.

**Static comparison.** A binary prefix code for fixed positive masses can attain mean length below H+1: lengths $\lceil-\log_2 w_i\rceil$ satisfy Kraft and their weighted mean is below H+1. A fixed balanced search among L leaves instead has logarithmic depth. These are static coding comparisons, not construction/update bounds or an equivalence with a particular adaptive algorithm. The ternary optimum comparison above follows from its entropy lower bound. None supplies the missing dynamic repair-cost premise.

### 18.6 Regime-Dependent Behaviour

These are exact coherent mass-sampling statements; L counts positive entries. Cost includes the root visit. For uniform positive entries, entropy is $\log_2 L$ and both mean depth and maximum positive-entry depth are $\Theta(\log L)$ as L grows: entropy gives the mean lower bound and the pointwise theorem the height upper bound. Zero entries can extend the tree without satisfying this height claim.

| Mass family | Entropy | Mean walk work |
| --- | --- | --- |
| Supported on k positive entries | At most $\log_2 k$ | $O(1+\log k)$ |
| Uniform on L positive entries | $\log_2 L$ | $O(1+\log L)$ |
| Truncated Zipf with fixed exponent $\alpha>1$ | Bounded as L grows | $O(1)$ |
| Truncated geometric with fixed $0\lt\beta\lt1$ | Bounded as L grows | $O(1)$ |

For Zipf use the convergent sum $\sum_{j\geq1}j^{-\alpha}\log j$; for geometric weights use $\sum_{j\geq0}j\beta^j$. A hotspot count alone is insufficient: one atom of mass $1-\delta$ and L equal tail atoms of total mass $0\lt\delta\lt1$ has entropy $h_2(\delta)+\delta\log_2 L$. Heavy-tailed alone therefore does not imply constant mean work. A governed Fibonacci spine has linear height in its entry count but bounded entropy; mean and worst-case depth must not be interchanged.

### 18.7 The Two Roles: Code and Policy

The G-V Graph's coding-theoretic content separates cleanly across the two
trees.

**The G-Tree is a spatial code.** Its bottom contour satisfies a base-2
Kraft equality $\sum 2^{-d_i} = 1$ for the completed contour — a structural consequence of partitioning $[0,2^N)$ into dyadic receiving cells. Here $d_i$ is terminal receiver depth or semi-internal receiver depth plus one for the virtual missing-half leaf; it is not uniformly plateau depth. The code
allocates precision toward distributional mass: deep cells (long codes)
where intensity is high, shallow cells (short codes) where it is low. This
motivates a rate-distortion question once the error objective is specified.

**The V-Tree is the allocation policy.** It determines where the G-Tree
spends its precision budget; under §18.2's premises its expected sampling
depth is at most $1+5H/(3\log_2 3)$ when sampling the coherent additive masses. The golden ratio describes the pointwise depth bound, not the sharp mean coefficient or the structure of the code.

| Phase      | Structure      | Cost scope     | Purpose                    | Coding role       |
| ---------- | -------------- | ------------ | -------------------------- | ----------------- |
| Attention  | V-Tree walk    | Expected depth $\leq1+5H/(3\log_2 3)$ when sampling the masses of §18.2 | Scale and region selection | Allocation policy |
| Resolution | G-Tree descent | At most the geometric depth limit | Cell-level refinement      | Description code  |

Spatial cost depends on $N$. Policy cost depends on $H$. These are
independent quantities.

### 18.8 Amortised Rebalancing Under Proportional Traffic

A depth-weighted estimate would require an independent bound of $O(1+d_i)$ on the complete repair work attributable to an observation at entry i. Under that additional assumption and §18.2's premises, if observation probabilities equal those same coherent mass fractions $w_i$, summing gives $O(1+H)$, which is constant only when H is bounded. The repair stopping theorem does not establish that per-observation cost premise, and a net-height charge cannot supply it (§12.9). This remains a conditional estimate, not an amortised guarantee.

### 18.9 Cost Summary

Charge actual work, with unit-cost scalar operations unless stated otherwise. No typical update law follows from stopping.

| Operation | Cost scope |
| --- | --- |
| Route and update receiving own | $O(1+d_{\mathrm{geo}})$ before ancestor folds and policy work |
| Propagate G/V values and local candidates | Visited ancestor paths, plus comparison and plateau-maintenance work |
| One topology primitive | Bounded local links; depth metadata, folds, flags, candidate enumeration and maps are additional even for exact addition |
| Complete repair | $O(Q+kh)$ for Q initial candidates and k primitives only under §11.13's producer/walk premises; add numerical fallbacks, scans and other maintenance |
| Split | Bounded creation/zero append; preprocessing, indexing, propagation, admission and repair are separate |
| One eviction | Transfer and local unlink plus changed paths, plateau bases, discovery and trailing repair |
| Budget maintenance | Charge every selection, removal and repair; a full candidate rescan visits the current V tree |
| Range sum / point routing | $O(1+N)$ scalar/coordinate steps under their respective arithmetic preconditions |
| Ready plateau floor lookup | $O(\log(P+1))$; an ordinary ordered map does not imply logarithmic rank/select |
| Exact mass sampling | §18.2's mean depth; $O(1+H)$ work for constant-cost child selection, not a guarantee for the native rounded draw law |
| Image extraction | At least output size; a full traversal visits the V tree and emitted records |
| On-demand plateau map | Charge construction separately from lookup |

A proportional-traffic update estimate additionally needs an independent per-update work bound. Observation probabilities $p_i$ give a depth average $\sum_i p_i d_i$, not automatically the entropy of stored mass fractions. Concurrent contention likewise needs a distribution and synchronization model; shallow paths alone give no constant-contention theorem.

### 18.10 Non-Additive Value Spaces

The property hierarchy P0–P5 is stated for general
$(I, \oplus, \nu, \preceq)$. Under ordinary addition, the hierarchy
collapses (§2.5) and admits essentially one fully-featured configuration.
Under non-additive operations, the properties genuinely separate:

- **Max aggregation** $(\mathbb{R}_{\geq 0},\max,0,\leq)$ satisfies P0–P5 but gives no bound on entry depth from the root-to-entry key ratio. A binary comb of L unit entries is governed, has all structural keys one and depth L−1. The additive Fibonacci recurrence is absent.

- **Multiplicative monoid** $([1,\infty),\times,1,\leq)$ is Standard under the order-preserving map $x\mapsto\log x$: products become sums and ground becomes zero. Exact governed-tree depth bounds apply to logarithmic keys; for a key above one its mass fraction is $\log I_e/\log I_{\mathrm{root}}$. The mean theorem samples those logarithmic masses, not the raw multiplicative keys. Rounded multiplication needs separate arithmetic evidence.

These algebraic examples do not select additional arithmetic or sampling implementations.

### 18.11 Recommended Test Configurations

The following non-standard configurations exercise specific property boundaries and serve as regression tests for implementations.

> **Shifted configuration** $([1, \infty),\mskip 5mu +,\mskip 5mu 1,\mskip 5mu \leq)$: Properties $\lbrace\text{P0, P1, P2, P5}\rbrace$. This configuration has P2 without P3 — ground is at the bottom but is not idempotent. Use as a regression test for:
>
> - New entries are minimal (P2); this alone does not establish neutral old keys or discharge the coverage catalogue.
> - Ghost fast path: should **not** activate (P4 fails; $1 + a = a + 1 \neq a$).
> - Violation-free splits: structural node gets importance $1 + 1 = 2 \neq 1$. Check whether this creates violations.
> - P1 alone does not establish proportional sampling; the exact recipe requires nonnegative additive mass keys (§6.5).

> **Non-associative test configuration**: Define $a \oplus b = a + b + \min(a,\thinspace b)$ on $[0, \infty)$ with $\nu = 0$ and $\preceq\mskip 5mu = \mskip 5mu\leq$. Properties: P0, P1, P2, P3, P4, but **not** P5. Verification: closure ($a, b \geq 0 \implies a + b + \min(a, b) \geq 0$), commutativity (symmetric), compatibility ($a \leq b \implies a + c + \min(a, c) \leq b + c + \min(b, c)$), P4 ($0 + a + \min(0, a) = a$). Non-associativity: $(1 \oplus 2) \oplus 3 = 4 \oplus 3 = 10$ but $1 \oplus (2 \oplus 3) = 1 \oplus 7 = 9$. Use as a regression test for:
>
> - Contraction/promotion: must trigger propagation (P5 fails).
> - Pointwise depth: superadditivity $a\oplus b\geq a+b$, extended through each current fold, supplies the Fibonacci recurrence despite failure of P5. With current keys and V-I3, the grandparent key is at least the parent key plus the target key. This bounds depth relative to the root key; it does not identify that key with the sum of entry masses or establish the additive mean-sampling theorem.

---

## Chapter 19. Spray Resistance

### 19.1 Defence Layers

The local positive threshold, independent creation-depth policy, structural split conditions and prospective budget admission each constrain creation for a different reason. They do not prove that every diffuse workload remains insignificant. A present effective hard limit bounds node count at every structural instant by D-I6; successful maintenance restores the derived soft target. These are size guarantees, not accuracy or churn guarantees.

### 19.2 Behaviour Under Spray

Diffuse observations may spread importance over many cells, but their V-depths depend on the complete competitive history. A low local value can fail threshold eligibility; an entry that has not earned a shallow V-position can fail creation policy. An eligible split can still be refused by prospective admission. None of those tests implies that an already retained terminal is below a later maintenance priority.

Maintenance removes the lowest-priority current terminal until a target is reached. A structurally load-bearing node stays until its descendants are gone; it can then become a terminal candidate in the same maintenance operation. No protected-depth floor shields hot terminals if reaching the target requires their removal. The selected geometric tie rule makes equal-depth choices deterministic but does not minimize churn.

### 19.3 Resource Bound and Host Contraction

With a present effective hard limit $H$, $n(t)\leq H(t)$ at every structural instant under the admission and publication premises of §7. A successful limited public mutation returns with $n\leq L(E,Q)$. In policy-only mode, $H=2Q+1$ and $L=Q$. These bounds count logical nodes; they are not byte-memory, latency or accuracy bounds. With neither input, the budget policy supplies no workload-independent node ceiling.

The expression $R\Delta/((1-\lambda)\theta)$ may describe an intensity balance under a particular attenuation model, but it is not a node-count theorem of this maintenance policy. Attenuation or annihilation alone does not force contraction below the current target. To request a smaller retained graph after a spray, the host lowers the policy limit; successful setting completes current terminal removal and repair before publishing the new target. At a valid target of one, only the root remains. This size result does not restore lost detail or an earlier spatial distribution.

## Chapter 20. Structural Summary

```
   ┌──────────────────────────────────────────────────────────┐
   │              G-Tree (spatial, additively evolving)       │
   │                                                          │
   │              [0, 8)  sum=33, own=10                      │
   │             /            \                               │
   │         [0,4) s=15     [4,8) s=8                         │
   │          own=15          own=8                           │
   │          / \             / \                             │
   │      [0,2) [2,4)    [4,6) [6,8)                          │
   │       s=0   s=0      s=0   s=0                           │
   │       own=0 own=0    own=0 own=0                         │
   │                                                          │
   │  G-nodes have 0, 1, or 2 children.                       │
   │  g.own = direct accumulation. g.sum = own + children.    │
   │  Internal nodes are FROZEN — children intercept traffic. │
   │  Semi-internal nodes are PARTIALLY exposed.              │
   │                                                          │
   │  The bottom contour is the observation-receiving surface.│
   │  Fully exposed cells (no dependents) can be refined.     │
   │  Partially exposed cells (one dependent) can be restored │
   │  through promotion, when creation is admitted.         │
   │  Refinement adds resolution. Eviction removes it.        │
   │  Admitted restoration regrows it after competition.     │
   │  Only unprotected nodes (0 children) can be evicted.     │
   │                                                          │
   │  G-nodes serve as V-entries at multiple levels:          │
   │  contour and above-contour nodes all participate.        │
   └──────────────────────────────────────────────────────────┘
                 │
   ┌─────────────┼────────────────────────────────────────────┐
   │             ▼        V-Tree (tournament bracket)         │
   │                                                          │
   │           SR(33, 3-node, has_evictable=T)                │
   │           ├── L(15)  [0,4)  d=1 exposed=F — FROZEN       │
   │           ├── m₁(8, 3-node, has_evictable=T)             │
   │           │   ├── R(8) [4,8)  d=2 exposed=F — FROZEN     │
   │           │   ├── s₁(0, 2-node, has_evictable=T)         │
   │           │   │   ├── LL(0) [0,2) d=3 exposed=T          │
   │           │   │   └── LR(0) [2,4) d=3 exposed=T          │
   │           │   └── s₂(0, 2-node, has_evictable=T)         │
   │           │       ├── RL(0) [4,6) d=3 exposed=T          │
   │           │       └── RR(0) [6,8) d=3 exposed=T          │
   │           └── root(10) [0,8) d=1 exposed=F — FROZEN      │
   │                                                          │
   │  Entries (V-leaves) = G-nodes. Structural = scaffolding. │
   │  Positive-entry depths obey the qualified mass bound.    │
   │  Exposed flag: exposed cells participate in observation. │
   │  Evictable flag: prunes eviction scan efficiently.       │
   │  Legacy promotion: semi-internal entries that earn       │
   │  promotion create their missing child as a side-effect.  │
   │  Comparisons ignore coordinates; dispatch uses G state.  │
   │  Exact standard totals agree; derived totals may differ.│
   │  Every entry is guaranteed live. No ghost checks needed. │
   └──────────────────────────────────────────────────────────┘
```

**The G-Tree** is a spatial index that grows where the V-Tree authorizes
resolution and shrinks when unprotected contour cells are evicted. Its
bottom contour is a step function of plateaus (§5.6) — the semantic output
unit for spatial queries. The live ordered map projection provides
$O(\log P)$ point queries, range iteration, and an $O(1)$
structural-complexity heartbeat. Its routing topology controls which
V-entries receive observations — the upward shield. Its structure controls
which entries may be evicted — the structural shield.

**The V-Tree** is a tournament where G-node entries compete for attention. Coherent exact nonnegative additive masses have the pointwise and mean sampling bounds of Chapter 18. The native sampler has §6.5's discrete draw law instead. At a usable boundary, traversal reaches live entries; interrupted storage has no such query guarantee.

**The two trees protect each other.** G-routing intercepts direct traffic while both children remain. G-terminal eligibility prevents orphaning during removal. Current V-uncles supply the local key constraint, without requiring the G-parent to be the uncle.

**Geometry is the G-Tree's concern.** V-key comparisons know no coordinates; mutation dispatch still consults G-state.

**Competitive ordering is the V-Tree's concern.** Splitting, restoration and removal jointly depend on G-eligibility, V-position, admission and maintenance.

**Temporal semantics are the user's concern.** Stored accumulation has its carrier's arithmetic. The built-in filter (§14) supports attenuation, amplification and zero-base scaling through one three-parameter function; none alone promises spatial contraction or recovery.

**The design in one sentence.** The G-Tree folds current ledger parts by spatial ancestry; the V-Tree governs those nodes by current importance. Their orders are complementary interfaces, not algebraic inverses.


# Contour Ranges (Extension to the Dual-Tree Value-Stratified Index)

> _Convention._ Unqualified `§` references are to the main body of this document. References within the contour-range part use the prefix `§CR`.

---

## §CR.1 Definition

Plateaus $P_0, P_1, \ldots, P_{P-1}$ are indexed and totally ordered by the endpoint lattice $\mathcal{E} = \lbrace a_0, a_1, \ldots, a_{P-1}\rbrace \cup \lbrace 2^N\rbrace$, where $a_j$ is the contour step coordinate at which plateau $P_j$ begins (P-I1). Each plateau $P_j$ occupies the contour tile $[a_j, a_{j+1})$.

A **contour range** is a contiguous sequence of plateaus:

$$\mathcal{R} = [a_s,\mskip 5mu a_{e+1}) \qquad 0 \leq s \leq e < P$$

selecting every plateau whose contour step coordinate falls in the half-open interval: $P_s, P_{s+1}, \ldots, P_e$. The spatial extent is:

$$\mathop{\mathrm{span}}(\mathcal{R}) = [a_s,\mskip 5mu a_{e+1})$$

No plateau is partially included. Every constituent plateau's full contour tile lies within the span.

**Terminal cases.**

- When $s = e$: the contour range contains a single plateau $P_s$. Its span is $[a_s, a_{s+1})$ — the plateau's contour tile.
- When $s = 0$ and $e = P - 1$: the contour range spans the full domain $[0, 2^N)$.
- The upper sentinel $a_{e+1} = 2^N$ when $e = P - 1$ (the last plateau).

The indices label the mathematical order; the public selector returns endpoint keys. A stored ordered map provides predecessor/successor searches in $O(\log P)$, not constant-cost ranks or logarithmic numeric index selection. Iterating $k$ selected plateaus costs $O(\log P+k)$; obtaining an uncached map additionally requires building it.

---

## §CR.2 Basis Set

### §CR.2.1 Definition

The **basis set** of a contour range $\mathcal{R} = [a_s, a_{e+1})$ is the set of G-nodes returned by the segment-tree decomposition of §CR.8.1 applied to $(G_\text{root}, a_s, a_{e+1})$.

The segment-tree decomposition recurses through the G-Tree, selecting nodes by three mechanisms:

- **Fully-contained selection.** A G-node whose entire interval $[R.l, R.r)$ falls within $[a_s, a_{e+1})$ is selected directly. This applies to terminals, internals, and semi-internals alike — the node's internal structure is irrelevant.
- **Semi-internal early selection.** A semi-internal G-node that is not fully contained, but whose present-child half and absent-child half both overlap the range, is selected directly. This prevents the double-counting that would result from recursing into the present child (selecting descendants) and then also selecting the semi-internal for an absent right child (whose `.sum` already includes those descendants). An absent left child would already return before right recursion. See §CR.8.1 for the algorithm and §CR.8.4 for the correctness argument.
- **Boundary selection.** A semi-internal G-node where only the absent child's territory overlaps the range (the present child's territory does not) is selected at the boundary.

The decomposition terminates at each selected node — no descendant of a selected node is separately selected. This gives an antichain, not a minimum-cardinality cover among all possible whole-node supports. The guarded recursion, rather than that informal optimisation, defines which nodes are selected.

### §CR.2.2 Coverage

Each basis element $R$ has a **coverage** — the portion of $[a_s, a_{e+1})$ that $R$ is responsible for tiling:

| Selection path in the algorithm                                          | Coverage of $R$                                            |
| ------------------------------------------------------------------------ | ---------------------------------------------------------- |
| Fully-contained check (`start ≤ R.l` and `R.r ≤ end`)                    | $[R.l,\mskip 5mu R.r)$                                             |
| Semi-internal early selection (both halves overlap, not fully contained) | $[R.l,\mskip 5mu R.r) \mskip 5mu\cap\mskip 5mu [a_s,\mskip 5mu a_{e+1})$                   |
| Boundary selection (only absent half overlaps)                           | Uncovered half of $[R.l,\mskip 5mu R.r) \mskip 5mu\cap\mskip 5mu [a_s,\mskip 5mu a_{e+1})$ |

A fully-contained element covers its entire G-node interval. A semi-internal selected by early selection covers the intersection of its full interval with the range; the excess (if any) is boundary thatching (§CR.3). A boundary-selected semi-internal covers only its uncovered half that falls within the range; its surviving child's territory constitutes boundary thatching.

> _Note (context-dependent coverage)._ The same G-node can appear as a basis element for different contour ranges with different coverages. A semi-internal node fully contained in a wide range has coverage equal to its full interval. The same node appearing via early selection in a narrower range has coverage equal to its interval intersected with that range. The coverage is a property of the (node, range) pair, not of the node alone. §CR.14.7 demonstrates this with a concrete example.

### §CR.2.3 Derived Properties

> **Theorem (Complete Cover, CR-I2).** $\bigcup_{R \in \text{basis}} \text{coverage}(R) = [a_s, a_{e+1})$.
>
> _Proof._ Every point in the range is reached by exactly one recursive path that terminates at a basis element. The three selection mechanisms are exhaustive for any node whose interval overlaps the range: (1) the fully-contained check handles nodes entirely within the range; (2) the semi-internal early selection handles semi-internals straddling the range boundary where both halves overlap; (3) the original boundary and child-recursion logic handles all remaining cases (internal nodes recurse into both children, and semi-internals where only the absent half overlaps are selected directly). In all cases, the selected node's coverage includes the portion of the range that the recursive path was responsible for. No point in the range escapes all three checks. $\square$

> **Theorem (Disjointness, CR-I3).** The coverages of distinct basis elements are pairwise disjoint.
>
> _Proof._ Each recursive call partitions the parent's interval at the midpoint. Left and right subproblems receive disjoint sub-ranges. All three selection mechanisms terminate recursion upon selection (the fully-contained check returns, the semi-internal early selection returns, and the boundary selection returns), so no descendant of a selected node is separately selected. This ensures no ancestor–descendant pair coexists in the basis, which would be the only way for coverages to overlap given the partitioning structure. Distinct recursive paths therefore produce disjoint coverages. $\square$

> **Theorem (Minimality, CR-I4).** No proper ancestor of any basis element is also selected by the decomposition for the same range.
>
> _Proof._ The decomposition is a single top-down recursion. A node is selected only when recursion terminates at it. If an ancestor were also selected, recursion would have terminated at the ancestor and never reached the descendant — a contradiction. $\square$

**Single-plateau reduction.** When $s = e$, $\mathop{\mathrm{span}}(\mathcal{R}) = [a_s, a_{s+1})$. The segment-tree decomposition applied to this interval produces exactly $\mathop{\mathrm{basis}}(P_s)$ as defined in §5.6.1. The semi-internal early selection does not fire for single-plateau ranges because the midpoint of a semi-internal node is always a step coordinate (the depth changes between the present and absent sides), so a single-plateau range — which spans between consecutive step coordinates — cannot overlap both halves of a semi-internal simultaneously.

---

## §CR.3 Thatching

A contour range exhibits thatching at its boundaries in exactly the same way a plateau exhibits thatching at its boundaries. This is the same mechanism at both scales.

### §CR.3.1 What Thatching Is

A basis element's `.sum` accounts for energy across its full G-node interval $[R.l, R.r)$. When this interval extends beyond the basis element's coverage — beyond the contour range's span — the excess energy is **thatching**. The basis element's structural `.sum` is accepted in full; the excess is the price of using whole-node accounting without pro-ration.

### §CR.3.2 Boundary Thatching

A contour range can have thatching at its start ($a_s$) and at its end ($a_{e+1}$). A boundary or early-selected semi-internal basis element has:

- Its coverage inside $[a_s, a_{e+1})$ — this is why it qualifies as a basis element
- Territory extending outside $[a_s, a_{e+1})$ — this is the thatch
- Its `.sum` covering both — the in-range coverage and the out-of-range territory

Thatching can arise from two sources:

1. **Absent-child thatching** (original case). A semi-internal selected via boundary selection drags in its surviving child's `.sum`, which covers territory outside the range.
2. **Present-child thatching** (from early selection). A semi-internal selected via early selection may have part of its present child's territory outside the range. Its `.sum` includes that territory via G-I1.

At most one thatching semi-internal at each boundary. At most two total. This bound holds because the decomposition follows at most one path per boundary, and each path selects at most one semi-internal via early or boundary selection before terminating.

### §CR.3.3 Interior Thatching

Consider two adjacent plateaus $P_j$ and $P_{j+1}$, both inside $\mathcal{R}$, connected by a semi-internal G-node $R$. At the individual-plateau level, $R$ appears as a boundary basis element of one plateau, and the surviving child (or its descendants) appears in the other plateau's basis. The thatching at their shared boundary means $R.\mathop{\mathrm{sum}}$ includes energy also counted by $P_{j+1}$'s basis elements.

**When the semi-internal is fully contained in the range** — both halves fall within $[a_s, a_{e+1})$ — the segment-tree decomposition selects $R$ via the fully-contained check. Recursion terminates at $R$ without separately selecting its surviving child. The child is subsumed. G-I1 makes $R.\text{sum}$ the stored aggregate for $[R.l, R.r)$; IEEE values carry a radius for its represented-leaf reference. The thatching that existed between the two plateaus vanishes: the aggregate is selected once through $R.\mathop{\mathrm{sum}}$.

**When the semi-internal straddles the range boundary** — its full interval extends outside $[a_s, a_{e+1})$ — it is not fully contained. If both halves overlap the range, the semi-internal early selection (§CR.8.1) fires, selecting the node directly and preventing recursion into the present child. The interior thatching is resolved (no double-counting), but boundary thatching is introduced from the portion of the node's interval outside the range. If only the absent half overlaps, the node is selected via boundary selection as before.

More generally, consolidation may select an ancestor even higher than $R$ — any G-node whose full interval falls within the range and subsumes multiple per-plateau basis elements.

### §CR.3.4 Summary

| Location                                | Thatching | Mechanism                                                                                                 |
| --------------------------------------- | --------- | --------------------------------------------------------------------------------------------------------- |
| At start boundary ($a_s$)               | Possible   | Boundary or early-selected semi-internal; surviving-child or present-child territory extends before range |
| At end boundary ($a_{e+1}$)             | Possible   | Boundary or early-selected semi-internal; surviving-child or present-child territory extends past range   |
| Interior (between constituent plateaus) | Resolved  | Fully-contained selection or early selection subsumes semi-internals into whole-node accounting           |

A contour range cares about thatching at its start and end, in exactly the same way a plateau cares about thatching at its start and end.

---

## §CR.4 Basis Consolidation

The basis of a contour range may be strictly smaller than the union of its constituent plateaus' bases. When adjacent plateaus' basis elements are children (or deeper descendants) of a common G-node whose full interval falls within $[a_s, a_{e+1})$, the fully-contained selection picks the ancestor instead. Multiple per-plateau basis elements collapse into one.

This consolidation is what resolves interior thatching (§CR.3.3). It is also what makes multi-plateau energy accounting structurally different from summing individual plateau energies — consolidation introduces **ancestor `.own` energy** that no individual plateau captured (§CR.9).

**Extreme case.** If a valid contour range $[a_s, a_{e+1})$ exactly matches some G-node's interval:

$$\mathop{\mathrm{basis}}(\mathcal{R}) = \lbrace R\rbrace, \qquad E(\mathcal{R}) = R.\mathop{\mathrm{sum}}$$

All internal plateau structure is subsumed by a single node.

**Bound.** $|\mathop{\mathrm{basis}}(\mathcal R)|\leq\max(1,2N)$. At depth below $N$, at most two partial boundary paths continue; a fully contained sibling terminates. Early selection can only shorten these paths. At $N=0$ the full-domain root is the single basis element.

For valid ranges, each selected node in a narrower range is retained or replaced by an ancestor when the range widens (§CR.9.3). Thus $|\mathop{\mathrm{basis}}(\mathcal R)|\leq\sum_{j=s}^{e}|\mathop{\mathrm{basis}}(P_j)|$: each outer basis element contains at least one of the per-plateau basis elements. Strict inequality holds when several such elements consolidate.

---

## §CR.5 First and Last Basis Elements

The first basis element of $\mathcal{R}$ (leftmost in spatial order) covers coordinate $a_s$. It is either the first plateau's first basis G-node, or an ancestor of it produced by consolidation. The last basis element (rightmost) covers the coordinate just before $a_{e+1}$. It is either the last plateau's last basis G-node, or an ancestor of it.

If the first basis element is a semi-internal whose territory extends before $a_s$ (selected via early selection or boundary selection), its `.sum` includes energy outside the range. This is start-boundary thatching.

If the last basis element is a semi-internal whose territory extends past $a_{e+1}$, its `.sum` includes energy outside the range. This is end-boundary thatching.

Consolidation only merges upward — it never splits. The spatial extent of the contour range is anchored at the extremal G-nodes of the first and last constituent plateaus, or at ancestors that contain them.

---

## §CR.6 Energy

The **energy** of a contour range is the sum of its basis elements' sums:

$$\boxed{E(\mathcal{R}) \mskip 5mu=\mskip 5mu \sum_{R \mskip 5mu\in\mskip 5mu \mathop{\mathrm{basis}}(\mathcal{R})} R.\mathop{\mathrm{sum}}}$$

This is the same stored-fold definition as for a single plateau. For algebraic identities, write $x_g=g.\text{own}$ and define $U(\mathcal R)$ as the union of the complete G-subtrees rooted at its basis nodes. Write $W(S)=\sum_{g\in S}x_g$ in exact real arithmetic. The antichain property makes these subtrees disjoint, hence $E(\mathcal R)=W(U(\mathcal R))$ for exact additive sums. For rounded carriers this is the represented-own reference, not necessarily the returned center; the identities below do not assert bitwise equality of differently grouped native folds.

The energy includes boundary thatching at $a_s$ and $a_{e+1}$, because boundary semi-internals' `.sum` values include their out-of-range contributions. This is accepted by definition — the same acceptance that a single plateau makes at its boundaries.

For exact additive parts, the energy does not double-count interior thatching, because basis consolidation (§CR.4) and the semi-internal early selection (§CR.8.1) have already resolved it. However, consolidation introduces a second effect: **ancestor `.own` energy** — the pre-split accumulation of G-nodes that span multiple plateaus and are selected as basis elements only when the range is wide enough to fully contain them. Newly counted own parts can also lie strictly below a newly selected ancestor: membership in the union of selected subtrees, not membership in the basis alone, determines the gain. The interplay between removed duplicate parts and newly included parts governs the relationship with the sum of constituent plateau energies (§CR.9).

---

## §CR.7 Invariants

$$\textbf{CR-I1 (Valid Endpoints):}\quad a_s, a_{e+1} \in \mathcal{E}, \mskip 5mu\mskip 5mu s \leq e, \mskip 5mu\mskip 5mu 0 \leq s < P, \mskip 5mu\mskip 5mu 0 \leq e < P$$

$$\textbf{CR-I2 (Complete Cover):}\quad \bigcup_{\mathop{\mathrm{basis}}(\mathcal{R})} \text{coverage}(R) \mskip 5mu=\mskip 5mu [a_s,\thinspace a_{e+1})$$

$$\textbf{CR-I3 (Disjointness):}\quad \forall\thinspace R \neq R' \in \mathop{\mathrm{basis}}(\mathcal{R}):\mskip 5mu \text{coverage}(R) \thinspace\cap\thinspace \text{coverage}(R') = \emptyset$$

$$\textbf{CR-I4 (Minimality):}\quad \text{No proper ancestor of any basis element is also in the basis for this range}$$

$$\textbf{CR-I5 (Energy):}\quad E(\mathcal{R}) = \sum_{\mathop{\mathrm{basis}}(\mathcal{R})} R.\mathop{\mathrm{sum}}$$

$$\textbf{CR-I6 (Determinism):}\quad \mathop{\mathrm{basis}}(\mathcal{R}) \text{ is uniquely determined by the G-Tree state and } [a_s,\thinspace a_{e+1})$$

$$\textbf{CR-I7 (Consistency):}\quad s = e \implies \mathop{\mathrm{basis}}(\mathcal{R}) = \mathop{\mathrm{basis}}(P_s) \mskip 5mu\text{ and }\mskip 5mu E(\mathcal{R}) = E(P_s)$$

$$\textbf{CR-I8 (Boundary Thatch):}\quad \text{Basis elements whose } \texttt{.sum} \text{ covers territory outside the span occur only at the}$$
$$\text{start and end boundaries, at most one each}$$

> _Note (CR-I2 and CR-I3 use coverage)._ The tiling and disjointness invariants are stated in terms of coverage (§CR.2.2), not in terms of the G-node's full interval. For fully-contained basis elements, coverage equals the full interval. For boundary and early-selected semi-internals, coverage is the intersection of the relevant territory with the range. The proofs appear in §CR.2.3.

---

## §CR.8 Computation

### §CR.8.1 Algorithm

```
function contour_range_basis(g_root, a_s, a_{e+1}) → basis:
    require current lattice endpoints and a_s < a_{e+1}  // CR-I1
    basis ← {}
    decompose(g_root, a_s, a_{e+1}, basis)
    return basis

function decompose(g, start, end, basis):
    if g = null or g.r ≤ start or g.l ≥ end:
        return

    // Fully contained — select as basis element
    if start ≤ g.l and g.r ≤ end:
        basis ← basis ∪ {g}
        return

    m ← midpoint(g.l, g.depth, N)

    // Semi-internal early selection guard.
    //
    // When a semi-internal node is not fully contained but both its
    // present-child half and absent-child half overlap the range,
    // select it directly and return. Without this guard, the algorithm
    // would recurse into the present child (selecting descendants) and
    // then also select the node for the absent child — producing an
    // ancestor–descendant pair in the basis. Since the node's .sum
    // already includes those descendants' .sum values (by G-I1), the
    // result would be double-counted energy and a violation of CR-I4.
    //
    // The guard trades fine-grained present-child decomposition for
    // correctness: the node's .sum covers its full interval, introducing
    // boundary thatching from territory outside the range. This is the
    // same trade-off that single plateaus make at their boundaries.
    left_absent  ← (g.left = null)
    right_absent ← (g.right = null)
    if left_absent ≠ right_absent:       // exactly one child absent: semi-internal
        left_overlaps  ← max(g.l, start) < min(m, end)
        right_overlaps ← max(m, start) < min(g.r, end)
        if left_overlaps and right_overlaps:
            basis ← basis ∪ {g}
            return

    // Standard recursion into children
    if g.left ≠ null:
        decompose(g.left, start, end, basis)
    else if max(g.l, start) < min(m, end):
        // g is semi-internal; only its absent left half overlaps the range.
        // The present (right) child's territory does not overlap.
        basis ← basis ∪ {g}
        return

    if g.right ≠ null:
        decompose(g.right, start, end, basis)
    else if max(m, start) < min(g.r, end):
        // g is semi-internal; only its absent right half overlaps the range.
        // The present (left) child's territory does not overlap.
        basis ← basis ∪ {g}
        return
```

### §CR.8.2 Cost

$O(1+N)$ node visits and at most $\max(1,2N)$ basis elements. A terminal intersecting a valid lattice range is fully contained: its interior has no contour step. It returns before midpoint evaluation, including at final depth and at $N=0$. Arbitrary off-lattice ranges are not inputs to this contour algorithm.

### §CR.8.3 Energy Query

```
function contour_range_energy(g_root, a_s, a_{e+1}) → energy:
    basis ← contour_range_basis(g_root, a_s, a_{e+1})
    return sum(R.sum for R in basis)
```

$O(1+N)$ node visits and basis-fold additions, excluding map construction, selected-plateau counting and numerical-policy costs.

### §CR.8.4 Correctness of the Semi-Internal Early Selection

**Selection rule.** When a partial semi-internal overlaps the range in both halves, select it and stop. With a present left child, omitting the guard can recurse left before selecting the parent for the absent right half, double-counting descendants. With a missing left child, the left boundary branch would already select the parent and return before right recursion; the symmetric guard keeps that result. Thus the guard is necessary for the former traversal order, not newly necessary in both orientations.

An internal node recurses into present children. A terminal intersecting a valid lattice range has already passed the fully-contained return. A semi-internal with only its absent half overlapping selects itself; with only its present half overlapping it recurses. These cases exhaust valid ranges and preserve the antichain.

**Single-plateau ranges (CR-I7).** The guard cannot fire for single-plateau ranges. The midpoint of a semi-internal node is always a step coordinate in $\mathcal{E}$ (the receiver depth changes between the present and absent halves). A single-plateau range $[a_j, a_{j+1})$ spans between consecutive step coordinates, so it cannot overlap both halves of a semi-internal whose midpoint lies at a step coordinate between $a_j$ and $a_{j+1}$ — by definition, that midpoint would be $a_j$ or $a_{j+1}$ itself, placing one half entirely outside the range. Therefore, the guard's firing condition is never satisfied, and single-plateau behavior is identical to the original algorithm.

> **Lemma (midpoint of a semi-internal is a step coordinate).** Let $g$ be a semi-internal G-node with interval $[l, r)$ and midpoint $m = (l + r) / 2$. Its present child covers one half and its absent child covers the other. On the present-child side, all receivers have depth $\geq d_g + 1$ (they are $g$'s present child or its descendants). On the absent-child side, all receivers have depth $d_g$ (the receiver is $g$ itself in its uncovered half). Therefore the receiver depth changes at $m$: the present-child half has depth $\geq d_g + 1$ and the absent-child half has depth $d_g$. By definition (§5.6.4), a step coordinate is a point where receiver depth changes, so $m \in \mathcal{E}$. $\square$

---

## §CR.9 Algebra

### §CR.9.1 Concatenation

For contour ranges $\mathcal{R}_1 = [a_s, a_m)$ and $\mathcal{R}_2 = [a_m, a_{e+1})$ sharing boundary $a_m \in \mathcal{E}$:

$$\mathcal{R}_1 \cdot \mathcal{R}_2 = [a_s,\mskip 5mu a_{e+1})$$

The concatenated range contains all plateaus from $P_s$ through $P_e$.

**Basis consolidation under concatenation.** G-nodes that were boundary thatching elements at $a_m$ in $\mathcal{R}_1$ or $\mathcal{R}_2$ individually may become interior to the concatenation. Consolidation absorbs them upward. Additionally, G-nodes whose full intervals straddle $a_m$ — not captured by either sub-range's basis individually — may now be fully contained and selected by the concatenation's decomposition.

$$|\mathop{\mathrm{basis}}(\mathcal{R}_1 \cdot \mathcal{R}_2)| \mskip 5mu\leq\mskip 5mu |\mathop{\mathrm{basis}}(\mathcal{R}_1)| + |\mathop{\mathrm{basis}}(\mathcal{R}_2)|$$

**Exact additive identity.** Put $U_1=U(\mathcal R_1)$, $U_2=U(\mathcal R_2)$ and $U_C=U(\mathcal R_1\cdot\mathcal R_2)$. Nesting (§CR.9.3) gives $U_1\cup U_2\subseteq U_C$. Define

$$G=W\bigl(U_C\setminus(U_1\cup U_2)\bigr),\qquad T=W(U_1\cap U_2).$$

$$\boxed{E(\mathcal R_1\cdot\mathcal R_2)=E(\mathcal R_1)+E(\mathcal R_2)+G-T.}$$

**Proof sketch.** Count every own part by its membership in $U_1,U_2,U_C$. Parts in neither smaller set contribute $G$; parts in both were counted twice and lose one copy through $T$. All others occur once. This inclusion-exclusion identity also holds for signed additive parts. For nonnegative parts $G,T\geq0$, but their difference has no fixed sign. They depend on the complete ranges and current tree, not on the join coordinate alone.

**Missing gain.** On $[0,8)$, take a full root with own ten; its left child $[0,4)$ has own eight and two children, terminal $[0,2)$ with own seven and full $[2,4)$ with zero own and zero terminal children. The right child $[4,8)$ is terminal with zero own. The receiver depths are respectively two, three and one on $[0,2),[2,4),[4,8)$, so every stated endpoint is in $\mathcal E$. The adjacent ranges $[0,2)$ and $[2,8)$ have energies seven and zero; their union has energy twenty-five. Thus $G=18,T=0$: both the root's ten and its left child's eight are newly included, although only the root is selected in the joined basis.

**Partial duplication.** In §CR.14.10, $[2,4)$ has energy twelve and $[4,16)$ has energy fifty. Their join has energy fifty, with $G=0,T=12$. Charging the present child's whole sum thirty would subtract parts the first range never counted.

### §CR.9.2 Splitting

At any interior plateau boundary $a_m \in \mathcal{E}$ with $s < m \leq e$:

$$\mathcal{R} = [a_s, a_m) \cdot [a_m, a_{e+1})$$

Splitting is the inverse of concatenation. Reading the concatenation identity in the opposite direction:

$$E([a_s, a_m)) + E([a_m, a_{e+1})) \mskip 5mu=\mskip 5mu E(\mathcal{R}) \mskip 5mu-\mskip 5mu G \mskip 5mu+\mskip 5mu T$$

Here $G,T$ are computed from the two halves and their union as in §CR.9.1. Splitting drops newly included parts and can count shared parts twice. The sign of $-G+T$ is indeterminate.

### §CR.9.3 Nesting

**Theorem (counted-set nesting).** For current lattice ranges $\mathcal R_I\subseteq\mathcal R_O$, $U(\mathcal R_I)\subseteq U(\mathcal R_O)$. Consequently $E(\mathcal R_I)\leq E(\mathcal R_O)$ for exact additive nonnegative own parts.

**Proof.** An inner selected node was either fully contained or selected because its absent half intersects the query (including the early guard). Full containment and absent-half intersection persist upon widening. Therefore the outer traversal selects the same node or stops at an ancestor; it cannot descend past it. Every complete subtree counted inside is thus contained in a counted outer subtree. Antichain selection prevents duplicate own parts within either set. Summing nonnegative parts over the inclusion proves the inequality. $\square$

The set inclusion is geometric; the numerical inequality needs exact additive nonnegative parts. It is not asserted merely from P1, nor for signed, Absolute or native rounded totals.

**Counterexample (signed ledger).** On $[0,4)$, let the root have own $-3$, its terminal left child own $2$, and its full right child own zero with two terminal children of own one. There are two plateaus, $[0,2)$ at depth one and $[2,4)$ at depth two. Their energies are both two, while the full-domain energy is one. Thus $E([0,2))=2>1=E([0,4))$.

**Counterexample (rounded centers).** Let $N=4$ and take a full binary right spine with terminal cells $[0,8),[8,12),[12,14),[14,15),[15,16)$ of respective own values $1,1,2^{53},0,0$; all internal owns are zero. The contour lattice is $\lbrace0,8,12,14,16\rbrace$. Binary64 nearest-even subtree folding gives root center $1+(1+(2^{53}+0))=2^{53}$, while left-folding the guarded basis of $[0,14)$ gives $(1+1)+2^{53}=2^{53}+2$. The inner center exceeds the outer center although the exact counted sets are nested. The arithmetic expressions here denote the stated rounded evaluation order.

### §CR.9.4 Energy Algebra Summary

| Operation     | Energy relation                                                  | Direction                                          |
| ------------- | ---------------------------------------------------------------- | -------------------------------------------------- |
| Concatenation | $E(\text{concat}) = E(\mathcal{R}_1) + E(\mathcal{R}_2) + G - T$ | Indeterminate ($G, T \geq 0$ under non-neg `.own`) |
| Splitting     | $E(\mathcal{R}_1) + E(\mathcal{R}_2) = E(\mathcal{R}) - G + T$   | Indeterminate (inverse of concatenation)           |
| Nesting       | $E(\text{inner}) \leq E(\text{outer})$                           | Non-negative (requires non-neg `.own`)             |

These numerical relations use exact additive parts. Under nonnegativity, widening cannot decrease energy; concatenation and splitting have no universal direction because newly included mass and duplicate mass have independent magnitudes. Native rounded folds can regroup operands, so the set identities alone do not prove equalities or ordering of their stored centers.

---

## §CR.10 Properties

### §CR.10.1 Full-Domain Range

$$\mathop{\mathrm{basis}}([0, 2^N)) = \lbrace G_{\text{root}}\rbrace, \qquad E = G_{\text{root}}.\mathop{\mathrm{sum}}$$

All plateaus subsumed. All interior thatching resolved. No boundary thatching — the root has no exterior. The root's `.own` energy — invisible to any individual plateau whose basis does not include the root — is captured by the full-domain range.

### §CR.10.2 Single-Plateau Range (CR-I7)

$$\mathop{\mathrm{basis}}([a_j, a_{j+1})) = \mathop{\mathrm{basis}}(P_j), \qquad E = E(P_j)$$

By construction: the same algorithm applied to the same interval (§CR.8.4 proves the semi-internal early selection does not fire). The contour range's boundary thatching at $a_j$ and $a_{j+1}$ is exactly the plateau's boundary thatching.

### §CR.10.3 Mutation Sensitivity

One elementary split, restoration or terminal removal changes receiver depth on one interval; only its endpoint adjacencies change, so the plateau count changes by at most two (§5.6.6; terminal removal is Lemma 12.2). An outer observation or bulk mutation may contain many such primitives. Endpoint membership and basis validity are different: a mutation can change the basis, its sums and plateau indices while leaving both endpoint coordinates in $\mathcal E$. Recompute against the current tree; surviving keys do not validate a cached basis or energy.

**Re-anchoring.** Against an available current map, floor/ceiling lookups cost $O(\log P)$. Outward snapping takes the floor of the start and ceiling of the end, preserving the original spatial interval. Inward snapping takes the ceiling of the start and floor of the end; if the new start is at least the new end, the result is empty and no contour range exists. These are caller policies, not implicit behavior of `contour_range`. Numeric indices are snapshot-relative. Rebuilding an uncached map is additional work.

**Temporal scaling.** Scaling alone preserves topology and therefore the geometric basis but changes values. Associated repair or budget maintenance may change topology and the lattice. Neither unchanged keys nor a uniform scale validates a previously computed energy; obtain the answer from the resulting ready state.

### §CR.10.4 Cross-Plateau Energy

The plateau energy of a contour range is the sum of its constituent plateaus' individual energies. Where a type names an overlap carrier (§CR.10.5), cross-plateau energy is the contour-range energy less that plateau energy:

$$E_{\times}(\mathcal{R}) = \iota(E(\mathcal{R})) - \sum_{j=s}^{e} \iota(E(P_j))$$

$E_\times$ aggregates the net of consolidation gains and resolved thatching across all interior plateau boundaries within $\mathcal{R}$. For a real-additive ledger its sign can vary even under nonnegative $g.\text{own}$; its magnitude and range obey §CR.10.5:

- $E_\times > 0$ when ancestor `.own` energy gained by consolidation exceeds resolved thatching.
- $E_\times < 0$ when resolved thatching exceeds gained ancestor energy.
- $E_\times = 0$ when the two effects cancel, or when there are no interior semi-internals and no spanning ancestors with non-zero `.own`.

The uniform-depth tree of §16.3.6 has one plateau with root basis, so $E_\times=0$. At the intermediate state in §16.4.4 after LR's removal, the two plateau energies are 23 and zero while the root total is 33; then $E_\times=10>0$. Consolidation, rather than root ownership alone, decides whether the root's own value was omitted.

---

### §CR.10.5 The Energy Carrier

The **plateau energy** of a contour range $\mathcal{R}$ is $\sum_{j=s}^{e}\iota(E(P_j))$. Its **cross-plateau energy** is $E_\times = \iota(E(\mathcal{R})) - \sum_j\iota(E(P_j))$ (§CR.10.4). Both are derived quantities (§2.9.2); neither overlapping sum is first formed in the ledger.

An exact or rounded overlap provider keyed to the ledger and selected for the query (§8.8.4) supplies a carrier $E$. Each $E(P_j)$ and $E(\mathcal{R})$ enters $E$ through the property's map, and the sum and the difference are formed in $E$, so the ledger needs no subtraction. Where no provider is supplied, the structure does not compute the two quantities.

**Multiplicity.** An own value $x_g$ counts in a plateau sum only when that plateau's basis holds an ancestor-or-self of $g$. Each node belongs to at most one basis (§5.6.1), so $x_g$ counts in at most $N + 1$ of the $E(P_j)$ (P-I5).

**Ranges for a real-additive ledger**, meaning one whose values are real numbers aggregated by $+$. Let $A=\sum_g|x_g|$ be the absolute mass. If $m_g$ counts the selected individual plateaus containing part $x_g$ and $b_g\in\lbrace0,1\rbrace$ records its inclusion in the joined range, nesting (§CR.9.3) gives $m_g>0\Rightarrow b_g=1$. Since $m_g\leq N+1$, the cross coefficient satisfies $-N\leq b_g-m_g\leq1$. Therefore

$$\Bigl|\sum_j E(P_j)\Bigr| \leq (N+1)A, \qquad |E_\times| \leq \max(1,N)A$$

With Nonnegative Order, $A = X$ (the total), and more sharply:

$$0 \leq \sum_j E(P_j) \leq (N+1)X, \qquad -NX \leq E_\times \leq X$$

The lower cross-energy bound is attained by a one-child chain of depth N with all mass X at its tip: each of its N+1 plateaus counts X and the full range counts X once. The nonnegative form fails for signed parts. The two-plateau tree in §CR.9.3 has $N=2$, $X=1$ and plateau energy $2+2=4>(N+1)X=3$. A full uniform-depth tree would instead have one plateau with root basis and would not supply this counterexample.

**What an exact carrier must hold.**
- *A nonnegative real-additive ledger with $R \subseteq [0, M]$, for a real $M$ that need not be representable:* every magnitude up to $(N+1)M$. For an unsigned realisation of width $w$, $w + \lceil \log_2(N+1) \rceil + 1$ signed bits suffice.
- *$R$ unbounded above:* no finite magnitude suffices.
- *A signed real-additive ledger whose absolute mass never exceeds a real $A_{\max}$:* every magnitude up to $(N+1)A_{\max}$.
- *Other ledgers:* the type asserting the property vouches for its carrier's range.

A rounded carrier computes the quantities with rounding, as its property states, and carries no range guarantee.

## §CR.11 Summary Table

| Concept                 | Definition                                                                                                                                                      |
| ----------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Contour range**       | $[a_s, a_{e+1})$ — contiguous plateaus $P_s$ through $P_e$, indexed by $\mathcal{E}$                                                                            |
| **Basis set**           | G-nodes returned by segment-tree decomposition with semi-internal early selection — same algorithm framework as single-plateau basis                            |
| **Coverage**            | Per-element portion of the span: full interval (fully contained), range intersection (early-selected semi-internal), or uncovered half (boundary semi-internal) |
| **Energy**              | $\sum_{\text{basis}} R.\mathop{\mathrm{sum}}$ — same formula as single-plateau energy                                                                              |
| **Plateau energy**      | $\sum_{j=s}^{e}E(P_j)$, available only with a selected exact or rounded overlap provider (§CR.10.5) |
| **Cross-plateau energy** | $E(\mathcal{R})-\sum_jE(P_j)$, formed in that same carrier; an undefined rounded result has no numeric value |
| **Start thatching**     | Boundary or early-selected semi-internal at $a_s$ whose territory extends before the range                                                                      |
| **End thatching**       | Boundary or early-selected semi-internal at $a_{e+1}$ whose territory extends past the range                                                                    |
| **Interior thatching**  | Resolved by fully-contained selection and early selection — does not appear in the contour range                                                                |
| **Consolidation gain** | $W(U_C\setminus(U_1\cup U_2))$ — all newly counted own parts, including parts below a newly selected ancestor |
| **First basis element** | First plateau's first G-node, or ancestor via consolidation                                                                                                     |
| **Last basis element**  | Last plateau's last G-node, or ancestor via consolidation                                                                                                       |
| **Basis size** | At most $\max(1,2N)$ and at most the sum of the constituent plateau basis sizes |
| **Computation cost** | Basis traversal $O(1+N)$; public query additionally acquires the map and counts selected plateaus (§CR.12.5) |
| **Single-plateau case** | Identical by construction, including boundary thatching (early selection does not fire)                                                                         |

---

## §CR.12 Plateau Selection

### §CR.12.1 Problem

For $0\leq l\lt r\leq2^N$, select the smallest current contour range containing $[l,r)$. Geometric bounds may be arbitrary representable coordinates; they need not be cell boundaries.

### §CR.12.2 Definition

Let $s=\max\lbrace j:a_j\leq l\rbrace$ and $e=\max\lbrace j:a_j\lt r\rbrace$. The selected plateaus are $P_s,\ldots,P_e$, with enclosing endpoints $(a_s,a_{e+1})$. These indices specify the mathematics; the public selector returns endpoints, not numeric ranks.

### §CR.12.3 Properties

Every plateau meeting $[l,r)$ is selected, and only such plateaus are selected. Thus $[l,r)\subseteq[a_s,a_{e+1})$, with equality exactly when both query endpoints lie in $\mathcal E$. This follows from the strict upper comparison: a plateau starting at $r$ does not overlap the query. The same definition handles integer and floating bounds without subtracting one or taking a floating predecessor.

### §CR.12.4 Algorithm

```
function select_plateaus(l, r) → optional (start, end):
    validate NaN and endpoint kind as in §3.2.4
    r ← min(r, domain_end)
    if l ≥ r: return None
    start ← greatest plateau key ≤ l, or return None
    last ← greatest plateau key < r, or return None
    end ← next plateau key after last, or domain_end
    return (start, end)
```

This interface does not clamp the start. In particular, a negative float start or negative zero has no floor key, although point routing would reach the leftmost receiver (§3.2.4).

### §CR.12.5 Cost

With a current ordered map, selection costs $O(\log P)$; enumerating or counting $k$ selected plateaus adds $O(k)$. A map built on demand costs at least its traversal and construction work; the selector does not acquire logarithmic rank/select merely by using an ordered map. The public contour-range result counts selected plateaus even when no overlap provider is selected, so its work with a ready map is $O(1+N+\log P+k)$, apart from carrier arithmetic.

### §CR.12.6 Composition with Contour Range Construction

```
function contour_range_from_coordinates(g_root, l, r):
    (start, end) ← select_plateaus(l, r), or return None
    return contour_range(g_root, start, end)
```

Selection widens the spatial question. The returned range's uniform energy is evaluated on the widened endpoints, not on the original $[l,r)$. A caller wanting both questions must also call `range_sum(l..r)`.

## §CR.13 Uniform-Within-Cell Energy

### §CR.13.1 Problem

For an arbitrary interval $R=[l,r)$, attribute each stored own part uniformly across its full cell. This answers a spatial model, unlike contour energy, which counts selected whole subtrees with thatching.

### §CR.13.2 Definition

In the exact real-additive model let $x_g=g.\mathrm{own}$ and $J_g=[g.l,g.r)$. Define

$$f_g(R)=\frac{\max(0,\min(g.r,r)-\max(g.l,l))}{g.r-g.l},\qquad Q(R)=\sum_g f_g(R)x_g.$$

The recursive `range_sum` of §5.5.2 computes this expression when all shares and sums are exact. Fully contained subtrees contribute their whole sums. With dyadic boundaries each fraction is dyadic, not necessarily a ratio of two powers of two: $3/8$ is an example.

The public field `exact_energy` retains its existing name but holds the uniform-within-cell range answer. That name promises neither exact historical attribution nor unrounded arithmetic. The implemented shares, cap and checked folds follow §5.5.2; they need not equal $Q$ bit for bit.

### §CR.13.3 Algorithm

Use §5.5.2's single range-sum procedure, including its endpoint resolution, share cap and checked additions. There is no separate uncapped arithmetic path for contour results.

### §CR.13.4 Cost

The traversal visits $O(1+N)$ nodes. There are at most two partial boundary paths, with fully covered sibling subtrees returned at once; a depth-zero root still takes one visit. Arithmetic cost is additional.

### §CR.13.5 The Uniform-Within-Cell Assumption

An own part can combine pre-split observations, absorbed child mass and observations routed to a vacated half. Its original locations are not recoverable from that total. Uniform pro-ration is a model choice, not a best estimator without a loss function and prior. Even an aligned query can need ancestor shares (§5.5.2). Contour energy avoids pro-ration, accepting whole-subtree thatching instead; it is not thereby an exact count for its spatial interval.

### §CR.13.6 Relationship to Contour Range Energy

For a current contour range $R$, let $U=U(R)$ be the set of counted own parts (§CR.6). In exact additive arithmetic define

$$B=\sum_{g\in U}(1-f_g(R))x_g,\qquad A=\sum_{g\notin U}f_g(R)x_g.$$

$$\boxed{E(R)=Q(R)+B-A.}$$

**Proof.** Separate the sum defining $Q$ into $g\in U$ and $g\notin U$; adding $B$ makes each counted coefficient one and subtracting $A$ removes every uncounted coefficient. Membership in $U$, not membership in the basis, is decisive: a descendant of a selected node is already counted even when it is not selected itself.

For nonnegative parts $B,A\geq0$. The former is uniformly attributed mass outside $R$ from counted subtrees; the latter is the share inside $R$ from uncounted parts. Neither dominates. Signed parts retain the identity but not these signs. Derived numerical differences require the carrier of §CR.10.5; native rounded centers do not acquire this exact identity from their support sets.

| Condition in the exact model | Relation |
| --- | --- |
| $B=A$ | $E(R)=Q(R)$ |
| Full domain | $B=A=0$, so $E(R)=Q(R)$ |
| $B=0,A>0$ | $E(R)\lt Q(R)$ |
| $B>0,A=0$ | $E(R)>Q(R)$ |

### §CR.13.7 When to Use Which

| Question | Answer and limit |
| --- | --- |
| Structural energy of a plateau group | $E(R)$; consistent with individual plateau energy, with no universal spatial upper/lower guarantee |
| Structural decomposition | Guarded basis; minimal under its selection rule, not among arbitrary overlapping supports |
| Uniform spatial attribution | $Q(R)$ in the exact model, or `range_sum` with its declared arithmetic; arbitrary coordinate endpoints |
| Total stored domain energy | Both public paths return the stored root total |
| Historical mass in a proper interval | Neither answer determines it; the root-own counterexample of §5.5.2 applies |

### §CR.13.8 Composition with Plateau Selection

```
function query_range(g_root, l, r):
    (start, end) ← select_plateaus(l, r), or return None
    structural ← contour_range(g_root, start, end)
    original_uniform ← range_sum(g_root, l, r)
    return (structural, original_uniform)
```

The structural result's `exact_energy` concerns $[start,end)$, while `original_uniform` concerns $[l,r)$. The identity in §CR.13.6 compares energies on the same interval. With an available map and $k$ selected plateaus, public work is $O(1+N+\log P+k)$, plus carrier arithmetic.

---

## §CR.14 Worked Examples

### §CR.14.1 First Example: Setup

Domain $[0, 16)$ ($N = 4$). Standard configuration ($T = \mathbb{R}_{\geq 0}$, all $g.\text{own} \geq 0$). A current G-Tree state, interpreted with exact additive arithmetic:

```
[0,16) own=5, sum=50
├── [0,8)  semi-internal (surviving child [4,8)), own=12, sum=32
│   └── [4,8) internal, own=3, sum=20
│       ├── [4,6) terminal, own=9, sum=9
│       └── [6,8) terminal, own=8, sum=8
└── [8,16) internal, own=6, sum=13
    ├── [8,12) terminal, own=4, sum=4
    └── [12,16) terminal, own=3, sum=3
```

The semi-internal `[0,8)` lost its left child `[0,4)` in a prior eviction. Its uncovered half is `[0,4)`, and its surviving child is `[4,8)`.

**Verification of G-I1:**

- `[4,8).sum = 3 + 9 + 8 = 20` ✓
- `[0,8).sum = 12 + 20 = 32` ✓ (semi-internal: one child only)
- `[8,16).sum = 6 + 4 + 3 = 13` ✓
- `[0,16).sum = 5 + 32 + 13 = 50` ✓

**Contour:** `[0,4)` at depth 1 (uncovered half of `[0,8)`), `[4,6)` and `[6,8)` at depth 3 (terminals, children of `[4,8)` at depth 2), `[8,12)` and `[12,16)` at depth 2.

**Plateaus:**

| Plateau | Depth | Contour tile | Basis        | Energy |
| ------- | ----- | ------------ | ------------ | ------ |
| $P_0$   | 1     | $[0,4)$      | $\lbrace[0,8)\rbrace$  | 32     |
| $P_1$   | 3     | $[4,8)$      | $\lbrace[4,8)\rbrace$  | 20     |
| $P_2$   | 2     | $[8,16)$     | $\lbrace[8,16)\rbrace$ | 13     |

$\mathcal{E} = \lbrace 0, 4, 8, 16\rbrace$. Three plateaus.

Note: $P_0$'s basis element `[0,8)` is semi-internal. It was selected as a boundary element — its uncovered half `[0,4)` matches $P_0$'s tile, but its surviving child `[4,8)` extends into $P_1$'s territory. This is **boundary thatching**: $P_0$'s energy (32) includes `[4,8).sum` = 20, which also appears as $P_1$'s energy.

Sum of individual plateau energies: $32 + 20 + 13 = 65$.

---

### §CR.14.2 Contour Range: Full Domain

$\mathcal{R} = [0, 16)$. Algorithm: `[0,16)` is fully contained ($0 \leq 0$ and $16 \leq 16$). Basis $= \lbrace[0,16)\rbrace$. Energy $= 50$.

**Cross-plateau energy:**

$$E_\times = E(\mathcal{R}) - \sum_{j} E(P_j) = 50 - 65 = -15$$

The deficit of 15 decomposes into two competing effects:

- **Consolidation gain** $G = 5$: `[0,16).own` — the root is selected by the concatenation but by neither sub-range.
- **Resolved thatching** $T = 20$: $P_0$'s boundary thatching counted `[4,8).sum` = 20 in both $P_0$ and $P_1$; the full-domain range counts it once.
- Net: $G - T = 5 - 20 = -15$. ✓

**Thatching dominates.** The resolved double-counting (20) far exceeds the gained ancestor `.own` (5).

---

### §CR.14.3 Contour Range: Left Half

$\mathcal{R} = [0, 8)$. Algorithm:

- `[0,16)` partially overlaps `[0,8)`.
- Left child `[0,8)`: $0 \leq 0$ and $8 \leq 8$ → fully contained → **basis element**.
- Right child `[8,16)`: `g.l = 8 ≥ end = 8` → out of range → skip.

Basis $= \lbrace[0,8)\rbrace$. Energy $= 32$.

This is a two-plateau range ($P_0$ and $P_1$). Sum of individual energies: $32 + 20 = 52$.

$$E_\times = 32 - 52 = -20$$

- Resolved thatching $T = 20$: `[0,8)` as a fully-contained element subsumes both $P_0$'s thatching semi-internal and $P_1$'s basis element `[4,8)`.
- Consolidation gain $G = 0$: `[0,8)` was already $P_0$'s basis element — no new ancestor `.own` is gained.
- Net: $0 - 20 = -20$. ✓

---

### §CR.14.4 Contour Range: Right Half

$\mathcal{R} = [8, 16)$. Algorithm: `[8,16)` fully contained → basis element.

Basis $= \lbrace[8,16)\rbrace$. Energy $= 13$.

Single-plateau range ($P_2$ only). $E_\times = 13 - 13 = 0$. No interior boundaries, no effects.

---

### §CR.14.5 Concatenation

Concatenate $\mathcal{R}_1 = [0, 8)$ and $\mathcal{R}_2 = [8, 16)$:

- $E(\mathcal{R}_1) = 32$
- $E(\mathcal{R}_2) = 13$
- $E(\mathcal{R}_1 \cdot \mathcal{R}_2) = E([0, 16)) = 50$

Checking:

$$E(\text{concat}) = E(\mathcal{R}_1) + E(\mathcal{R}_2) + G - T = 32 + 13 + 5 - 0 = 50 \mskip 5mu\checkmark$$

- Consolidation gain at join point 8: $G = 5$ (`[0,16).own`).
- Resolved thatching at join point 8: $T = 0$ (no semi-internal straddles the join).

**Consolidation gain dominates.** The concatenation is _more_ energetic than the sum of its parts because `[0,16).own` = 5 was invisible to both sub-ranges.

---

### §CR.14.6 Nesting

Inner $= [8, 16)$, outer $= [0, 16)$.

$$E(\text{inner}) = 13 \leq 50 = E(\text{outer}) \mskip 5mu\checkmark$$

Inner $= [0, 8)$, outer $= [0, 16)$.

$$E(\text{inner}) = 32 \leq 50 = E(\text{outer}) \mskip 5mu\checkmark$$

Inner $= [4, 8)$, outer $= [0, 8)$. (Both valid: $4, 8 \in \mathcal{E}$.)

$$E([4,8)) = 20 \leq 32 = E([0,8)) \mskip 5mu\checkmark$$

The gap of 12 is `[0,8).own` = 12. The wider range captures this because `[0,8)` is its basis element; the narrower range's basis element is `[4,8)` (a descendant).

---

### §CR.14.7 Context-Dependent Coverage

The G-node `[0,8)` (semi-internal) has the following roles in the three queries:

| Range          | Selection path                                                    | Coverage of `[0,8)` | Role                                    |
| -------------- | ----------------------------------------------------------------- | ------------------- | --------------------------------------- |
| $P_0 = [0, 4)$ | Boundary selection (uncovered half `[0,4)` overlaps $P_0$'s tile) | $[0, 4)$            | Boundary element; thatches into `[4,8)` |
| $[0, 8)$       | Fully contained ($0 \leq 0$ and $8 \leq 8$)                       | $[0, 8)$            | Interior element; no thatching          |
| $[0, 16)$      | Not selected (subsumed by `[0,16)`)                               | N/A                 | Not a basis element                     |

In $P_0$'s basis, `[0,8)`'s coverage is `[0,4)` — only the uncovered half. In the contour range `[0,8)`'s basis, the same node's coverage is `[0,8)` — the full interval. The surviving child `[4,8)` is inside the range, so the fully-contained check fires.

---

### §CR.14.8 Uniform Energy vs. Contour Range Energy

Uniform energy $Q([0,8))$ (§CR.13):

```
range_sum([0,16), 0, 8):
    [0,16) partially overlaps. own_contribution = 5 × 8/16 = 2.5
    range_sum([0,8), 0, 8):
        Fully contained. Return 32.
    range_sum([8,16), 0, 8):
        g.l = 8 ≥ end = 8. Return 0.
    Return 2.5 + 32 + 0 = 34.5
```

$Q([0,8)) = 34.5$. $E(\mathcal{R}) = 32$.

$$34.5 > 32 \implies Q>E(\mathcal R)$$

Decomposition per §CR.13.6: $E=Q+B-A$.

- $B = 0$: no boundary thatching (the sole basis element `[0,8)` is fully contained — its entire interval is within $[0,8)$).
- $A=2.5$: the pro-rated root own ($5\times8/16$). The root is outside $U$; every own part below `[0,8)` is already in $U$.
- Check: $32 = 34.5 + 0 - 2.5$. ✓

---

### §CR.14.9 Summary of Numerical Results (First Example)

| Range     | Basis                 | $E(\mathcal{R})$ | $\sum E(P_j)$ | $E_\times$ | Dominant effect      |
| --------- | --------------------- | ---------------- | ------------- | ---------- | -------------------- |
| $[0, 16)$ | $\lbrace[0,16)\rbrace$          | 50               | 65            | −15        | Thatching resolution |
| $[0, 8)$  | $\lbrace[0,8)\rbrace$           | 32               | 52            | −20        | Thatching resolution |
| $[8, 16)$ | $\lbrace[8,16)\rbrace$          | 13               | 13            | 0          | None                 |
| $[4, 8)$  | $\lbrace[4,8)\rbrace$           | 20               | 20            | 0          | None                 |
| $[4, 16)$ | $\lbrace[4,8),\mskip 5mu [8,16)\rbrace$ | 33               | 33            | 0          | None                 |

**Concatenation demonstrations:**

| $\mathcal{R}_1$ | $\mathcal{R}_2$ | $E(\mathcal{R}_1) + E(\mathcal{R}_2)$ | $E(\text{concat})$ | $G$ | $T$ | Direction     |
| --------------- | --------------- | ------------------------------------- | ------------------ | --- | --- | ------------- |
| $[0,8)$         | $[8,16)$        | 45                                    | 50                 | 5   | 0   | Gain > thatch |
| $[0,4)$         | $[4,8)$         | 52                                    | 32                 | 0   | 20  | Thatch > gain |
| $[4,8)$         | $[8,16)$        | 33                                    | 33                 | 0   | 0   | Neither       |

The three cases demonstrate all three regimes: gain-dominant, thatch-dominant, and balanced.

**Uniform decomposition for every lattice range.** The same own parts give:

| Range | $E$ | $Q$ | $B$ | $A$ |
| --- | --- | --- | --- | --- |
| $[0,4)$ | 32 | 7.25 | 26 | 1.25 |
| $[4,8)$ | 20 | 27.25 | 0 | 7.25 |
| $[8,16)$ | 13 | 15.5 | 0 | 2.5 |
| $[0,8)$ | 32 | 34.5 | 0 | 2.5 |
| $[4,16)$ | 33 | 42.75 | 0 | 9.75 |
| $[0,16)$ | 50 | 50 | 0 | 0 |

Each row satisfies $E=Q+B-A$. For example, $B([0,4))=12/2+20=26$ is the portion of the selected left subtree attributed outside the range, while $A([0,4))=5/4=1.25$ is the root share.

---

### §CR.14.10 Second Example: Semi-Internal Early Selection

This example demonstrates the semi-internal early selection guard (§CR.8.1) on a contour range where the range boundary falls inside the present-child territory of a semi-internal node.

**G-Tree state.** Domain $[0, 16)$ ($N = 4$).

```
Root [0,16) internal, own=10, sum=60
├── [0,8) semi-internal (LEFT child [0,4) present, right ABSENT), own=15, sum=45
│   └── [0,4) internal, own=10, sum=30
│       ├── [0,2) terminal, own=8, sum=8
│       └── [2,4) internal, own=6, sum=12
│           ├── [2,3) terminal, own=4, sum=4
│           └── [3,4) terminal, own=2, sum=2
└── [8,16) terminal, own=5, sum=5
```

The semi-internal `[0,8)` has its left child `[0,4)` present and its right child `[4,8)` absent. Its uncovered half is `[4,8)`. The present child's subtree has non-uniform depth — the contour changes at coordinate 2.

**Verification of G-I1:**

- `[2,3).sum = 4` ✓ `[3,4).sum = 2` ✓
- `[2,4).sum = 6 + 4 + 2 = 12` ✓
- `[0,2).sum = 8` ✓
- `[0,4).sum = 10 + 8 + 12 = 30` ✓
- `[0,8).sum = 15 + 30 = 45` ✓
- `[8,16).sum = 5` ✓
- `[0,16).sum = 10 + 45 + 5 = 60` ✓

**Contour:** `[0,2)` at depth 3, `[2,3)` and `[3,4)` at depth 4, `[4,8)` at depth 1 (uncovered by `[0,8)`), `[8,16)` at depth 1.

**Plateaus:**

| Plateau | Depth | Contour tile | Basis                 | Energy |
| ------- | ----- | ------------ | --------------------- | ------ |
| $P_0$   | 3     | $[0,2)$      | $\lbrace[0,2)\rbrace$           | 8      |
| $P_1$   | 4     | $[2,4)$      | $\lbrace[2,4)\rbrace$           | 12     |
| $P_2$   | 1     | $[4,16)$     | $\lbrace[0,8),\mskip 5mu [8,16)\rbrace$ | 50     |

$\mathcal{E} = \lbrace 0, 2, 4, 16\rbrace$. Three plateaus. $P_2$'s basis element `[0,8)` is the semi-internal — selected because its uncovered half `[4,8)` falls in $P_2$'s tile. Its `.sum = 45` includes `[0,4).sum = 30`, which is thatching from $P_0$ and $P_1$ territory.

Sum of individual plateau energies: $8 + 12 + 50 = 70$.

---

### §CR.14.11 Contour Range [2, 16) — With Early Selection

The contour range $[2, 16)$ spans $P_1$ and $P_2$: $a_s = 2 \in \mathcal{E}$, $a_{e+1} = 16 \in \mathcal{E}$.

**Algorithm trace:**

```
decompose([0,16), 2, 16):
  Not fully contained (2 > 0). m = 8.
  Left child [0,8):
    Not fully contained (2 > 0). m = 4.
    Semi-internal check: left child [0,4) present, right child null.
      left_absent = false, right_absent = true → semi-internal.
      left_overlaps: max(0, 2) = 2 < min(4, 16) = 4? YES.
      right_overlaps: max(4, 2) = 4 < min(8, 16) = 8? YES.
    ★ Both overlap → early selection. ADD [0,8). Return.

  Right child [8,16):
    Fully contained (2 ≤ 8 and 16 ≤ 16). ADD [8,16). Return.
```

**Result:** basis $= \lbrace[0,8),\mskip 5mu [8,16)\rbrace$. Energy $= 45 + 5 = 50$.

**Boundary thatching:** the selected node's span is $[0,8)$ and its coverage in this query is $[2,8)$. Its whole sum includes parts uniformly attributable to $[0,2)$ outside the query. This is start-boundary thatching from early selection; the reported coverage does not change the stored own parts counted in $U$.

**Nesting:** $E([2,16)) = 50 \leq 60 = E([0,16))$. ✓

---

### §CR.14.12 What Would Go Wrong Without the Guard

Without the semi-internal early selection, the algorithm would proceed as follows on the same range $[2, 16)$:

```
decompose([0,8), 2, 16):
  Not fully contained. m = 4.
  [NO GUARD — proceed to standard recursion]
  Left child [0,4) exists → recurse:
    decompose([0,4), 2, 16):
      Not fully contained (2 > 0). m = 2.
      Left child [0,2): g.r = 2 ≤ start = 2. Return.
      Right child [2,4): fully contained (2 ≤ 2, 4 ≤ 16). ADD [2,4).
  Right child of [0,8): NULL.
    max(4, 2) = 4 < min(8, 16) = 8? YES. ADD [0,8). Return.
```

**Buggy result:** basis $= \lbrace[2,4),\mskip 5mu [0,8),\mskip 5mu [8,16)\rbrace$. Energy $= 12 + 45 + 5 = 62$.

**Double-counting:** `[0,8).sum = 45` includes `[0,4).sum = 30`, which includes `[2,4).sum = 12`. The energy from `[2,4)` is counted twice: once directly (12) and once as a component of `[0,8).sum`.

**CR-I4 violated:** `[0,8)` is a proper ancestor of `[2,4)`; both are in the basis.

**Nesting violated:** $E([2,16)) = 62 > 60 = E([0,16))$ — a sub-range has more energy than the full domain.

The early selection guard prevents this by selecting `[0,8)` at the semi-internal check and returning _before_ recursing into `[0,4)`.

---

### §CR.14.13 Off-Lattice Range [0, 8)

Here $8\notin\mathcal E$: the last plateau is $[4,16)$. The public `contour_range(0,8)` therefore returns `None`. If the basis procedure is applied directly to this particular interval, the full-containment check selects $[0,8)$ and returns its sum 45 before the guard. This raw decomposition is not a public contour-range result, and does not license arbitrary off-lattice calls to that procedure.

The public `range_sum(0..8)` is valid and returns $10\times8/16+45=50$. The five from root own is present even though the query boundaries match a stored child's cell.

### §CR.14.14 Energy Decomposition (Second Example)

For the contour range $[2, 16)$ with the guarded basis $\lbrace[0,8),\mskip 5mu [8,16)\rbrace$:

Uniform energy:

```
range_sum([0,16), 2, 16):
  [0,16) partially overlaps. own share = 10 × 14/16 = 8.75.
  Left child [0,8):
    [0,8) partially overlaps. own share = 15 × 6/8 = 11.25.
    Left child [0,4):
      [0,4) partially overlaps. own share = 10 × 2/4 = 5.
      [0,2): g.r = 2 ≤ start = 2. Return 0.
      [2,4): fully contained. Return 12.
      Return 5 + 0 + 12 = 17.
    Right child: null. Return 0.
    Return 11.25 + 17 = 28.25.
  Right child [8,16): fully contained. Return 5.
  Return 8.75 + 28.25 + 5 = 42.
```

$Q([2,16)) = 42$. $E(\mathcal{R}) = 50$.

Decomposition per §CR.13.6:

$$E=Q+B-A$$

$B$ = boundary thatching from `[0,8)` covering territory $[0, 2)$ outside the range.

$$B = \text{range\char95 sum}([0,8), 0, 2) = 15 \times \tfrac{2}{8} + \text{range\char95 sum}([0,4), 0, 2)$$
$$= 3.75 + \bigl(10 \times \tfrac{2}{4} + 8\bigr) = 3.75 + 13 = 16.75$$

$A$ is the share from `[0,16)`, the sole partially overlapping node outside $U$. The intermediate `[0,4)` is inside $U$ and must not be added again to $A$.

$$A = 10 \times 14/16 = 8.75$$

Check: $50 = 42 + 16.75 - 8.75 = 50$. ✓

---

### §CR.14.15 Summary of Numerical Results (Second Example)

| Range | Guarded basis | $E$ | $Q$ | $B$ | $A$ | Exact identity |
| --- | --- | --- | --- | --- | --- | --- |
| $[0,16)$ | $\lbrace[0,16)\rbrace$ | 60 | 60 | 0 | 0 | $60=60$ |
| $[0,2)$ | $\lbrace[0,2)\rbrace$ | 8 | 18 | 0 | 10 | $8=18-10$ |
| $[2,4)$ | $\lbrace[2,4)\rbrace$ | 12 | 22 | 0 | 10 | $12=22-10$ |
| $[4,16)$ | $\lbrace[0,8),[8,16)\rbrace$ | 50 | 20 | 37.5 | 7.5 | $50=20+37.5-7.5$ |
| $[2,16)$ | $\lbrace[0,8),[8,16)\rbrace$ | 50 | 42 | 16.75 | 8.75 | $50=42+16.75-8.75$ |
| $[0,4)$ | $\lbrace[0,4)\rbrace$ | 30 | 40 | 0 | 10 | $30=40-10$ |

All endpoints in this table lie in $\mathcal E$. The off-lattice raw decomposition of §CR.14.13 instead gives $45=50+0-5$; the public contour result is absent.

**Partial duplication at the join.** For $[2,4)$ and $[4,16)$, $U_1\cap U_2$ is exactly the subtree $[2,4)$ of total twelve. Their union already equals $U([2,16))$, so $G=0$. Thus $12+50+0-12=50$. Subtracting the whole present-child total thirty would be wrong.

**Nesting.** The current lattice intervals satisfy $E([0,2))=8\leq30=E([0,4))\leq60$, and $E([2,4))=12\leq50=E([2,16))\leq60$. These are exact nonnegative examples of counted-set inclusion, not a test on the off-lattice interval $[0,8)$.

# The Progressive Entropic-Wavelet Exposure Image

## Output of the Dual-Tree Value-Stratified Index

> _Convention._ Unqualified section references in this part name its own sections. A reference prefixed `§IDEA M-` names a main-body section of this same document.

---

## Chapter 1. What It Is

The Dual-Tree Value-Stratified Index (G-V Graph) is a living structure. It grows under eligible observations, contracts when maintenance requires it, and restructures through competition. Its state records current ledger values and retained resolution, not a statistical decision about which observations were noise.

The **Progressive Entropic-Wavelet Exposure Image** (PEWEI) is a static reading of that state. It is to the G-V Graph what a photograph is to a scene: a snapshot of a dynamic process, taken at a moment. The snapshot retains current own datums; it does not reconstruct the full measurement history.

The PEWEI is extracted by a single breadth-first walk of the V-Tree (§9), reading existing node fields and separately copying root_total. A child fold and a guarded baseline ratio are derived per transition. The spatial decomposition and competitive V-depth ordering were produced by the observations, policy and maintenance that built the graph.

The same observations supply both the ledger and any proposed calibration data. No separate estimation pass is needed to read the baselines, but independent noise information does not follow. §6 states the provenance and statistical premises.

---

## Chapter 2. Structure

A PEWEI carries required root_total in the accumulator carrier, copied from the G-root's stored subtree total at extraction, independently of its ordered **layers** at V-depths. Empty visible layers do not imply zero total. The unreleased geometry_version remains 2; no child mask is added. A fresh empty graph carries its stored zero. Remove total_energy and try_total_energy in favor of the field; try_visible_energy folds only stored transition baselines and terminal totals, in layer order, and can fail on unrepresentable addition. Within each layer, two populations of nodes appear:

**Phase transition nodes.** These are V-entries backed by G-nodes with retained sub-scale cells (internal or semi-internal — at least one G-child). Each carries:

| Field                  | Source         | Meaning                                                  |
| ---------------------- | -------------- | -------------------------------------------------------- |
| Region $[l, r)$        | G-node range   | The spatial domain of this transition                    |
| Baseline $B$           | $g.\text{own}$ | Direct accumulation at this node (see note below)        |
| Total $S$ | $g.\text{sum}$ | Stored subtree total; ancestral own is separate |
| Child fold R (children_total) | Checked immediate-child sum | Current left-plus-right stored subtree totals, absent child zero |
| Baseline ratio $R / B$ | Derived        | Refinement relative to baseline ($B > 0$ guard required) |

**Terminal nodes.** These are V-entries backed by terminal G-nodes (zero children). Each carries:

| Field           | Source                        | Meaning                                           |
| --------------- | ----------------------------- | ------------------------------------------------- |
| Region $[l, r)$ | G-node range                  | The spatial domain of this measurement            |
| Intensity I | Stored g.sum | Terminal subtree total; equals own under exact coherence |

Node::residual_refinement() instead computes stored total minus own. The two meanings agree under exact additive coherence, not under rounding: baseline $2^{53}$ and child fold one can give stored total $2^{53}$ and residual zero. The public names distinguish them; the baseline ratio uses children_total. Identities below that equate R with S−B assume exact additive coherence; rounded child folds and parent residuals keep their distinct meanings.

Phase transition nodes record **where children remain**. Terminal nodes record **the current finest retained subdivision**. Neither population by itself identifies historical point mass in its region: earlier ancestor own remains at the ancestor.

> **Baseline semantics depend on G-node state.** The baseline $B = g.\text{own}$ carries different provenance for different node states:
>
> | G-node state            | Baseline contains                                                                                        | Character                                 |
> | ----------------------- | -------------------------------------------------------------------------------------------------------- | ----------------------------------------- |
> | Internal (2 children) | Current own, possibly including earlier absorption/receiving/filtering | Fixed against new observations while both children remain |
> | Semi-internal (1 child) | Current own from direct receipt, absorption and any filtering | Hybrid of retained history and ongoing receipt |
>
> For fully internal nodes, B is fixed against new observations, but is a pristine pre-refinement measurement only under §6.1's provenance conditions. For semi-internal nodes, $B$ is contaminated by post-split events: it includes energy folded in from the removed child (§IDEA M-12.5 Step 5) and fresh observations in the vacated half. The baseline ratio $R / B$ has correspondingly different interpretations in the two cases. §6 develops the consequences.
>
> The baseline ratio requires a positive denominator and supported scalar division. A pristine Standard split has $B>\theta>0$, but filtering can later make it zero. Common positive exact scaling of B and R leaves R/B unchanged; depth-selective scaling need not. At zero base, positive-exponent parts vanish, while a zero-exponent target root remains (§IDEA M-14.3). The ratio is read only after the resulting parts and folds are current.

---

## Chapter 3. The Layer Ordering

The PEWEI emits one layer per V-Tree depth. This is competitive depth order, not value rank or geometric depth order. Empty positions preserve V-depth indices.

**Counterexample.** Let the V-root have children $[1,T,T]$, with T an arbitrarily large balanced subtree of equal leaf masses greater than one. The unit entry appears at depth one while arbitrarily many heavier entries appear later; all max-uncle constraints hold. No bounded rank error follows.

A record can be visible without being spatially usable. Its activation depth for the parent-connected descent is the maximum V-depth of the G entries on its root-to-record ancestry. An orphan behind a hidden parent remains inside the coarser total until that chain is visible.

Early layers may be empty — containing only structural scaffolding whose entry-children appear at the next depth. This is normal. The first non-empty layer in a typical tree is layer 1.

Under §IDEA M-18.2's coherent exact nonnegative additive-mass premises, sampling those same masses gives:

$$E[d]\leq1+\frac{5H}{3\log_2 3}.$$

where $H$ is the Shannon entropy of the importance distribution. This is a mean-depth bound, not a significance-ordering or rounded-probability guarantee. Two entries at the same V-Tree depth may have different importances, and an entry at depth $k+1$ may outweigh one at depth $k$ without being in violation (its uncle is still heavier). The layer ordering is V-depth order; no quantitative rank-approximation guarantee follows.

---

## Chapter 4. Progressive Reconstruction

A PEWEI supports reconstruction at any truncation depth, but reconstruction is not naive summation. Because phase transition nodes' totals ($g.\text{sum}$) include their descendants' contributions, simply summing all visible nodes would double-count. A top-down reconstruction algorithm (§10) resolves this by distinguishing each transition's **baseline** ($g.\text{own}$, used as additive background when children are visible) from its **total** ($g.\text{sum}$, used as a lump substitute when children are truncated). The mechanism is developed fully in §10; the properties that result are:

- **The domain is covered at every cutoff, including an empty prefix.** The independent root_total supplies the initial assigned total. RC-I1 conserves representable nonnegative integer mass; rounded reconstruction retains §10.4's numerical qualifications. A visible orphan remains unplaced until its ancestry appears.

- **Each layer exposes another V-depth.** Its entries need not be the next largest by weight. A layer can make additional spatial detail available when the required ancestor context is present; the sampling theorem supplies no rank or reconstruction-error guarantee.

- **The exact additive model has a depth bound.** Under §IDEA M-18.1's premises, each positive entry obeys its pointwise weight/depth inequality. This does not order all entries by weight or prove a best k-term approximation. The mean bound of §IDEA M-18.2 additionally samples those same masses; native rounded probabilities need their own error account.

| Cutoff | Reconstruction |
| --- | --- |
| No root record visible | One full-domain span carrying root_total |
| Root visible, children hidden | The root's assigned total remains coarse |
| Prefix through V-depth k | Parent-connected visible records can activate subdivisions; other records remain inside coarse totals |
| Complete image, full cutoff | Retained geometry is available; ancestral own is still distributed by the chosen background model |

No cutoff is a best-approximation or noise-rejection certificate.
**Reconstruction is additive, not replacement.** Each transition's baseline persists as uniform background beneath finer-scale detail added by its children. §10.2 develops why naive replacement is incorrect and demonstrates the energy accounting failure it produces.

---

## Chapter 5. The Wavelet Decomposition

The G-Tree is an adaptive multi-resolution decomposition of the domain $[0,2^N)$. Its parallel to wavelet transforms is structural, not an algebraic identity:

| Haar quantity | G-Tree parallel | Limit |
| --- | --- | --- |
| Scaling (coarse approximation) | Current own B | Pristine pre-split provenance requires §6.1 |
| Detail (signed contrast) | $S_L-S_R$ under supported subtraction | Child fold $R=S_L+S_R$ is not contrast |
| Zero detail | Equal left/right values | Eviction does not imply equality or zero mass |

Under exact addition, B, $S_L$ and $S_R$ are three quantities with $S=B+S_L+S_R$. B and $S_L-S_R$ alone do not determine S: $(B,S_L,S_R)=(0,1,1)$ and $(0,2,2)$ have the same baseline and contrast but totals two and four. Keeping both baseline and child fold permits reconstruction; it is not an orthogonal wavelet transform.

The decomposition is adaptive in two ways. Geometry follows eligible observations, restoration and removal under the budget; competitive V-depth determines extraction order (§3). Neither adaptation proves that smooth regions stay coarse or structured regions become fine. A repeatedly observed missing half can stay coarse under the existing guards (§IDEA M-13.2).

**Benchmark cascading.** Along a G-ancestor chain, current own values supply local data at several scales. The V-uncles used for competition need not be these G-ancestors. Bootstrap and catalytic splits need not follow a promotion; restoration can retain absorbed mass. No monotone baseline sequence or calibration law follows.

For fixed topology and ownership, depth-selective exact scaling changes these data according to §IDEA M-14.3's exponents. Uniform positive scaling leaves baseline ratios unchanged. Zero base annihilates positive-exponent values but can preserve the target-root datum; scaling alone removes no cells.

---

## Chapter 6. Pre-Refinement Baselines and Their Interpretation

The PEWEI exposes current own datums at retained scales and locations. No separate estimation step produces them; their pre-refinement interpretation requires the provenance conditions below. This section presents what the baselines are (§6.1), one natural interpretation as noise floors (§6.2), and the trade-offs of self-calibration (§6.3).

### 6.1 Frozen Baselines as Datums

The baseline is current stored own. Immediately after a pristine split, with no later filtering, transfer or renewed receiving phase, it is the pre-split ledger. An internal node restored after absorption need not retain that provenance: own two can become five after receiving a removed child's three and remain five after a zero child is restored. Temporal filters also change own. Internal geometry alone does not certify immutable split-time data.

The datum is stored without a separate estimation pass. Exact arithmetic makes it an exact ledger value under its update history, not an expectation or noise parameter. Rounded arithmetic adds its stated numerical qualification.

### 6.2 Noise-Floor Interpretation

A statistical interpretation needs a stochastic process, exposure times and the rule selecting/splitting the region. Under a fixed-exposure Poisson model, count mean and variance equal the intensity times exposure; an observed adaptive baseline is not itself that expectation, and the standard deviation is the square root of the mean. Stopping and selection change the relevant conditional law. For additive noise, an external variance model is likewise needed.

**Counterexamples.** Two equal child totals five/five give child fold ten with zero left-right contrast. A uniform region observed long enough after a split can exceed any fixed positive baseline without acquiring spatial structure. Maintenance can remove a positive child solely to meet its budget. Thus neither positive refinement, competitive promotion nor removal is a noise test.

In a complete image, each nonroot terminal has a chain of ancestral transitions to the root. A root terminal has an empty chain; a prefix can omit ancestors. For a visible connected chain with positive baselines:

```
Phase transition F₁ at scale 0: baseline B₁
    Phase transition F₂ at scale 1: baseline B₂
        Phase transition F₃ at scale 2: baseline B₃
            Terminal T: intensity I

Relative intensity profile of T:
    Against scale 0: I / B₁   (intensity relative to global baseline)
    Against scale 1: I / B₂   (intensity relative to regional baseline)
    Against scale 2: I / B₃   (intensity relative to local baseline)
```

Each ratio with a positive denominator is a scale-specific **relative intensity** measurement for the terminal node's value — how much this terminal's stored total exceeds (or falls below) each current ancestral own datum. These are not confidence intervals or p-values; they are deterministic intensity ratios. Converting them to statistical confidence requires a noise model the PEWEI does not supply.

### 6.3 Self-Calibration: Strengths and Limitations

The baselines are produced from the same observations they calibrate, without a separate estimation pass. This has concrete advantages:

- **Direct.** Each baseline is a stored ledger value, exact only under the arithmetic and provenance premises in §6.1.
- **Spatially adaptive.** Each region has its own baseline.
- **Scale-adaptive.** Each level of refinement has its own baseline.
- **Zero overhead.** No separate calibration pass, no auxiliary data structure.

It also has a structural limitation:

- **Circular.** The observations and selection policy determine the retained geometry and baselines together. A pristine split baseline was accumulated before that split; absorption, renewed receipt and filtering can change it afterwards. Reusing these data as thresholds does not create an independent calibration sample.

Temporal precedence does not imply statistical independence. For example, conditionally independent counts before and after the split can share a random latent intensity and hence be dependent marginally. A stopping-time split adds selection. Independence, exposure normalization and a calibrated false-positive rule must be supplied by a statistical model; the stored baselines establish none of them.

---

## Chapter 7. Coding Structure

The G-V Graph distributes coding-theoretic content across both trees. The G-Tree is the code. The V-Tree is the significance map that governs its shape.

**The G-Tree is a dynamic spatial code.** Its bottom contour partitions $[0, 2^N)$ into dyadic cells whose widths sum to the domain:

$$\sum_{\text{cells}} 2^{-d_i} = 1$$

Here $d_i$ is contour word length: receiver depth for a terminal, and receiver depth plus one for a semi-internal's virtual missing-half leaf. Plateau depth remains receiver depth. This base-2 Kraft equality is a structural consequence of the completed contour being a complete partition. Every contour mutation (refinement, restoration, eviction) preserves it. The completed contour is a valid, complete prefix code at coherent boundaries.

**Spatial allocation differs from source coding.** Source coding assigns short codewords to frequent symbols — compression. The G-Tree's allocation aims in the inverse direction: eligible high-importance receivers can receive deeper cells (long codes, finer resolution). This is a policy direction, not a monotone relation between physical mass and cell depth; missing-half nonrestoration and budget removal are limits. The G-Tree is a description code — it represents a distribution, not compresses a message. This framing is conceptual; this document does not formalise a rate-distortion objective or prove optimality in that sense.

**The V-Tree is the significance ordering.** It ranks the G-Tree's decomposition coefficients by competitive importance. Under §IDEA M-18.1's coherent exact nonnegative additive-mass premises, a positive entry has depth at most $\log_\varphi(1/w_i)+1$; sampling those same masses gives mean depth at most $1+5H/(3\log_2 3)$ (§IDEA M-18.2). The argument controls the full path, not a minimum information gain at every step.

| Coding-theoretic concept     | G-V Graph mechanism                                   | Owner   |
| ---------------------------- | ----------------------------------------------------- | ------- |
| Code structure               | Base-2 Kraft equality (contour partition)             | G-Tree  |
| Code length                  | Completed contour leaf depth $d_i$; not uniformly receiver depth | G-Tree |
| Allocation direction | Policy aims precision toward eligible importance | G-Tree |
| Decomposition coefficients   | $g.\text{own}$ at each scale and location             | G-nodes |
| Competitive ordering | V-Tree depth, not numerical rank | V-Tree |
| Mean sampling depth | $\leq1+5H/(3\log_2 3)$ under §IDEA M-18.2 | V-Tree |
| Sharp mean coefficient | $5/(3\log_2 3)$; additive one retained | V-Tree |
| Progressive readout          | Breadth-first V-Tree walk                             | V-Tree  |
| Dynamic codebook maintenance | Competitive rebalancing (local operations)            | V-Tree  |

The progressive readout traverses V-depth layers. The exact additive depth and mean bounds constrain sampling paths, not the weight rank of every emitted entry, truncation quality, or complete update work. The G-tree's completed contour supplies the spatial code.

---

## Chapter 8. Relation to Embedded Wavelet Coding

The PEWEI shares two structural ideas with embedded multi-resolution coding: parent-child containment across scales and a progressively exposed representation. These are analogies, not a codec equivalence or a compression/distortion bound.

| Coding idea | PEWEI mechanism | Qualification |
| --- | --- | --- |
| Coefficient hierarchy | G-cell containment | Values are own and subtree ledgers, not orthogonal coefficients |
| Ordered disclosure | V-depth layers | No quantitative weight-rank guarantee |
| Omitted detail | Hidden records or removed cells | Hidden records remain in assigned totals; removed positive mass is absorbed |
| Local context | Current own baselines | No calibrated significance threshold follows |
| Refinement of a prefix | Newly parent-connected records | A deeper V-layer need not add a deeper G-cell or reduce error |

Budget maintenance chooses current eligible terminals by V-depth, not a magnitude/noise rejection threshold. The extraction reads the resulting retained structure. A statistical thresholding or bit-allocation rule would be an additional construction with its own model and objective (§11).

---

## Chapter 9. Extraction

```
function extract_pewei(g_root, v_root) → PEWEI:
    pewei ← new PEWEI(geometry_version=2, root_total=g_root.sum)
    queue ← [] if v_root is absent else [v_root]
    depth ← 0

    while queue is not empty:
        next_queue ← []
        layer ← new Layer(depth)

        for v in queue:
            if v is entry:
                g ← v.gnode
                if has_dependents(g):
                    // Phase transition node (internal or semi-internal)
                    layer.add_transition(
                        region = [g.l, g.r),
                        baseline = g.own,
                        total = g.sum,
                        children_total = checked child fold of g,
                        baseline_ratio =
                            children_total / g.own if g.own > 0
                            else undefined
                    )
                else:
                    // Terminal node (zero children)
                    layer.add_terminal(
                        region = [g.l, g.r),
                        intensity = g.sum
                    )

            if v is structural:
                for c in v.children:
                    next_queue.append(c)

        pewei.set_layer(depth, layer)
        // Preserve empty positions through the last emitted entry.
        // Trailing empty layers may be trimmed.

        queue ← next_queue
        depth ← depth + 1

    return pewei
```

Cost: $O(L+S)$ visits and scalar operations for L V-entries and S structural V-nodes, plus output and carrier-arithmetic cost. Each V-node is visited once. The child fold and ratio use boundedly many scalar operations per transition; large-carrier arithmetic need not be constant time.

Layers are indexed by V-Tree depth. The V-root is typically structural (after the first split), so depth 0 produces no entries — the first non-empty layer is typically depth 1. Leading/interior empty positions are preserved so indices remain V-depths; only trailing empty layers may be omitted. Extraction also captures the root's actual tracked sum for the private bound path. Its binding includes root_total, geometry, cutoff and the existing record identities; the scalar wire form does not carry that evidence.

---

## Chapter 10. Reconstruction From Truncated PEWEI

Given the first $k$ layers of a PEWEI, reconstruct the signal over $[0, 2^N)$.

### 10.1 The Additive Property

Reconstruction is **additive across scales, not replacement.** Each transition's baseline ($g.\text{own}$) is a uniform background layer over its region. Children add finer-scale structure on top of that background — they do not replace it. The baseline is current own mass, including any absorbed or filtered contributions, that must persist through finer reconstruction.

G-I1 gives the accounting identity in the exact additive model:

$$g.\text{sum} = g.\text{own} + \sum_{c \in \text{children}(g)} c.\text{sum}$$

For reconstruction this means:

- **Expanded** (G-children visible at the truncation depth): partition the baseline between the children's regions. Children contribute their own values recursively. In exact arithmetic, total = baseline + Σ children = $g.\text{sum}$ by G-I1.
- **Truncated** (G-children not visible): contribute the stored total directly. In exact arithmetic, total = $g.\text{sum}$.

Both cases conserve represented integer energy when the partition satisfies RC-I1 and all totals are representable. IEEE pro-rating, subtraction and folding can round, so bitwise equality of the two totals is not promised. Uniform background partition is a model for unknown positions within the retained support. It is not justified by assuming all current own arrived before a pristine split; absorption and missing-half receipt can also contribute. Spatial range pro-ration uses the same model (§IDEA M-5.5.2).

### 10.2 Why Replacement Is Wrong

A flat-overwrite model (stamp total, let children replace) breaks energy conservation:

```
[0,8): own=10, sum=33
  [0,4): terminal, intensity=15
  [4,8): terminal, intensity=8
```

Replacement: stamp `[0,8) → 33`, then replace `[0,4) → 15`, `[4,8) → 8`. Grand total = 23. **Missing 10** — the root's baseline.

Additive: background 10 over `[0,8)`, pro-rated `10/2 = 5` per half, plus children. `[0,4) = 5 + 15 = 20`, `[4,8) = 5 + 8 = 13`. Grand total = 33. ✓

The root's pre-split energy was real measurement that does not vanish when children appear. It persists as a uniform background that children refine.

### 10.3 Algorithm

Build the current visible region lookup through inclusive max_layer. Let a descent state be $(C,a,t)$: region, inherited ancestor background, and assigned subtree total. Start with the domain, zero background and root_total. A visible record's total must agree with the assigned total under the applicable validation policy.

1. With no visible record, a terminal, or a transition with no immediate child visible, emit a+t on C. A deeper orphan behind a missing record is not placed.
2. Otherwise partition a+b between the two geometric halves, where b is the visible transition baseline.
3. With both children visible, recurse with their own stored totals and respective background shares.
4. With exactly one visible child of total u, recurse there; emit the other background share plus the checked remainder t−b−u on the missing half.

The whole-domain total is an assigned amount, not an extra baseline. Starting the old background accumulator at root_total while also adding a visible root would double-count it. Rootless and zero-entry prefixes instead emit one coarse span carrying root_total.

Charge validation, lookup construction and output separately. A balanced ordered lookup has logarithmic lookup cost; a linear reconstruction claim requires an appropriate indexed traversal, not merely naming a map. Every placed record is visited once and every emitted span costs output work.

### 10.4 Validity Conditions

#### RC-I1 — Integer reconstruction partition

At each expanded reconstruction cell, inherited integer background `b` is divided into nonnegative integer values `l` and `r` satisfying

$$
l+r=b.
$$

An image is **additive-consistent** when a visible root record's total equals root_total and each both-visible transition's stored total equals its baseline plus both child totals in realised addition. Reconstruction additionally validates nonnegative residuals and representability. In the exact nonnegative integer scope, these conditions and RC-I1 imply conservation through expansion and truncation. For rounded or undeclared carriers, subtraction availability alone does not certify these additive identities.

**Argument.** Each descent state emits total $a+t$. In a two-child branch, conservation follows from $a+b+t_l+t_r=a+t$; in a one-child branch from $a+b+u+(t-b-u)=a+t$. The initial inherited mass is zero and initial total is root_total; a visible root supplies the same total by the required equality. Nonnegative validated remainders and RC-I1 give covering spans. Induction proves every prefix conserves root_total in this exact scope.

**Falsifiers.** Duplicating `floor(b/2)` for odd b; using the wrong geometric half in a one-visible branch; unchecked overflow; or accepting inconsistent image totals. In particular, header seven with root total ten, baseline two and children three and five fails root/header equality despite local additivity. Header five with root total ten, own two and sole child three fails the same equality despite visible own sum five; without it the complete check would leave hidden remainder five.

A caller-built image lies outside A-I1: it has no stored-part history that proves bounded folds. Its own geometry and arithmetic must report unrepresentable results. Partition halving is likewise outside A-I1.

**Completeness and validation.** v_depth_limit=None declares complete extraction; Some(k) allows omitted entries beyond inclusive V-depth k. A later reconstruction cutoff does not change this declaration. A complete nonempty image includes the root record and each nonroot record's parent. In the exact nonnegative scope, its visible-own fold must equal root_total. With nonnegative hidden remainders, parent closure makes the root equal that fold plus all hidden remainders; equality forces them to zero, including the sole-child case. A complete root total ten, baseline two and sole visible child three is therefore rejected. The same positive hidden remainder can be legitimate in a partial image. No mask distinguishes an absent child from an omitted zero subtree.

A present root record agrees with the header by copy identity. Geometry and checked arithmetic remain required; private rounded evidence must bind to the header as well as records. A rootless prefix with total 103 emits 103 even when its visible descendants sum differently. Those descendants remain unplaced until their ancestor chain appears.

**Complete-image numerical validation.** Validation has three outcomes: valid, invalid and indeterminate. Where addition is declared exact, a representable checked layer fold must equal root_total; an unrepresentable reference-fold intermediate alone is indeterminate for every carrier; an already established disproof takes precedence. For rounded carriers, compare that fold with the stored root using the existing bound snapshot, tracked radii and applicable arithmetic-history evidence. With usable evidence, equal centers or overlapping certified enclosures satisfy the rounded compatibility check; certified disagreement is invalid; unavailable or inconclusive evidence is indeterminate. An independent geometry or copy-identity failure still invalidates the image; failure of the diagnostic reference fold makes that numerical assessment indeterminate, without changing existing local arithmetic refusals. Rounded compatibility proves neither equality of exact underlying totals nor bitwise conservation of a refined reconstruction. For declared exact nonnegative additive values, each represented running prefix is a lower bound for the full fold: exceeding its assigned total is Mismatch immediately. If exact difference is also declared and the remaining allowance is representable, an operand exceeding that allowance proves Mismatch before a possibly unrepresentable addition. Without such a disproof, an unavailable fold remains Indeterminate. Signed cancellation and rounded centers do not license this prefix inference. Under declared exact addition, both-visible-child equality with children_total applies to signed as well as nonnegative carriers; the partial-child upper bound requires nonnegativity.

The bound comparison folds transition baselines as represented leaves and terminal totals with their stored evidence, in the same order as try_visible_energy; the root remains its stored tracked aggregate. Neither side is manufactured as a zero-error aggregate. A scalar image has no private evidence for this rounded sum relation: equal scalar bits alone do not turn its indeterminate comparison into a certified one. Indeterminate means no established mismatch and no established numerical compatibility; reconstruction of such an image requires the caller's explicit acceptance of indeterminacy and remains subject to existing arithmetic guards, without a conservation certificate. Public validation of a complete f32 or f64 image can never return valid: bound images are crate-internal and graph reconstruction returns spans, not their numerical report. Indeterminate includes gross disagreement: with matching root/header ten, baseline two, children_total eight and sole child three, the complete scalar floating image is indeterminate. The same payload declared partial is valid if its structural guards pass, because no numerical assessment is required; that status proves no equality of its totals. A complete image with no records and a header unequal to zero is structurally invalid for every carrier.

The image interface is assess_validity(), returning the three distinct outcomes rather than a binary Result; the old validate() method is removed. require_valid accepts only Valid; accept_valid_or_indeterminate explicitly accepts either non-invalid outcome. Reconstruction requires a ValidationAcceptance argument with that same choice and reassesses the image it consumes. Stored-image loading makes the latter choice explicitly: it accepts Valid and Indeterminate and refuses Invalid; a loaded image is not thereby certified valid.

**Counterexample to literal rounded equality.** Binary64 root own $A=2^{53}$ and two unit children give stored root $A+(1+1)=A+2$, but the visible layer fold $(A+1)+1=A$. A coherent complete extraction is not invalidated by that rounding difference: usable enclosures certify compatibility, otherwise the result is indeterminate. Neither changing the header nor declaring the image partial is permitted as a substitute for this assessment.

A scalar image has no private arithmetic certificate. Detached nonnegative reconstruction refuses a negative residual; a graph-backed path clamps only certified rounding noise under its existing bound policy. Rounded output need not sum bitwise to root_total. Signed results retain their existing arithmetic semantics outside the positivity theorem.

> **Design note.** A visible grandchild behind a hidden parent remains unplaced. The header now supplies a correct coarse total while placement waits; it does not invent the missing parent's baseline.

### 10.5 Properties at Valid Truncation Points

At every reconstruction cutoff of an accepted image, within the stated arithmetic scope:

- The domain is tiled without geometric gaps or overlaps; RC-I1 conserves representable integer mass while allowing an odd-unit spatial asymmetry, and IEEE pro-rating remains rounded.
- The spatial distribution uses parent-connected visible records; an orphan's recorded location does not yet affect it.
- Unresolved regions carry assigned totals; uniform background partition is a model, not an optimality theorem.
- Adding a layer can activate subdivisions while preserving ancestral own as background; no improvement under an unspecified error measure follows.
- Spatial distribution **within** a region is approximate: baselines are pro-rated uniformly, regardless of whether the original observations were spatially uniform within the region. For semi-internal nodes whose baseline includes absorbed and directed energy (§2 note), this pro-rating is a model assumption, not an exact decomposition.

---

## Chapter 11. Denoising From the PEWEI

Each transition provides a possible denoising context, not a calibrated noise estimate. **OPEN-DENOISING** comprises the process/exposure model, selection conditioning, threshold, treatment of zero baselines, cascade order, and consistency of the resulting image. No denoising operation is specified.

For nonnegative scalar I and B and a chosen $\lambda\geq0$, the illustrative map
$$\operatorname{shrink}(I,B)=B+\operatorname{sign}(I-B)\max(\lvert I-B\rvert-\lambda,0)$$
moves I toward B. It can increase I: $I=2$, $B=5$, $\lambda=1$ gives three. Neither B nor a ratio to B supplies the missing variance or exposure estimate (§6.2). Any ratio requires a positive denominator and supported division.

Changing one terminal intensity without changing enclosing totals produces an inconsistent image. For root own ten and terminal totals fifteen and eight, the total is thirty-three; changing fifteen to twelve requires a new total thirty and child fold twenty. Retaining root_total thirty-three would not conserve the transformed ledger.

A candidate transform on a complete exact image therefore needs a declared output measure, nonnegative representable changed own parts, refolded subtree totals and child folds, refreshed ratios and a matching new root_total. Preserving the original total would additionally require an explicit redistribution rule. On a partial image, hidden own parts prevent that full refold; a method must specify their treatment or refuse, rather than silently treating them as zero. Rounded arithmetic and bound-snapshot rebinding require their own validity argument.

The local baseline data are available without another estimation pass. Whether they improve a chosen loss under a stated statistical model remains open.

---

## Chapter 12. Properties

### 12.1 Total Energy Conservation

This conservation statement concerns represented leaves and exact arithmetic. Conserving integer partition preserves the represented scalar total for a valid image with a representable total; rounded reconstruction may change the emitted floating scalar total. A detached image has no history certificate merely by satisfying geometry validation.

At every cutoff (§10.4), including an absent root record, reconstruction covers the domain from the independent root_total. Integer pro-rating truncates the first share, but RC-I1 assigns the exact remainder to the second, conserving represented nonnegative integer mass for valid images with representable totals. IEEE subtraction, pro-rating and refolding round, so emitted floating scalar totals need not equal the represented root center bit for bit. A certified nonnegative clamp can increase the represented sum by the magnitude clamped; ordinary pro-rating and summation roundoff are separate. Coarsening loses distributional detail.

The algorithm's distinction between baselines and totals prevents
double-counting of visible structure. It does not erase floating
roundoff, and no detached geometry check certifies a
negative rounded residual.

### 12.2 Scale-Adaptive Pre-Refinement Baselines

The phase transition nodes expose current own values without a separate estimation pass. Pristine pre-refinement provenance needs §6.1's conditions. Using these values for noise calibration additionally needs the process, exposure and selection model of §6.2.

### 12.3 Competitive Ordering and Sampling Depth

Under §IDEA M-18.2's coherent exact nonnegative additive-mass premises, sampling those same masses gives mean depth at most $1+5H/(3\log_2 3)$. The first k layers expose a V-depth prefix, with no quantitative rank or truncation-quality guarantee. Entries at the same V-depth may have different importances, so no single-entry exact significance ordering follows. Signed values and native rounded sampling do not inherit this exact bound without additional premises (§IDEA M-18.2).

### 12.4 Adaptive Basis

The decomposition adapts through observation, eligibility, competition and maintenance, not a fixed transform. High mass need not mean contrast: equal child totals five/five have positive child fold and zero contrast (§6.2). The retained sparsity pattern is policy-dependent.

### 12.5 Dynamic Origin, Static Output

The PEWEI is a static snapshot of a dynamic process. Extracting at different moments can change values, geometry and V-depth layers. More observations do not force refinement or a rising baseline ratio: a missing half can stay coarse, and receiving mass may increase B instead of R. Common positive exact scaling leaves R/B unchanged; selective scaling can change it. Scaling alone preserves cells, even when values become zero; required repair and maintenance can separately change topology. The image develops under observation and temporal policy, like a photograph under varying exposure.

### 12.6 Completeness

The PEWEI contains:

| Component | Representation | Scope |
| --- | --- | --- |
| Whole-domain assigned total | root_total | Independent of the layer prefix |
| Retained multi-resolution ledger | Regions, baselines and subtree totals | Uniform placement of coarse mass is a model |
| Competitive ordering | V-depth layer positions | Sampling-depth theorem is not a rank guarantee |
| Current own datums | Transition baselines | Pristine provenance and calibration require §6 |
| Retained topology | Terminal/transition regions | Complete images determine G geometry; prefixes may hide ancestry |

These fields are copied or derived in one traversal. A truncation-quality guarantee is not another stored component; it requires a specified error criterion and proof.
---

## Chapter 13. The Name

**Progressive.** Truncation at a valid depth yields a domain-covering reconstruction. Emitted totals retain the pro-rating and numerical limits in §10.4. Each layer exposes another V-depth, not necessarily the next-largest entries. The coherent exact nonnegative additive model has the pointwise depth bound and, when sampled by those same masses, the mean bound; signed and rounded interfaces retain their respective qualifications.

**Entropic.** Under the exact Standard premises, competitive ordering
satisfies the $\varphi$-bounded depth inequality. V-Tree depth is the
cost of probabilistic routing in that model. Finite nonnegative rounded
governance orders represented-leaf keys exactly, but rounded scalar
sampling probabilities do not inherit an exact depth guarantee.

**Wavelet.** The G-Tree is an adaptive multi-resolution decomposition. Current own supplies scaling-like data, and children's sum asymmetry supplies a detail-like contrast under supported subtraction. The parallel is structural, not an algebraic wavelet basis (§5).

**Exposure.** Own records accumulated measurement under its actual receiving, absorption and filtering history. A pristine baseline records the value at a split; the format does not record exposure duration or certify signal discovery. The image develops under progressive measurement as a photograph develops under light.

**Image.** A static reading of a living structure. A snapshot. A record of current stored measurement and retained resolution, with the provenance limits in §6.

# Multi-dimensional directions

Weighted points arrive in a product of ordered domains. With nonnegative weights and exact accumulation, the basic question is how much mass lies inside a box. An honest answer gives lower and upper bounds that contain the true mass, allowing for location detail the structure has discarded.

For a finite product, one approach gives every point its own fixed address on one ordered line. The one-dimensional guarantees then apply to the encoded stream under their original assumptions. To answer box questions, stored mass is interpreted through the original regions represented by the stored cells. The chosen order makes some region shapes cheap to represent and others expensive.

Knowing each axis separately constrains the possible combinations, but generally does not determine them. A view intended to distinguish dependence must retain joint information, rather than only rank the popularity of regions.

A single total already gives sound bounds, but they may be too wide to help. Under a memory limit, choosing which regions stay finely resolved is a separate problem: which axis to split, where to cut and when to coarsen. Fixed curve orderings, cells formed by independently refining the axes, and several fixed views are candidate approaches. Which choices give useful accuracy and update cost for this structure remains open.

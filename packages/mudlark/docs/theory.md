# The Dual-Tree Value-Stratified Index: A Coding-Theoretic Foundation

## A Conceptual Design Document From First Principles in Information Theory

---

# Part I: The Code

---

## Chapter 1. A Binary Partition Is a Code

### 1.1 The Kraft Identity

Let $[0, 2^N)$ be a discrete domain. A **complete dyadic partition** $\mathcal{C}$ of this domain is a collection of half-open dyadic intervals

$$\mathcal{C} = \bigl\lbrace[l_i, r_i) : r_i - l_i = 2^{k_i},\mskip 5mu k_i \geq 0\bigr\rbrace$$

that tile the domain without gaps or overlaps:

$$\bigsqcup_{i} [l_i, r_i) = [0, 2^N)$$

Define the **depth** of each cell as $d_i = N - k_i$ (the number of bisections from the full domain to this cell's width). Then:

$$\sum_{i} 2^{-d_i} = \sum_{i} \frac{r_i - l_i}{2^N} = \frac{1}{2^N}\sum_{i}(r_i - l_i) = \frac{2^N}{2^N} = 1$$

This is the **Kraft equality**. Not an inequality — an equality. The partition is complete (no unused codewords) and prefix-free (no cell is a prefix of another, because they tile disjointly). Every complete dyadic partition satisfies this identity. Every set of depths $\lbrace d_i\rbrace$ satisfying Kraft with equality corresponds to a unique complete dyadic partition.

**This is the foundational identity of the entire architecture.** A binary tree's leaf set, viewed as an adaptive partition of the domain, is isomorphic to a complete prefix-free binary code. The leaf depths are the codeword lengths. The partition is the code. The code is the partition. This is not an analogy.

### 1.2 What the Code Describes

In source coding (compression), codewords are assigned to symbols: frequent symbols get short codewords, rare symbols get long codewords. The code allocation is **away from** distributional mass — short codes for heavy symbols, which take few bits precisely because they appear often.

The G-Tree operates in the **dual direction**: it is a **description code**. Deep cells (long codewords) are assigned to regions of high intensity. Shallow cells (short codewords) cover regions of low intensity. The code allocates precision **toward** distributional mass.

This is the rate-distortion dual of source coding. Source coding minimises the description length of a message drawn from a distribution. The description code minimises the spatial distortion of a distribution given a precision budget. Both are governed by the same mathematics — the Kraft equality, the entropy bound, the trade-off between fidelity and cost — but with the direction reversed.

|                        | Source Coding               | Description Coding (G-Tree)      |
| ---------------------- | --------------------------- | -------------------------------- |
| **Depth assignment**   | Short for frequent          | Deep for intense                 |
| **Direction**          | Away from mass              | Toward mass                      |
| **Objective**          | Minimise description length | Minimise spatial distortion      |
| **Constraint**         | Kraft equality              | Kraft equality                   |
| **Optimal allocation** | $d_i = \log_2(1/p_i)$       | $d_i \propto$ local significance |
| **Overhead**           | Relative to entropy         | Relative to entropy              |

### 1.3 The Code Is Dynamic

The G-Tree's partition is not fixed. It evolves through three mutations:

| Mutation                                               | Code operation                                                                         | Kraft effect                       |
| ------------------------------------------------------ | -------------------------------------------------------------------------------------- | ---------------------------------- |
| **Refinement** (split a cell)                          | Replace one codeword of length $d$ with two of length $d+1$                            | $-2^{-d} + 2 \cdot 2^{-(d+1)} = 0$ |
| **Restoration** (re-split a partially contracted cell) | Same as refinement                                                                     | $0$                                |
| **Eviction** (remove a cell, parent absorbs)           | Replace two codewords of length $d+1$ with one of length $d$ (when both children gone) | $-2 \cdot 2^{-(d+1)} + 2^{-d} = 0$ |

Every mutation preserves the Kraft equality. The code is always complete, always prefix-free, always a valid partition. This is not maintained by careful bookkeeping — it is a structural invariant of binary partition. You cannot split a dyadic interval into two dyadic halves and violate Kraft. The partition cannot become incomplete or redundant through any sequence of splits and merges.

The intermediate state — one child evicted, one surviving (semi-internal node) — represents a code where one codeword at length $d$ has been partially refined. The parent covers the vacated half at depth $d$; the surviving child covers its half at depth $d+1$. The partition is still complete:

$$2^{-(d+1)} + 2^{-(d+1)} = 2^{-d} \quad\longrightarrow\quad 2^{-(d+1)} + 2^{-d} \cdot \frac{1}{2} = 2^{-d} \cdot \frac{1}{2} + 2^{-(d+1)}$$

The semi-internal node contributes $2^{-d} \cdot (1/2)$ (the uncovered half) and the child contributes $2^{-(d+1)}$ (the covered half). Sum = $2^{-d}$. Kraft holds.

### 1.4 The Code Has Finite Precision

The domain $[0, 2^N)$ has $2^N$ addressable points. The maximum codeword length is $N$ (a cell of width 1). This is the code's resolution limit. No codeword can represent finer structure than a single point.

For floating-point domains, $N$ is an explicit parameter bounding the maximum refinement depth — the user's declaration of how many levels of spatial (or abstract) precision are meaningful.

### 1.5 The Code Is the G-Tree

Every statement about the G-Tree in the specification is equivalently a statement about this dynamic code:

| G-Tree concept                                            | Code concept                                     |
| --------------------------------------------------------- | ------------------------------------------------ |
| G-node at depth $d$                                       | Codeword of length $d$                           |
| Contour (set of terminal + uncovered semi-internal cells) | Current codebook                                 |
| Contour refinement (split)                                | Codeword lengthening                             |
| Contour simplification (eviction)                         | Codeword shortening                              |
| G-Tree sum propagation                                    | Distributional mass accounting                   |
| Root node                                                 | The empty codeword (length 0, covers everything) |
| Dyadic interval $[l, r)$                                  | The symbol this codeword describes               |

The specification's 200 pages of spatial language — routing, contours, plateaus, midpoints — are the operational mechanics of maintaining this dynamic code. The spatial language is the **implementation**. The code is the **mathematical object**.

---

## Chapter 2. The Allocation Problem

### 2.1 The Problem

Given a finite precision budget (bounded number of codewords, equivalently bounded number of G-nodes), how should codeword lengths be assigned to regions of the domain?

More precisely: observations arrive as pairs $(x, \Delta)$ — a coordinate and a weight. The code must continuously allocate its precision budget to track the evolving distribution of observations. Regions receiving heavy observation should have fine codewords (deep cells). Regions receiving light observation should have coarse codewords (shallow cells). The allocation must adapt as the distribution changes.

This is a **rate-distortion allocation problem**. The "rate" is the precision budget (codeword count). The "distortion" is the spatial error introduced by representing a continuous distribution with a finite codebook. The optimal trade-off is governed by the distribution's entropy.

### 2.2 Why the Problem Is Hard

A static allocation is easy: given a known distribution $p(x)$, assign $d_i \approx \log_2(1/p_i)$ and you achieve near-optimal rate-distortion. But:

1. **The distribution is unknown.** Observations arrive one at a time. The true distribution is never fully revealed.
2. **The distribution is non-stationary.** Regions that were hot become cold. New hotspots emerge. The code must adapt.
3. **The adaptation must be local.** Global restructuring on every observation is $O(n)$. Practical systems need per-observation cost that is sublinear.
4. **The adaptation must be monotone in evidence.** A region that has consistently received heavy observations should not lose precision due to a transient fluctuation elsewhere.

The architectural answer is: separate the code from the policy that shapes it.

### 2.3 The Two Trees

The code (the G-Tree) maintains the partition and accounts for accumulated mass. The policy (the V-Tree) decides where to allocate and deallocate codewords.

| Concern                                            | Owner  | Object                                  |
| -------------------------------------------------- | ------ | --------------------------------------- |
| What partition exists right now                    | G-Tree | The current codebook (contour)          |
| How much mass each codeword region has accumulated | G-Tree | Sum propagation (G-I1)                  |
| Which codewords should be lengthened (refined)     | V-Tree | Competitive ranking → shallow position  |
| Which codewords should be shortened (evicted)      | V-Tree | Competitive ranking → deep position     |
| How efficiently the policy adapts                  | V-Tree | Fibonacci depth bound ($1.44 \times H$) |

This separation is natural from the coding perspective: a code is a mathematical structure; the allocation policy is a separate decision process. Conflating the two — as most tree-based data structures do — limits the policy to structural properties of the code (balance factors, node counts) rather than distributional properties of the data (importance, entropy).

---

## Chapter 3. The Policy: A Competitive Tournament

### 3.1 The Policy Interface

The V-Tree ranks codeword entries by an opaque **importance** measure. The ranking governs two code mutations:

1. **Codeword lengthening (refinement):** Only entries with high rank (shallow V-Tree position) may split their cells. This ensures precision is allocated to globally significant codewords.

2. **Codeword shortening (eviction):** Only entries with low rank (deep V-Tree position) and no structural dependents may be removed. This ensures precision is deallocated from globally insignificant codewords.

The policy never sees coordinates, intervals, or spatial structure. It sees only importance values through an opaque algebraic interface. This opacity is what enables self-composition (Part III): the policy works identically regardless of what the coordinates represent.

### 3.2 The Algebraic Interface

The importance values inhabit a **value space** $\mathcal{V} = (I, \oplus, \nu, \preceq)$:

| Component              | Role                                  | Code-theoretic meaning                         |
| ---------------------- | ------------------------------------- | ---------------------------------------------- |
| $I$ (carrier)          | The set of importance values          | The measurement type for codeword significance |
| $\oplus$ (aggregation) | Combine two importances               | Aggregate significance of a code subtree       |
| $\nu$ (ground)         | Starting importance for new codewords | A fresh codeword has contributed nothing       |
| $\preceq$ (ordering)   | Compare significances                 | Which codeword is more informative             |

The base axioms (P0) require closure, commutativity, compatibility ($a \preceq b \implies a \oplus c \preceq b \oplus c$), and total ordering. These are the minimum needed for the tournament to function coherently.

Optional properties enable additional features:

| Property               | Statement                                       | Feature enabled                                 |
| ---------------------- | ----------------------------------------------- | ----------------------------------------------- |
| P1 (bounded below)     | $\exists \bot: \forall x, \bot \preceq x$       | Proportional sampling; Fibonacci bound          |
| P2 (grounded)          | $\forall a: \nu \preceq a$                      | Violation-free codeword insertion               |
| P3 (idempotent ground) | $\nu \oplus \nu = \nu$                          | Violation-free structural nodes                 |
| P4 (identity)          | $\forall a: \nu \oplus a = a$                   | Ghost eviction fast path                        |
| P5 (associativity)     | $(a \oplus b) \oplus c = a \oplus (b \oplus c)$ | Propagation-free rearrangement; Fibonacci bound |

**Theorem (Additive Collapse).** Under ordinary addition on a connected subset of $\mathbb{R}$, the unique fully-featured value space is $(\mathbb{R}_{\geq 0}, +, 0, \leq)$, which satisfies P0–P5 simultaneously. Every other additive choice loses at least one property.

This theorem is important because it means the standard configuration is not a design choice — it is the unique algebraic optimum under addition. The architecture discovers the right importance type rather than imposing it.

The theorem is about real addition. Binary floating addition is not
associative, and a declaration of `ValueDomain::NonNegative` does not prove
that every earlier mutation respected it. In the graph, `Exact` compares
native checked sums. The sealed IEEE policies retain per-derived-value error
radii relative to currently represented leaves, alongside count evidence
and its history flags. An unsupported or missing certificate yields an
indeterminate assessment. Finite NonNegative governance compares exact
represented-leaf keys through certified intervals or exact fallback, as
specified in §THEORY M-A.8.4–M-A.8.6. Signed graphs retain arithmetic
results but do not inherit the Standard sampling or depth guarantees;
cancellation can make a finite numerical enclosure uninformative.

### 3.3 The Tournament Structure

The V-Tree is a tree with branching factor 2 or 3 where:

- **Leaves** are codeword entries (V-entries backed by G-nodes)
- **Internal nodes** are pure structural scaffolding (no external identity, freely created and destroyed)
- **High-importance entries sit near the root; low-importance entries sit deep**

The tournament maintains a single structural invariant:

$$\textbf{V-I3 (Max-Uncle):}\quad c.\text{int} \leq \max\lbrace u.\text{int} : u \in \text{uncles}(c)\rbrace$$

For finite NonNegative IEEE values the operative comparison uses the exact
represented-leaf key $K$ in place of each rounded `int`; see §THEORY M-A.8.4.

A node may not outrank every one of its uncles. When it does, the tournament restructures — promoting the node toward the root.

**Why max-uncle rather than a balance condition?** Balance conditions (AVL, red-black) constrain the tree's shape: heights, colors, node counts. These structural properties have no natural connection to the distributional properties we care about (importance, entropy, rate-distortion). The uncle constraint is a **value-based** constraint: it constrains the relationship between importance values, not structural properties. This is what enables the entropy-sensitive depth bound.

### 3.4 The Three Shields

The code and policy protect each other through three mechanisms that create a stable governance cycle:

**Shield 1: Observation routing (G-Tree → V-Tree, upward).** When a codeword is refined (cell splits), its children intercept all future observations in the parent's range. The parent's importance freezes. This creates a fixed benchmark — the competitive bar that children must surpass to earn promotion.

Without this shield, the parent would continue accumulating importance alongside its children. The benchmark would be a moving target. Children could never outgrow it. The competitive mechanism would be dead. **The code's spatial topology (routing) is the mechanism that creates fixed benchmarks for the policy.**

**Shield 2: Uncle constraint (V-Tree → entries, downward).** The max-uncle constraint stabilises children's positions. Three siblings of comparable importance coexist indefinitely — a violation requires beating _all_ uncles. The tournament restructures only on dramatic dominance, not on every fluctuation.

Without this shield, every minor importance change would cause restructuring. The code would thrash — codewords continuously lengthening and shortening in response to noise rather than signal.

**Shield 3: Structural immunity (G-Tree → eviction, structural).** Only codewords with no dependents (no finer sub-codewords relying on them) may be evicted. The code contracts from its finest tips inward.

Without this shield, evicting a codeword could orphan its sub-codewords — creating gaps in the partition, violating the Kraft equality.

### 3.5 The Lifecycle of a Codeword

The three shields create a complete lifecycle:

```
ACTIVE CODEWORD (on the contour, receiving observations)
    │
    │ importance exceeds θ, shallow V-position
    │ → REFINE: cell splits, codeword lengthens
    ▼
FROZEN BENCHMARK (above the contour, no observations)
    │ children intercept all traffic
    │ importance frozen at pre-split value
    │
    ├─── one child evicted ───► PARTIALLY ACTIVE
    │                            (semi-internal: half exposed)
    │                            │
    │                            ├─── other child evicted ───► ACTIVE again
    │                            │     (fully exposed, cycle restarts)
    │                            │
    │                            └─── competitive promotion ──► FROZEN again
    │                                  (missing child restored)
    │
    └─── (never reached directly: both children gone) ──► ACTIVE
         (cycle restarts, or evicted if globally insignificant)
```

**The competitive promotion mechanism** is the key innovation. When a partially active codeword (one child evicted) accumulates enough importance to outgrow all its uncles in the tournament, the tournament restructures — and the restructuring itself creates the missing child. The codeword re-freezes as a benchmark. The contour regrows at that point.

No separate threshold, no explicit "regrowth" operation. The same competitive mechanism that governs the tournament doubles as the gate for contour growth. **The code grows through competition.**

---

## Chapter 4. The Efficiency Bound

### 4.1 The Fibonacci Depth Theorem

**Theorem.** In any V-Tree satisfying V-I3 (max-uncle) and V-I2 (branching factor 2 or 3), with P1 (bounded below) and P5 (associativity), an entry with weight fraction $w_i = v_i.\text{int} / I_{\text{total}}$ has depth:

$$d_i \leq \log_\varphi\negthinspace\left(\frac{1}{w_i}\right) + 1$$

where $\varphi = \frac{1+\sqrt{5}}{2}$.

**Proof.** Consider a path from root to entry $v$ at depth $d$: $v_0, v_1, \ldots, v_d = v$. Write $I_k = v_k.\text{int}$.

**The Fibonacci recurrence.** For $k \geq 2$, the triple $(v_k, v_{k-1}, v_{k-2})$ is child–parent–grandparent. V-I3 requires that $v_k$ does not exceed every uncle. Since $v_{k-2}$ has at least 2 children (V-I2), $v_{k-1}$ has at least one sibling $u$ with $u.\text{int} \geq v_k.\text{int}$. Therefore:

$$I_{k-2} = I_{k-1} + \sum_{\text{siblings}} u.\text{int} \geq I_{k-1} + I_k$$

This uses P1 (non-negative importance, so additional siblings cannot decrease the sum) and P5 (associativity, so the telescoping is valid). The recurrence $I_{k-2} \geq I_{k-1} + I_k$ runs **backward from the leaf** — it is the Fibonacci recurrence with initial conditions $I_d = v.\text{int}$ and $I_{d-1} \geq v.\text{int}$.

**Unwinding.** By induction, $I_{d-j} \geq F_{j+1} \cdot I_d$, where $F_n$ is the $n$-th Fibonacci number. At the root: $I_0 = I_{\text{total}}$, so:

$$\frac{1}{w_i} = \frac{I_{\text{total}}}{I_d} = \frac{I_0}{I_d} \geq F_{d+1} \geq \varphi^{d-1}$$

$$\boxed{d_i \leq \log_\varphi\negthinspace\left(\frac{1}{w_i}\right) + 1}$$

$\blacksquare$

### 4.2 The Coding-Theoretic Meaning

The Fibonacci depth bound is an entropy bound in disguise. Every step down the V-Tree gains at least $\log_2 \varphi \approx 0.694$ bits of information about which codeword entry will be reached. The bound says:

$$\text{depth to reach entry } i \leq \frac{\log_2(1/w_i)}{\log_2 \varphi} + O(1) = \frac{\text{self-information of } i}{\log_2 \varphi} + O(1)$$

The self-information $\log_2(1/w_i)$ is the minimum number of bits needed to specify entry $i$ from the distribution $\lbrace w_i\rbrace$. The Fibonacci bound says the V-Tree requires at most $1/\log_2\varphi \approx 1.44$ times this minimum. **The V-Tree is a near-optimal probability routing structure.**

### 4.3 Expected Sampling Cost

**Corollary.** Proportional sampling — choosing entry $i$ with probability $w_i$ — has expected cost:

$$E[\text{cost}] = \sum_i w_i \cdot d_i \leq \sum_i w_i \cdot \left(\frac{\log_2(1/w_i)}{\log_2\varphi} + 1\right) = \frac{H}{\log_2\varphi} + 1 \approx 1.44\thinspace H + 1$$

where $H = \sum_i w_i \log_2(1/w_i)$ is the Shannon entropy. $\square$

**Comparison to optimal:**

- **Information-theoretic lower bound:** $H / \log_2 3 \approx 0.63\thinspace H$ (maximum $\log_2 3$ bits per step at a 3-node)
- **V-Tree upper bound:** $1.44\thinspace H + 1$
- **Gap:** $\log_\varphi 3 \approx 2.28$

The 2.28× gap is the cost of maintaining the ranking through purely local operations (the uncle constraint). A globally optimal structure would achieve the lower bound but would require non-local restructuring on every update. The V-Tree's locality — every violation is resolved by touching $O(1)$ nodes in a bounded neighbourhood — is what makes the structure practical.

### 4.4 Tightness

The bound is tight. A Fibonacci chain construction achieves it: set $w_i \propto \varphi^{-i}$ along a degenerate 2-node chain. Every entry sits at maximum permitted depth. The uncle constraint is satisfied with equality at every level: $I_{k-2} = I_{k-1} + I_k$ exactly.

The leading coefficient $1/\log_2\varphi$ is not an artefact of the proof. It is the genuine per-step information yield of the Fibonacci recurrence.

### 4.5 The AVL Parallel

The Fibonacci recurrence appears in both AVL trees and V-Trees:

|                | AVL                                     | V-Tree                                  |
| -------------- | --------------------------------------- | --------------------------------------- |
| **Constraint** | Height-balance ($\Vert h_L - h_R\Vert \leq 1$) | Max-uncle ($c \leq \max\lbrace u\rbrace$)          |
| **Nature**     | Structural (heights)                    | Value-based (importances)               |
| **Recurrence** | $N_h \geq N_{h-1} + N_{h-2} + 1$        | $I_{k-2} \geq I_{k-1} + I_k$            |
| **Growth**     | Minimum nodes grow as $\varphi^h$       | Minimum importance grows as $\varphi^d$ |
| **Bound**      | $h \leq \log_\varphi n + O(1)$          | $d \leq \log_\varphi(1/w_i) + O(1)$     |
| **Overhead**   | $1/\log_2\varphi \approx 1.44$          | $1/\log_2\varphi \approx 1.44$          |

Both sacrifice the same 44% overhead for the same reason: the local constraint's extremal case follows the Fibonacci sequence, and $\log_2\varphi \approx 0.694$ is the per-step entropy of that sequence.

The difference: AVL bounds height by node count (a structural quantity). The V-Tree bounds depth by weight fraction (a distributional quantity). The V-Tree's bound is sensitive to the distribution — concentrated distributions give shallow depth, uniform distributions give logarithmic depth, heavy-tailed distributions give constant expected depth. AVL's bound is always $\Theta(\log n)$ regardless of the distribution.

### 4.6 Regime-Dependent Behaviour

| Distribution regime   | $H$         | Expected sampling cost | Balanced tree    |
| --------------------- | ----------- | ---------------------- | ---------------- |
| $k$ hotspots          | $O(\log k)$ | $O(\log k)$            | $\Theta(\log L)$ |
| Uniform               | $\log_2 L$  | $\leq 1.44 \log_2 L$   | $\log_2 L$       |
| Zipf ($\alpha > 1$)   | $O(1)$      | $O(1)$                 | $\Theta(\log L)$ |
| Geometric ($\beta^i$) | $O(1)$      | $O(1)$                 | $\Theta(\log L)$ |

The V-Tree's cost adapts to the distribution's entropy. A balanced segment tree always costs $\Theta(\log L)$. For concentrated distributions — a few dominant codewords — the V-Tree achieves $O(1)$ expected sampling while the balanced tree still costs $O(\log L)$.

---

## Chapter 5. The Projection: Bridging Mass to Policy

### 5.1 The Fundamental Separation

The code (G-Tree) accumulates **ledger values** $T$ — the raw measurement. The policy (V-Tree) ranks by **importance values** $I$ — the governance signal. These types are intentionally distinct:

- **Ledger** ($T$): may be signed, complex, vector-valued — whatever the domain needs.
- **Importance** ($I$): must satisfy the value space axioms (ordered, aggregatable, optionally non-negative).

The bridge between them is the **projection function**:

$$\pi : I \times T \to I$$

The projection is the user's declaration of what "mattering" means. Under identity projection $\pi(i, \Delta) = i + \Delta$, importance equals raw accumulation. Under absolute projection $\pi(i, \Delta) = i + |\Delta|$, importance tracks cumulative absolute activity regardless of sign. Under a custom projection, importance tracks whatever the user decides is significant.

### 5.2 The Three Standard Configurations

The additive collapse theorem (§3.2) restricts the landscape:

| Configuration | Carrier $I$           | Ground $\nu$ | Projection $\pi$ | Properties | Missing features          |
| ------------- | --------------------- | ------------ | ---------------- | ---------- | ------------------------- | ----- | ----------------------- |
| **Standard**  | $\mathbb{R}_{\geq 0}$ | $0$          | $i + \Delta$     | P0–P5      | None                      |
| **Absolute**  | $\mathbb{R}_{\geq 0}$ | $0$          | $i +             | \Delta     | $                         | P0–P5 | None (importance ≠ own) |
| **Signed**    | $\mathbb{R}$          | $0$          | $i + \Delta$     | P0, P3–P5  | Sampling, Fibonacci bound |

The mathematical standard and absolute configurations share the same real value space $(\mathbb{R}_{\geq 0}, +, 0, \leq)$ and differ only in projection. Both achieve P0–P5, giving the exact-model features including the Fibonacci bound. IEEE floats approximate that model and do not satisfy exact P5. The signed configuration loses P1 (no lower bound in $\mathbb{R}$) and with it loses proportional sampling and the depth guarantee.

The exhaustiveness theorem proves these three are the only non-dominated additive configurations: every other choice under ordinary addition on a connected carrier is either equivalent to one of these or strictly dominated by one.

### 5.3 Single-Entry Update Principle

Each observation updates exactly one V-entry's importance — the receiving codeword's entry. The V-Tree's total importance is determined by the projection:

- Under standard configuration: $I_{\text{total}} = \sum_i \Delta_i = G_{\text{root}}.\text{sum}$
- Under absolute configuration: $I_{\text{total}} = \sum_i |\Delta_i|$

No double-counting in the exact model. **The represented total is conserved across exact structural mutations** (splits, evictions, absorptions), which makes the Fibonacci bound meaningful there. IEEE structural refolds can change rounded centers; their radii enclose exact combinations of current represented leaves, not a historically exact total. Observation and decay deliberately change those leaves.

---

## Chapter 6. The Dynamics: How the Code Evolves

### 6.1 The Observation Flow as Code Maintenance

An observation $(x, \Delta)$ triggers a sequence of code maintenance operations:

1. **Route to codeword.** Descend the code tree to find which current codeword covers coordinate $x$. Cost: $O(d_{\text{geo}})$.

2. **Accumulate mass.** Update the codeword's ledger ($g.\text{own} \mathrel{+}= \Delta$) and importance ($g.\text{importance} \leftarrow \pi(g.\text{importance}, \Delta)$). This is the raw measurement step.

3. **Propagate aggregates.** Update the code tree's cumulative sums (G-I1) along the root-ward path, and the tournament's structural aggregates (V-I1) along the tournament's root-ward path. These are independent propagations over independent trees.

4. **Detect violations.** The importance increase may cause the entry or its tournament ancestors to exceed their uncles. Walk the tournament path, checking V-I3 at each level.

5. **Attempt code lengthening.** If the receiving codeword has accumulated sufficient importance ($> \theta$) and holds a globally significant tournament position ($\text{depth}_V \leq D_{\text{create}}$), split the cell. This creates two new codewords and freezes the parent as a benchmark.

6. **Resolve violations.** The tournament restructures to restore V-I3 via contraction, standard promote, skip promote, or legacy promote. Each primitive touches $O(1)$ nodes in a bounded neighbourhood.

7. **Code contraction.** Globally insignificant codewords (deep in the tournament, no structural dependents) are evicted. Their mass is absorbed by the parent codeword. The code shortens.

**Every step is a code maintenance operation.** Steps 1–3 are measurement and accounting. Step 4 is violation detection. Step 5 is code lengthening (rate allocation). Step 6 is tournament maintenance (policy update). Step 7 is code shortening (rate deallocation).

### 6.2 Catalytic Splitting: The Code Remembers

When a codeword splits, the parent is not consumed. It persists as a V-entry carrying pre-split importance — a **frozen benchmark**. The children start at ground importance $\nu$ and must earn their way up against this fixed bar.

This is the coding-theoretic essence of the catalytic property:

$$\text{Code at time } t: \quad [\underbrace{l, r}_{\text{codeword } c, \text{ importance } I})\qquad\longrightarrow$$

$$\text{Code at time } t+1: \quad \underbrace{[l, m)}_{\text{codeword } c_L, \text{ importance } \nu}\quad \underbrace{[m, r)}_{\text{codeword } c_R, \text{ importance } \nu}\quad + \quad \underbrace{c}_{\text{frozen benchmark, importance } I}$$

The frozen benchmark is the code's **memory** at this scale. It records: "at the moment the code decided to allocate more precision to this region, the undifferentiated energy was $I$." This is a direct measurement at the moment of the code's structural decision. It is exact, scale-specific, and spatially localised.

### 6.3 The Inversion: Code and Policy Diverge

For internal codewords (both children present), the code's and policy's rankings of the same node diverge over time and eventually invert:

$$\frac{g.\text{own}}{g.\text{sum}} \to 0 \qquad\text{as descendants accumulate}$$

The code (ranking by sum) sees the node as increasingly important — it contains ever more mass. The policy (ranking by importance) sees it as increasingly negligible — a shrinking fraction of the original.

The root is the extreme: highest sum (it contains everything) but lowest eventual importance (frozen at the earliest, most ancient value).

The inversion is the **derivative/integral duality**:

|           | G-Tree (sum)                 | V-Tree (importance)                      |
| --------- | ---------------------------- | ---------------------------------------- |
| Direction | Top-down: parents ≥ children | Bottom-up: children eventually > parents |
| Measures  | Cumulative mass (integral)   | Scale-specific contribution (derivative) |
| Root      | Maximum                      | Minimum among frozen entries             |
| Leaves    | Minimum                      | Maximum among active entries             |

The code says "how much mass is contained here and below." The policy says "how much mass arrived _at this scale specifically_." One is the integral. The other is the derivative. They measure the same signal from complementary directions.

### 6.4 Eviction as Code Contraction

When a codeword is evicted:

1. Its mass is absorbed by the parent: $p.\text{own} \mathrel{+}= g.\text{sum}$
2. The parent's tournament entry strengthens
3. The parent may re-enter the active contour
4. The code shortens by one codeword

**Energy conservation.** Exact absorption moves a child's contribution into the parent's own without changing the root's represented total. For IEEE values, the new parent own is a represented leaf and G ancestors refold; their rounded centers can change, while radii follow the changed leaf reference. The Kraft equality is preserved geometrically (one fewer cell at depth $d$, the parent covers the vacated range at depth $d-1$).

**Code contraction is the inverse of code lengthening.** Lengthening (split) allocates precision; eviction deallocates it. The two operations compose to create a self-regulating cycle where the code continuously reallocates its precision budget toward active regions.

### 6.5 Benchmark Compounding: The Code Hardens

Repeated lengthening–shortening cycles at a given code position compound the frozen benchmark:

$$B^{(k)} \approx B^{(k-1)} \cdot \alpha_k, \qquad \alpha_k > 1$$

After $k$ cycles, reaching depth $D$ along a root-to-leaf path costs:

$$\sum_{d=0}^{D} B_d \sim \frac{D^2 \cdot \theta}{2}$$

The cost grows quadratically with depth. Each additional level of precision costs linearly more. This is the code's **long-term memory**: it remembers that a region was previously explored and found wanting, and demands stronger evidence before re-investing.

Under temporal attenuation ($\lambda < 1$), benchmarks soften — the code forgives old judgments. Under amplification ($\lambda > 1$), benchmarks harden — the code becomes more demanding. Under annihilation ($\lambda = 0$), benchmarks reset — the code starts fresh.

### 6.6 Convergence to Fixed Point

Repeated unbounded eviction calls reach a fixed point under the full static-policy, nonnegative zero-identity, ghost-inertness and successful-drain premises of §A.7. The fixed point can retain protected or depth-ineligible entries; it need not be the root.

**Potential function.** $\Phi = |G| + S$ where $S$ is the semi-internal count.

| Event | $\Delta\lvert G\rvert$ | $\Delta S$ | $\Delta\Phi$ |
| --- | --- | --- | --- |
| Eviction (parent becomes semi-internal) | $-1$    | $+1$ | $0$  |
| Eviction (parent becomes terminal)      | $-1$    | $-1$ | $-2$ |
| Legacy promotion                        | $+1$    | $-1$ | $0$  |

The potential is weakly non-increasing. Together with $S\leq|G|-1$ it bounds each drain's legacy quota by $N-1$, where $N=|G|_0$. Ghost-only batches cannot consume that quota, and at most $N-1$ batches contain a positive eviction. Thus §A.7 proves at most $(N-1)^2$ legacy promotions and $N-1+(N-1)^2$ evictions before the fixed point, with finite total work under the applicable drain theorem. Height-form estimates remain conditional on open hypothesis (C) and do not account for all repair work.

---

## Chapter 7. Temporal Modulation: The Code's Time Constant

### 7.1 The Filter Contract

A **temporal filter** modifies importance and ledger accumulators throughout the code tree. The architecture provides a contract — a set of invariants that must be restored after the filter completes — and one built-in implementation. The filter is the user's temporal policy; the architecture adapts to whatever the filter produces.

### 7.2 The Built-In Three-Parameter Filter

The built-in filter scales accumulators by a depth-dependent factor:

$$\lambda(d) = \text{att}^{1 + q \cdot (2d_{\text{local}}/D - 1)}$$

Three parameters control the scaling:

| Parameter                   | Range         | Effect                                              |
| --------------------------- | ------------- | --------------------------------------------------- |
| $\text{att}$ (scale factor) | $[0, \infty)$ | Direction: annihilation, attenuation, amplification |
| $q$ (selectivity)           | $[0, 1]$      | Depth-dependence: uniform to fully selective        |
| root                        | G-subtree     | Spatial targeting                                   |

The per-depth exponent is log-linear, producing:

| Depth within subtree             | Factor             |
| -------------------------------- | ------------------ |
| Root ($d_{\text{local}} = 0$)    | $\text{att}^{1-q}$ |
| Midpoint                         | $\text{att}$       |
| Deepest ($d_{\text{local}} = D$) | $\text{att}^{1+q}$ |

**Q-invariance.** The selectivity $q$ is invariant under composition: $k$ ticks at $(\text{att}, q)$ equals one tick at $(\text{att}^k, q)$. This makes the filter bank commute with time discretisation — a property unique to the log-linear profile.

### 7.3 Four Temporal Regimes

| $\text{att}$ | Effect        | Code-theoretic meaning                                                                                  |
| ------------ | ------------- | ------------------------------------------------------------------------------------------------------- |
| $0$          | Annihilation  | Hard reset of codeword significances. Zeroed entries lose all competitive standing.                     |
| $(0, 1)$     | Attenuation   | Exponential forgetting. Old codewords become less significant. The code contracts to track the present. |
| $1$          | Identity      | No temporal policy. Raw accumulation. The code reflects lifetime significance.                          |
| $> 1$        | Amplification | Reinforcement. Surviving codewords become more significant. The code sharpens.                          |

**Annihilation ($\text{att} = 0$) with $q = 1$: the detail flush.** The convention $0^0 = 1$ preserves the subtree root while zeroing all descendants. The coarsest codeword in the targeted region survives; all refinement must be re-earned. This is the code-theoretic equivalent of resetting to the coarsest resolution while preserving the base-level measurement.

### 7.4 V-I3 Preservation Under Scaling

**Uniform scaling** ($q = 0$): exact common scaling preserves exact governance (§A.14). IEEE decay rounds represented leaves separately, so the selected key-based regime performs a bulk refold, eligibility update, key scan and drain (§§A.8.4–A.8.6); it does not skip repair on the basis of uniformity. A no-op preserves state, and built-in zero attenuation produces zero leaves even from infinite own.

**Non-uniform scaling** ($q > 0$): different code depths receive different factors. An uncle at code depth 5 (strong attenuation) may weaken below a nephew at code depth 2 (mild attenuation). **V-I3 violations are expected.** The trailing rebalance restores the tournament.

**Integer types** under uniform scaling: floor-truncation produces different rounding patterns across siblings, potentially creating violations even under uniform $\lambda$. The violations are rare (arising only from rounding discrepancies) but not statically excludable.

### 7.5 The Code as a Spatiotemporal Filter Bank

When temporal modulation is applied, the code's state is a three-stage spatiotemporal filter:

1. **Analysis.** The code's depth structure defines spatial subbands. Each contour depth corresponds to a spatial resolution. Observations route to individual cells; sum propagation accounts for each observation at every coarser scale.

2. **Processing.** The tournament ranks entries across subbands. Temporal scaling adjusts subbands at depth-dependent rates: attenuation suppresses cold subbands; amplification boosts fine-scale subbands; annihilation resets them.

3. **Synthesis.** The PEWEI reconstruction (Part II) reassembles the filtered subbands into a spatial intensity function.

---

# Part II: The Code's Output

---

## Chapter 8. The Progressive Entropic-Wavelet Exposure Image

### 8.1 The PEWEI as Code Readout

The PEWEI is a static reading of the dynamic code's state. It is extracted by a single breadth-first walk of the V-Tree — not the G-Tree — producing layers in approximate significance order.

The V-Tree's competitive ranking determines the layer ordering. The G-Tree's spatial structure determines each entry's region, baseline, and total. The PEWEI reads both trees through their shared nodes.

### 8.2 Two Node Types

**Phase transition nodes** (internal/semi-internal G-nodes): codewords that have been refined. They carry:

| Field                  | Source          | Code-theoretic meaning                             |
| ---------------------- | --------------- | -------------------------------------------------- |
| Region $[l, r)$        | G-node interval | The symbol this codeword describes                 |
| Baseline $B$           | $g.\text{own}$  | Pre-refinement measurement (the frozen benchmark)  |
| Total $S$              | $g.\text{sum}$  | Total mass in this region including all refinement |
| Refinement $R = S - B$ | Derived         | Mass attributed to confirmed sub-scale structure   |
| Ratio $R/B$            | Derived         | Refinement relative to baseline                    |

**Terminal nodes** (zero-child G-nodes): codewords at the finest current resolution. They carry:

| Field           | Source                        | Code-theoretic meaning                                       |
| --------------- | ----------------------------- | ------------------------------------------------------------ |
| Region $[l, r)$ | G-node interval               | The symbol this codeword describes                           |
| Intensity $I$   | $g.\text{own} = g.\text{sum}$ | Direct measurement at the code's finest available resolution |

### 8.3 Progressive Reconstruction

The PEWEI supports truncation at any layer depth $k$. Reconstruction uses G-I1 ($g.\text{sum} = g.\text{own} + \sum_c c.\text{sum}$) to separate baselines from refinements:

- **Expanded node** (children visible at truncation depth): the baseline persists as uniform background. Children add finer structure additively.
- **Truncated node** (children not visible): the total $g.\text{sum}$ serves as a lump substitute. No spatial detail below this codeword.

This additive reconstruction covers the domain while preserving ancestral baselines as background. Integer pro-rating truncates and IEEE subtraction, pro-rating and folding can round, so emitted scalar totals need not equal the represented root total. A nonnegative negative residual needs a graph-backed certificate for silent clamping, while a scalar image refuses it. Each additional layer refines the estimate by splitting coarse regions into sub-regions with confirmed structure.

**Replacement is wrong.** Stamping a parent's total and then overwriting with children's values loses the parent's baseline — the pre-refinement energy that persists as background. The additive property is a consequence of the catalytic split: the parent was not consumed, so its energy persists.

### 8.4 Self-Calibrating Baselines

Each frozen benchmark is a direct measurement at the moment the code decided to allocate more precision. Under a spatially uniform null hypothesis, the baseline is the expected energy in the region before spatial structure was resolved. The refinement $R = S - B$ is the energy attributed to confirmed sub-scale structure.

The baselines are:

- **Exact** (direct measurement, not an estimate)
- **Spatially adaptive** (each region has its own)
- **Scale-adaptive** (each refinement level has its own)
- **Zero-cost** (no separate calibration pass)
- **Self-referential** (deposited by the same observations they calibrate)

The self-referentiality is the trade-off: the same data determines both the signal structure and the calibration threshold. Under intensity-proportional noise models (Poisson, counting), the baseline $B$ is both the expected background and the natural noise scale. Under additive noise models (Gaussian), converting $B$ to a noise floor requires an external variance estimate.

### 8.5 The Wavelet Parallel

The G-Tree's decomposition is structurally parallel to wavelet analysis:

| Wavelet concept     | G-Tree structural parallel                  |
| ------------------- | ------------------------------------------- |
| Scaling coefficient | $g.\text{own}$ (pre-refinement measurement) |
| Detail coefficient  | Children's sum asymmetry ($S_L - S_R$)      |
| Zero coefficient    | Evicted children (no structure found)       |

The parallel is richer than exact: a G-Tree node carries three independent quantities ($g.\text{own}$, $S_L$, $S_R$) versus a wavelet node's two (scaling + detail). The additional degree of freedom separates pre-refinement energy from post-refinement energy — a distinction wavelets do not make.

### 8.6 The Coding Structure of the PEWEI

| Coding concept                   | PEWEI mechanism                            |
| -------------------------------- | ------------------------------------------ |
| Code structure                   | Kraft equality (contour partition)         |
| Codeword lengths                 | G-Tree depths                              |
| Decomposition coefficients       | $g.\text{own}$ at each scale               |
| Significance ordering            | V-Tree layer assignment ($\leq 1.44H + 1$) |
| Progressive truncation           | Breadth-first V-Tree walk                  |
| Zerotree / insignificant subtree | Evicted code region (contracted, absorbed) |
| Per-coefficient calibration      | Frozen baseline at split time              |

The PEWEI encodes signal, significance ordering, and calibration context in a single extraction pass at cost $O(|V|)$.

---

## Chapter 9. Plateaus: The Code's Structural Complexity

### 9.1 Definition

A **plateau** is a maximal contiguous run of the code's contour at a single depth. It is the natural unit of the code's spatial output — within a plateau, all codewords have the same length, meaning the code has judged the region to be uniform at this resolution.

### 9.2 The Plateau Count as Structural Entropy

The number of distinct plateaus $P$ measures the code's structural complexity. A uniform code has $P = 1$. A maximally fragmented code has $P \propto L$ (number of codewords).

The bound $P \leq |G|$ holds unconditionally. Under sustained contraction, the ceiling tightens monotonically: fewer codewords means fewer possible depth changes.

The plateau count is a direct measure of the code's departure from uniformity. In information-theoretic terms, it measures the **structural entropy** of the code — the complexity of the depth profile, independent of the values carried by the codewords.

### 9.3 Thatching

At semi-internal code boundaries, the parent plateau and child plateau overlap in spatial extent. The parent's basis element (the semi-internal node) has sum $g.\text{sum}$ that includes the child's contribution. This multi-counting is correct by design — each layer of thatch is real energy from a different epoch of the code's history:

- Pre-split energy (observations before the code refined)
- Post-split routing (observations in the vacated half)
- Absorbed energy (from evicted siblings)

Thatching is the code's manifestation of its multi-scale memory. The ordered map's basis edges tile the domain (no gaps); the thatching shows where the code's history layers overlap.

---

# Part III: Self-Composition

---

## Chapter 10. Why the Code Composes

### 10.1 The Key Observation

The code (G-Tree) maintains a dynamic Kraft-tight partition of $[0, 2^N)$, allocating precision toward observed mass, governed by a competitive tournament within $1.44\times$ of entropy-optimal.

**Nothing in this description mentions spatial coordinates.**

The code accepts integers in $[0, 2^N)$ as observation coordinates. It routes observations to the current codeword covering each integer. It accumulates mass, propagates sums, detects violations, resolves the tournament, and adjusts the codebook. At no point does it inspect the coordinate's semantic content.

The code works identically on:

- Physical spatial coordinates ($x$ ∈ $[0, 2^N)$)
- Ordinal positions in a learned vocabulary ($\text{ord}(x) \in [0, p)$)
- Z-interleaved rank–co-rank pairs ($\zeta(\hat{k}, \hat{j}) \in [0, 2^{N_z})$)
- Hilbert curve images ($\eta(x, y) \in [0, 2^{N_H})$)
- Any deterministic mapping to integers in the domain

The Kraft equality holds for any partition of any integer range. The Fibonacci bound holds for any tournament satisfying V-I3. The eviction convergence holds for any code with the three shields. **Every theorem in the specification holds under arbitrary coordinate substitution.**

This is why the composition sections in the original documents are brief. From the coding-theoretic perspective, feeding derived coordinates into the code is using a code as a code. There is nothing to prove. There is nothing to justify. The code doesn't know and doesn't care what the coordinates represent.

### 10.2 From Spatial Index to Universal Code

The reframing:

| "Spatial index" framing                | Coding-theoretic framing                            |
| -------------------------------------- | --------------------------------------------------- |
| The G-Tree indexes spatial coordinates | The code partitions an integer range                |
| Routing finds the cell containing $x$  | The code identifies the codeword for symbol $x$     |
| Refinement subdivides a spatial region | The code lengthens a codeword (adds precision)      |
| Eviction coarsens spatial resolution   | The code shortens a codeword (removes precision)    |
| The contour is a spatial step function | The codebook is the current set of codewords        |
| Plateau: contiguous same-depth region  | Codeword run: consecutive symbols at same precision |
| **Derived coordinates are special**    | **All coordinates are the same**                    |

The last row is the difference. Under the spatial framing, feeding non-spatial data into a spatial index requires justification. Under the coding framing, it's the default.

---

## Chapter 11. Factored Composition via Tensor-Product Z-Curves

### 11.1 The Problem

Given observations in a 2D domain $\Omega = [0, 2^{N_x}) \times [0, 2^{N_y})$, learn both the marginal structure (what spatial features exist along each axis independently) and the joint structure (which pairs of features interact significantly).

### 11.2 The Architecture

Three independent 1D codes:

$$\mathcal{G}_x \text{ over } [0, 2^{N_x}), \qquad \mathcal{G}_y \text{ over } [0, 2^{N_y}), \qquad \mathcal{G}_z \text{ over } [0, 2^{N_z})$$

The first two learn per-axis feature vocabularies. The third discovers significant feature interactions.

### 11.3 Double-Referenced Ordinals

For an element at position $k$ in a vocabulary of size $p$, define the **rank–co-rank pair**:

$$\hat{k} = (k, \mskip 5mu p - 1 - k)$$

The pair lies on the anti-diagonal $k + (p - 1 - k) = p - 1$. When the vocabulary changes:

| Mutation      | Positions $< m$              | Positions $> m$              |
| ------------- | ---------------------------- | ---------------------------- |
| Insert at $m$ | Rank unchanged, co-rank $+1$ | Rank $+1$, co-rank unchanged |
| Delete at $m$ | Rank unchanged, co-rank $-1$ | Rank $-1$, co-rank unchanged |

**Total cascade property:** Every vocabulary change of size 1 shifts every surviving element's double ordinal by $\pm 1$ in exactly one component. No element is unchanged. This is the key innovation: under single ordinals, positions below the mutation point are unaffected — creating mixed-version references. The rank–co-rank encoding guarantees that all references are invalidated simultaneously.

### 11.4 The Z-Interleave

Define the joint coordinate by 4-fold bit interleaving:

$$\zeta(\hat{k}, \hat{j}) = \bigoplus_{b \geq 0} \left(k_b \cdot 2^{4b+3} + (p_x - 1 - k)_b \cdot 2^{4b+2} + j_b \cdot 2^{4b+1} + (p_y - 1 - j)_b \cdot 2^{4b}\right)$$

The 4-fold interleave preserves Z-locality: a $\pm 1$ change in any component flips a low-order bit in that component's lane, producing bounded displacement in Z-space.

### 11.5 The Observation Protocol

On observation $(x, y, \Delta)$:

$$\mathcal{G}_x.\text{observe}(x, \Delta) \to k = \text{ord}_x(x), \quad p_x = |P_x|$$
$$\mathcal{G}_y.\text{observe}(y, \Delta) \to j = \text{ord}_y(y), \quad p_y = |P_y|$$
$$\mathcal{G}_z.\text{observe}\negthinspace\left(\zeta\bigl((k, p_x{-}1{-}k),\mskip 5mu(j, p_y{-}1{-}j)\bigr), \Delta\right)$$

Each tree is a standard unmodified code. Only the routing (coordinate computation) is novel.

### 11.6 Vocabulary Change as Benchmark Transfer

When $\mathcal{G}_x$ refines or contracts a plateau, $p_x$ changes by $\pm 1$. By the total cascade property, **every** double ordinal shifts. Every Z-address in $\mathcal{G}_z$ moves. Entries at pre-mutation addresses cease receiving observations — their importances freeze as competitive benchmarks. Fresh entries accumulate at corrected addresses from ground importance $\nu$.

**This is the catalytic split mechanism operating across codes.** The marginals' structural decisions become the joint code's admission criteria through ordinal instability alone. No explicit inter-code communication exists. The competitive mechanism is the transfer channel.

The instability is the point. It forces all joint entries to re-validate against the current vocabulary state. The V-Tree tournament resolves which re-validated pairings are genuinely significant (they outgrow their benchmarks through fresh observation) and which were artefacts of the old vocabulary (they never accumulate enough to promote). Self-prioritised healing: the most actively observed pairings heal first.

### 11.7 Properties

Every property of the base code holds for the joint code — because the joint code is a base code:

| Property              | Guarantee                                                       |
| --- | --- |
| Kraft equality        | $\sum 2^{-d_i} = 1$ over joint codewords                        |
| Fibonacci depth bound | $d_i \leq \log_\varphi(1/w_i) + 1$ for joint entries            |
| Sampling cost         | $\leq 1.44\thinspace H_z + 1$ expected                                   |
| Eviction accounting | Finite event bound under §A.7; height estimates conditional; actual drain costs follow §§A.8.3–A.8.6 |
| Energy conservation   | $\mathcal{G}_z.\text{root.sum}$ conserved through all mutations |
| Vocabulary coherence  | Total cascade → all live entries reference current vocabulary   |
| Benchmark locality    | $\pm 1$ displacement → Z-adjacent stale/fresh pairs             |
| Sparsity | $\lvert G_z\rvert\leq\min(n_{\text{obs}},p_x\cdot p_y)$ |

---

## Chapter 12. Multi-View Composition

### 12.1 Complementary Views

The factored construction uses axis-aligned marginal codes ($\mathcal{G}_x$, $\mathcal{G}_y$). A Hilbert curve code $\mathcal{G}_H$ provides a complementary view:

| Structure in 2D             | $\mathcal{G}_z$ (axis-aligned) cost | $\mathcal{G}_H$ (Hilbert) cost            |
| --------------------------- | ----------------------------------- | ----------------------------------------- | --- | ------------------------------- |
| Axis-aligned rectangle      | $O(1)$                              | $O(\text{perimeter} / \text{resolution})$ |
| Rank-1 separable $f(x)g(y)$ | $O(\text{rank})$                    | $O(\text{support area})$                  |
| Diagonal line               | $O(p \cdot                          | \sin 2\alpha                              | )$  | $O(1)$ up to quadrant crossings |
| Compact convex region       | $O(p_x + p_y)$                      | $O(1)$                                    |

The two views have complementary representation costs. Structures that are simple in one view may be complex in the other, and vice versa.

### 12.2 The Five-Code Architecture

$$\boxed{(x,y,\Delta)} \xrightarrow{\text{marginals + Hilbert}} \underbrace{\mathcal{G}_x \otimes \mathcal{G}_y}_{\text{axis features}} \mskip 5mu\Big\Vert\mskip 5mu \underbrace{\mathcal{G}_H}_{\text{spatial features}} \xrightarrow{\zeta(\text{r-cr})} \underbrace{\mathcal{G}_z}_{\text{interactions}} \mskip 5mu\Big\Vert\mskip 5mu \mathcal{G}_H \xrightarrow{\zeta(\text{r-cr})} \underbrace{\mathcal{G}_\mu}_{\text{cross-view}}$$

Five independent 1D codes in two layers:

**Layer 1:** Three independent views of $\Omega$:

- $\mathcal{G}_x$: marginal $x$-structure
- $\mathcal{G}_y$: marginal $y$-structure
- $\mathcal{G}_H$: 2D spatial proximity structure (via Hilbert curve)

**Layer 2:** Two interaction-discovery codes:

- $\mathcal{G}_z$: significant axis-aligned feature interactions (from $\mathcal{G}_x \otimes \mathcal{G}_y$)
- $\mathcal{G}_\mu$: cross-view correspondences (from $\mathcal{G}_z \otimes \mathcal{G}_H$)

The meta-code $\mathcal{G}_\mu$ discovers which axis-aligned feature interactions correspond to which contiguous spatial structures. It provides connectivity (multiple $\mathcal{G}_z$-cells mapping to the same $\mathcal{G}_H$-cluster are fragments of one feature), decomposition (each spatial cluster is annotated with its axis-aligned interactions), and consistency (significance agreement across views increases confidence).

Each observation triggers five independent code updates. No code communicates with any other except through the shared observation's derived coordinates. The architecture is embarrassingly parallel at the per-observation level.

---

# Part IV: The Complete Picture

---

## Chapter 13. The Architecture as Rate-Distortion Optimiser

### 13.1 The Optimisation Objective

The G-V Graph continuously solves:

$$\min_{\mathcal{C}} D(\mathcal{C}, \mu) \quad \text{subject to} \quad |\mathcal{C}| \leq \text{budget}$$

where $\mathcal{C}$ is the codebook (contour), $\mu$ is the observed distribution, $D$ measures the spatial distortion of representing $\mu$ with codebook $\mathcal{C}$, and the budget is the node count ceiling.

The solution is approximate and dynamic:

- The V-Tree governs which codewords earn precision (code lengthening) and which lose it (eviction), producing a locally optimal allocation at each step.
- The Fibonacci bound guarantees the allocation is within $1.44\times$ of entropy-optimal for sampling.
- The budget mechanism (dynamic $D_{\text{evict}}$) provides a hard ceiling with graceful degradation.
- Temporal modulation controls the time constant of the optimisation — how quickly the code forgets old evidence and adapts to new.

### 13.2 The Separation Principle

The architecture cleanly separates three concerns:

**The code** (G-Tree): maintains the Kraft-tight partition, accounts for mass, propagates sums. Purely structural. Correct for any partition of any integer range.

**The policy** (V-Tree): ranks codewords by competitive importance, governs allocation and deallocation. Correct for any importance values satisfying the value space axioms.

**The temporal filter** (user-supplied): modulates the importance landscape over time. Correct for any filter satisfying the temporal contract.

These three concerns are mutually independent:

- The code works with any policy. (Different value spaces produce different allocation strategies; all result in valid codes.)
- The policy works with any code content. (The V-Tree never inspects coordinates, intervals, or ledger values.)
- The filter works with any code/policy state. (The filter modifies accumulators and lets the policy adapt.)

### 13.3 The Golden Ratio's Role

The golden ratio $\varphi$ appears in the architecture's **efficiency**, not its **structure**:

| Where $\varphi$ appears                                           | What it measures                           |
| ----------------------------------------------------------------- | ------------------------------------------ |
| Fibonacci depth bound ($\log_\varphi(1/w_i)$)                     | Maximum depth per unit of self-information |
| Expected sampling cost ($1.44H + 1$)                              | Policy overhead per unit of entropy        |
| Maximum information per step ($\log_2\varphi \approx 0.694$ bits) | Per-step routing efficiency                |
| Extremal configuration                                            | Fibonacci chain (degenerate 2-node path)   |

$\varphi$ lives in the policy — in how quickly the tournament identifies where the code's precision budget should next be spent. It does not appear in the code's structure (the Kraft equality holds regardless of $\varphi$) or in the code's content (the mass accumulated is independent of $\varphi$).

The Fibonacci recurrence $I_{k-2} \geq I_{k-1} + I_k$ is the tightest configuration the max-uncle constraint permits. The ratio of consecutive Fibonacci numbers converges to $\varphi$. Therefore $\log_2\varphi$ is the per-step entropy of the constraint's extremal case. Any local constraint with minimum branching factor 2 and the "no child beats all uncles" property produces the same recurrence and the same constant.

### 13.4 Cost Summary

| Operation                        | Cost                                                          | Code-theoretic meaning          |
| --- | --- | --- |
| Observation (route + accumulate) | $O(d_{\text{geo}})$                                           | Route to codeword, update mass  |
| Tournament update                | $O(h_V)$                                                      | Update policy ranking           |
| Rebalance per observation | Actual repair work; the proportional-traffic estimate in §IDEA M-18.8 needs an additional cost premise | Restore tournament invariant |
| Code lengthening (split)         | $O(1)$ when P2+P3                                             | Create two new codewords        |
| Code shortening (eviction)       | $O(h_V)$                                                      | Remove one codeword             |
| Sampling                         | $O(1.44H + 1)$ expected                                       | Route through tournament        |
| Point query                      | $O(\log P)$                                                   | Plateau lookup                  |
| Range query                      | $O(N)$                                                        | Code-tree segment decomposition |
| PEWEI extraction | $O(\lvert V\rvert)$ | Single breadth-first walk |
| Repeated contraction | At most $N-1+(N-1)^2$ evictions under §A.7; charge actual drain work separately | Reach a static-policy fixed point |

---

## Chapter 14. The Information-Theoretic Content

### 14.1 What the Code Stores

At any moment, the G-V Graph's state encodes:

1. **The current codebook** (contour): a Kraft-tight partition reflecting the code's current judgment about where precision should be allocated.

2. **The mass distribution** (G-node sums): how much observed mass each codeword region contains, at every scale from codeword to root.

3. **The significance ranking** (V-Tree structure): which codewords are most important, maintained within $1.44\times$ of entropy-optimal.

4. **The refinement history** (frozen benchmarks): at every scale where the code decided to allocate more precision, the pre-refinement measurement is preserved as a datum.

5. **The temporal state** (accumulated importances): the combined effect of past observations and past temporal modulations, determining each codeword's competitive position.

### 14.2 What the Code Produces

**Three orthogonal projections** of this state:

**The plateau map** (G-Tree projection): a spatially-ordered step function. Each plateau reports its depth (precision level), basis elements, and total energy. This is the code's learned shape — where it invested precision and how much mass it found.

**The PEWEI** (V-Tree projection): a significance-ordered layer sequence. Each layer contains the next-most-significant codewords with their baselines, totals, and refinements. This is the code's learned ranking — which structures are most important and at what scale.

**Proportional sampling** (V-Tree operation): an entropy-optimal random walk that reaches codeword $i$ with probability $w_i$ in expected cost $\leq 1.44H + 1$. This is the code's stochastic interface — attention allocation proportional to significance.

Neither projection subsumes the others. The plateau map is spatial but not significance-ordered. The PEWEI is significance-ordered but not spatial. Sampling is probabilistic. Three views of the same code.

### 14.3 What Makes It Universal

The code accepts any integers as coordinates. The policy works through any value space satisfying P0. The temporal filter is user-supplied. The projections work regardless of coordinate semantics.

Therefore:

- A single 1D code over physical coordinates is a spatial index.
- A single 1D code over Hilbert-transformed 2D coordinates is a 2D spatial index.
- A single 1D code over Z-interleaved rank–co-rank ordinals is a joint interaction discoverer.
- Multiple 1D codes composed through derived coordinates form a multi-view analyser.

In every case, the code maintains Kraft equality, the tournament provides $1.44\times$-efficient ranking, repair stopping has the premises of §A.8, static-policy eviction convergence has the separate premises of §A.7, energy is conserved, and the PEWEI is extractable. The theorems don't change because the mathematics doesn't depend on coordinate semantics.

### 14.4 The Fundamental Identity

A binary partition over a dyadic domain is a prefix-free code. A dynamic binary partition governed by a competitive tournament is a dynamic code with near-optimal significance ordering. The Kraft equality is the structural invariant. The Fibonacci bound is the efficiency guarantee. The three shields are the mechanism that makes the dynamics stable. The PEWEI is the readout format. Self-composition is coordinate substitution.

Every component of the architecture is a consequence of taking the Kraft identity seriously — not as a theorem about codes, but as the definition of what the data structure IS.

$$\boxed{\sum_{i} 2^{-d_i} = 1}$$

The code is the partition. The partition is the code. Everything else follows.

---

# Appendix A. Proof Catalogue

---

## A.1 Kraft Preservation Under Code Mutation

**Theorem.** Every code mutation (split, eviction, restoration) preserves $\sum_i 2^{-d_i} = 1$.

**Sketch.** Split replaces one cell at depth $d$ with two at depth $d+1$: $\Delta K = -2^{-d} + 2\cdot 2^{-(d+1)} = 0$. Eviction and restoration are the reverse. The semi-internal intermediate (one child gone) still tiles correctly: uncovered half contributes $2^{-(d+1)}$ through the parent, surviving child contributes $2^{-(d+1)}$, total $= 2^{-d}$. Every mutation swaps contributions of equal weight. $\square$

---

## A.2 Fibonacci Depth Bound

**Theorem.** Under V-I3, V-I2, P1, P5: entry $i$ with weight $w_i$ has depth $d_i \leq \log_\varphi(1/w_i) + 1$.

**Sketch.** On the root-to-leaf path $v_0, \ldots, v_d$, write $I_k = v_k.\text{int}$. For $k \geq 2$: $v_{k-2}$ has $\geq 2$ children (V-I2), so $v_{k-1}$ has a sibling $u$ with $u.\text{int} \geq I_k$ (by V-I3). Non-negative importance (P1) ensures additional siblings don't decrease the sum. Hence $I_{k-2} \geq I_{k-1} + I_k$ — the Fibonacci recurrence backward from the leaf.

Normalise: $\alpha_j = I_{d-j}/I_d$, with $\alpha_0 = 1$, $\alpha_1 \geq 1$. Induction gives $\alpha_j \geq F_{j+1}$. At the root: $1/w_i = \alpha_d \geq F_{d+1} \geq \varphi^{d-1}$. Invert: $d \leq \log_\varphi(1/w_i) + 1$. $\square$

---

## A.3 Expected Sampling Cost

**Corollary.** $E[\text{cost}] \leq H/\log_2\varphi + 1 \approx 1.44H + 1$.

**Sketch.** Apply A.2 per entry: $d_i \leq \log_2(1/w_i)/\log_2\varphi + 1$. Weight by $w_i$ and sum: $\sum w_i d_i \leq H/\log_2\varphi + 1$. $\square$

---

## A.4 Tightness of the Leading Coefficient

**Theorem.** The coefficient $1/\log_2\varphi$ is achieved by a Fibonacci chain.

**Sketch.** Construct a 2-node chain with entry importances $I_k = C\varphi^{-k}$. Each uncle constraint is satisfied: $I_{k+2} = C\varphi^{-(k+2)} \leq C\varphi^{-k} = I_k$ since $\varphi > 1$. The Fibonacci recurrence holds with equality throughout: structural aggregates telescope via $1 + \varphi^{-1} = \varphi$. Weight fractions $w_k \propto \varphi^{-k}$ give $E[\text{cost}] = H/\log_2\varphi$ asymptotically. $\square$

---

## A.5 Violation-Free Catalytic Splits (P2 + P3)

**Theorem.** Under P2 ($\nu \preceq a$ for all $a$) and P3 ($\nu \oplus \nu = \nu$), catalytic splits create no V-I3 violations.

**Sketch.** New entries have importance $\nu$. By P2, $\nu \preceq u$ for every uncle $u$. No violation. The new structural node has importance $\nu \oplus \nu = \nu$ by P3 — same argument. Existing grandchildren's max uncle is unchanged or strengthened (the new sibling $s$ at importance $\nu$ can only raise the max, not lower it). $\square$

---

## A.6 Additive Collapse Theorem

**Theorem.** Under $\oplus = +$ on connected $I \subseteq \mathbb{R}$: (1) P3 ⟺ P4 ⟺ $\nu = 0$. (2) P1 ⟺ $I = [m,\infty)$, $m \geq 0$. (3) The unique P0–P5 space is $(\mathbb{R}_{\geq 0}, +, 0, \leq)$.

**Sketch.**

(1) P3: $\nu + \nu = \nu \implies \nu = 0$. P4: $\nu + a = a \implies \nu = 0$. Converses immediate.

(2) P1 gives minimum $m$. Closure: $m + m = 2m \in I$ requires $m \geq 0$. Unbounded above (else $a + a$ escapes for $a$ near sup). Connectedness yields $[m, \infty)$.

(3) P2 forces $\nu = m$ (minimum). P3 forces $\nu = 0$. Together: $m = 0$, $I = [0,\infty)$. P5 is free (addition is associative). $\square$

---

## A.7 Eviction Convergence

**Theorem (static-policy eviction fixed point).** Start with a finite coherent G/V graph satisfying governance, with $N=|G|_0\geq1$ G-nodes. Permit no observations, splits, decay, gate changes or other external mutations; hold the eviction depth fixed. Values are nonnegative with zero identity, and zero removals have the ghost-inertness property of §IDEA M-12.9.3(B). Every trailing drain completes successfully with governance restored and complete dependency coverage; each unbounded `check_evictions()` scans all eligible entries, re-verifies them and finishes its finite maintenance. Only eviction and the four repair primitives mutate the graph. Then repeated calls reach a fixed point with no eligible entries. Total legacy promotions are at most $(N-1)^2$, and total evictions are at most $N-1+(N-1)^2$ (hence also at most $N+(N-1)^2$). This theorem does not require hypothesis (C) and does not assert contraction to the root.

**Proof.** Write $S$ for the current semi-internal count and $\Phi=|G|+S$. An eviction changes $\Phi$ by zero (internal parent becomes semi-internal) or $-2$ (semi-internal parent becomes terminal); a legacy promotion changes it by zero. Other repair primitives leave G unchanged. Thus $\Phi\leq\Phi_0\leq2N-1$. Since $S\leq|G|-1$, $2S+1\leq\Phi$, giving $S\leq N-1$ at every boundary, including the start of each drain. By §A.12 that drain performs at most $N-1$ legacy promotions.

Each batch starts governed: this is an initial premise and the successful postcondition of the preceding drain. A batch containing only zero evictions preserves governance by ghost inertness and performs no legacy promotion. Every batch with a legacy promotion therefore contains a positive-importance eviction. A new legacy heir is terminal and zero; without observations or splits it cannot acquire children, become semi-internal, receive absorption from a child, or become positive. Each positive eviction consequently removes a distinct original non-root G-node. There are at most $N-1$ such evictions and hence at most $N-1$ batches that can perform legacy promotions. Multiplying the batch count by the per-drain quota gives $\mathrm{LP}\leq(N-1)^2$.

Each eviction removes one original node or one created heir, once only; the original root survives. This counts initially present zero nodes as well as positive nodes, so $\mathrm{E}\leq N-1+\mathrm{LP}\leq N-1+(N-1)^2$. Every call returning a positive eviction count spends at least one of these events. A call returning zero makes no eviction or trailing repair; its complete scan found no eligible entry in an unchanged graph. With static conditions this is a fixed point. Thus at most $N-1+(N-1)^2$ nonempty calls precede the terminating zero-return call. $\square$

**Finite work, not a practical polynomial work bound.** There are finitely many batches, scans and eviction-maintenance operations. Under the respective exact or finite NonNegative IEEE premises, charge each drain using §§A.8.3–A.8.6 and sum those finite costs, plus scanning and other maintenance. Finite event counts do not bound all resolver primitives by a height polynomial. A failed drain, a heuristic-ceiling exit or an incomplete candidate scan does not satisfy the theorem; zero identity alone does not establish ghost inertness for arbitrary arithmetic or value projections. The selected IEEE protocol must remain within its finite nonnegative regime throughout all batches.

**Open height-form estimate (C).** §IDEA M-12.9.3(C) hypothesizes $O(h_V)$ legacy promotions per positive-importance eviction. Neither a proof nor a refutation is established. The source supplies the semi-internal quota above, but $S$ is not bounded by V height. A promoted entry moves upward, while later contractions and side-effect repairs can demote entries or revisit levels; the legacy branch also changes off-path uncle shields. Neither local upward movement nor finite repair stopping establishes (C). A proof needs an amortized charge for every legacy event across the entire eviction-induced cascade; a refutation needs a family of realizable G/V states and legal traces with an unbounded legacy-count-to-height ratio.

With ghost inertness and (C), the height-form accounting estimates $O(|G|_0h_V)$ counted events and their listed local costs. It omits other resolver primitives and numerical/scheduling work, so even (C) alone would not prove the former total-work claim. Without the ghost-inertness premises neither this fixed-point theorem nor an $O(|G|_0h_V^2)$ replacement guarantee applies.

---

## A.8 Rebalance Termination

**Theorem (exact repair).** Fix a finite V-tree with nonnegative real entry weights and exact addition and comparison, without arithmetic overflow. At repair entry, every authoritative structural intensity and every cached child intensity in a parent's child list equals that node's exact current entry-leaf sum (V-I1 and cache coherence). During repair, entries retain their weights, except that a legacy promotion may add a zero-weight entry and consume one of the initially semi-internal G-nodes. Structural nodes have two or three children; contraction isolates a maximum-weight child, ties following the existing child order. Use the source resolver's contraction, standard promotion, skip promotion and escalation rules, including its rechecks after contraction: indirect escalation tests the merged node after contraction, and after grandparent contraction continues if either that node or the isolated child remains violated. Every sequence of calls resolving a currently violated node is finite. A finite, complete work queue therefore drains and leaves V-I3 satisfied. The result permits zero weights and arbitrary ordering of pending violations; it does not assume that an individual entry is never demoted.

The theorem concerns the repair recurrence, not an iteration ceiling. The source's debug panic and release break at its heuristic ceiling do not establish that the queue has drained, and the bound below does not justify that ceiling. Queue coverage is a separate premise: termination alone cannot discover an omitted violation. The source facts used here are `rebalance::{contract,standard_promote,skip_promote,legacy_promote,resolve,escalate_after_promote}`, the strict `is_violated` predicate, and the semi-internal consumption lemma (§THEORY M-A.12). The initial sum/cache premise is maintained by `observe` copying the updated entry intensity to its parent cache before `vtree::propagate_v_sums`, which folds each ancestor with `recompute_structural_intensity` and refreshes its parent cache; `vtree_remove_leaf` similarly refolds the removal path. Bootstrap/catalytic split constructs zero entries and matching packed caches; the repair primitives copy child intensities into new packed lists, and legacy promotion explicitly refolds and refreshes its changed parent. Exact associativity preserves enclosing sums across the other regroupings. These are producer obligations starting from a coherent tree, not a claim that `rebalance` repairs arbitrary pre-existing sum/cache corruption. Exact arithmetic and nonnegative weights are mathematical premises; native floating addition does not supply them merely by implementing `Accumulator`.

### A.8.1 Binary-expansion cost

For each ternary node, expand it conceptually into a binary node isolating its heaviest child and a binary node joining the other two. Apply this throughout the tree without changing the entries. Let $F$ be the exact weighted external path length of this expanded binary tree. Equivalently, if $W(x)$ is the exact sum of the entry weights below $x$ and $d(e)$ is an entry's actual depth, then $F = \sum_e W(e)d(e) + \sum_{p:\thinspace|\mathop{\mathrm{children}}(p)|=3}(W(p)-\max_{x\in\mathop{\mathrm{children}}(p)}W(x))$.

**Derived.** Contraction preserves $F$: lowering its two merged subtrees adds precisely the ternary correction it removes. Standard promotion of children of weights $a,b$ beside a sibling of weight $s$ changes $F$ by $s-\max(a,b,s)\leq0$. Skip promotion of subtrees of weights $c,s$ beside uncle $u$ changes $F$ by $u-\max(c,s,u)$. An ordinary skip has $c>u$ after the final recheck, so its change is strictly negative. An escalation skip has either the isolated child or its merged sibling strictly heavier than the current uncle, so its change is also strictly negative; this includes indirect escalation and a grandparent contraction that reparents the affected nodes. These formulas depend on exact subtree weights, not on the rounded structural scalars.

Legacy promotion need not decrease $F$. There are at most $S$ such promotions, where $S$ is the initial semi-internal count (§THEORY M-A.12). Divide the execution at these finitely many events. Within each resulting interval the entry multiset is fixed. With $n$ entries a binary expansion has depth at most $n-1$, so $F$ takes only finitely many values: each is a sum of the fixed weights times integer depths in $\lbrace 0,\ldots,n-1\rbrace$. This supplies well-foundedness even for arbitrary fixed real weights; boundedness alone would not. For same-format finite IEEE leaves considered as exact real numbers, $F$ is additionally an integer multiple of that format's smallest positive subnormal.

### A.8.2 Neutral repairs cannot continue indefinitely

It remains to exclude an infinite interval of repairs preserving $F$. Such an interval has no skip or legacy promotion. Its only primitives are contractions and standard promotions with $s\geq\max(a,b)$. Suppose one existed. Since entry count bounds height and fanout, choose a shallowest node $p$ whose child list changes infinitely often, after discarding a finite prefix during which nodes above it still change. The node, its parent and its external uncle context are then fixed. Internal changes in a sibling subtree do not change that sibling's exact weight. Let $U$ be the maximum weight of the siblings of $p$, the uncle threshold for children of $p$. If $p$ is the root, its children cannot violate, so no standard promotion into $p$ is possible and $p$ can contract at most once; thus $p$ is not the root.

Only contraction of $p$ and standard promotion into $p$ can now change its child list. They must alternate between two and three children. Consider a neutral standard promotion into $p$: a child of weight $M=a+b$ was violated, so $M>U$; its sibling has weight $H\geq\max(a,b)$. The resulting children have weights $a,b,H$. If escalation fires here, contracting $p$ cannot remove its trigger: a direct trigger still has weight greater than $U$, and an indirect trigger leaves the merged node of weight $M>U$. Escalation must therefore change a node above $p$ or perform a strict-decrease skip, both excluded in this interval. Consequently escalation does not fire, and $H\leq U<M$.

The children of this ternary $p$ are all at most $U$, so none can trigger contraction by being violated. A grandchild can trigger contraction of $p$ only through its uniquely heaviest child $h$ of weight $H$: every descendant of either other child has weight at most that child's weight, which is at most an uncle's weight. This reasoning covers grandparent contractions in both ordinary resolve and escalation. If the maximum is tied, no grandchild can violate against the other maximum and contraction cannot occur at all. In the remaining case let $B=\max(a,b)$; just before contraction, some direct child of $h$ has weight greater than $B$.

That contraction isolates $h$ and creates its sibling $m$ of weight $M=a+b$, whose children have weights $a,b$. While $p$ remains binary, no direct child of $h$ can be promoted by standard promotion: every such weight is at most $H<M$, its sole uncle's weight. No direct child of $m$ can be promoted either, since $a,b\leq H$. Skips are excluded by strict decrease. The only possible change to the direct child list of $h$ is therefore contraction of $h$, which preserves its maximum child and cannot lower the maximum. Changes deeper down preserve these child weights. The condition $\max\lbrace W(x):x\text{ child of }h\rbrace>B$ persists.

The only possible standard promotion back into $p$ is now promotion of $m$: $h$ is not violated because $H\leq U$. That promotion restores the same three subtree roots and necessarily triggers indirect escalation, because a child of $h$ still exceeds $B$. As above, the merged node has weight $M>U$, forcing an ancestor change or a strict-decrease skip. This contradicts the assumed neutral interval. Thus $p$ cannot change infinitely often, and there is no infinite neutral repair sequence. Together with the finite number of strict decreases and legacy events, this proves termination. $\square$

### A.8.3 Scope, cost and witnesses

**Derived cost bound.** The proof is qualitative rather than a logarithmic repair bound. A deliberately loose finite bound follows from the same argument: with $N=n+S$ possible entry identities, there are at most $T_N=2N\thinspace 16^N N!$ ordered entry-labelled tree shapes with at most $2N-1$ nodes. In an interval without legacy creation, a productive resolve cannot revisit a shape: exact weights and semi-internal flags are fixed, and repeating the intervening choices would otherwise give an infinite repair sequence. Hence at most $(S+1)T_N+S$ productive resolves occur. Each resolve uses at most five primitives. This combinatorial bound is not a practical iteration budget, an amortized height bound, or a justification for the source ceiling.

For $k$ elementary regroupings, refolding and complete rechecking at bounded fanout adds $O(\sum_{i=1}^{k}h_i)\subseteq O(kh_{\max})$ arithmetic, cache and candidate work. A finite initial queue of size $Q_0$ incurs at most $Q_0$ plus the number of appended candidates in pops, including stale entries. This counts the added refold/recheck work only; existing depth invalidation and other structural maintenance are separate. Exact and Opaque implementations need no additional refold walks for this theorem.

**Witness against the simpler potential.** Let the root have children $p$ and an entry of weight $5$, and let $p$ have entry children $8,7,6$. Resolving the entry of weight $7$ contracts $p$ into $[8,[7,6]]$ and returns because $7\leq8$. The actual leaf-depth cost rises from $47$ to $60$ across that complete resolve, while $F$ remains $60$. This refutes per-resolve descent of the uncorrected potential, not termination. It also demonstrates why a bound on promotions must account for demotions.

**Inexact boundary.** Neither the formulas for $F$ nor the neutral argument may substitute rounded structural values for exact subtree weights. A rounded heaviest-child choice need not maximize $W$, and a rounded violation need not imply the strict inequality used for a skip. Refolding can also change $U$ without changing its represented leaves. Therefore this theorem does not prove termination of native floating governance with or without refolding. The selected exact-reference rule and its separate stopping theorem follow in §§A.8.4–A.8.6; signed and nonfinite graphs do not acquire a nonnegative exact-arithmetic guarantee.

### A.8.4 IEEE governance reference and comparison obligations

**V-K1 (Represented-leaf reference).** In the finite NonNegative IEEE branch, the reference leaf is the authoritative stored V-entry intensity interpreted as an exact nonnegative binary32/binary64 number. Its backing G own value must be equal under the C02 copy-coherence contract for the standard branch; separately evaluating observation accumulation twice is permitted only if that equality is established. A mismatch is a copy-coherence failure, not permission to choose whichever carrier is convenient. Define $K(x)$ as the exact sum of these represented V-entry leaves below $x$. Input-delta history and rounded structural caches are not leaves of this reference. Other importance projections keep their declared entry/backing-importance relation. Regrouping preserves enclosing K because it partitions the same leaves; a legacy zero heir adds zero. This proves reference stability during structural repair.

**V-KO (Comparison coherence).** Refold changed enclosing nodes through the root and copy authoritative scalar/radius pairs into all affected packed caches before any dependent filter, maximum-uncle, heaviest-child, escalation or recheck comparison. Every certificate used must enclose the current K of its referenced subtree. In particular, maximum-uncle reads through the grandparent's packed child list require that refresh; an old certificate is not a certificate of a changed reference. Use strict order when certified intervals are disjoint. Two finite valid zero-radius certificates are exact singleton keys, so their centers decide strict order or equality without widening or fallback; equal keys preserve leftmost child order. All other unresolved overlap, equality or unavailable evidence requires exact represented-leaf summation, never native center order or a tuned tolerance. These rules prove that each comparison equals exact K order: containment proves the disjoint case, singleton equality proves the zero-radius case, and exact summation proves the remaining cases.

Decode binary32 leaves in integer units $2^{-149}$ and binary64 leaves in units $2^{-1074}$, adding without overflow. For $N=n+S$ possible leaves including legacy heirs, $277+\lceil\log_2N\rceil$ and $2098+\lceil\log_2N\rceil$ unsigned bits respectively suffice. Finite leaf keys remain valid when a derived scalar overflows; unavailable scalar evidence triggers fallback. Scalars and certificates follow [ADR-M-044](../adr/044-derived-value-error-radii.md)'s nearest-even, gradual-underflow, no-reassociation and outward-bound contracts. Certificates unavailable under an unsupported arithmetic environment cannot authorize the fast path.

**V-I3-K (IEEE max-uncle governance).** For every node c with uncles, $K(c)\leq\max_u K(u)$. This replaces native scalar V-I3 in the finite NonNegative IEEE branch. All topology-steering comparisons, resolver rechecks, full scans, public invariant checks and diagnostic audits use this relation; producer filters may only discard certified satisfaction and must enqueue uncertainty. Copy equality, local fold checks, public scalar equality and scalar sampling remain distinct contracts. A center one rounding step above an uncle center is not a governance violation when their keys are ordered. Signed and admitted-nonfinite branches have no termination claim here; invalid negative/NaN own is refused under the domain contract. Exact and Opaque keep their existing paths and incur none of these IEEE walks or metadata.

### A.8.5 Maintained coverage and mutation obligations

**V-K2 (Governance state).** Maintain a checked count of nonfinite V-entry leaves and private states Unestablished, Established, TrackedPending and Ineligible. Established certifies V-I3-K everywhere. At coherent mutation boundaries, TrackedPending certifies that every violation is queued or is the single in-flight candidate owned by the resolver. Intermediate guarded writes may temporarily violate that coverage; no consumer may infer certification from the state while the mutation guard is active. Before the first leaf, cache or topology write, leave Established for TrackedPending and arm an unwind guard; complete cache refresh and producer enumeration before committing that guard. On a caught unwinding panic, poison certification to Unestablished. Ineligible records an admitted nonfinite entry without requiring reuse validation on every mutation; signed IEEE graphs use native comparison and carry no governance guard. Before reuse of a poisoned IEEE NonNegative graph, validate structural and copy coherence, rebuild G, V and plateau folds, repair plateau thatch hops after normalization, recheck coherence, withdraw count evidence for lost pending stages, recount entries and perform an establishment scan; failure cannot certify a repaired graph. This does not roll back partial writes. Guarding before the write and poisoning on unwind prevent a changed graph from retaining an Established mark or an incomplete queue from retaining certification.

After a caught mutation panic, infallible readings of an IEEE NonNegative graph, including `extract`, `extract_to`, `layers` and `layers_to`, are unspecified until a later mutation successfully revalidates it; graph-backed `try_reconstruct` refuses with `GraphNeedsRevalidation` while the graph is Unestablished. Its count evidence is withdrawn on reuse. Partial writes are not rolled back. Exact, Opaque and signed graphs have no reuse validation, so their partial writes persist.

Update the nonfinite count once for each entry replacement/allocation/removal, before choosing the regime for any later comparison; derived-scalar overflow does not count as a nonfinite leaf. Establish by a full key scan on first finite eligibility, when the last nonfinite entry leaves, after untrusted graph loading or recovery, and after untracked bulk replacement. Construction of a lone zero entry is the trivial scan. Clone preserves certification only with a coherent copy of leaves, topology, count, state and queue. Decay stages and validates prospective leaves, updates the count and performs its bulk refold and key scan once; a no-op preserves state. Built-in zero attenuation returns zero before multiplication, even for infinite own; an actual NaN prospective own from any other operation is a domain error rejected before committing the staged buffer. An empty covered queue is not an establishment boundary: ordinary observations must not rescan the graph merely because they call rebalance.

**V-K3 (Dependency coverage).** A key predicate depends only on its node key, its uncle keys and uncle identities. For every possibly changed key or new node, enumerate that node and its old/new nephews; for topology changes enumerate reparented nodes and nodes through two child edges below changed child-list owners, retaining old adjacency before deallocation. Each node has at most six nephews. A node outside these sets has unchanged inputs and cannot newly violate. An increasing observation changes only its entry-to-root path and can only create violations on that path; a decreasing observation requires nephews of that path. Unknown direction uses both. Removal adds shrink/collapse neighborhoods; absorption/removal uses both receiving and removed paths without assuming rounded conservation. Zero splits and all four repair primitives cover their new/changed-uncle neighborhoods, including preprocessing contraction when a split is later declined. These arguments prove the producer sets in ADR-M-044's V-K3 table; G-only, flag and coherent cache/radius-only changes preserve K and uncle identities. A future uncovered producer must invalidate certification and scan before claiming governance.

**V-K4 (Queue and return coverage).** Retain existing pending candidates across covered mutations, including batched evictions. Filters discard only certified satisfaction; uncertainty adds work. On every normal return from a single `resolve` call on a valid tree, a live key-violated popped candidate must be requeued before relinquishing its in-flight status; otherwise the candidate must be dead or satisfied. The no-grandparent-after-contraction incomplete exit is a structural failure: poison certification to Unestablished and end the drain unsuccessfully, without retrying that candidate as ordinary repair work. Preserve failure status until structural/copy validation or reconstruction and a fresh establishment scan permit reuse. Logging alone is insufficient; neither a failed drain nor an abandoned queue establishes governance. Revalidate queued identities after slot reuse and cover newly allocated nodes independently. Arm an ownership unwind guard before removing a candidate from the queue, so even a panic in comparison before the first primitive poisons certification. Maintain the queue-or-in-flight invariant at coherent mutation boundaries during a single `resolve` call and the queue-only invariant between such calls; guarded intermediate writes are subject to V-K2. An establishment scan supplies the base case; V-K3 and conservative filters preserve it through each mutation, and the return postcondition closes the gap created by popping. Thus a successfully drained queue with no failure, active mutation or in-flight candidate proves V-I3-K globally, independent of debug audits.

Current represented leaf weights are fixed throughout a drain (one `rebalance` call), apart from legacy zero heirs. External covered producers, including batched evictions, may change them between drains while the queue is pending. The stopping theorem concerns a drain after the last of finitely many external mutations, not an infinite stream of observations. Mutation instrumentation, valid certificates, coherent caches and the return guard are normative obligations, not assertions that the current native source already satisfies them.

### A.8.6 Float stopping theorem, proof and cost

**Theorem (IEEE repair stopping).** For a finite structurally valid V-tree satisfying §§A.8.4–A.8.5, with finite nonnegative represented entry leaves and the source resolver's four primitives, dispatch and escalation structure, a drain after finitely many external mutations terminates and establishes V-I3-K. The finite branch must not panic or break merely on the heuristic iteration ceiling, discard remaining candidates, or count resource failure as successful completion.

**Proof.** Construct an exact shadow tree on the same entry identities and topology, defining every authoritative structural weight and child cache as K. It satisfies the exact theorem's initial coherence premise by definition even though actual floating caches are rounded. V-KO makes every violation, maximum, heaviest child, tie, escalation and recheck identical to an exact shadow decision; the structural inputs (semi-internal state, V depth and the eviction depth passed once per drain) are also the same in the shadow tree. Fresh scalar refolds cannot alter K. With fixed leaves after the last external mutation, legacy adds only finitely many zero heirs, and §§A.8.1–A.8.3 exclude infinite productive repair sequences by finite potential levels and the neutral-repair argument. Every valid violated call is productive: without a parent/grandparent it could not initially violate; any contraction-only return already performed a primitive, and the remaining dispatch promotes. The source's no-grandparent-after-contraction exit is unreachable on a valid tree because contraction leaves each surviving child attached. This is not a termination argument for corrupted topology; such a failure must poison certification and end the drain unsuccessfully under V-K4. V-K4 adds at most one residual-target candidate per normal return on a valid tree, while every primitive and every external mutation adds finitely many candidates; satisfied or stale pops add none. Hence finitely many productive calls imply finitely many total pops. V-K4 at exhaustion proves V-I3-K. No supposed step or empirical iteration bound is used. $\square$

**Cost and boundary.** Use h for maximum V height during the operation, Q for initial candidates, k for primitives, D for the sum of entry depths plus N, and B for the key width in machine words. Exponent-offset limb accumulation costs O(L+B) word operations per fallback over L leaves; simple full-width addition gives the conservative O(LB) bound. Ordinary established-state observations with well-separated certificates add O(h_G+h_V) work, or O(h_G log P+h_V) with plateau tracking, excluding structural work. Near ties add the sum of fallback costs; Q=O(h) initial observation candidates can cost O(Nh+hB), and k primitives add worst-case O(kh(N+B)). Establishment/bulk scans cost O(D+NB) by repeated streaming or O(NB) work and temporary storage by bottom-up keys. Diagnostic/debug audits add full key scans, even on ordinary observations, and are not included in the production-path bound. The exact theorem's finite combinatorial bound is not a practical latency guarantee. Key depth/entropy arguments do not become exact promises about rounded scalar sampling probabilities.

**Native-float boundary witness.** Let q be $2^{-53}$ for binary64 or $2^{-24}$ for binary32, with root children $[0,p]$, p children $[1,s,0]$, and s children $[q,1]$. Native rounded heaviest selection ties at 1 and isolates the first child, although K(s)=1+q. Resolving s contracts p and returns satisfied by the rounded uncle; the exact binary-expansion cost rises from $6+3q$ to $6+4q$. Refolding alone therefore cannot use the exact descent proof; no native-floating cycle is asserted. Exact-reference heaviest selection instead isolates s. The selected rule, not a ceiling or absence of failures, supplies the shadow correspondence.

---

## A.9 Plateau-Count Bound

**Proposition.** $P \leq |G|$.

**Sketch.** Each plateau has $\geq 1$ contour cell. Distinct plateaus have disjoint cells. Each cell has a unique backing G-node. Therefore $P \leq L \leq |G|$. $\square$

---

## A.10 Bounded Plateau Change Per Eviction

**Lemma.** $\Delta P \in \lbrace-2, -1, 0, +1, +2\rbrace$ per eviction.

**Sketch.** Eviction at depth $d$ changes the contour to $d-1$ at coordinates $[l, r)$. Two boundary points, each contributing $\Delta \in \lbrace-1, 0, +1\rbrace$ depending on whether the far-side depth equals $d$ (new transition: $+1$), $d-1$ (removed transition: $-1$), or neither (unchanged: $0$). Sum of two such contributions gives $\Delta P \in \lbrace-2, \ldots, +2\rbrace$. All five values are constructively achievable. $\square$

---

## A.11 Budget Invariant

**Invariant.** $|G| + S + 2 \leq G_{\max}$ at every call boundary.

**OPEN-BUDGET-PROGRESS.** The sketch asserts that evictions restore headroom within the call. A split adds two to $|G|+S$; only removal of the last child of a semi-internal parent subtracts two, while other evictions and legacy promotions are neutral. Sufficient such progress before another split is an unproved premise (§IDEA M-7.5), not a consequence of §A.7 or hypothesis (C). The invariant remains the stated contract; this note records its proof obligation without changing the budget mechanism.

**Sketch.** Per `observe()`: the catalytic split adds 2 G-nodes ($\Delta(|G|+S) = +2$). Legacy promotions: $\Delta|G| = +1$, $\Delta S = -1$, net $\Delta(|G|+S) = 0$. Evictions: $\Delta|G| = -1$, $\Delta S \in \lbrace-1, +1\rbrace$, net $\Delta(|G|+S) \leq 0$. So the only positive change is the split's $+2$. The $+2$ headroom in the invariant absorbs exactly one split. The soft trigger fires before headroom is exhausted; evictions restore it. Minimum $G_{\max} \geq 5$: initialization gives $1 + 0 + 2 = 3$; bootstrap split pushes to $3 + 0 + 2 = 5$. $\square$

---

## A.12 Semi-Internal Consumption Lemma

**Lemma.** During any trailing rebalance, legacy promotions $L \leq S$ (semi-internal count at start).

**Sketch.** Each LP consumes one semi-internal (converts it to internal by creating the missing child). No other rebalancing primitive (contraction, standard/skip promote) touches the G-Tree. No G-children are added or removed except by LP. The semi-internal pool can only shrink. Stock $S$, each draw costs 1, so $L \leq S$. $\square$

---

## A.13 Two-Path Coverage Lemma

**Lemma.** Steps 4 and 8 of eviction together detect every persisting V-I3 violation.

**Sketch.** Violations require either (a) self-importance increased past uncle, or (b) uncle decreased below self. Step 3 withdraws the child's represented value before increasing the parent's along **Path 1** (parent → V-root); Step 4 walks Path 1 catching (a). The withdrawal decreases importances along **Path 2** (removed entry's parent → V-root), and Step 7 removes the zeroed entry; Step 8's push functions walk Path 2 checking siblings' children, catching (b).

Off-path node $X$: own importance unchanged (not on either path). Uncle on Path 1 → strengthened → no violation. Uncle on Path 2 → weakened → $X$ adjacent to Path 2, caught by push functions. Uncle on neither → unchanged → no violation. The withdrawal-first transfer avoids a transient double count for nonnegative values; Step 8 checks the decrease path after the transfer and structural removal, and rebalancing re-checks queued candidates. $\square$

---

## A.14 V-I3 Preservation Under Uniform Scaling

**Theorem (exact common scaling).** Multiplying every exact entry weight by the same finite $\lambda\geq0$ preserves exact max-uncle governance: exact subtree sums scale by that factor, so every inequality is preserved; zero makes all keys zero. $\square$

Actual IEEE decay rounds each represented leaf separately, so fresh exact leaf keys need not share one common scale. It must use the bulk refold, count update, scan and drain obligations of §§A.8.4–A.8.6, even for uniform decay; the no-op factor one preserves state. Built-in factor zero returns zero before multiplying infinite own, but other invalid prospective own values remain domain errors. Nonuniform scaling and integer truncation likewise do not obtain preservation from the exact common-scaling proof.

---

## A.15 Q-Invariance of the Built-In Filter

**Theorem.** $k$ applications of $(\text{att}, q)$ equal one application of $(\text{att}^k, q)$.

**Sketch.** The scaling factor is $\lambda(d) = \text{att}^{e(d)}$ where $e(d) = 1 + q(2d/D - 1)$. Then $\lambda(d)^k = \text{att}^{k\cdot e(d)} = (\text{att}^k)^{e(d)}$. The exponent profile $e(d)$ — and hence $q$ — is invariant under raising $\text{att}$ to a power. $\square$

---

## A.16 Total Cascade of Double Ordinals

**Theorem.** Every vocabulary change of size 1 shifts every surviving element's rank–co-rank pair by $\pm 1$ in exactly one component.

**Sketch.** Insert at position $m$ in vocabulary of size $p$. Element at position $k$:

- $k < m$: rank unchanged, co-rank $= (p-1-k) \to (p-k)$, change $(0, +1)$.
- $k \geq m$: rank $= k \to k+1$, co-rank $= (p-1-k) \to (p-1-k)$, change $(+1, 0)$.

Deletion symmetric with $-1$. Every element shifts in exactly one component. No element unchanged. Anti-diagonal shifts from $p-1$ to $p$ (insert) or $p-2$ (delete), consistent with vocabulary size change.

**Consequence:** All Z-addresses in the joint code shift, forcing universal freeze-and-recompete — no mixed-vocabulary references. $\square$

---

# Appendix B. The Information-Theoretic Invariants

These invariants hold throughout the system's lifecycle:

| Invariant                      | Statement                                                      | Origin                                    |
| --- | --- | --- |
| **Kraft Equality**             | $\sum_{\text{contour}} 2^{-d_i} = 1$                           | Structural: dyadic partition completeness |
| **Energy Conservation**        | Root sum = total observed mass                                 | G-I1: summation invariant                 |
| **Tournament Ordering**        | $c.\text{int} \leq \max\lbrace u.\text{int}\rbrace$ at all non-root nodes | V-I3: max-uncle constraint                |
| **Depth Bound**                | $d_i \leq \log_\varphi(1/w_i) + 1$ (when P1 + P5)              | Fibonacci recurrence from V-I3            |
| **Sampling Bound**             | $E[\text{cost}] \leq 1.44H + 1$ (when P1 + P5)                 | Corollary of depth bound                  |
| **Budget Ceiling** | $\lvert G\rvert+S+2\leq G_{\max}$ | Per-observe accounting; OPEN-BUDGET-PROGRESS (§A.11) |
| **Repair stopping** | Finite drains under the exact or selected finite NonNegative IEEE premises; no universal height-based work bound | §§A.8–A.8.6 |
| **Compositional Universality** | All above hold under arbitrary coordinate substitution         | Code accepts any integer input            |

The first invariant is structural — it holds unconditionally for any complete dyadic partition. The next five are maintained by the dynamic mechanisms (three shields, tournament rebalancing, budget control). The last is the universality property that enables self-composition.

Together they constitute the complete information-theoretic content of the architecture: a dynamic prefix-free code with near-optimal governance, conserved energy, bounded resources and repair stopping under the stated premises.

---

_The code is the partition. The partition is the code. $\varphi$ lives in how efficiently the policy learns where to spend the code's precision budget. Everything else follows._

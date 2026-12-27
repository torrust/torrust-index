# The Dual-Tree Value-Stratified Index: A Coding-Theoretic Foundation

## A Conceptual Design Document From First Principles in Information Theory

This document states and proves the structure's properties. It does not state which realisations satisfy them.

---

**Notation is local to the stated result.** The following recurring symbols change roles only where explicitly redefined; subscripts and calligraphic letters distinguish the product-domain definitions.

| Symbol | Principal roles and scopes |
| --- | --- |
| C | A partition when calligraphic (§1); contour count (§1.3); cover count (§11.2) |
| D | Value domain (§§3, 5); materialized depth range (§7); summed entry-depth cost (§A.8) |
| L | Positive-entry count (§4); contour count (§A.10); soft node target (§A.11) |
| S | Semi-internal count (§1.3); subtree total (§8); initial semi-internal count (§§A.8, A.12) |
| T | Terminal count (§1.3); ledger carrier (§5); finite shape-count bound when subscripted (§A.8) |
| N | Coordinate width; explicitly redefined as initial node count in §§6.6 and A.7 |
| H | Sampling entropy (§4); subtree weight (§A.8.2); hard node ceiling (§A.11) |

# Part I: The Code

---

## Chapter 1. A Binary Partition Is a Code

### 1.1 The Kraft Identity

Let $[0, 2^N)$ be a discrete domain. A **complete dyadic partition** $\mathcal{C}$ of this domain is a collection of half-open dyadic intervals

$$\mathcal{C} = \bigl\lbrace[l_i, r_i) : r_i-l_i=2^{k_i},\quad k_i\in\lbrace0,\ldots,N\rbrace,\quad l_i/2^{k_i}\in\mathbb Z\bigr\rbrace$$

that tile the domain without gaps or overlaps:

$$\bigsqcup_{i} [l_i, r_i) = [0, 2^N)$$

Define the **depth** of each cell as $d_i = N - k_i$ (the number of bisections from the full domain to this cell's width). Then:

$$\sum_{i} 2^{-d_i} = \sum_{i} \frac{r_i - l_i}{2^N} = \frac{1}{2^N}\sum_{i}(r_i - l_i) = \frac{2^N}{2^N} = 1$$

This is the **Kraft equality**. Not an inequality — an equality. The partition is complete (no unused codewords) and prefix-free (no cell is a prefix of another, because they tile disjointly). Every complete dyadic partition satisfies this identity. A finite multiset of nonnegative integer depths satisfying Kraft with equality admits a complete dyadic partition when no depth exceeds N, not necessarily a unique one: depths $(1,2,2)$ allow either half of the domain to be the unsplit half. Spatially ordered lengths carry more information than their multiset. For the converse, arrange widths in nonincreasing order: every preceding width is an integer multiple of the next, so each new left endpoint is aligned, and Kraft makes the widths exhaust the domain. Widths alone without alignment do not give coordinate prefixes: $[0,1),[1,3),[3,4)$ tile $[0,4)$ but the middle cell is not a binary-prefix interval.

**This is the foundational identity of the entire architecture.** A binary tree's leaf set, viewed as an adaptive partition of the domain, is isomorphic to a complete prefix-free binary code. The leaf depths are the codeword lengths. The partition is the code. The code is the partition. This is not an analogy.

### 1.2 What the Code Describes

In source coding (compression), codewords are assigned to symbols: frequent symbols get short codewords, rare symbols get long codewords. The code allocation is **away from** distributional mass — short codes for heavy symbols, which take few bits precisely because they appear often.

The G-Tree's intended allocation runs in the **dual direction**: it is a **description code**, aiming finer cells toward important regions. This is a policy direction, not a monotone theorem relating physical mass to depth; a repeatedly observed missing half can stay coarse (§3.5).

This suggests a rate-distortion question, not an established duality theorem. Source coding minimises the description length of a message drawn from a distribution. A spatial partition's approximation quality requires a specified distortion, query family and resource model (§10.4). Kraft constrains the partition but does not prove that the allocation policy minimizes spatial error.

|                        | Source Coding               | Description Coding (G-Tree)      |
| ---------------------- | --------------------------- | -------------------------------- |
| **Depth assignment**   | Short for frequent          | Deep for intense                 |
| **Direction**          | Away from mass              | Toward mass                      |
| **Objective**          | Minimise description length | Allocate spatial precision; distortion objective open      |
| **Constraint**         | Kraft inequality; equality for a complete code | Kraft equality                   |
| **Ideal real-valued length** | $\log_2(1/p_i)$; binary code lengths are integers | No spatial optimum proved |
| **Overhead**           | Relative to entropy         | Requires a specified spatial objective |

### 1.3 The Code Is Dynamic

The G-Tree's partition is not fixed. It evolves through three mutations:

| Mutation                                               | Code operation                                                                         | Kraft effect                       |
| ------------------------------------------------------ | -------------------------------------------------------------------------------------- | ---------------------------------- |
| **Refinement** (split a cell)                          | Replace one codeword of length $d$ with two of length $d+1$                            | $-2^{-d} + 2 \cdot 2^{-(d+1)} = 0$ |
| **Restoration** (fill a missing half) | Replace its virtual contour leaf by a materialized leaf of the same width and word | $0$ |
| **Eviction** (remove a cell, parent absorbs)           | Replace two codewords of length $d+1$ with one of length $d$ (when both children gone) | $-2 \cdot 2^{-(d+1)} + 2^{-d} = 0$ |

Every mutation preserves the Kraft equality. The code is always complete, always prefix-free, always a valid partition. This is not maintained by careful bookkeeping — it is a structural invariant of binary partition. You cannot split a dyadic interval into two dyadic halves and violate Kraft. The partition cannot become incomplete or redundant through any sequence of splits and merges.

The intermediate state — one child evicted, one surviving (semi-internal node) — represents a code where one codeword at length $d$ has been partially refined. The parent covers the vacated half at depth $d$; the surviving child covers its half at depth $d+1$. The partition is still complete:

$$2^{-(d+1)} + 2^{-(d+1)} = 2^{-d} \quad\longrightarrow\quad 2^{-(d+1)} + 2^{-d} \cdot \frac{1}{2} = 2^{-d} \cdot \frac{1}{2} + 2^{-(d+1)}$$

The semi-internal receiver has depth d, but its missing-half contour word has length d+1, just like its surviving terminal sibling. Both contributions are $2^{-(d+1)}$, with sum $2^{-d}$. The first child removal changes the receiver, not the contour word; removing the last child merges the two halves.

For n G-nodes, T terminals, S semi-internals and C contour cells, $C=T+S$ and $n=2T+S-1$, hence $n+S=2C-1$. Split changes $(n,C)$ by $(2,1)$, restoration by $(1,0)$, first-child removal by $(-1,0)$ and last-child removal by $(-1,-1)$.

### 1.4 The Code Has Finite Precision

The domain $[0, 2^N)$ has $2^N$ addressable points. The maximum codeword length is $N$ (a cell of width 1). This is the code's resolution limit. No codeword can represent finer structure than a single point.

For floating-point domains, $N$ is an explicit parameter bounding the maximum refinement depth — the user's declaration of how many levels of spatial (or abstract) precision are meaningful.

Finite spatial resolution is separate from finite value representation. A value realisation stores only a representable subset of its mathematical value space; §A.17 gives the premises under which every designated fold remains representable.

### 1.5 The Code Is the G-Tree

The completed contour has the following coding interpretation. G-nodes additionally retain own ledgers and materialization state; the codebook alone does not determine those:

| G-Tree concept                                            | Code concept                                     |
| --------------------------------------------------------- | ------------------------------------------------ |
| G-node at depth $d$ | Path prefix of length d; codewords are completed-contour leaves |
| Contour (set of terminal + uncovered semi-internal cells) | Current codebook                                 |
| Contour refinement (split)                                | Codeword lengthening                             |
| Contour simplification (last-child eviction) | Codeword shortening; first-child eviction changes the receiver, not the codebook |
| G-Tree sum propagation                                    | Distributional mass accounting                   |
| Root node | The empty prefix; a codeword only for the unsplit contour |
| Dyadic interval $[l, r)$                                  | The symbol this codeword describes               |

Routing, contours, plateaus and midpoints are the operational mechanics of maintaining this code; the code is the mathematical object.

---

## Chapter 2. The Allocation Problem

### 2.1 The Problem

Given a finite precision budget (bounded number of codewords or bounded number of G-nodes, with different charges), how should codeword lengths be assigned to regions of the domain?

More precisely: observations arrive as pairs $(x, \Delta)$ — a coordinate and a weight. The code must continuously allocate its precision budget to track the evolving distribution of observations. Regions receiving heavy observation should have fine codewords (deep cells). Regions receiving light observation should have coarse codewords (shallow cells). The allocation must adapt as the distribution changes.

This motivates a **rate-distortion allocation problem** once distortion and resources are defined. For a codeword-count budget, the "rate" is the precision budget and the "distortion" is the spatial error of the finite codebook. A codeword count and a full G-node count are related but different charges. Entropy of governance weights controls sampling depth (§4.3), not the optimal spatial error. Sound support enclosures and the separate accuracy question are stated in §§10–11.

### 2.2 Why the Problem Is Hard

Even a known distribution does not determine an optimal spatial partition without an objective. The source-coding prescription $d_i\approx\log_2(1/p_i)$ concerns symbol lengths, not a proved spatial error bound. Online allocation adds further difficulties:

1. **The distribution is unknown.** Observations arrive one at a time. The true distribution is never fully revealed.
2. **The distribution is non-stationary.** Regions that were hot become cold. New hotspots emerge. The code must adapt.
3. **The adaptation must be local.** Global restructuring on every observation is $O(n)$. Practical systems need per-observation cost that is sublinear.
4. **The adaptation must be monotone in evidence.** A region that has consistently received heavy observations should not lose precision due to a transient fluctuation elsewhere.

The architectural direction is: separate the code from the policy that shapes it. The goals above are not all established properties; §§10–11 separate sound answers from resource-limited accuracy, and §13.4 states the remaining work-cost premises.

### 2.3 The Two Trees

The code (the G-Tree) maintains the partition and accounts for accumulated mass. The policy (the V-Tree) decides where to allocate and deallocate codewords.

| Concern                                            | Owner  | Object                                  |
| -------------------------------------------------- | ------ | --------------------------------------- |
| What partition exists right now                    | G-Tree | The current codebook (contour)          |
| Which current ledger parts each G-subtree holds | G-Tree | Sum propagation (G-I1)                  |
| Which codewords should be lengthened (refined)     | V-Tree | Competitive ranking → shallow position  |
| Which terminal G-nodes should be evicted | V-Tree | Competitive depth priority; only last-child eviction shortens codewords |
| Expected depth when sampling stored importance                  | V-Tree | Expected depth $\leq1+5H/(3\log_2 3)$ when sampling the coherent additive masses of §4.3 |

This separation is natural from the coding perspective: a code is a mathematical structure; the allocation policy is a separate decision process. Conflating the two — as most tree-based data structures do — limits the policy to structural properties of the code (balance factors, node counts) rather than distributional properties of the data (importance, entropy).

### 2.4 Structural and Accounting Invariants

An **uncle** of a V-node is a sibling of its parent; a **nephew** is a child of one of its siblings. G-parenthood is independent of these V-relations.

The G-Tree is a finite rooted binary tree. **G-I1** says each G-node sum folds its own ledger value and the sums of its children. **G-I2** limits fanout to zero, one or two. **G-I3** gives every G-node an aligned dyadic cell; child parent links are reciprocal and every node is reachable from the root. **G-I4** gives each G-node exactly one V-entry at usable boundaries and each V-entry one backing G-node; where importance is stored as a copy, the entry's own importance equals its backing G-node importance. A node with one child is **semi-internal**; its uncovered half remains on the contour.

The V-Tree contains at least one entry (**V-I0**). A structural node's intensity folds its children's intensities and each cached child intensity agrees with that child (**V-I1**). Structural nodes have two or three children (**V-I2**); entries are leaves and structural nodes are not entries (**V-I5**). **V-I3** requires a node with a grandparent not to exceed every uncle in importance, with the rounded replacement V-I3-K defined in §A.8.4. **V-I4** is the two-way entry/backing correspondence of G-I4. The entry's exposed flag agrees with whether its G-node has uncovered range (**V-I6**), its evictable flag with having no G-dependents (**V-I6b**), and a structural node's subtree flag with whether any descendant entry is evictable (**V-I7**).

Signed diagnostic completion can publish coherent ready storage with pending violations; ready ownership alone does not assert V-I3 (§A.18).

**BM-I1** permits maintenance removal only of a nonroot terminal G-node; V-depth ranks candidates rather than excluding them. At successful construction and mutation boundaries, published sums and caches are current and the structural and flag invariants hold. Intermediate mutation states may have stale aggregates; §A.18 states their status after interruption.

---

## Chapter 3. The Policy: A Competitive Tournament

### 3.1 The Policy Interface

The V-Tree ranks codeword entries by an opaque **importance** measure. The ranking governs two code mutations:

1. **Codeword lengthening (refinement):** Only entries with high rank (shallow V-Tree position) may split their cells. This is a competitive depth gate, not a significance-rank or spatial-error guarantee.

2. **Contour simplification (eviction):** Maintenance chooses the deepest current eligible entries, with terminal G-backing and root exclusion. Even the sole eligible terminal can be heavy; depth priority does not certify insignificance.

The tournament comparison never sees coordinate values: it sees importance through an opaque algebraic interface. Mutation dispatch additionally consults G-terminal/semi-internal state, depth and admission. This opacity is what enables coordinate substitution (Chapter 12): the policy works identically regardless of what the coordinates represent.

### 3.2 The Algebraic Interface

The importance values inhabit a **value space** $\mathcal{V} = (I, \oplus, \nu, \preceq)$:

| Component              | Role                                  | Code-theoretic meaning                         |
| ---------------------- | ------------------------------------- | ---------------------------------------------- |
| $I$ (carrier)          | The set of importance values          | The measurement type for codeword significance |
| $\oplus$ (aggregation) | Combine two importances               | Aggregate significance of a code subtree       |
| $\nu$ (ground)         | Starting importance for new codewords | A fresh codeword has contributed nothing       |
| $\preceq$ (ordering)   | Compare significances                 | Which codeword is more informative             |

The base axioms (P0) require closure, commutativity, compatibility ($a \preceq b \implies a \oplus c \preceq b \oplus c$), and total ordering. Together with $\nu\in I$, these type the comparison/aggregation interface; they do not prove regrouping invariance, probability normalisation or repair termination.

Optional properties enable additional features:

| Property | Statement | What it establishes |
| --- | --- | --- |
| P1 (bounded below) | $\exists\bot:\forall x,\bot\preceq x$ | A minimum; not additive mass or probability |
| P2 (grounded) | $\forall a:\nu\preceq a$ | A fresh key is minimal; old shields can still change |
| P3 (idempotent ground) | $\nu\oplus\nu=\nu$ | A fresh pair has ground aggregate |
| P4 (identity) | $\forall a:\nu\oplus a=a$ | Omission of that identity operand, with a separate realised test for each carrier |
| P5 (associativity) | $(a\oplus b)\oplus c=a\oplus(b\oplus c)$ | Grouping-independent mathematical folds; native rounding can violate the law |

Finite exact repair needs current nonnegative additive keys, the selected ordered rewrites and complete finite coverage (§A.8). Sampling and the depth bounds need their own coherent additive-mass premises (§4). Compatibility alone cannot bound a group by an uncle bounding each member: $4\leq5$ twice but $4+4>5$. Commutativity alone cannot reassociate: averaging gives $(0\oplus0)\oplus4=2$ and $0\oplus(0\oplus4)=1$.

**Theorem (Additive Collapse).** On a non-singleton connected subset of $\mathbb R$, closed under ordinary addition and carrying the usual order, the unique value space satisfying P0–P5 is $(\mathbb R_{\geq0},+,0,\leq)$ (§A.6). Every other choice under those hypotheses loses at least one of these properties.

The standard value space supplies all five properties under these hypotheses. This is a classification of algebraic laws, not an optimality or exhaustiveness theorem for observation projections or user objectives.

The theorem is about real addition. Rounded binary floating addition is not associative, and declaring a nonnegative sign domain does not establish that an unknown history respected it. An exact consistency policy compares checked native sums; a rounded policy retains per-derived-value error radii and companion count evidence relative to current represented leaves (§A.8.4). Missing or unsupported evidence makes a relation indeterminate. Finite nonnegative rounded governance compares exact represented-leaf keys through certified intervals or exact fallback (§§A.8.4–A.8.6). Signed values retain their arithmetic results but do not inherit the nonnegative sampling or depth guarantees; cancellation can make an enclosure uninformative.

A *realisation* denotes values exactly in a value space $(D, \oplus, \nu, \preceq)$, and stores those of a representable set $R \subseteq D$ with $\nu \in R$. $R$ is an *initial segment* when $b \in R$, $a \in D$ and $a \preceq b$ imply $a \in R$. For example, unsigned integers of width $w$ realise $(\mathbb{N}, +, 0, \leq)$ with $R = \lbrace 0, \ldots, 2^w - 1 \rbrace$; $R$ is not closed under addition, but $D$ is.

- *Arithmetic* is either exact (realised $\oplus$ is exact wherever the result is in $R$) or rounded (binary floating, nearest-even, gradual underflow, overflow to an admitted infinity).
- The *sign domain* is nonnegative or signed.
- The *consistency policy* is exact, rounded or opaque, and governs comparison and certification only.

### 3.3 The Tournament Structure

The V-Tree is a tree with branching factor 2 or 3 where:

- **Leaves** are codeword entries (V-entries backed by G-nodes)
- **Internal nodes** are pure structural scaffolding (no external identity, freely created and destroyed)
- **The policy promotes entries that exceed their uncles; depth is its competitive priority, not an ordering by individual importance**

The tournament's competitive key relation, alongside its separate topology and accounting conditions, is:

$$\textbf{V-I3 (Max-Uncle):}\quad c.\text{int} \leq \max\lbrace u.\text{int} : u \in \text{uncles}(c)\rbrace$$

For finite nonnegative rounded values the operative comparison uses the exact represented-leaf key $K$ in place of each rounded `int`; see §A.8.4.

A node may not outrank every one of its uncles. When it does, the tournament restructures — promoting the node toward the root.

**Why max-uncle rather than a balance condition?** Balance conditions (AVL, red-black) constrain the tree's shape: heights, colors, node counts. These structural properties have no natural connection to the distributional properties we care about (importance, entropy, rate-distortion). The uncle constraint is a **value-based** constraint: it constrains the relationship between importance values, not structural properties. This is what enables the entropy-sensitive depth bound.

### 3.4 The Three Shields

The code and policy protect each other through three mechanisms that create a stable governance cycle:

**Shield 1: Observation routing (G-Tree → V-Tree, upward).** When a codeword is refined (cell splits), its children intercept all future observations in the parent's range. The parent's importance freezes. This retains a benchmark in the V-tree. Promotion compares a child's current V-uncles, which need not include its G-parent.

Copying all nonnegative descendant observations into parent own would make that benchmark grow too; where it serves as an uncle this can prevent descendants from outgrowing it. **The code's spatial topology (routing) creates own values fixed against direct traffic while both children remain.**

**Shield 2: Uncle constraint (V-Tree → entries, downward).** A node violates only when it exceeds every current V-uncle. Its grandparent, not its parent, determines whether it has one uncle or two. The relation supplies no noise margin: in $((1,1),1)$ an arbitrarily small positive increase at an inner unit creates a violation. Other repairs may move a satisfied node.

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
    │                            └─── admitted promotion ──► FROZEN again
    │                                  (missing child restored)
    │
    └─── (never reached directly: both children gone) ──► ACTIVE
         (cycle can restart, or maintenance can select it)
```

**The competitive promotion mechanism** is the key innovation. When a partially active codeword (one child evicted) outgrows all its uncles, the tournament restructures. Admission at the creation boundary permits restoration of the missing child; otherwise skip promotion resolves the violation without regrowth. After an admitted restoration the codeword re-freezes as a benchmark.

No separate threshold, no explicit "regrowth" operation. Competition selects a restoration candidate; admission at its creation boundary (§A.11) also governs whether the node is created. **The code grows through competition.**

This policy does not guarantee eventual restoration. After bootstrap and removal of one zero child, the G-root's entry can remain at V-depth one. Repeated observations in its missing half cannot create a grandparent violation, and a semi-internal G-node cannot split. The half remains coarse even with available budget; no additional restoration trigger is selected.

### 3.6 Repair Primitives and Dispatch

Repair uses four primitives. **Contraction** changes a three-child structural V-node into a two-child one by isolating a maximum child and grouping the other two. **Standard promotion** disperses a binary structural child into a binary parent, leaving three children. **Skip promotion** moves any live child intact past its binary parent into a binary grandparent; the child may itself be binary during escalation. **Legacy promotion** does the same while creating a $\nu$-importance heir for a semi-internal G-node, subject to creation admission (§A.11). A declined restoration uses skip promotion. Escalation after standard promotion checks the new parent’s heaviest child and that child’s direct children, contracts if needed, rechecks, and skips a still violated target to prevent a neutral cycle.

Dispatch first contracts a three-child parent, re-reads the target's parent and rechecks the target, then chooses standard promotion only for a binary structural target. Other targets use legacy or skip promotion according to entry kind, semi-internal state and admission; maintenance suppresses restoration. Before skip or legacy promotion, contract a ternary destination, re-read the links and recheck the violation. A ternary target is never exploded into its binary parent: doing so would create four children. The target initially has a grandparent when it violates. The branch in which contraction would leave it without a grandparent is unreachable on a valid tree; if encountered, repair fails rather than declaring the queue drained. Value-only changes update stored parts and refold each affected ancestor from its current children, refreshing the parent's cached child value. Each regrouping similarly refreshes affected sums and caches before dependent comparisons.

---

## Chapter 4. The Efficiency Bound

### 4.1 The Fibonacci Depth Theorem

**Theorem.** Let a finite V-tree satisfy V-I2 (each internal node has two or three children) and V-I3 (max-uncle), with exact nonnegative additive entry masses and coherent subtree sums of those same masses. Let the total $I_{\text{total}}$ be positive. Every positive-mass entry with fraction $w_i=v_i.\text{int}/I_{\text{total}}$ has depth:

$$d_i \leq \log_\varphi\negthinspace\left(\frac{1}{w_i}\right) + 1$$

where $\varphi = \frac{1+\sqrt{5}}{2}$. A single root entry has depth zero. Zero-mass entries have no finite pointwise logarithmic bound here; the all-zero case needs a separate sampling policy. P1 and P5 alone do not supply the additive-mass premise.

**Proof.** Consider a path from root to entry $v$ at depth $d$: $v_0, v_1, \ldots, v_d = v$. Write $I_k = v_k.\text{int}$.

**The Fibonacci recurrence.** For $k \geq 2$, the triple $(v_k, v_{k-1}, v_{k-2})$ is child–parent–grandparent. V-I3 requires that $v_k$ does not exceed every uncle. Since $v_{k-2}$ has at least 2 children (V-I2), $v_{k-1}$ has at least one sibling $u$ with $u.\text{int} \geq v_k.\text{int}$. Therefore:

$$I_{k-2} = I_{k-1} + \sum_{\text{siblings}} u.\text{int} \geq I_{k-1} + I_k$$

This uses exact additive subtree sums and nonnegative masses, so additional siblings cannot decrease the sum. The recurrence $I_{k-2} \geq I_{k-1} + I_k$ runs **backward from the leaf** — it is the Fibonacci recurrence with initial conditions $I_d = v.\text{int}$ and $I_{d-1} \geq v.\text{int}$.

**Unwinding.** By induction, $I_{d-j} \geq F_{j+1} \cdot I_d$, where $F_n$ is the $n$-th Fibonacci number. At the root: $I_0 = I_{\text{total}}$, so:

$$\frac{1}{w_i} = \frac{I_{\text{total}}}{I_d} = \frac{I_0}{I_d} \geq F_{d+1} \geq \varphi^{d-1}$$

$$\boxed{d_i \leq \log_\varphi\negthinspace\left(\frac{1}{w_i}\right) + 1}$$

$\blacksquare$

### 4.2 The Coding-Theoretic Meaning

The Fibonacci depth bound is an entropy bound in disguise. It controls the accumulated path length in terms of self-information. It is not a lower bound on the information gained at every individual edge. Under §4.1's premises:

$$\text{depth to reach entry } i \leq \frac{\log_2(1/w_i)}{\log_2 \varphi} + O(1) = \frac{\text{self-information of } i}{\log_2 \varphi} + O(1)$$

Self-information is the ideal information content of an outcome, not a separately attainable integer code length for every entry. The bound is $d_i\leq\log_2(1/w_i)/\log_2\varphi+1$; it retains an additive one. The multiplicative comparison also depends on the branching degree used to measure cost (§4.3). **The V-Tree is a probability routing structure.**

### 4.3 Expected Sampling Cost

Sampling in this section selects each entry i with probability $w_i$ from §4.1. Exact child-mass ratios telescope to that distribution. Let $H=\sum_{i:w_i>0}w_i\log_2(1/w_i)$ be its entropy in bits. Cost means edges traversed, excluding random-number generation, arithmetic and update work. Native rounded probabilities require their own error account.

Averaging the pointwise Fibonacci bound first gives the valid but nonsharp estimate $E[d]\leq 1+H/\log_2\varphi$. The mean admits a stronger bound.

**Theorem (sharp mean depth).** For every finite V-tree satisfying V-I2 and V-I3 with coherent exact nonnegative additive masses of positive total, sampled in proportion to those same masses,

$$E[d]\leq 1+\frac{5H}{3\log_2 3}.$$

This is a theorem about governed trees; reachability under the update algorithm is a separate question.

**Proof sketch.** Normalize total mass to one. At each positive-mass internal node let m be its mass, h the entropy of its child fractions and p their maximum. Counting visits and expanding log probabilities along paths give $\sum m=E[d]$ and $\sum mh=H$. Put $c=3\log_2(3)/5$; it suffices to show $\sum m(c-h)\leq c$.

A positive deficit $m(c-h)$ requires $p>5/8$. No child share exceeds p, so $h\geq\log_2(1/p)\geq1-p$, and $h\geq1>c$ when $p\leq1/2$; here $c\lt1$ because $3^3\lt2^5$. For $1/2\lt p\leq5/8$, grouping the other children gives $h\geq h_2(p)\geq h_2(5/8)>c$, since binary entropy $h_2$ decreases on $[1/2,1]$. The last comparison is equivalent to $2^{120}>5^{25}\cdot3^{39}$. If the heaviest child is a leaf, $c-h\leq c-(1-p)\leq pc$; charge at most $mpc$ to that leaf.

If the heaviest child is internal, let its entropy be $h'$ and put $r=1-p$. Expand that child once. Each resulting component is at most r: its children are bounded by their uncles through V-I3, and the other original children have total r. Thus $p\leq3r$, so $p\leq3/4$, and the expanded entropy is $h+ph'$. Keeping only the cap can only lower the minimum. Moving mass toward a component already larger, until it reaches r or the smaller empties, cannot increase entropy. The minimizing vectors under this cap, with zeros omitted, are

$$\begin{array}{c|c}5/8\leq p\leq2/3&(r,r,2p-1)\cr 2/3\leq p\leq3/4&(r,r,r,3p-2).\end{array}$$

On either interval their entropy minus $c(1+p)$ is concave, so endpoint checks suffice. At $5/8$ it is positive because the entropy is $h_2(5/8)+(5/8)h_2(3/5)>c(1+p)$, using $h_2(3/5)>h_2(5/8)>c$; at $2/3$ it is zero since $\log_2 3=c(5/3)$; at $3/4$ it is positive since $2>7c/4$. Consequently $m(c-h)\leq mp(h'-c)$: charge the deficit to the internal child's surplus.

Every charged internal child has a surplus and a unique parent, so no surplus is charged twice or passed through another deficit. Leaf charges total at most c. Summing proves $cE[d]-H\leq c$. Zero-mass branches contribute nothing. $\square$

**Comparison to optimal.** Let OPT be the least mean depth among decision trees with at most three children per internal node for the same entry distribution. Each decision contributes at most $\log_2 3$ bits of conditional mean information, so $H\leq(\log_2 3)\mathrm{OPT}$. Therefore

$$E[d]\leq1+\frac53\mathrm{OPT}.$$

The family in §4.4 proves the leading multiplier sharp for static governed trees with any fixed additive constant. This is not a necessary cost of locality or a bound on complete update work. The V-Tree's locality — each repair primitive changes topology at $O(1)$ nodes in a bounded neighbourhood — is what makes the structure practical. Local repair primitives do not by themselves bound their number in an update; §A.8 supplies the applicable stopping and cost premises.

### 4.4 Pointwise and Mean Tightness

**Individual depth.** Let $T_0$ be a marked leaf of mass one and $T_1=(1,0)$. For $d\geq2$, place $T_{d-1}$ and a single leaf of mass equal to the total of $T_{d-2}$ under a new root. Inductively the new uncle covers the heaviest child of $T_{d-1}$, so governance holds. The marked leaf has depth d and total mass is $F_{d+1}$. Starting instead with $T_1=(1,1)$ gives an all-positive family with total $F_{d+2}$. These families prove the sharp leading coefficient $1/\log_2\varphi$ for individual depth versus self-information. The additive one is necessary already for $(1,0)$, or as the limit of $(1,\varepsilon)$ with $\varepsilon>0$.

**Mean depth.** Start with one positive leaf and replace every positive leaf of mass a by $((a/3,a/3),a/3)$ in each round. Each output has a sibling at least as heavy, so later expansions keep their new children shielded; all old subtree masses stay fixed. After k rounds there are $3^k$ equal positive leaves, with $H=k\log_2 3$ and $E[d]=5k/3$. Finally pair each positive leaf with a zero leaf. The same shielding argument preserves governance and adds one to every sampled depth:

$$H=k\log_2 3,\qquad E[d]=1+\frac{5k}{3}=1+\frac{5H}{3\log_2 3}.$$

This attains the mean bound for every nonnegative integer k. With all entry masses positive, the inequality is strict: every leaf charge is then strict since $p\lt1$ and $c\lt1$, and without leaf charges the net deficit is nonpositive. Nevertheless $(1,\varepsilon)$ as $\varepsilon\downarrow0$ shows that one remains the best uniform additive constant. Omitting the zero padding gives an all-positive family with the same leading coefficient; a balanced ternary tree has OPT=k for that family. Thus no smaller leading multiplier than $5/3$ can hold with a fixed additive constant. These are static witnesses, not a proof of reachability by the update rules.

The Fibonacci coefficient is sharp for an individual entry, not for the mean. A finite geometric tail does not make every Fibonacci inequality an equality; a bounded-entropy limiting chain cannot establish a sharp mean coefficient as entropy grows.

### 4.5 The AVL Parallel

The Fibonacci recurrence appears in both AVL trees and V-Trees:

|                | AVL                                     | V-Tree                                  |
| -------------- | --------------------------------------- | --------------------------------------- |
| **Constraint** | Height-balance ($\Vert h_L - h_R\Vert \leq 1$) | Max-uncle ($c \leq \max\lbrace u\rbrace$)          |
| **Nature**     | Structural (heights)                    | Value-based (importances)               |
| **Recurrence** | $N_h \geq N_{h-1} + N_{h-2} + 1$        | $I_{k-2} \geq I_{k-1} + I_k$            |
| **Growth**     | Minimum nodes grow as $\varphi^h$       | Minimum importance grows as $\varphi^d$ |
| **Bound**      | $h \leq \log_\varphi n + O(1)$          | $d \leq \log_\varphi(1/w_i) + O(1)$     |
| **Pointwise coefficient** | $1/\log_2\varphi \approx 1.44$          | $1/\log_2\varphi \approx 1.44$          |

The pointwise bounds have the same leading coefficient because their extremal recurrences are Fibonacci: AVL height versus node count, and individual V-entry depth versus inverse mass fraction. This does not identify their approximation ratios or the mean V-depth coefficient, which is $5/(3\log_2 3)$ (§4.3).

The difference: AVL bounds height by node count (a structural quantity). The V-Tree bounds depth by weight fraction (a distributional quantity). The V-Tree's positive-entry depth bound is sensitive to mass fraction; mean depth is entropy-sensitive. The precise family assumptions and the distinction from whole-tree height are stated in §4.6. AVL's bound is always $\Theta(\log n)$ regardless of the distribution.

### 4.6 Regime-Dependent Behaviour

These are exact coherent mass-sampling statements; L counts positive entries. Depth d counts edges (§4.3); the visit cost here is $1+d$, including the root. For uniform positive entries, entropy is $\log_2 L$ and both mean depth and maximum positive-entry depth are $\Theta(\log L)$ as L grows: entropy gives the mean lower bound and the pointwise theorem the height upper bound. Zero entries can extend the tree without satisfying this height claim.

| Mass family | Entropy | Mean walk work |
| --- | --- | --- |
| Supported on k positive entries | At most $\log_2 k$ | $O(1+\log k)$ |
| Uniform on L positive entries | $\log_2 L$ | $O(1+\log L)$ |
| Truncated Zipf with fixed exponent $\alpha>1$ | Bounded as L grows | $O(1)$ |
| Truncated geometric with fixed $0\lt\beta\lt1$ | Bounded as L grows | $O(1)$ |

For Zipf use the convergent sum $\sum_{j\geq1}j^{-\alpha}\log j$; for geometric weights use $\sum_{j\geq0}j\beta^j$. A hotspot count alone is insufficient: one atom of mass $1-\delta$ and L equal tail atoms of total mass $0\lt\delta\lt1$ has entropy $h_2(\delta)+\delta\log_2 L$. Heavy-tailed alone therefore does not imply constant mean work. A governed Fibonacci spine has linear height in its entry count but bounded entropy; mean and worst-case depth must not be interchanged.

---

## Chapter 5. The Projection: Bridging Mass to Policy

### 5.1 The Fundamental Separation

The code (G-Tree) accumulates **ledger values** $T$ — the raw measurement. The policy (V-Tree) ranks by **importance values** $I$ — the governance signal. These types are intentionally distinct:

- **Ledger** ($T$): may be signed, complex or vector-valued within the operation contracts and any properties it asserts (§5.4).
- **Importance** ($I$): must satisfy the value space axioms (ordered, aggregatable, optionally non-negative).

The bridge between them is the **projection function**:

$$\pi : I \times O \to I$$

Here $O$ is the observation type; the additive examples specialise to $O=T$. A map defined only on ledger increments must explicitly compose with an $O\to T$ conversion. The projection is the user's declaration of what "mattering" means. Under identity projection $\pi(i, \Delta) = i + \Delta$, importance equals raw accumulation. Under absolute projection $\pi(i, \Delta) = i + |\Delta|$, importance tracks cumulative absolute activity regardless of sign. Under a custom projection, importance tracks whatever the user decides is significant.

### 5.2 The Three Standard Configurations

The additive collapse theorem (§3.2) identifies a carrier satisfying all five properties under its stated hypotheses. Three useful projection examples are:

| Configuration | Carrier $I$ | Ground | Projection for $O=T$ | Properties |
| --- | --- | --- | --- | --- |
| Standard | $\mathbb R_{\geq0}$ | $0$ | $i+\Delta$ | P0–P5 |
| Absolute | $\mathbb R_{\geq0}$ | $0$ | $i+\lvert\Delta\rvert$ | P0–P5 |
| Signed | $\mathbb R$ | $0$ | $i+\Delta$ | P0, P3–P5 |

Standard and Absolute meet the same exact nonnegative additive-key premises and differ in observation meaning. Signed values need not define probabilities and have no nonnegative depth or repair-stopping guarantee. IEEE accumulation does not satisfy exact P5. These examples are not exhaustive: $i+\Delta^2$ is another map into the same nonnegative carrier, with a different purpose. A property-set comparison does not order those purposes.

One field may serve ledger own and importance only when realised initialisation and all observation, transfer and temporal updates agree. An elevated importance ground beside zero ledger own already forbids that alias; matching an algebraic projection formula is insufficient.

### 5.3 Single-Entry Update Principle

Each observation updates exactly one V-entry's importance — the receiving codeword's entry. With zero initial values, exact additive updates, independent transfer of the two carriers, and no temporal changes, the totals over accepted observations are:

- Under standard configuration: $I_{\text{total}} = \sum_i \Delta_i = G_{\text{root}}.\text{sum}$
- Under absolute configuration: $I_{\text{total}} = \sum_i |\Delta_i|$

No double-counting in the exact model. **The represented total is conserved across exact structural mutations** (splits, evictions, absorptions), and no designated fold between their endpoint states exceeds that total under §A.17's premises. This keeps both the total and its intermediate arithmetic representable, which makes the Fibonacci bound meaningful there. IEEE structural refolds can change rounded centers; their radii enclose exact combinations of current represented leaves, not a historically exact total. Observation and decay deliberately change those leaves.

### 5.4 The Ledger Contract, Operations and Properties

The mathematical ledger $(T,+,\text{zero})$ is a commutative monoid. The realised finite operations additionally follow their checked/exact or rounded contracts; native floating addition is not associative merely because real addition is. Temporal scaling, weighted sampling, range pro-ration, subtraction and diagnostics have separate capabilities and numerical limits.

A *property* is a further assertion over an operation or a carrier. It adds a guarantee and never replaces the operation. A type asserting none is a full core realisation. Unless stated otherwise, a property's laws concern realised operations on represented values.

- **Nonnegative Order.**
  - (i) $(D, +, \text{zero}, \preceq)$ satisfies P0, P2, P4 and P5 for a total order $\preceq$ on the mathematical domain $D$.
  - (ii) Every admitted represented value is at least zero.
  - (iii) Realised comparison agrees with $\preceq$ on represented values.
  - The represented set need not be closed under addition.
- **Exact Realised Addition** (over ledger addition). Mathematical addition is associative, commutative and cancellative, with $\text{zero}$ as identity even for unrepresented mathematical values. Realised addition agrees exactly with it whenever the result is representable; checked addition refuses other results rather than rounding, saturating or wrapping. Regrouped finite folds agree when their required intermediates are representable. This asserts neither represented closure, sign, order, a represented difference, exact sharing nor aggregate currency, and does not guarantee a successful fallback fold.
- **Exact Difference** (per carrier, over its difference operation). Premise: Exact Realised Addition. If a represented $d$ with $a \oplus d = b$ exists, the realised difference returns it, and it is unique. Otherwise the operation reports that none exists.
- **Bounded Share** (over range pro-ration). Premise: Nonnegative Order. For every finite represented $x \succeq \text{zero}$ and every $0 \leq p \leq t$ with $t > 0$, the type's pro-rated share $s$ satisfies $\text{zero} \preceq s \preceq x$. The same holds for scaling by $r \in [0, 1]$.
- **Exact Overlap Carrier.** Premise: realised ledger addition is exact. A carrier $E$ with exact arithmetic over a commutative group, and an injective $\iota$ that preserves addition. $E$ represents every plateau energy and cross-plateau energy (§9.4) of every coherent state.
- **Rounded Overlap Carrier.** Premise: the ledger's values are binary floating values. A signed binary floating $E$ that holds each ledger value exactly, with both quantities computed in $E$ by rounded arithmetic. Results may be infinite. An undefined operation leaves the quantity with no numeric value. This is reported either as a not-a-number value, which then marks an undefined derived result and not invalid stored state (§A.8.4), or as an explicit unavailable outcome.

A consistency policy governs comparison and certificates, not arithmetic. A successful captured stored-change computation under both Exact Realised Addition and Exact Difference establishes the mathematical value of the current parts even when another refold order has an unrepresentable intermediate. Otherwise current parts are folded; this fallback can itself refuse. An opaque policy does not exclude a declared property, and an unavailable independent reference leaves the relation indeterminate rather than certifying it.

---

## Chapter 6. The Dynamics: How the Code Evolves

### 6.1 The Observation Flow as Code Maintenance

Let $\theta>0$ be the local split-importance threshold and $D_{\mathrm{create}}\geq0$ the independent maximum V-depth for creation. An observation $(x,\Delta)$, including admitted zero, triggers a sequence of code maintenance operations:

1. **Route to codeword.** Descend the code tree to find which current codeword covers coordinate $x$. Cost: $O(1+d_{\text{geo}})$.

2. **Accumulate mass.** Validate qualifying prospective totals before writing, capture prior own and importance values, then store the ledger mapping and projected importance. The commit phase begins at the first write.

3. **Propagate aggregates.** Refold G sums and V intensities from current stored parts and children along their root-ward paths. Under both Exact Realised Addition and Exact Difference, a captured prior aggregate may instead receive the part's stored change. Each carrier follows its actual new value, not the requested amount; prospective totals were checked in validation (§A.17).

4. **Detect violations.** An importance increase can expose the entry-to-root path; a decrease can expose off-path nephews. Schedule current candidates through the complete producer catalogue (§A.13), retaining any pending work.

5. **Attempt code lengthening.** For a terminal receiver below final G-depth with importance above $\theta$, **preprocessing** contracts a ternary V-parent, isolating its heaviest child and scheduling all changed dependencies. Re-read the entry's V-depth, then require $\text{depth}_V\leq D_{\mathrm{create}}$ and creation admission (§A.11) before splitting. A root entry uses the bootstrap branch. A declined split leaves the receiver accumulating but does not undo preprocessing: contracting $[4,4,4]$ beside uncle five creates a node of eight and repair remains due.

6. **Resolve violations.** The tournament attempts to restore V-I3 via contraction, standard promote, skip promote or legacy promote. Each primitive rewires $O(1)$ links; propagation, metadata and queued repair remain separately charged (§13.4). A completed nonnegative drain establishes governance under §A.8's premises. Signed repair can stop diagnostically with pending candidates and still publish ready ownership (§A.18).

7. **Code contraction.** If the operating target requires removal, maintenance chooses current terminal nodes by V-depth priority and absorbs their mass into their parents. Deep position supplies priority, not an absolute insignificance test; maintenance can remove a hot terminal.

**Every step is a code maintenance operation.** Steps 1–3 are measurement and accounting. Step 4 is violation detection. Step 5 is code lengthening (rate allocation). Step 6 is tournament maintenance (policy update). Step 7 removes G-nodes; only removing the last child shortens the completed contour's codewords (§1.3).

### 6.2 Catalytic Splitting: The Code Remembers

When a codeword splits, the parent is not consumed. It persists as a V-entry carrying pre-split importance — a **frozen benchmark**. The children start at ground importance $\nu$ and compete against their current V-uncles; their G-parent need not be one of them.

This is the coding-theoretic essence of the catalytic property:

$$\text{Code at time } t: \quad [\underbrace{l, r}_{\text{codeword } c, \text{ importance } I})\qquad\longrightarrow$$

$$\text{Code at time } t+1: \quad \underbrace{[l, m)}_{\text{codeword } c_L, \text{ importance } \nu}\quad \underbrace{[m, r)}_{\text{codeword } c_R, \text{ importance } \nu}\quad + \quad \underbrace{c}_{\text{frozen benchmark, importance } I}$$

The frozen benchmark is the code's **memory** at this scale. It records: "at the moment the code decided to allocate more precision to this region, the undifferentiated energy was $I$." This is a direct measurement at the moment of the code's structural decision. It is a scale-specific stored datum, exact under the carrier premises. Its split-time provenance lasts only while no absorption, renewed receiving phase or temporal filter changes own (§6.3).

### 6.3 The Inversion: Code and Policy Diverge

For a node that remains fully internal, with no decay, absorption or other own mutation, let its fixed exact nonnegative own be $B$ and its descendant total be $A_t$. Then $g.\text{own}/g.\text{sum}=B/(B+A_t)$ when the denominator is positive. This tends to zero if $A_t\to\infty$; nonnegative increments alone do not imply that premise. Summable positive increments can leave a positive limit. Neither the root's age nor the uncle constraint makes its importance the least: an untouched descendant can remain zero below a positive frozen root.

The analogy is structural rather than algebraic: sum aggregates downward; importance records the selected contribution at a scale. One is the integral. The other is the derivative. This does not order all entries by age, value or V-depth.

### 6.4 Eviction as Code Contraction

When a codeword is evicted:

1. Capture the child's ledger and importance values, then withdraw its contributions before depositing them in the parent (§A.17).
2. The parent's tournament entry receives the transferred importance (nondecreasing under exact nonnegative addition)
3. The parent may re-enter the active contour
4. The code loses one contour word only when the parent becomes terminal; otherwise a virtual missing-half word replaces the removed child (§1.3)

**Energy conservation.** Exact absorption moves a child's contribution into the parent's own without changing the root's represented total. For IEEE values, the new parent own is a represented leaf and G ancestors refold; their rounded centers can change, while radii follow the changed leaf reference. Kraft equality is preserved by the contour-word transitions of §1.3; receiver depth can change while contour width stays fixed.

**Code contraction is the inverse of code lengthening.** Lengthening (split) allocates precision; eviction deallocates it. They support reallocation under subsequent admissible operations, not eventual recovery: a semi-internal root at V-depth one can receive arbitrarily many observations in its missing half without an uncle violation, while the terminal-only split gate refuses. That half may stay coarse indefinitely.

### 6.5 Benchmark Compounding: The Code Hardens

Exact nonnegative absorption gives $B_{k+1}=B_k+C_k$, where C is the transferred contribution. This is additive memory, not a compulsory geometric growth law. Removing zero children leaves B unchanged; fixed additions give linear growth. Temporal scaling can further change B, according to current ownership and depth.

No quadratic observation cost in target depth follows. G-parenthood is not V-unclehood; with permissive creation and admission, threshold-sized observations can rebuild a contracted path one terminal at a time at linear mass cost. Other gate settings can prevent reconstruction indefinitely. A hypothetical sequence $B_d=(d+1)\theta$ has quadratic sum, but the policy does not imply that sequence.


### 6.6 Convergence to Fixed Point

Budget maintenance removes current eligible terminals until the target is met, with repair completed (§A.11). A different static eligibility policy has a finite-event argument under the additional premises of §A.7; it is not the supported maintenance operation.

**Potential function.** $\Phi = |G| + S$ where $S$ is the semi-internal count.

| Event | $\Delta\lvert G\rvert$ | $\Delta S$ | $\Delta\Phi$ |
| --- | --- | --- | --- |
| Split (bootstrap or catalytic) | $+2$ | $0$ | $+2$ |
| Eviction (parent becomes semi-internal) | $-1$    | $+1$ | $0$  |
| Eviction (parent becomes terminal)      | $-1$    | $-1$ | $-2$ |
| Legacy promotion                        | $+1$    | $-1$ | $0$  |

The potential is weakly non-increasing during the static eviction and repair process; splits raise it by two and require admission (§A.11). Together with $S\leq|G|-1$ it bounds each drain's legacy quota by $N-1$, where $N=|G|_0$. Ghost-only batches cannot consume that quota, and at most $N-1$ batches contain a positive eviction. Thus §A.7 proves at most $(N-1)^2$ legacy promotions and $N-1+(N-1)^2$ evictions before the fixed point, with finite total work under the applicable drain theorem. Net height decrease does not charge legacy events (§A.7); no height-polynomial work bound follows.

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
| $\text{att}$ (scale factor) | $[0,+\infty]$; NaN refused | Direction: annihilation, attenuation, amplification |
| $q$ (selectivity)           | $[0, 1]$      | Depth-dependence: uniform to fully selective        |
| root                        | G-subtree     | Spatial targeting                                   |

The per-depth exponent is log-linear, producing:

| Depth within subtree             | Factor             |
| -------------------------------- | ------------------ |
| Root ($d_{\text{local}} = 0$)    | $\text{att}^{1-q}$ |
| Midpoint                         | $\text{att}$       |
| Deepest ($d_{\text{local}} = D$) | $\text{att}^{1+q}$ |

Here D is the maximum materialized depth relative to the target root before mutation. For D=0 use uniform factor att. For D>0 the tables apply and $0^0=1$ preserves the zero-exponent root at q=1.

**Q-invariance of a fixed profile.** Exact powers with fixed exponents satisfy $(a^{e_d})^k=(a^k)^{e_d}$ for positive finite a. Any fixed exponent profile has this property. Complete mutations need not compose: topology, ownership or D can change between calls, and rounded arithmetic is not exact multiplication. For truncating integers, two ticks at factor 3/4 on own two give zero; one tick at factor 9/16 gives one.

### 7.3 Four Temporal Regimes

| $\text{att}$ | Effect        | Code-theoretic meaning                                                                                  |
| ------------ | ------------- | ------------------------------------------------------------------------------------------------------- |
| $0$ | Zero base | Positive-exponent values become zero; the zero-exponent root is preserved when D>0 and q=1. |
| $(0, 1)$ | Attenuation | Positive-exponent values shrink in exact arithmetic. Contraction still requires maintenance; no below-target removal follows from scaling alone. |
| $1$          | Identity      | No temporal policy. Raw accumulation. The code reflects lifetime significance.                          |
| $> 1$ | Amplification | Positive-exponent positive values grow in exact arithmetic. Further refinement depends on the gates, admission and later observations. |

Positive infinity is admitted, with $\infty^0=1$ and $\infty^e=\infty$ for positive e; a zero-depth-range target uses att directly. Prospective-value checks can still refuse unsupported results.

**Annihilation ($\text{att} = 0$) with $q = 1$ and D>0: the detail flush.** The convention $0^0 = 1$ preserves the subtree root while zeroing all descendants. The coarsest codeword in the targeted region survives; all refinement must be re-earned. Scaling itself retains the topology. A D=0 target is instead zeroed, and required maintenance is separate from zeroing.

### 7.4 V-I3 Preservation Under Scaling

**Uniform scaling** ($q = 0$): exact common scaling preserves exact governance (§A.14). IEEE decay rounds represented leaves separately, so the selected key-based regime performs a bulk refold, eligibility update, key scan and drain (§§A.8.4–A.8.6); it does not skip repair on the basis of uniformity. A no-op preserves state, and built-in zero attenuation produces zero leaves even from infinite own.

**Non-uniform scaling** ($q > 0$): different code depths receive different factors. An uncle at code depth 5 (strong attenuation) may weaken below a nephew at code depth 2 (mild attenuation). **V-I3 violations can occur.** Successful trailing repair restores the tournament under its stated premises.

**Integer types** under uniform scaling: floor-truncation produces different rounding patterns across siblings, potentially creating violations even under uniform $\lambda$. No frequency bound for these violations is asserted.

### 7.5 The Code as a Spatiotemporal Filter Bank

When temporal modulation is applied, the code's state is a three-stage spatiotemporal filter:

1. **Analysis.** The code's depth structure defines spatial subbands. Each contour depth corresponds to a spatial resolution. Observations route to individual cells; sum propagation accounts for each observation at every coarser scale.

2. **Processing.** The tournament ranks entries across subbands. Temporal scaling adjusts subbands at depth-dependent rates: attenuation suppresses selected depth bands, not an independently measured coldness class; amplification boosts them, and zero-base scaling follows its exponent-zero convention.

3. **Synthesis.** The PEWEI reconstruction (Part II) reassembles the filtered subbands into a spatial intensity function.

---

# Part II: The Code's Output

---

## Chapter 8. The Progressive Entropic-Wavelet Exposure Image

### 8.1 The PEWEI as Code Readout

The PEWEI is a static reading of the dynamic code's state. It is extracted by a single breadth-first walk of the V-Tree — not the G-Tree — producing layers in V-depth order.

The V-Tree's competitive depths determine the layer ordering. This is not a significance-rank guarantee: for positive M, the governed tree $[0,[M,M],[M,M]]$ emits only zero at its first entry-bearing layer, with all mass deeper. The G-Tree's spatial structure determines each entry's region, baseline, and total. The PEWEI reads both trees through their shared nodes. It also copies the G-root's stored subtree total into required root_total, outside the layers, including when a cutoff emits no entries.

### 8.2 Two Node Types

**Phase transition nodes** (internal/semi-internal G-nodes): codewords that have been refined. They carry:

| Field                  | Source          | Code-theoretic meaning                             |
| ---------------------- | --------------- | -------------------------------------------------- |
| Region $[l, r)$        | G-node interval | The symbol this codeword describes                 |
| Baseline $B$ | $g.\text{own}$ | Current own; pristine pre-split provenance only under §8.4 |
| Total $S$              | $g.\text{sum}$  | Stored subtree ledger total; ancestral mass is separate |
| Child fold R (children_total) | Immediate-child stored sums | Current sub-scale ledger amount |
| Ratio $R/B$ | Derived when B is positive | Child fold relative to current own |

**Terminal nodes** (zero-child G-nodes): codewords at the finest current resolution. They carry:

| Field           | Source                        | Code-theoretic meaning                                       |
| --------------- | ----------------------------- | ------------------------------------------------------------ |
| Region $[l, r)$ | G-node interval               | The symbol this codeword describes                           |
| Intensity I | Stored g.sum | Terminal subtree total; own equality requires exact coherence |

Node::residual_refinement() retains the distinct stored S−B calculation. For baseline $2^{53}$ and child fold one, rounded S can be $2^{53}$, giving residual zero. The child-fold ratio and parent residual are not interchangeable.

### 8.3 Progressive Reconstruction

#### RC-I1 — Integer reconstruction partition

At each expanded reconstruction cell, inherited integer background `b` is divided into nonnegative integer values `l` and `r` satisfying

$$
l+r=b.
$$

An image is **additive-consistent** when a visible root record's total equals root_total and each both-visible transition's stored total equals its baseline plus both child totals in realised addition. Reconstruction additionally validates nonnegative residuals and representability. In the exact nonnegative integer scope, these conditions and RC-I1 imply conservation through expansion and truncation. For rounded or undeclared carriers, subtraction availability alone does not certify these additive identities.

**Argument.** Each descent state emits total $a+t$. In a two-child branch, conservation follows from $a+b+t_l+t_r=a+t$; in a one-child branch from $a+b+u+(t-b-u)=a+t$. The initial inherited mass is zero and initial total is root_total; a visible root supplies the same total by the required equality. Nonnegative validated remainders and RC-I1 give covering spans. Induction proves every prefix conserves root_total in this exact scope.

For complete exact images, parent closure and nonnegative residuals make the root equal the visible-own fold plus all hidden remainders. Requiring that fold to equal root_total closes the complete sole-child gap without a child mask.

**Complete-image numerical validation.** Validation has three outcomes: valid, invalid and indeterminate. Where addition is declared exact, a representable checked layer fold must equal root_total; an unrepresentable reference-fold intermediate alone is indeterminate for every carrier; an already established disproof takes precedence. For rounded carriers, compare that fold with the stored root using the existing bound snapshot, tracked radii and applicable arithmetic-history evidence. With usable evidence, equal centers or overlapping certified enclosures satisfy the rounded compatibility check; certified disagreement is invalid; unavailable or inconclusive evidence is indeterminate. An independent geometry or copy-identity failure still invalidates the image; failure of the diagnostic reference fold makes that numerical assessment indeterminate, without changing existing local arithmetic refusals. Rounded compatibility proves neither equality of exact underlying totals nor bitwise conservation of a refined reconstruction. For declared exact nonnegative additive values, each represented running prefix is a lower bound for the full fold: exceeding its assigned total is Mismatch immediately. If exact difference is also declared and the remaining allowance is representable, an operand exceeding that allowance proves Mismatch before a possibly unrepresentable addition. Without such a disproof, an unavailable fold remains Indeterminate. Signed cancellation and rounded centers do not license this prefix inference. Under declared exact addition, both-visible-child equality with children_total applies to signed as well as nonnegative carriers; the partial-child upper bound requires nonnegativity.

The bound comparison folds transition baselines as represented leaves and terminal totals with their stored evidence, in the same order as try_visible_energy; the root remains its stored tracked aggregate. Neither side is manufactured as a zero-error aggregate. A scalar image has no private evidence for this rounded sum relation: equal scalar bits alone do not turn its indeterminate comparison into a certified one. Indeterminate means no established mismatch and no established numerical compatibility; reconstruction of such an image requires the caller's explicit acceptance of indeterminacy and remains subject to existing arithmetic guards, without a conservation certificate. Public validation of a complete f32 or f64 image can never return valid: bound images are crate-internal and graph reconstruction returns spans, not their numerical report. Indeterminate includes gross disagreement: with matching root/header ten, baseline two, children_total eight and sole child three, the complete scalar floating image is indeterminate. The same payload declared partial is valid if its structural guards pass, because no numerical assessment is required; that status proves no equality of its totals. A complete image with no records and a header unequal to zero is structurally invalid for every carrier.

The image interface is assess_validity(), returning the three distinct outcomes rather than a binary Result; the old validate() method is removed. require_valid accepts only Valid; accept_valid_or_indeterminate explicitly accepts either non-invalid outcome. Reconstruction requires a ValidationAcceptance argument with that same choice and reassesses the image it consumes. Stored-image loading makes the latter choice explicitly: it accepts Valid and Indeterminate and refuses Invalid; a loaded image is not thereby certified valid.

**Counterexample to literal rounded equality.** Binary64 root own $A=2^{53}$ and two unit children give stored root $A+(1+1)=A+2$, but the visible layer fold $(A+1)+1=A$. A coherent complete extraction is not invalidated by that rounding difference: usable enclosures certify compatibility, otherwise the result is indeterminate. Neither changing the header nor declaring the image partial is permitted as a substitute for this assessment.

**Falsifiers.** Duplicating `floor(b/2)` for odd b; using the wrong geometric half in a one-visible branch; unchecked overflow; or accepting inconsistent image totals. In particular, header seven with root total ten, baseline two and children three and five fails root/header equality despite local additivity. Header five with root total ten, own two and sole child three fails the same equality despite visible own sum five; without it the complete check would leave hidden remainder five.

The PEWEI supports truncation at any layer depth $k$. Reconstruction uses G-I1 ($g.\text{sum} = g.\text{own} + \sum_c c.\text{sum}$) to separate baselines from refinements:

- **Expanded node** (children visible at truncation depth): the baseline persists as uniform background. Children add finer structure additively.
- **Truncated node** (children not visible): the total $g.\text{sum}$ serves as a lump substitute. No spatial detail below this codeword.

This additive reconstruction covers the domain while preserving ancestral baselines as background. Integer pro-rating truncates the first half, but RC-I1 assigns the exact complementary remainder to the other half, conserving represented nonnegative integer mass for valid images with representable totals. IEEE subtraction, pro-rating and folding can round, so emitted floating scalar totals need not equal the represented root center bit for bit. A negative residual in a nonnegative domain needs a graph-backed certificate for silent clamping, while a scalar image refuses it. An additional layer can activate retained descendants once their ancestors appear; it need not improve any specified error.

**Replacement is wrong.** Stamping a parent's total and then overwriting with children's values loses the parent's baseline — current own that persists as background. The additive property is a consequence of the catalytic split: the parent was not consumed, so its energy persists.

### 8.4 Baselines and Statistical Interpretation

A baseline is current own, obtained without another estimation pass. It equals pristine pre-split mass only if no intervening absorption, renewed receiving phase or filter changed it. Restoring a missing child does not restore the old provenance.

A child fold measures accumulated sub-scale ledger mass, not contrast: equal child totals five/five have child fold ten and left-right difference zero. Long uniform exposure can exceed a fixed historic baseline. Budget removal need not reject a statistically insignificant value.

A noise interpretation needs a stochastic process, exposure times and selection rule. For a fixed-exposure Poisson count, mean and variance equal intensity times exposure; an adaptively stopped baseline is neither automatically the expectation nor a calibrated standard deviation. Additive-noise models need variance information. Temporal precedence does not imply independence: past and future observations can share a latent random intensity. These are stored data for a possible statistical model, not an automatic noise calibration theorem.

### 8.5 The Wavelet Parallel

The G-Tree's decomposition is structurally parallel to wavelet analysis:

| Wavelet concept     | G-Tree structural parallel                  |
| ------------------- | ------------------------------------------- |
| Scaling coefficient | $g.\text{own}$ (current own datum) |
| Detail coefficient  | Children's sum asymmetry ($S_L - S_R$)      |
| Missing coefficient | Removed child; its mass may have been positive and absorbed |

The parallel is not an algebraic wavelet transform. Under exact addition, a binary G-node has three quantities ($g.\text{own}$, $S_L$, $S_R$), whereas a Haar pair has two (scaling and detail). Own and $S_L-S_R$ do not determine total: $(0,1,1)$ and $(0,2,2)$ have the same own and contrast but totals two and four. The extra ledger separates current own from descendant mass, not necessarily before-split from after-split history.

### 8.6 The Coding Structure of the PEWEI

| Coding concept                   | PEWEI mechanism                            |
| -------------------------------- | ------------------------------------------ |
| Code structure                   | Kraft equality (contour partition)         |
| Codeword lengths | Completed contour depths, including missing-half virtual leaves |
| Decomposition coefficients       | $g.\text{own}$ at each scale               |
| Significance ordering            | V-depth order, not a rank guarantee; mean depth $\leq1+5H/(3\log_2 3)$ under §4.3 |
| Progressive truncation           | Breadth-first V-Tree walk                  |
| Omitted spatial detail | Removed cells, possibly carrying positive absorbed mass |
| Per-region data | Current own; provenance and statistical premises in §8.4 |

The PEWEI copies current ledgers and V-depth positions in one extraction pass, costing $O(|V|)$ visits plus output and arithmetic. It provides data for possible calibration, not a calibrated statistic.

---

## Chapter 9. Plateaus: The Code's Structural Complexity

### 9.1 Definition

A **plateau** is a maximal contiguous run of the code's contour at a single depth. It is the natural unit of the code's spatial output — within a plateau, all current receivers have the same geometric depth. This is a structural equality of resolution, not evidence that the underlying signal is uniform.

### 9.2 The Plateau Count as Structural Entropy

The number of distinct plateaus $P$ measures the code's structural complexity. A uniform code has $P = 1$. A maximally fragmented code has $P \propto L$ (number of codewords).

The bound $P \leq |G|$ holds unconditionally. Under sustained contraction, the ceiling tightens monotonically: fewer codewords means fewer possible depth changes.

The plateau count is a direct measure of the code's departure from uniformity. In information-theoretic terms, it measures the **structural entropy** of the code — the complexity of the depth profile, independent of the values carried by the codewords.

### 9.3 Thatching

At semi-internal code boundaries, basis spans can overlap although the plateau tiles do not. A parent's selected subtree sum includes its present child's own parts, which may also occur in another plateau's energy. This is repeated accounting of the same stored parts, not distinct energy contributed by different epochs.

Pre-split, post-eviction and absorbed observations explain how own parts arose; they do not justify adding overlapping subtree sums as disjoint mass. Thatching is the code's manifestation of its multi-scale memory. The ordered map's basis tiles partition the domain, while their spans show where structural energies overlap.

### 9.4 Plateau Bases and Energy

The G-Tree covers $[0,2^N)$ with aligned dyadic cells. The root has geometric depth zero, a child has one greater depth than its parent, and no cell exceeds depth $N$. A terminal contributes its full cell to the contour; a semi-internal node contributes the half without a child. This **own uncovered range** is the node's current receiving region. A balanced internal has no receiving region, but its stored own value remains in its subtree sum. At each coordinate the unique contour cell is the deepest present node whose receiving region contains it. A **plateau** is a maximal contiguous run with one receiver depth, the geometric depth of that deepest present G-node. This is not the virtual contour-word depth: a missing half has word length one greater than its receiver's depth (§1.3).

The basis is determined by guarded top-down decomposition. For a queried plateau interval, skip disjoint nodes; select a wholly contained node and stop; otherwise select a semi-internal node whose absent half intersects the query and stop; otherwise recurse into present children. A partial terminal cannot occur: no contour boundary lies inside it. A selected terminal or balanced internal contributes its full cell as **tile**; a selected semi-internal contributes its uncovered half. Its full cell is its **span**. For one plateau the semi-internal guard never needs both halves: their receiver depths differ. Selected nodes are non-ancestral, and a node belongs to at most one plateau basis. The plateau's **run** is the hull of its basis spans, and its energy folds their current G sums. Minimality means that the recursion selects the first eligible ancestor; it is not minimisation over arbitrary overlapping supports.

The five plateau invariants state the following conditions locally:

- **P-I1, deterministic tiling.** If the receiver depth changes at $0=a_0<a_1<\cdots<a_{P-1}$ and $a_P=2^N$, the ordered plateau keys are exactly $a_0,\ldots,a_{P-1}$. The tiles of basis nodes of plateau $P_i$ cover exactly $[a_i,a_{i+1})$, and its run is the hull of their spans, containing that interval. The run is equal to the interval when no semi-internal basis node extends beyond its tile.
- **P-I2, minimal deterministic basis.** Every selected node's tile lies in its plateau; no ancestor satisfying that condition can replace it; and a selected node belongs to that plateau alone. Here a tile is the full cell of a terminal or balanced internal node, and the uncovered half of a semi-internal node. This makes the basis unique for the G-Tree state.
- **P-I3, tile disjointness.** Tiles of basis nodes from distinct plateaus do not intersect, even when their full spans overlap.
- **P-I4, one-hop thatch.** If a semi-internal basis node’s direct child belongs to another plateau’s basis, the parent thatches that unique, different plateau. It does not by itself thatch every plateau reached through further descendants.
- **P-I5, thatch depth.** At coordinate $x$, count the plateaus with a basis span containing $x$. This thatch depth is at most the contour cell's geometric depth at $x$ plus one: the owning plateau contributes one and each semi-internal ancestor can add at most one.

A contour range spans consecutive plateaus. Apply the same guarded recursion: a partial semi-internal whose absent half intersects the range is selected before descending into its present half, even when both halves overlap. Its coverage is its full cell intersected with the query; stopping prevents selection of both an ancestor and a descendant. For example, on an all-left chain the range crossing the root's missing right half selects the root alone, not the root and a left descendant. Coverage tiles the query, and selected complete subtrees are disjoint. The basis has at most $\max(1,2N)$ nodes, with at most two partial boundary paths.

Write $U(R)$ for the union of complete subtrees selected for range $R$ and $W(S)=\sum_{g\in S}g.\mathrm{own}$ in exact additive arithmetic. Then $E(R)=W(U(R))$. Widening a lattice range retains a selected node or selects an ancestor, since full containment and absent-half intersection persist; hence $U(R)\subseteq U(R')$ for $R\subseteq R'$, and nonnegative exact energies are monotone. For adjacent ranges with union $C$, inclusion-exclusion gives $E(C)=E(R_1)+E(R_2)+G-T$, where $G=W(U(C)\setminus(U(R_1)\cup U(R_2)))$ and $T=W(U(R_1)\cap U(R_2))$. Their difference has no fixed sign, and neither term is determined by the join coordinate alone.

A spatial range sum instead uses one full or pro-rated share of each own part's cell; even a child-aligned interval can require ancestor shares. In the exact real model put $f_g(R)=|R\cap J_g|/|J_g|$ and $Q(R)=\sum_g f_g(R)g.\mathrm{own}$ for full cell $J_g$. Then $E(R)=Q(R)+\sum_{g\in U(R)}(1-f_g(R))g.\mathrm{own}-\sum_{g\notin U(R)}f_g(R)g.\mathrm{own}$ by separating counted from uncounted parts. Neither answer is an exact historical spatial total. Native rounded folds need not satisfy these exact identities or monotonicity of centers; §A.17's bounded-fold claim needs its stated arithmetic and bounded shares.

The **plateau energy** of a contour range is the sum of its individual plateau energies; **cross-plateau energy** is its contour-range energy less that sum. Their expansions overlap, so they use the named overlap carrier of §5.4.

A stored own part contributes to a plateau sum only when that plateau's basis contains an ancestor or the node itself. Because each G-node belongs to at most one plateau basis, basis nodes are non-ancestral, and a root-to-node path has at most $N+1$ nodes, the part appears in at most $N+1$ plateau sums.

---

## Chapter 10. Supported Contributions and Sharp Enclosures

### 10.1 The information retained

Fix a finite nonempty domain $\Omega$. An arbitrary-order stream $(x_t,w_t)$, $x_t\in\Omega$, $w_t\in\mathbb Z_{\ge0}$, defines $\rho_n=\sum_{t\le n}w_t\delta_{x_t}$ and $W_n=\rho_n(\Omega)$. Arithmetic is exact; only a successfully accepted prefix is represented. Out-of-domain points, overflow and interrupted updates do not establish this premise. This scope is narrower than the library's value and temporal interfaces.

**Definition (support summary).** A finite indexed family $\mathcal S$ of pairs $(S_v,c_v)$, with $\varnothing\ne S_v\subseteq\Omega$ and $c_v\in\mathbb Z_{\ge0}$, defines
$$\mathcal F(\mathcal S)=\lbrace\sum_v\rho_v:\rho_v\ge0,\thinspace \rho_v(\Omega)=c_v,\thinspace \mathop{\mathrm{supp}}(\rho_v)\subseteq S_v\rbrace.$$
Measures are integer-valued. Soundness means $\rho_n\in\mathcal F(\mathcal S)$; for a real-valued question q about the measure, sharp endpoints are $\min_{\mathcal F}q,\max_{\mathcal F}q$. Additional trace, indivisibility or marginal constraints are not implicit. Extrema need not realize every intervening real value.

### 10.2 Accounting and transitions

**Proposition (own-ledger interpretation).** Starting empty, fed only by the stream of §10.1 and never temporally filtered, a graph whose count ledger satisfies Nonnegative Order and Exact Realised Addition (§5.4), and whose receiver update adds exactly the incoming weight $w_t$ to that ledger, represents a sound summary: $c_v$ is every G-node's own ledger value, not its importance; $S_v$ is its full geometric cell, not merely its current receiving half.
*Sketch.* Observation adds a point measure at a containing receiver. Split and legacy restoration create zero-own children. V rearrangement leaves supports unchanged. Terminal eviction adds its contribution to the containing parent. Induct; include internal own values and exclude reconstructed initial history. G-I1 then gives $W=\sum_vc_v=\mathrm{root.sum}$.

**Proposition (information order).** Adjoining zero contributions leaves $\mathcal F$ unchanged; replacing contributions by their summed mass on a containing support enlarges $\mathcal F$. Thus zero refinement changes no sharp answer, and absorption cannot tighten it.
*Sketch.* Keep each old latent measure, or sum the absorbed measures. Conversely, shrinking a positive old support without additional evidence is not universally sound: put its mass at an excluded point. A known incoming point or retained subregion evidence is a different premise.

### 10.3 Sharp subset answers and transfer

**Theorem (subset bounds).** For every $E\subseteq\Omega$,
$$b^-(E)=\sum_{S_v\subseteq E}c_v,\qquad b^+(E)=\sum_{S_v\cap E\ne\varnothing}c_v,\qquad b^-(E)\le\rho_n(E)\le b^+(E).$$
Both endpoints are sharp. *Sketch.* Each crossing contribution can be placed wholly in $S_v\setminus E$ or $S_v\cap E$; choices are independent across contributions. Hence $b^+-b^-$ is precisely the crossing mass, and exactness means no positive support crosses E.

**Theorem (transfer of totals).** Given only totals of a partition $\mathcal P$, $\rho(E)$ is a function of those totals for every finite nonnegative measure iff E is a union of cells of $\mathcal P$.
*Sketch.* Sum whole cells for sufficiency. For necessity, move a unit point mass across E inside one old cell. The target need not be a member of any covering partition. Coarsening permits addition; refinement supplies no inverse.

### 10.4 Information and accuracy

**Corollary (early-mass floor).** A root contribution c makes every nonempty proper subset's width at least c. More generally
$b^+(\lbrace x\rbrace)-b^-(\lbrace x\rbrace)=\sum_{v:x\in S_v,\thinspace S_v\ne\lbrace x\rbrace}c_v.$
Zero refinement leaves this floor unchanged. Exact answers for every subset require singleton positive supports; one total on $\Omega$ already gives sharp $[0,W]$ answers to every nonempty proper subset.

**Necessary accuracy condition.** Width at most $\varepsilon W$ for all subsets requires the displayed singleton sum to be at most $\varepsilon W$ everywhere. It is not sufficient: two consecutive pair supports of mass $W/2$ on four ordered atoms give singleton widths $W/2$, but the middle pair has width W.

**Information bound.** With K atoms, known integer total W and a fixed b-bit complete state, exact subset answers require $b\ge\lceil\log_2\binom{W+K-1}{K-1}\rceil$.
*Sketch.* Stars and bars counts histograms; singleton queries distinguish them. Numbering histograms attains the information bound without an efficiency claim. This is a bit bound, not a node bound with unbounded integers.

### 10.5 Changes of population

Exact uniform scaling by $\lambda\ge0$ scales every latent measure and count enclosure; between arrivals it defines $\rho_n=\lambda_n\rho_{n-1}+w_n\delta_{x_n}$. Real-mass feasible sets scale with it. Fixed-unit integer extrema, selective age weighting, rounding and deletion need separate premises: subtracting at today's leaf is unjustified when the old mass remains at an ancestor. No signed-ledger or reconstructed-density guarantee follows from the preceding proofs.

---

# Part III: Product Domains and Coordinate Substitution

## Chapter 11. Product Domains, Fixed Maps and Dependence

### 11.1 The problem and the map

Let $\Omega=\prod_{i=1}^d[0,2^{\ell_i})$, with integer atoms and $\ell_i\ge0$. Use the exact nonnegative accepted history of §10.1. A box is $E=\prod_i A_i$, each $A_i$ an interval. Fixed embeddings admit other finite ordered domains; padding has zero mass. Coordinate calibration and query endpoints are part of the problem, not learned ordinal labels.

**Problem Q1 (sound answers).** Return the sharp support-only count enclosure for any box, and identify its population and mapping.

**Proposition (fixed maps).** For fixed $f:\Omega\to\mathcal K$, encoded history is $f_\ast\rho_n=\sum_{t\le n}w_t\delta_{f(x_t)}$. An encoded support I pulls back to $f^{-1}(I)$; omit empty preimages carrying zero mass. The accepted point contributions prove soundness on $\Omega$. Injectivity preserves atomic identity, not resolution lost by aggregation.
*Sketch.* Partition accepted point contributions by their receivers and pull their supports back. For time-dependent $f_t$, the stored measure is instead $\sum_tw_t\delta_{f_t(x_t)}$, generally different from $f_{n\ast}\rho_n$; a single old point at which the maps differ is a witness.

### 11.2 Morton prefixes and the product lattice

**Theorem (interleave).** A fixed schedule using each coordinate bit once, most significant first within each axis, gives a bijection of width $N=\sum_i \ell_i$. A prefix fixes $a_i$ leading bits on axis i; its inverse image is one dyadic product cell of depths $(a_1,\ldots,a_d)$. Consequently §10 applies to full G-node supports under this map.
*Sketch.* Distinct bit positions give the inverse bijection; prefix constraints factor by axis. Reading G supports costs $O(dG)$ interval comparisons per box, excluding decoding and arithmetic. N bounds coordinate routing, not tournament repair.

**Proposition (rigidity).** For two $\ell$-bit axes, with strict alternation starting with x, a g-bit prefix has depths $(\lceil g/2\rceil,\lfloor g/2\rfloor)$. A dyadic product at depths $(a,b)$ has the exact minimum prefix cover size
$$m(a,b)=\begin{cases}2^{a-b-1},&a>b,\cr 2^{b-a},&a\le b.\end{cases}$$
*Sketch.* The last prescribed bit is at position $2a-1$ or $2b$. Enumerate the free bits preceding it; no shorter contained prefix can leave that prescribed bit free. For an arbitrary fixed schedule preserving bit order within each axis, the same argument gives $2^{r-a-b}$, where r is the last position of a prescribed bit, or zero when none is prescribed. Thus under strict alternation, for $\ell\ge1$ a full row requires $2^\ell$ cells and a full column $2^{\ell-1}$; for $\ell=0$ both require one.

**Construction (product cells).** Independent axis refinements range over the coordinatewise depth lattice; midpoint subdivision along any chosen axis preserves a product partition. §10 still applies, but a tree choosing its axis separately at each cell is a different store from one fixed-interleave G-tree. Its complete leaf partition satisfies $\sum_{\text{leaves}}2^{-\sum_i a_i}=1$. Arbitrary fixed cuts preserve the support proof, not this volume formula.

**Counterexample (alignment).** In a domain with $\ell\ge5$, $[7,23)$ has maximal dyadic pieces of widths $(1,8,4,2,1)$, so its square requires at least 25 dyadic products, whereas an aligned side-16 square is one. A contained dyadic projection cannot cross a maximal-piece boundary. Independent depths remove an aspect-ratio restriction, not all position dependence.

**Counterexample (constant Hilbert covers).** In two dimensions, a standard recursive Hilbert prefix cell is a dyadic square or half-square: consecutive subquadrants share an edge, so their paired union is a half-square. The interval $[1,2^\ell-1)$ has $2\ell-2$ maximal dyadic pieces for $\ell\ge2$; its square therefore needs at least $(2\ell-2)^2$ cells by the same projection argument. Convexity alone gives no constant exact-cover bound.

### 11.3 Dependence between two groups of axes

Split the axes into two nonempty groups, $\Omega=\mathcal X\times\mathcal Y$. For group boxes A,B and $W>0$, define
$$\Gamma(A,B)=\frac{\rho(A\times B)}W-\frac{\rho(A\times\mathcal Y)\rho(\mathcal X\times B)}{W^2}.$$
This is empirical excess share over the product baseline. For marginal share $\alpha$, $|\Gamma|\le\alpha(1-\alpha)\le1/4$: use joint share at most the smaller marginal and then complement the other event. Magnitude favours sizeable regions.

**Proposition (simple enclosure).** Let $j^\pm,m_{\mathcal X}^\pm,m_{\mathcal Y}^\pm$ be §10.3's endpoints for the joint box and its two strips. Then
$$\frac{j^-}W-\frac{m_{\mathcal X}^+m_{\mathcal Y}^+}{W^2}\le\Gamma\le\frac{j^+}W-\frac{m_{\mathcal X}^-m_{\mathcal Y}^-}{W^2}.$$
Nonnegativity proves the inequalities. Joint attainment of the relevant extrema suffices for equality; it is not necessary when a product factor vanishes. Usually the enclosure is not sharp because its components share constraints.

**Theorem (sharp product-support enclosure).** Suppose $S_v=S_v^{\mathcal X}\times S_v^{\mathcal Y}$. Index the quadrants $AB,A B^c,A^c B,A^c B^c$ by $11,10,01,00$; let $z_{ij}$ be their masses. Then $\Gamma=(z_{11}z_{00}-z_{10}z_{01})/W^2$. A support reaches one singleton, one adjacent pair, or all four; denote their contribution totals by $c_{ij}$, $e_{11,10},e_{11,01},e_{10,00},e_{01,00}$ and $\omega$, respectively. Put
$$\begin{aligned}u_{11}&=c_{11}+e_{11,10}+e_{11,01},\cr u_{00}&=c_{00}+e_{10,00}+e_{01,00},\cr u_{10}&=c_{10}+e_{11,10}+e_{10,00},\cr u_{01}&=c_{01}+e_{11,01}+e_{01,00}.\end{aligned}$$
For integer masses set $\mathcal B(u,v,\omega)=\max_{z\in\lbrace0,\ldots,\omega\rbrace}(u+z)(v+\omega-z)$: it is $u(v+\omega)$ if $u>v+\omega$, $(u+\omega)v$ if $v>u+\omega$, and $\lfloor(u+v+\omega)^2/4\rfloor$ otherwise. The sharp endpoints are
$$\Gamma^-=\frac{c_{11}c_{00}-\mathcal B(u_{10},u_{01},\omega)}{W^2},\qquad \Gamma^+=\frac{\mathcal B(u_{11},u_{00},\omega)-c_{10}c_{01}}{W^2}.$$
*Sketch.* Moving mass from quadrant 10 to 11 or 00 increases the numerator by respectively $\delta(z_{00}+z_{01})$ or $\delta(z_{11}+z_{01})$; likewise for 01. A maximum therefore sends all movable mass to the 11/00 diagonal, then balances the free $\omega$; interchange diagonals for the minimum. Each allocation is attained at available atoms, independently per contribution. Real masses remove the floor. Extra constraints can tighten these support-only answers; different queries need not attain endpoints together.

**Counterexample (marginals and popularity).** The integer tables $(1,1;1,1)$ and $(2,0;0,2)$ have equal marginals and singleton dependence 0 and $1/4$. The independent table $(81,9;9,1)$ has its largest cell 81 but dependence zero. Marginals do not identify joint dependence; ranking mass is not ranking departure from independence.

**Counterexample (count versus dependence).** Three product supports in quadrant 11, quadrant 10 and the adjacent pair 01/00, with masses $W/8,W/8,3W/4$ and $8\mid W$, give an exact target count $W/8$ but sharp dependence interval $[-3/32,3/32]$. The missing information is in the marginal strip, even when the target is itself a retained cell.

### 11.4 Several views and changing questions

**Proposition (common population).** If fixed-map views give feasible sets $\mathcal F_j$ containing the same $\rho_n$, then $\rho_n\in\bigcap_j\mathcal F_j$. Intersecting sound intervals for one question is also sound, possibly weaker than optimizing over the intersection. Adding view totals duplicates mass; differing populations or weight schedules invalidate the premise. Deterministic-view agreement supplies no independent statistical replicate.

**Counterexample (ordinal identity).** For a plateau of zero-based rank k among P ordered plateaus, $0\le k<P$, its raw pair $(k,P-1-k)$ distinguishes counts, not boundary sets: a split-grown contour of depths $(2,2,3,3,3,3)$ becomes $(2,3,3,3,3,3,3)$ by splitting its second cell. In normalized domain coordinates the two-plateau boundary moves from $1/2$ to $1/4$, while first-quarter and upper-half points keep their pairs. Even a changed address can reach the same root receiver; address displacement is not freezing.

**Counterexample (changing the question).** Take $A=B=[7,23)$, $E=F=[0,32)$ and masses two at $(8,8),(40,40)$, six at $(1,40),(40,1)$. Both joint counts are two out of 16, but $\Gamma(A,B)=7/64$ and $\Gamma(E,F)=-1/8$. Replacing a box by a convenient enclosing cell can reverse the effect.

### 11.5 Open accuracy and discovery problems

Sound enclosures alone promise neither useful spatial accuracy nor discovery completeness. The value tournament's entropy bound does not supply these guarantees. The empirical dependence score also carries no causal or statistical-confidence interpretation without an additional model.

**Q2.** For a declared stream class, query family and memory/work bound, characterize achievable $(b^+-b^-)/W\le\varepsilon$ while accepting the whole stream. §10.4 is a necessary local condition, not a sufficient box bound. Specify bits or bounded records; unbounded integers are not a memory model.

**Q3.** For a finite query family and $\tau>0$, returning only boxes with an entire dependence interval outside $[-\tau,\tau]$ is sound. With declared memory/work limits and $\varepsilon>0$, completeness for all $|\Gamma|\ge\tau+\varepsilon$ is a separate open problem. Without those limits, exact atomic counts and enumeration of the finite query family suffice. Own-cell questions, nuisance mass, output limits and overlapping regions require explicit definitions.

**Directions.** Product partitions, bounding-box supports, free cuts, several fixed bit schedules and extra joint constraints retain the support logic but have different storage and update costs. Old mass cannot be subdivided without evidence; ordering, budget allocation, deletion, rounding and statistical selection need separate results.

---

## Chapter 12. Structural Scope of Coordinate Substitution

### 12.1 The Key Observation

The code (G-Tree) maintains a dynamic complete dyadic partition of $[0,2^N)$. Its competitive tournament supplies the depth and expected sampling bounds of §§4.1–4.3 under their stated premises.

**Nothing in this description mentions spatial coordinates.**

The code accepts integers in $[0, 2^N)$ as observation coordinates. It routes observations to the current codeword covering each integer. It accumulates mass, propagates sums, detects violations, resolves the tournament, and adjusts the codebook. At no point does it inspect the coordinate's semantic content.

The code works identically on:

- Physical spatial coordinates ($x$ ∈ $[0, 2^N)$)
- Ordinal positions in a current plateau vocabulary
- Bit-interleaved coordinate encodings
- Hilbert curve images at a fixed finite resolution
- Any deterministic mapping to integers in the domain

Kraft equality requires the complete dyadic prefix partition. The Fibonacci theorem requires V-I2, V-I3 and coherent exact nonnegative additive masses of positive total; the mean theorem additionally samples those same masses (§§4.1–4.3). The alternative static-policy convergence theorem (§A.7) additionally requires its finite coherent governed state, static complete candidate sweep, no external updates, ghost inertness and successful complete drains; it is not the supported maintenance operation (§A.11). **Changing the meaning of admitted integers leaves graph theorems intact under all their original premises.** Physical historical meaning is a separate fixed-map claim (§11.1).

Composition feeds derived coordinates into the same code. The structural argument depends on their admitted order and partition laws, not on what the coordinates represent.

### 12.2 From Spatial Index to Universal Code

The reframing:

| "Spatial index" framing                | Coding-theoretic framing                            |
| -------------------------------------- | --------------------------------------------------- |
| The G-Tree indexes spatial coordinates | The code partitions an integer range                |
| Routing finds the cell containing $x$  | The code identifies the codeword for symbol $x$     |
| Refinement subdivides a spatial region | The code lengthens a codeword (adds precision)      |
| Last-child eviction coarsens the contour | Codewords shorten; first-child eviction changes only their receiver |
| The contour is a spatial step function | The codebook is the current set of codewords        |
| Plateau: contiguous same-receiver-depth region | A run of receiving cells; codeword lengths can differ |
| **Derived coordinates are special**    | **All coordinates are the same**                    |

The last row is the difference. Under the spatial framing, feeding non-spatial data into a spatial index requires justification. Under the coding framing, it's the default. This concerns operation, not physical identity. Changing an encoding may change the meaning of pooled history without changing any graph operation. A terminal receiver at geometric depth r has contour word length r; a semi-internal receiver has word length r+1, the virtual leaf for its missing half. Plateau depth is receiver depth, so equal plateau depth need not mean equal cell width. These contour words differ from the full historical supports of Chapter 10.

---

# Part IV: The Complete Picture

---

## Chapter 13. Allocation Objectives and Structural Guarantees

### 13.1 The Optimisation Objective

A possible spatial objective is:

$$\min_{\mathcal{C}} D(\mathcal{C}, \mu) \quad \text{subject to} \quad |\mathcal{C}| \leq \text{budget}$$

where $\mathcal{C}$ is the codebook (contour), $\mu$ is the observed distribution, $D$ measures the spatial distortion of representing $\mu$ with codebook $\mathcal{C}$, and the budget bounds the codeword count. The distortion must be specified. A contour-size constraint is not the full G-node charge; that resource model must also be chosen.

The implemented mechanisms provide different, narrower guarantees:

- The V-Tree governs refinement and eviction. Refinement lengthens contour words; a first-child eviction can change receivers and materialization without changing the completed contour words.
- Sampling the coherent exact nonnegative additive masses gives expected depth at most $1+5H/(3\log_2 3)$ (§4.3); the Fibonacci bound is pointwise.
- Admission at each creation provides the hard ceiling (§A.11); successful maintenance restores the derived soft operating level.
- Temporal modulation changes importance and therefore future allocation. Its interpretation as event-age weighting needs the qualifications of §10.5.

### 13.2 The Separation Principle

The architecture cleanly separates three concerns:

**The code** (G-Tree): maintains the Kraft-tight partition, accounts for mass, propagates sums. Purely structural. Its guarantee is for the complete dyadic partition and the specified mutation rules, not arbitrary interval partitions.

**The policy** (V-Tree): assigns competitive depth priorities for allocation and deallocation. Its comparison interface accepts any value space satisfying P0; regrouping, repair completion, depth and sampling require their respective premises (§§3.2, 4 and A.8).

**The temporal filter** (user-supplied): modulates the importance landscape over time. Correct for any filter satisfying the temporal contract.

These interfaces separate concerns subject to their contracts:

- The code works with any policy obeying the geometric mutation and admission rules. (Different value spaces produce different allocation strategies; all result in valid codes under their stated premises.)
- The policy works with any code content. (The V-Tree never inspects coordinates, intervals, or ledger values.)
- The filter works with any code/policy state admitted by its value/temporal contract and completes the required governance repair. (The filter modifies accumulators and lets the policy adapt.)

### 13.3 The Golden Ratio's Role

The golden ratio $\varphi$ appears in the architecture's **efficiency**, not its **structure**:

| Where $\varphi$ appears                                           | What it measures                           |
| ----------------------------------------------------------------- | ------------------------------------------ |
| Fibonacci depth bound ($\log_\varphi(1/w_i)$)                     | Maximum depth per unit of self-information |
| Averaged pointwise bound ($H/\log_2\varphi+1$) | A loose mean bound; the sharp coefficient is $5/(3\log_2 3)$ (§4.3) |
| Fibonacci asymptotic rate ($\log_2\varphi \approx 0.694$) | Depth/self-information conversion                |
| Extremal configuration                                            | Fibonacci chain (degenerate 2-node path)   |

$\varphi$ lives in the policy — in how quickly the tournament identifies where the code's precision budget should next be spent. It does not appear in the code's structure (the Kraft equality holds regardless of $\varphi$) or in the code's content (the mass accumulated is independent of $\varphi$).

The Fibonacci recurrence $I_{k-2} \geq I_{k-1} + I_k$ is the tightest configuration the max-uncle constraint permits. The ratio of consecutive Fibonacci numbers converges to $\varphi$. This gives the asymptotic conversion factor in §4.1 under that theorem's branching and value assumptions, not a universal bound per individual step or for arbitrary local constraints.

### 13.4 Cost Summary

Charge actual work, with unit-cost scalar operations unless stated otherwise. No typical update law follows from stopping.

| Operation | Cost scope |
| --- | --- |
| Route and update receiving own | $O(1+d_{\mathrm{geo}})$ before ancestor folds and policy work |
| Propagate G/V values and local candidates | Visited ancestor paths, plus comparison and plateau-maintenance work |
| One topology primitive | Bounded local links; depth metadata, folds, flags, candidate enumeration and maps are additional even for exact addition |
| Complete repair | $O(Q+kh)$ for Q initial candidates and k primitives only under §A.8's producer/walk premises; add numerical fallbacks, scans and other maintenance |
| Split | Bounded creation/zero append; preprocessing, indexing, propagation, admission and repair are separate |
| One eviction | Transfer and local unlink plus changed paths, plateau bases, discovery and trailing repair |
| Budget maintenance | Charge every selection, removal and repair; a full candidate rescan visits the current V tree |
| Range sum / point routing | $O(1+N)$ scalar/coordinate steps under their respective arithmetic preconditions |
| Ready plateau floor lookup | $O(\log(P+1))$; an ordinary ordered map does not imply logarithmic rank/select |
| Exact mass sampling | §4.3's mean depth; $O(1+H)$ work for constant-cost child selection, not a guarantee for the native rounded draw law |
| Image extraction | At least output size; a full traversal visits the V tree and emitted records |
| On-demand plateau map | Charge construction separately from lookup |

A proportional-traffic update estimate additionally needs an independent per-update work bound. Observation probabilities $p_i$ give a depth average $\sum_i p_i d_i$, not automatically the entropy of stored mass fractions. Concurrent contention likewise needs a distribution and synchronization model; shallow paths alone give no constant-contention theorem.

---

## Chapter 14. The Information-Theoretic Content

### 14.1 What the Code Stores

At any moment, the G-V Graph's state encodes:

1. **The current codebook** (contour): a Kraft-tight partition reflecting the code's current judgment about where precision should be allocated.

2. **The stored mass account** (G-node sums): each subtree folds its own ledgers. Early ancestor own mass can lie physically inside a descendant's region without appearing in that descendant's sum. Chapter 10 gives the support-based historical enclosure.

3. **The significance ranking** (V-Tree structure): competitive importance governed by the uncle constraint; sampling the coherent exact nonnegative additive masses gives mean depth at most $1+5H/(3\log_2 3)$ (§4.3), without a rank-approximation guarantee.

4. **The current own datums** (baselines): retained at each scale, with pristine split-time provenance only while absorption, renewed receiving and filtering have not changed them (§8.4).

5. **The temporal state** (accumulated importances): the combined effect of past observations and past temporal modulations, determining each codeword's competitive position.

### 14.2 What the Code Produces

**Three projections** of this state:

**The plateau map** (G-Tree projection): a spatially-ordered step function. Each plateau reports its receiver depth, basis elements, and total energy; a semi-internal receiver's virtual contour leaf is one level deeper. This is the code's learned shape — where it invested precision. Basis energy need not locate all earlier ancestral mass in those physical regions (§10.3).

**The PEWEI** (V-Tree projection): a sequence of V-depth layers with baselines, totals, and refinements. It exposes the code's competitive ordering; neither exact weight order nor a quantitative rank-approximation guarantee follows from the depth or mean-sampling bound.

**Proportional sampling** (V-Tree operation): sampling the coherent exact nonnegative additive masses of §4.1, a random walk reaches entry i with probability $w_i$ and expected depth at most $1+5H/(3\log_2 3)$. This is the code's stochastic interface — attention allocation proportional to significance; rounded probabilities need their own error account.

The views expose different interfaces: the plateau map is spatially ordered, PEWEI is ordered by V-depth, and sampling is probabilistic. A complete image containing every G-region and own value determines the G-tree by containment and therefore its plateau map; an incomplete V-layer prefix need not do so. Three views of the same code.

### 14.3 What Makes It Universal

The code accepts any integers as coordinates. The policy's comparison interface requires P0, with stronger premises for regrouping, completed repair, depth and sampling. The temporal filter is user-supplied. The projections work regardless of coordinate semantics.

Therefore:

- A single 1D code over physical coordinates is a spatial index.
- A single 1D code over Hilbert-transformed 2D coordinates is a 2D spatial index.
- A fixed coordinate map can carry full-node supports to a product domain and give sound box enclosures in the restricted scope of Chapters 10–11.
- Multiple 1D codes composed through derived coordinates form a multi-view analyser. Physical-history answers require fixed maps and a common population; such views can combine sound constraints (§11.4).

In every case, the structural code maintains Kraft equality and the PEWEI is extractable. Expected sampling depth obeys §4.3 when the coherent exact nonnegative additive masses are also the sampling masses, and represented energy obeys the ledger accounting laws; rounded IEEE results retain their numerical qualifications. Repair stopping has the premises of §A.8, and budget maintenance has the separate premises of §A.11. Changing coordinate semantics alone does not remove those premises.

### 14.4 The Fundamental Identity

A binary partition over a dyadic domain is a prefix-free code. The codewords are the completed contour's leaf paths, including a virtual leaf for each missing half of a semi-internal; coordinate-bit interpretations additionally require dyadic cuts. A dynamic binary partition governed by a competitive tournament is a dynamic code. Its coherent exact nonnegative additive instance has Chapter 4's pointwise depth bound and, when sampled by those same masses, its mean bound. Kraft equality is structural; the Fibonacci efficiency bound needs that instance's ordering premises. The three shields describe its stability mechanism. The PEWEI is the readout format. Self-composition is coordinate substitution.

Kraft describes the geometric partition. Accounting, governance, support semantics and accuracy are separate statements with separate premises.

$$\boxed{\sum_{i} 2^{-d_i} = 1}$$

The code is the partition. The partition is the code.

---

# Appendix A. Proof Catalogue

---

## A.1 Kraft Preservation Under Code Mutation

**Theorem.** Every code mutation (split, eviction, restoration) preserves $\sum_i 2^{-d_i} = 1$.

**Sketch.** Split replaces one cell at depth $d$ with two at depth $d+1$: $\Delta K = -2^{-d} + 2\cdot 2^{-(d+1)} = 0$. Removing the last child reverses that replacement. First-child removal substitutes a virtual leaf of unchanged width, and restoration substitutes a materialized leaf for that virtual leaf; neither changes the word lengths. The semi-internal intermediate (one child gone) still tiles correctly: uncovered half contributes $2^{-(d+1)}$ through the parent, surviving child contributes $2^{-(d+1)}$, total $= 2^{-d}$. Every mutation swaps contributions of equal weight. $\square$

---

## A.2 Fibonacci Depth Bound

**Theorem.** Under §4.1's finite-tree, coherent exact nonnegative additive-mass premises and positive total, a positive entry with mass fraction $w_i$ has depth $d_i\leq\log_\varphi(1/w_i)+1$. The root-entry case has depth zero.

**Sketch.** On the root-to-leaf path $v_0, \ldots, v_d$, write $I_k = v_k.\text{int}$. For $k \geq 2$: $v_{k-2}$ has $\geq 2$ children (V-I2), so $v_{k-1}$ has a sibling $u$ with $u.\text{int} \geq I_k$ (by V-I3). Exact nonnegative additive masses ensure additional siblings do not decrease the sum. Hence $I_{k-2} \geq I_{k-1} + I_k$ — the Fibonacci recurrence backward from the leaf.

Normalise: $\alpha_j = I_{d-j}/I_d$, with $\alpha_0 = 1$, $\alpha_1 \geq 1$. Induction gives $\alpha_j \geq F_{j+1}$. At the root: $1/w_i = \alpha_d \geq F_{d+1} \geq \varphi^{d-1}$. Invert: $d \leq \log_\varphi(1/w_i) + 1$. $\square$

---

## A.3 Expected Sampling Cost

**Corollary.** Under A.2's premises, sampling those same masses gives the loose bound $E[d]\leq H/\log_2\varphi+1$. The sharp bound is $E[d]\leq1+5H/(3\log_2 3)$ (§4.3).

**Sketch.** Apply A.2 per entry: $d_i \leq \log_2(1/w_i)/\log_2\varphi + 1$. Weight by $w_i$ and sum: $\sum w_i d_i \leq H/\log_2\varphi + 1$. $\square$

---

## A.4 Distinct Pointwise and Mean Coefficients

**Theorem.** Under §§4.1–4.3's premises, the sharp leading coefficient for individual depth versus self-information is $1/\log_2\varphi$; the sharp mean-depth inequality is $E[d]\leq1+5H/(3\log_2 3)$.

**Sketch.** The recursive comb in §4.4 has marked-leaf depth d and total $F_{d+1}$, establishing pointwise asymptotic sharpness. Replacing each positive leaf by $((a/3,a/3),a/3)$ for k rounds gives equal positive masses, entropy $k\log_2 3$ and mean $5k/3$; zero padding adds one without entropy. This attains the mean upper bound proved by deficit/surplus accounting in §4.3. Static extremality makes no assertion about update reachability. $\square$

---

## A.5 Neutral Catalytic Append

**Theorem.** Under coherent exact nonnegative additive keys and zero ground, the catalytic zero append after preprocessing creates no new V-I3 violation.

**Sketch.** The new pair and its parent have key zero; all old ancestor keys are unchanged. Existing children of the receiving entry's sibling retain their old uncle and gain only a zero uncle. Other old predicates have unchanged inputs. Preprocessing and earlier updates can still leave pending violations.

P2 and P3 alone protect the new nodes, not old shields: minimum with ground zero changes `[[1,1],[1,1]]` to `[[1,1,[0,0]],[1,1]]`. The left key becomes zero and the right unit entries violate. Generic producers therefore need the complete dependency coverage of §A.13, not a test of ground idempotence alone.

---

## A.6 Additive Collapse Theorem

**Theorem.** Let $I\subseteq\mathbb R$ be non-singleton, connected and closed under ordinary addition, with usual order and $\nu\in I$. Then (1) P3 $\iff$ P4 $\iff\nu=0$; (2) P1 $\iff I=[m,\infty)$ for some $m\geq0$; (3) the unique P0–P5 space is $(\mathbb R_{\geq0},+,0,\leq)$.

**Sketch.** (1) $\nu+\nu=\nu$ forces $\nu=0$; identity gives the same conclusion, and both converses hold. (2) A minimum $m$ obeys $2m\in I$ and $2m\geq m$, so $m\geq0$. Non-singletonness supplies $a>m$, and all positive integer multiples of $a$ lie in $I$. Thus $I$ is unbounded above; connectedness fills $[m,\infty)$. The converse is immediate. (3) P2 identifies $\nu=m$, P3 forces zero, and P5 holds for real addition. $\square$

The excluded singleton $\lbrace0\rbrace$ also satisfies P0–P5. With reversed order, $(-\infty,0]$ and ground zero supply another fully satisfying space. Neither exception contradicts the qualified theorem, and neither this theorem nor its property-set ordering classifies observation projections.

---

## A.7 Alternative Static-Policy Eviction Convergence

This section analyzes a different fixed-eligibility sweep, not the selected budget-maintenance operation. It supplies no maintenance stopping rule or public operation.

Declining a restoration substitutes a skip promotion and cannot raise the event bounds below.

**Theorem (alternative static-policy eviction fixed point).** Let a static candidate policy be a fixed predicate over non-root terminal G-nodes, independent of graph values and unchanged during the sequence; a hypothetical sweep discovers every node satisfying it and re-verifies terminality before removal. Start with a finite coherent G/V graph satisfying governance, with $N=|G|_0\geq1$ G-nodes. Permit no observations, splits, decay or other external mutations. Values are nonnegative with zero identity, and zero removals leave the receiving entry and its ancestors' represented importance unchanged (ghost inertness). Every trailing drain completes successfully with governance restored and complete dependency coverage; each hypothetical sweep finishes its finite repair. Only eviction and the four repair primitives mutate the graph. Then repeated calls reach a fixed point with no eligible entries. Total legacy promotions are at most $(N-1)^2$, and total evictions are at most $N-1+(N-1)^2$ (hence also at most $N+(N-1)^2$). This theorem describes an alternative operation, not budget maintenance. It neither uses a height-decrease charge nor asserts contraction to the root.

**Proof.** Write $S$ for the current semi-internal count and $\Phi=|G|+S$. An eviction changes $\Phi$ by zero (internal parent becomes semi-internal) or $-2$ (semi-internal parent becomes terminal); a legacy promotion changes it by zero. Other repair primitives leave G unchanged. Thus $\Phi\leq\Phi_0\leq2N-1$. Since $S\leq|G|-1$, $2S+1\leq\Phi$, giving $S\leq N-1$ at every boundary, including the start of each drain. By §A.12 that drain performs at most $N-1$ legacy promotions.

Each batch starts governed: this is an initial premise and the successful postcondition of the preceding drain. A batch containing only zero evictions preserves governance and performs no legacy promotion: deleting a zero child from a ternary V-parent leaves that parent's key unchanged, and any lost zero uncle is replaced in the maximum by a nonnegative surviving uncle. Splicing a binary parent $[0,x]$ into $x$ preserves the key seen above it; every child of $x$ previously faced the zero uncle, so governance made its key zero and its new uncles cannot be smaller. No other predicate changes. Ghost inertness supplies the unchanged receiving-path keys; these topology checks supply the missing implication. Every batch with a legacy promotion therefore contains a positive-importance eviction. A new legacy heir is terminal and zero; without observations or splits it cannot acquire children, become semi-internal, receive absorption from a child, or become positive. Each positive eviction consequently removes a distinct original non-root G-node. There are at most $N-1$ such evictions and hence at most $N-1$ batches that can perform legacy promotions. Multiplying the batch count by the per-drain quota gives $\mathrm{LP}\leq(N-1)^2$.

Each eviction removes one original node or one created heir, once only; the original root survives. This counts initially present zero nodes as well as positive nodes, so $\mathrm{E}\leq N-1+\mathrm{LP}\leq N-1+(N-1)^2$. Every call returning a positive eviction count spends at least one of these events. A call returning zero makes no eviction or trailing repair; its complete scan found no eligible entry in an unchanged graph. With static conditions this is a fixed point. Thus at most $N-1+(N-1)^2$ nonempty calls precede the terminating zero-return call. $\square$

**Finite work, not a practical polynomial work bound.** There are finitely many batches, scans and eviction-maintenance operations. Under the respective exact or finite nonnegative rounded premises, charge each drain using §§A.8.3–A.8.6 and sum those finite costs, plus scanning and other maintenance. Finite event counts do not bound all resolver primitives by a height polynomial. A failed drain, a heuristic-ceiling exit or an incomplete candidate scan does not satisfy the theorem; zero identity alone does not establish ghost inertness for arbitrary arithmetic or value projections. The selected IEEE protocol must remain within its finite nonnegative regime throughout all batches.

**Counterexample (net height does not charge legacy creation).** Give G-root $G_0$ own one and children A (own one), B (zero), with A's children $A_1$ (one), $A_2$ (zero). The governed V-tree $[[G_0,A_1],[A,[A_2,B]]]$ has height three. Evict $A_1$, depositing its one into A: $[G_0,[A,[A_2,B]]]$ now has A of weight two above uncle one. Legacy promotion yields $[A,[\text{heir},[A_2,B]],G_0]$, with heir zero and height still three. All resulting comparisons hold. Thus even one legacy event need not decrease net height; no constant times net height decrease bounds the event count. This is a static governed-state counterexample, not a reachability claim. A different amortized charge would need its own definition and proof.

The finite event bound above uses semi-internal supply and distinct original positive removals, not height loss. Other resolver primitives and numerical/scheduling work remain separately charged. Without ghost inertness and the successful-drain premises, neither this fixed-point theorem nor an $O(|G|_0h_V^2)$ replacement guarantee applies.

---

## A.8 Rebalance Termination

**Theorem (exact repair in a closed ordered rewrite model).** Fix a finite V-tree with nonnegative real entry weights and exact addition and comparison, with every designated fold representable under §A.17. At repair entry, every authoritative structural intensity and every cached child intensity in a parent's child list equals that node's exact current entry-leaf sum (V-I1 and cache coherence). During repair, entries retain their weights, except that a legacy promotion may add a zero-weight entry and consume one of the initially semi-internal G-nodes. Structural nodes have two or three children; contraction isolates a maximum-weight child, ties following the existing child order. Use the contraction, standard promotion, skip promotion and escalation rules of §3.6, including its rechecks after contraction: indirect escalation tests the merged node after contraction, and after grandparent contraction continues if either that node or the isolated child remains violated. Assume all calls are finite legal compositions of those rewrites, all topology tests use current links, and escalation has the declared rechecks of §3.6. For those rewrites, §A.8.1 derives strict decrease for every escalation skip. Every such sequence of calls resolving a currently violated node is finite. A finite initial queue therefore drains and leaves V-I3 satisfied if coverage is complete, primitive producers append finitely many candidates, each productive return appends at most one residual target, and satisfied/dead pops append none. The result permits zero weights and arbitrary ordering of pending violations; it does not assume that an individual entry is never demoted.

The theorem concerns the repair recurrence, not an iteration ceiling. Any heuristic iteration ceiling does not establish that the queue has drained, and the bound below does not justify one. Queue coverage is a separate premise: termination alone cannot discover an omitted violation. The four primitives and dispatch are defined in §3.6. The strict violation predicate and the semi-internal consumption lemma (§A.12) supply the remaining repair premises. Propagation recomputes each ancestor from its current children and refreshes its parent cache; leaf removal likewise refolds its changed path. Bootstrap/catalytic split constructs zero entries and matching packed caches; the repair primitives copy child intensities into new packed lists, and legacy promotion explicitly refolds and refreshes its changed parent. Exact associativity preserves enclosing sums across the other regroupings. These are producer obligations starting from a coherent tree, not a claim that a repair drain corrects arbitrary pre-existing sum or cache corruption. Exact arithmetic and nonnegative weights are mathematical premises; native floating addition does not supply them merely by supporting accumulation.

**OPEN-REPAIR-REFINEMENT.** The theorem is conditional on closure of the complete dispatcher under this ordered model and on its queue hypotheses. The primitive formulas do not by themselves prove either. A concrete proof must cover intermediate parent/grandparent changes, every helper's current inputs, finite candidate production, admission refusals and slot reuse. An occupied queue slot may be treated as a fresh current candidate; retaining an in-flight identity across a rewrite requires a generation check. No proof of a universal P0 drain, or of an unconditional implementation work bound, is supplied here.

**Local fanout closure.** After contracting a ternary parent, a still-violated target must be the isolated maximum: a merged target has that maximum as its new uncle and cannot exceed it. Standard promotion therefore has a binary target and parent. Before skip or legacy promotion, a still-violated target c has parent key at least c and every uncle strictly below c, so contraction of a ternary grandparent isolates that parent. The destination is binary. Each displayed primitive consequently preserves fanout two or three; §A.8.1 supplies the strict-skip charge. This proves these local obligations, not complete producer coverage, lifetime safety or refinement of every helper and failure path.

### A.8.1 Binary-expansion cost

For each ternary node, expand it conceptually into a binary node isolating its heaviest child and a binary node joining the other two. Apply this throughout the tree without changing the entries. Let $F$ be the exact weighted external path length of this expanded binary tree. Equivalently, if $W(x)$ is the exact sum of the entry weights below $x$ and $d(e)$ is an entry's actual depth, then $F = \sum_e W(e)d(e) + \sum_{p:\thinspace|\mathop{\mathrm{children}}(p)|=3}(W(p)-\max_{x\in\mathop{\mathrm{children}}(p)}W(x))$.

**Derived.** Contraction preserves $F$: lowering its two merged subtrees adds precisely the ternary correction it removes. Standard promotion of children of weights $a,b$ beside a sibling of weight $s$ changes $F$ by $s-\max(a,b,s)\leq0$. Skip promotion of subtrees of weights $c,s$ beside uncle $u$ changes $F$ by $u-\max(c,s,u)$. An ordinary skip has $c>u$ after the final recheck, so its change is strictly negative. An escalation skip has either the isolated child or its merged sibling strictly heavier than the current uncle, so its change is also strictly negative; this includes indirect escalation and a grandparent contraction that reparents the affected nodes. These formulas depend on exact subtree weights, not on the rounded structural scalars.

Legacy promotion need not decrease $F$. There are at most $S$ such promotions, where $S$ is the initial semi-internal count (§A.12). Divide the execution at these finitely many events. Within each resulting interval the entry multiset is fixed. With $n$ entries a binary expansion has depth at most $n-1$, so $F$ takes only finitely many values: each is a sum of the fixed weights times integer depths in $\lbrace 0,\ldots,n-1\rbrace$. This supplies well-foundedness even for arbitrary fixed real weights; boundedness alone would not. For same-format finite IEEE leaves considered as exact real numbers, $F$ is additionally an integer multiple of that format's smallest positive subnormal.

### A.8.2 Neutral repairs cannot continue indefinitely

It remains to exclude an infinite interval of repairs preserving $F$. Such an interval has no skip or legacy promotion. Its only primitives are contractions and standard promotions with $s\geq\max(a,b)$. Suppose one existed. Since entry count bounds height and fanout, choose a shallowest node $p$ whose child list changes infinitely often, after discarding a finite prefix during which nodes above it still change. The node, its parent and its external uncle context are then fixed. Internal changes in a sibling subtree do not change that sibling's exact weight. Let $U$ be the maximum weight of the siblings of $p$, the uncle threshold for children of $p$. If $p$ is the root, its children cannot violate, so no standard promotion into $p$ is possible and $p$ can contract at most once; thus $p$ is not the root.

Only contraction of $p$ and standard promotion into $p$ can now change its child list. They must alternate between two and three children. Consider a neutral standard promotion into $p$: a child of weight $M=a+b$ was violated, so $M>U$; its sibling has weight $H\geq\max(a,b)$. The resulting children have weights $a,b,H$. If escalation fires here, contracting $p$ cannot remove its trigger: a direct trigger still has weight greater than $U$, and an indirect trigger leaves the merged node of weight $M>U$. Escalation must therefore change a node above $p$ or perform a strict-decrease skip, both excluded in this interval. Consequently escalation does not fire, and $H\leq U<M$.

The children of this ternary $p$ are all at most $U$, so none can trigger contraction by being violated. A grandchild can trigger contraction of $p$ only through its uniquely heaviest child $h$ of weight $H$: every descendant of either other child has weight at most that child's weight, which is at most an uncle's weight. This reasoning covers grandparent contractions in both ordinary resolve and escalation. If the maximum is tied, no grandchild can violate against the other maximum and contraction cannot occur at all. In the remaining case let $B=\max(a,b)$; just before contraction, some direct child of $h$ has weight greater than $B$.

That contraction isolates $h$ and creates its sibling $r$ of weight $M=a+b$, whose children have weights $a,b$. While $p$ remains binary, no direct child of $h$ can be promoted by standard promotion: every such weight is at most $H<M$, its sole uncle's weight. No direct child of $r$ can be promoted either, since $a,b\leq H$. Skips are excluded by strict decrease. The only possible change to the direct child list of $h$ is therefore contraction of $h$, which preserves its maximum child and cannot lower the maximum. Changes deeper down preserve these child weights. The condition $\max\lbrace W(x):x\text{ child of }h\rbrace>B$ persists.

The only possible standard promotion back into $p$ is now promotion of $r$: $h$ is not violated because $H\leq U$. That promotion restores the same three subtree roots and necessarily triggers indirect escalation, because a child of $h$ still exceeds $B$. As above, the merged node has weight $M>U$, forcing an ancestor change or a strict-decrease skip. This contradicts the assumed neutral interval. Thus $p$ cannot change infinitely often, and there is no infinite neutral repair sequence. Together with the finite number of strict decreases and legacy events, this proves termination. $\square$

### A.8.3 Scope, cost and witnesses

**Derived cost bound.** The proof is qualitative rather than a logarithmic repair bound. A deliberately loose finite bound follows from the same argument: with $n$ entries and $S$ semi-internal nodes at repair entry, at most $S$ legacy heirs can be created, so write $m=n+S$. There are at most $T_m=2m\thinspace 16^m m!$ ordered entry-labelled tree shapes with at most $2m-1$ nodes. In an interval without legacy creation, a productive resolve cannot revisit a shape: exact weights and semi-internal flags are fixed, structural allocation identities are erased, and choices are replayable from the ordered state. Repeating the intervening legal choices would otherwise give an infinite repair sequence. Hence at most $(S+1)T_m+S$ productive resolves occur. For the displayed dispatcher, at most five topology primitives occur: optional parent contraction, one standard promotion, then escalation's parent contraction, grandparent contraction and skip. The other branch uses at most parent contraction, grandparent contraction and one skip/legacy promotion. This count excludes helper walks and depends on no extra target-normalization rewrite or recursive resolver being inserted; another dispatch needs another count. This combinatorial bound is not a practical iteration budget, an amortized height bound, or a justification for any iteration ceiling.

For $k$ elementary regroupings, refolding and complete rechecking at bounded fanout adds $O(\sum_{i=1}^{k}h_i)\subseteq O(kh_{\max})$ arithmetic, cache and candidate work. A finite initial queue of size $Q_0$ incurs at most $Q_0$ plus the number of appended candidates in pops, including stale entries. This counts the added refold/recheck work only; existing depth invalidation and other structural maintenance are separate. Carriers declaring exact addition may retain unchanged enclosing sums without these extra refold walks; unqualified exact or opaque carriers may incur them.

**Witness against the simpler potential.** Let the root have children $p$ and an entry of weight $5$, and let $p$ have entry children $8,7,6$. Resolving the entry of weight $7$ contracts $p$ into $[8,[7,6]]$ and returns because $7\leq8$. The actual leaf-depth cost rises from $47$ to $60$ across that complete resolve, while $F$ remains $60$. This refutes per-resolve descent of the uncorrected potential, not termination. It also demonstrates why a bound on promotions must account for demotions.

**Inexact boundary.** Neither the formulas for $F$ nor the neutral argument may substitute rounded structural values for exact subtree weights. A rounded heaviest-child choice need not maximize $W$, and a rounded violation need not imply the strict inequality used for a skip. Refolding can also change $U$ without changing its represented leaves. Therefore this theorem does not prove termination of native floating governance with or without refolding. The selected exact-reference rule and its separate stopping theorem follow in §§A.8.4–A.8.6; signed and nonfinite graphs do not acquire a nonnegative exact-arithmetic guarantee.

### A.8.4 IEEE governance reference and comparison obligations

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
- **(iii) Count:** $k$ bounds rounded-operation occurrences in the unfolded expression for this result, and $ku\lt1$. A chronological global count suffices for disjoint expression trees; shared intermediate expressions require multiplicity or a separate dominating bound.

Then, with $\gamma_k = ku/(1 - ku)$:

$$s \in \bigl[a/(1+\gamma_k),\ a/(1-ku)\bigr]$$

If the history contains narrowing, add the absolute allowance $A = k\eta/(1 - ku)$:

$$s \in \bigl[\max(0, (a-A)/(1+\gamma_k)),\ (a+A)/(1-ku)\bigr]$$

Because $k$ counts every occurrence, $A$ covers every narrowing on every branch. Counting only executed instructions is insufficient for a shared expression: take $\eta=2^{-149}$, narrow the binary64 value $\eta/4$ to binary32 zero, and self-double five times in binary32. The stored result remains zero but the exact unfolded expression is $8\eta$. The six-stage allowance $6\eta/(1-6u)$ is smaller than $8\eta$ for $u=2^{-24}$. This is not a counterexample to a disjoint tree fold or to a count that includes the repeated narrowing occurrences.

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

**V-K1 (Represented-leaf reference).** In the finite nonnegative rounded branch, the reference leaf is the authoritative stored V-entry intensity interpreted as an exact nonnegative binary32/binary64 number. Its backing G own value must be equal under the copy-coherence clause of §2.4 for the standard branch; separately evaluating observation accumulation twice is permitted only if that equality is established. A mismatch is a copy-coherence failure, not permission to choose whichever carrier is convenient. Define $K(x)$ as the exact sum of these represented V-entry leaves below $x$. Input-delta history and rounded structural caches are not leaves of this reference. Other importance projections keep their declared entry/backing-importance relation. Regrouping preserves enclosing K because it partitions the same leaves; a legacy zero heir adds zero. This proves reference stability during structural repair.

**V-KO (Comparison coherence).** Refold changed enclosing nodes through the root and copy authoritative scalar/radius pairs into all affected packed caches before any dependent filter, maximum-uncle, heaviest-child, escalation or recheck comparison. Every certificate used must enclose the current K of its referenced subtree. In particular, maximum-uncle reads through the grandparent's packed child list require that refresh; an old certificate is not a certificate of a changed reference. Use strict order when certified intervals are disjoint. Two finite valid zero-radius certificates are exact singleton keys, so their centers decide strict order or equality without widening or fallback; equal keys preserve leftmost child order. All other unresolved overlap, equality or unavailable evidence requires exact represented-leaf summation, never native center order or a tuned tolerance. These rules prove that each comparison equals exact K order: containment proves the disjoint case, singleton equality proves the zero-radius case, and exact summation proves the remaining cases.

Decode binary32 leaves in integer units $2^{-149}$ and binary64 leaves in units $2^{-1074}$, adding without overflow. With $n$ entries and $S$ semi-internal nodes at drain entry, at most $S$ zero heirs can be created; write $m=n+S$. For $m$ possible leaves, $277+\lceil\log_2m\rceil$ and $2098+\lceil\log_2m\rceil$ unsigned bits respectively suffice. Finite leaf keys remain valid when a derived scalar overflows; unavailable scalar evidence triggers fallback. Scalars and certificates follow the nearest-even, gradual-underflow, no-reassociation and outward-bound premises stated above. Certificates unavailable under an unsupported arithmetic environment cannot authorize the fast path.

**V-I3-K (IEEE max-uncle governance).** For every node c with uncles, $K(c)\leq\max_u K(u)$. This replaces native scalar V-I3 in the finite nonnegative rounded branch. All topology-steering comparisons, resolver rechecks, full scans, public invariant checks and diagnostic audits use this relation; producer filters may only discard certified satisfaction and must enqueue uncertainty. Copy equality, local fold checks, public scalar equality and scalar sampling remain distinct contracts. A center one rounding step above an uncle center is not a governance violation when their keys are ordered. Signed and admitted-nonfinite branches have no termination claim here; invalid negative/NaN own is refused under the domain contract. Exact and opaque keep their existing paths and incur none of these IEEE walks or metadata.

### A.8.5 Maintained coverage and mutation obligations

**V-K2 (Governance state).** At a coherent boundary, established finite nonnegative rounded governance certifies V-I3-K everywhere; a pending state certifies that every violation is queued or is the single in-flight candidate. Intermediate writes cannot be inferred to satisfy either claim. Before a leaf, cache or topology write, leave established governance and arm the mutation guard (§A.18). Complete cache refresh and producer enumeration before successful completion. An interruption leaves the graph subject to M-I1: a later mutation first obtains certification of the full usable-graph requirements $U$, or refuses. A successful certification establishes the full usable-graph requirements $U$, including structural, copy, fold and plateau coherence and complete governance coverage. Count evidence with lost stages is absent after recovery. No method of certification is selected, and partial writes are not rolled back. When admitted nonfinite leaves are present, finite nonnegative governance is not established and V-I3-K is not claimed. A graph with signed values uses its own comparison regime and acquires no finite nonnegative stopping theorem.

An interrupted graph's queries carry no guarantee until certification succeeds. A realisation may refuse those queries. A copy carries the guard value of its source (§A.18). Count evidence whose history was interrupted is absent after recovery; a radius certificate may still assess a current fold. A no-op is not a successful certification merely because it returns normally.

The nonfinite-entry count changes with each entry replacement, creation and removal before a later regime choice. A complete key scan establishes finite eligibility after an untrusted load, a bulk replacement or the last nonfinite leaf's removal. A bulk value update refolds before its scan; an empty covered queue alone is not an establishment boundary.

**V-K3 (Dependency coverage).** A key predicate depends only on its node key, its uncle keys and uncle identities. For every possibly changed key or new node, enumerate that node and its old/new nephews; for topology changes enumerate reparented nodes and nodes through two child edges below changed child-list owners, retaining old adjacency before deallocation. Each node has at most six nephews. A node outside these sets has unchanged inputs and cannot newly violate. An increasing observation changes only its entry-to-root path and can only create violations on that path; a decreasing observation requires nephews of that path. Unknown direction uses both. Removal adds shrink/collapse neighborhoods; absorption/removal uses both receiving and removed paths without assuming rounded conservation. Zero splits and all four repair primitives cover their new/changed-uncle neighborhoods, including preprocessing contraction when a split is later declined. These arguments establish the producer candidate sets stated above; G-only, flag and coherent cache/radius-only changes preserve K and uncle identities. A future uncovered producer must invalidate certification and scan before claiming governance.

**V-K4 (Queue and return coverage).** Retain pending candidates across covered mutations, including batched evictions. Filters discard only certified satisfaction; uncertainty adds work. When a single repair resolution returns normally on a valid tree, a live key-violated candidate taken from the queue is either satisfied or returned to the queue before its in-flight ownership ends. A missing grandparent after contraction is a structural failure, not a successful repair: the drain ends without establishing governance and the mutation guard remains armed. An interruption likewise leaves the guard armed; a later mutation obeys M-I1 (§A.18). No particular certification method is prescribed. Logging alone is insufficient; neither a failed drain nor an abandoned queue establishes governance. Revalidate queued identities after slot reuse and cover newly allocated nodes independently. Establish in-flight ownership before removing a candidate from the queue, so interruption cannot silently discard the candidate. At coherent mutation boundaries during one repair resolution, maintain queue-or-in-flight coverage; between resolutions, maintain queue-only coverage. Guarded intermediate writes follow V-K2. A complete establishment scan supplies the base case; V-K3 and conservative filters preserve coverage through mutations, and the return condition closes the gap created by taking a candidate. Thus a successfully drained queue with no failure, active mutation or in-flight candidate proves V-I3-K globally, independent of debug audits.

Current represented leaf weights are fixed throughout one drain, apart from legacy zero heirs. External covered producers, including batched evictions, may change them between drains while the queue is pending. The stopping theorem concerns a drain after the last of finitely many external mutations, not an infinite stream of observations. Mutation instrumentation, valid certificates, coherent caches and the return guard are normative obligations, not assertions that a realisation already satisfies them.

### A.8.6 Float stopping theorem, proof and cost

**Theorem (conditional IEEE repair stopping).** For a finite structurally valid V-tree satisfying §§A.8.4–A.8.5, with finite nonnegative represented entry leaves and the four primitives, dispatch and escalation of §3.6, a drain after finitely many external mutations terminates and establishes V-I3-K provided the closed-model and queue hypotheses of §A.8 hold and every required comparison completes. The finite branch must not panic or break merely on the heuristic iteration ceiling, discard remaining candidates, or count resource failure as successful completion.

**Proof.** Construct an exact shadow tree on the same entry identities and topology, defining every authoritative structural weight and child cache as K. It satisfies the exact theorem's initial coherence premise by definition even though actual floating caches are rounded. V-KO makes every violation, maximum, heaviest child, tie, escalation and recheck identical to an exact shadow decision; the structural inputs (semi-internal state, V depth and the restoration-suppression choice during maintenance) are also the same in the shadow tree. Fresh scalar refolds cannot alter K. With fixed leaves after the last external mutation, legacy adds only finitely many zero heirs, and §§A.8.1–A.8.3 exclude infinite productive repair sequences by finite potential levels and the neutral-repair argument. Every valid violated call is productive: without a parent/grandparent it could not initially violate; any contraction-only return already performed a primitive, and the remaining dispatch promotes. A no-grandparent-after-contraction exit is unreachable on a valid tree because contraction leaves each surviving child attached. This is not a termination argument for corrupted topology; such a failure must poison certification and end the drain unsuccessfully under V-K4. V-K4 adds at most one residual-target candidate per normal return on a valid tree, while every primitive and every external mutation adds finitely many candidates; satisfied or stale pops add none. Hence finitely many productive calls imply finitely many total pops. V-K4 at exhaustion proves V-I3-K. No supposed step or empirical iteration bound is used. $\square$

**Cost and boundary.** Use h for maximum V height during the operation, Q for initial candidates, k for primitives, n for the entry count at drain entry, S for the semi-internal count then (which bounds legacy heir creation), m=n+S for possible entries during the drain, D for the sum of entry depths plus m, and B for the key width in machine words. Exponent-offset limb accumulation costs O(L+B) word operations per fallback over L leaves; simple full-width addition gives the conservative O(LB) bound. Ordinary established-state observations with well-separated certificates add O(h_G+h_V) work, or O(h_G log P+h_V) with plateau tracking, excluding structural work. Near ties add the sum of fallback costs; Q=O(h) initial observation candidates can cost O(mh+hB), and k primitives add worst-case O(kh(m+B)). Establishment/bulk scans cost O(D+mB) by repeated streaming or O(mB) work and temporary storage by bottom-up keys. Diagnostic/debug audits add full key scans, even on ordinary observations, and are not included in the production-path bound. The exact theorem's finite combinatorial bound is not a practical latency guarantee. Key depth/entropy arguments do not become exact promises about rounded scalar sampling probabilities.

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

## A.11 Budget Ceiling, Maintenance and Moving Limits

**Definitions.** A G-shape is a finite rooted tree of fanout at most two, with two-way parent links and every node reachable from the root. Write $n=|G|$ for its node count and $S$ for its semi-internal count. A structural instant is a state between indivisible structural steps. Split and restoration create G-nodes; eviction removes one. Contraction, standard or skip promotion, accumulation and decay value updates do not create G-nodes. Publishing a new limit state is a noncreation step with the separate acceptance condition LM-I2 below.

A budget measure $\mu$ maps G-shapes to nonnegative integers. It is admissible when (M1) $n\leq\mu$ on every G-shape, reachable or not; (M2) noncreation steps do not raise it; (M3) construction places it at or below the initial effective hard limit $H$ when present; and (M4) its post-creation value is determined at the creation boundary. D-I5 admits a split or restoration only when its prospective measure fits the current committed $H$. D-I6 is $n\leq\mu\leq H$ at every structural instant with a present ceiling. With no effective ceiling, budget admission makes no comparison; arena addressability remains independent.

**Theorem A.11.1.** D-I5 for an admissible measure and LM-I2 for meaningful limit publication establish D-I6 under the sequential structural model. Construction gives M3. Noncreation steps do not raise the measure, and admitted creations satisfy the current ceiling. At publication, LM-I2 places the unchanged or already-contracted G-shape under the new ceiling. Pending requests never govern earlier instants. $\square$

**Remark.** Requiring M1 only on reachable states would admit the constant $H$ just when the ceiling had already been assumed. The terminal count is not admissible because it need not bound $n$. A measure that repair without creation can raise violates M2.

**Proposition A.11.2.** $\Phi=n+S$ is admissible. A split raises it by two; an indivisible restoration adds a node and consumes one semi-internal status, leaving it unchanged; eviction leaves it unchanged or lowers it by two. Other steps do not change the G-shape. At construction $\Phi=1$, and $n\leq\Phi$ on every G-shape. An attached-but-unlinked intermediate restoration peak must be admitted against its peak or avoided by an indivisible primitive. This is a worked measure, not the selected one. $\square$

The proxy $\mu_{\text{static}}=2n-1$ is also admissible under M1–M4 and dominates $\Phi$. A restoration raises the proxy by two while leaving $\Phi$ unchanged, so proxy admission may decline a restoration that $\Phi$ admission would permit.

**Proposition A.11.3.** In a G-shape with $T$ terminals, $S=(n-T)-(T-1)$, with both brackets nonnegative. Count nodes and edges. Consequently $n\leq\Phi\leq2n-1$. This shape inequality does not imply $\Phi\leq L$ at a plain-count boundary. $\square$

**Remark.** A declined restoration becomes skip promotion, which strictly lowers the exact repair potential $F$ of §A.8.1. Suppressing restoration during maintenance has the same local repair alternative, so the repair stopping argument is unchanged; neither form adds a G-node.

The selected realization uses plain count $\mu=n$ with unrestricted restoration outside maintenance. It needs no semi-internal admission counter. The alternate $\Phi$ propositions remain mathematical instances; they do not supply a plain-count soft bound or a restoration quota.

### LM-I1 — Current limit derivation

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

### LM-I2 — Safe limit publication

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

### BM-I1 — Maintenance discipline

During budget maintenance:

1. Candidates are precisely non-root terminal G-nodes.
2. Removal selects a candidate of lowest current value-tree priority: greatest V-depth first, with a fixed tie rule.
3. No G-node creation occurs, including restoration during associated or trailing repair.
4. Discovery includes newly terminal parents.
5. Successful completion finishes the required structural, aggregate, plateau and governance repair.

**Argument.** Every nontrivial finite G-tree has a non-root terminal. Removing it preserves the geometric parent–child model and reduces the number of G-nodes. Suppressing restoration prevents maintenance from replacing removed nodes. Current ranking and rediscovery prevent a stale candidate snapshot from determining selection or completion.

**Falsifiers.** A protected terminal; a restoration during trailing repair; an overlooked newly terminal parent; selection using stale ranks; or successful completion with unresolved repair.

### BM-I2 — Successful maintenance bound

Let `μ` be an admissible measure, `L` the maintenance target, and `Fμ` an upper bound on the measure of root-only states. Assume `Fμ ≤ L`.

Maintenance continues while `μ > L`. Subject to completion of each required repair, it terminates with `μ ≤ L`, after at most the initial number of non-root G-nodes has been removed.

Ordinary maintenance uses the current derived soft limit. Policy-limit setting may instead use a validated prospective soft limit, without publishing that limit until maintenance completes.

**Argument.** BM-I1 supplies a candidate whenever more than one node remains and strictly reduces node count on each removal. Noncreation steps do not increase an admissible measure. At the root-only state the measure is at most `Fμ ≤ L`. Node count therefore supplies a decreasing termination measure even when an individual removal leaves `μ` unchanged.

For plain node count, `μ=n` and `Fμ=1`. Each removal lowers the measure by one. Starting maintenance at `nentry`, the operation removes exactly `max(0,nentry−L)` nodes when it stops immediately upon satisfying its integer target.

The termination of each repair is a separate premise. This argument supplies no constant-time bound.

**Falsifiers.** Successful return above the target; stopping when an initial candidate vector is exhausted; accepting `Fμ > L`; or treating an unsuccessful repair as completion.

### BM-I3 — Maintenance interval allowance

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

Once maintenance starts, creation remains suppressed through trailing repair. Newly semi-internal parents produced by removals therefore do not replenish a restoration allowance within that interval. Since $n_t\leq2L+1\leq H$, admission does not refuse an otherwise eligible creation for budget reasons during the interval; controller and structural conditions remain independent.

Limit setting contains no creation. Lowering its target uses BM-I2; raising the target preserves an already established smaller bound. Its maintenance and trailing repair likewise suppress restoration.

**Falsifiers.** Two observations without intervening maintenance; a second split in one interval; restoration after maintenance begins; an uncounted G-creation path; using a requested but uncommitted limit; or resuming ordinary creation from degraded state.

**OPEN-RETAINED-REFINEMENT.** A terminal at geometric depth $d$ has at least $d+1$ path nodes. At a successful plain-count boundary, $d\leq L-1$ whenever $L$ exists. This bounds retained depth but does not guarantee that a new split survives maintenance, a particular resolution is attained, or churn remains rare. A saturated chain can have both new children removed during the same observation. No constant-latency or accuracy bound follows from maintenance termination. **Question:** under which traffic, creation-gate and budget premises is a specified geometric resolution attained and retained with a bound on repeated creation/removal work?

The existing plateau bound $P\leq n$ gives $P\leq H$ while an effective ceiling is active. The stronger $\Phi\leq L$ boundary belongs only to a $\Phi$-limited alternative. The root-only measure is one, while a present plain-count hard limit must be at least three to derive a valid soft limit of at least one. At three, successful maintenance leaves only the root.

Stated for the sequential execution model of §A.18. Interrupted ownership offers no certification transition in this model; the maintenance requirement after any future certification remains conditional.

## A.12 Semi-Internal Consumption Lemma

A restoration declined by D-I5 does not consume a semi-internal node. Maintenance suppresses restorations throughout its repair, so removal-created semi-internal parents cannot replenish the earlier interval’s allowance.

**Lemma.** Let $S_0$ be the semi-internal G-node count at the start of one uninterrupted pre-maintenance interval. Across every repair drain in that interval, legacy promotions total at most $S_0$.

**Proof.** Each legacy promotion creates one missing child and consumes one semi-internal parent. Split adds two children to a terminal and does not increase the semi-internal population. Contraction and standard or skip promotion change only the V-tree; no G-child removal occurs before maintenance. The stock can only shrink before maintenance starts, so all drains together consume at most $S_0$. During maintenance restoration is suppressed, including in trailing repair. $\square$

---

## A.13 Transfer and Topology Coverage

**Lemma.** Starting with covered pending work, a removal preserves coverage if it enumerates both refolded paths and their off-path nephews, new/reparented nodes, and the old/new child groups through two levels below every changed child-list owner. Comparisons use coherent current keys; unresolved satisfaction remains pending.

**Sketch.** Each predicate reads its own key and its uncle keys and identities. Outside the enumerated dependencies, all those inputs are unchanged. Within them, changed self keys, changed shields, a binary collapse and a ternary-to-binary shrink are all checked. The residual-target rule retains work after a rewrite. This proves coverage, not termination.

Two ancestor walks alone are insufficient. Remove four from `[4,[3,1],[1,1]]` and transfer it to the paired unit entry, giving `[[3,5],[1,1]]`. The entry three now exceeds its uncle two although it is not on the receiving path; the remaining-siblings' children check after the 3→2 shrink finds it. Likewise a value decrease needs off-path nephews: in `[[2,1],2]`, halving the right entry violates the left two. Neither witness requires rounded arithmetic.

---

## A.14 V-I3 Preservation Under Uniform Scaling

**Theorem (exact common scaling).** Multiplying every exact entry weight by the same finite $\lambda\geq0$ preserves exact max-uncle governance: exact subtree sums scale by that factor, so every inequality is preserved; zero makes all keys zero. $\square$

Actual IEEE decay rounds each represented leaf separately, so fresh exact leaf keys need not share one common scale. It must use the bulk refold, count update, scan and drain obligations of §§A.8.4–A.8.6, even for uniform decay; the no-op factor one preserves state. Built-in factor zero returns zero before multiplying infinite own, but other invalid prospective own values remain domain errors. Nonuniform scaling and integer truncation likewise do not obtain preservation from the exact common-scaling proof.

---

## A.15 Q-Invariance of the Built-In Filter

**Theorem (exact fixed-profile values).** For fixed nonnegative exponents, a positive finite base att and positive integer k, k exact value scalings equal one scaling at base $\text{att}^k$. This is not a theorem about complete graph mutations, changing materialized depth or rounded multiplication.

**Sketch.** The scaling factor is $\lambda(d) = \text{att}^{e(d)}$ where $e(d) = 1 + q(2d/D - 1)$. Then $\lambda(d)^k = \text{att}^{k\cdot e(d)} = (\text{att}^k)^{e(d)}$. The exponent profile $e(d)$ — and hence q — is held fixed. This proof works for arbitrary fixed profiles. At base zero, positive exponents annihilate and exponent zero preserves under $0^0=1$; D=0 uses exponent one. $\square$

---

## A.16 Address Changes Do Not Freeze Receivers

For a plateau of zero-based rank k among P ordered plateaus, $0\le k<P$, the pair $(k,P-1-k)$ determines P. Different counts therefore have disjoint pair sets, but a returning count restores the same set. A changed pair can still reach the same materialized root cell; unchanged pairs can refer to moved plateau boundaries (§11.4). Neither arithmetic fact implies historical revalidation or frozen entries.

---

## A.17 Bounded-Part Representability

**Definitions.**
- **Part.** A stored own value (in the ledger) or importance (in the importance carrier). A carrier's total $X$ is the fold of all its stored parts.
- **Expansion.** The parts an operand stands for:
  - a part stands for itself;
  - a G sum stands for its subtree's own values (G-I1, §2.4);
  - a structural V intensity stands for its entries' importances (V-I1, V-I4, §2.4);
  - a *share* $c$ with $\nu \preceq c \preceq x$ stands for $\lbrace x \rbrace$.
- **Bounded fold.** The operands' expansions are pairwise disjoint, and each operand is at most the fold of its expansion.
- **Current.** A stored aggregate is current when it equals the fold of its expansion's stored parts.
- **Publication boundaries.** The successful completion of construction and of every mutation. At them the state is *coherent*: every stored aggregate is current, G-I4 (or copy coherence) holds, and V-I4 holds.
- **Designated folds.**
  - (a) G sums;
  - (b) structural V intensities;
  - (c) a single plateau's sum;
  - (d) contour-range energy;
  - (e) range sums on a ledger meeting A-I1's premises, with one bounded share per partially intersected own part as in A-O3 (§9.4); alignment does not remove ancestor shares;
  - (f) the fold of all entries;
  - (g) the fold of a node's children's sums;
  - any other fold whose operands' expansions are pairwise disjoint.
- **Not designated.** *Derived quantities* (folds over overlapping expansions, and differences of unfixed sign), and *prospective calculations*.

**A-I1 (Bounded Parts).** Each designated fold the structure performs is a bounded fold of one carrier's parts.

**Premises.**
- Exact arithmetic; nonnegative; $R$ an initial segment of $D$; $D$ satisfies P0, P2, P4 and P5 (for the ledger, Nonnegative Order, §5.4).
- When the fold is performed, every stored aggregate it reads is current, no part is stored twice, and $X \in R$.

**Lemma A.17.1 (monotone bounded fold).** Under P0, P2, P4 and P5, every intermediate result $F'$ of a bounded fold satisfies $\nu \preceq F' \preceq X$.

*Proof.*
1. By P5 and commutativity, $F'$ is the fold of a subset of the operands.
2. Compatibility bounds it by the fold of the union $U$ of their expansions.
3. Each part outside $U$ is at least $\nu$ (P2). Since $\nu \oplus \nu = \nu$ (P4), compatibility gives $\bigoplus_U x \preceq X$.
4. The lower bound follows in the same way. $\square$

**Theorem A.17.2.** Under A-I1's premises, every intermediate result of a designated fold lies in $R$.

*Proof.* Lemma A.17.1 and the initial-segment property. $\square$

**Proposition A.17.3.** In a coherent state, folds (a) to (g) are bounded. G-I1 and V-I1/V-I4 give disjoint decompositions of stored parts; the guarded plateau/contour traversal stops before descending below a selected node (§9.4), giving disjoint complete subtrees; and a spatial range sum uses at most one share of each own part, including shares of unselected ancestors. An upward refold reads only current operands. Under both Exact Realised Addition and Exact Difference for the ledger, (g) equals a node's sum less its own value. Without that conjunction the equality can fail: with aggregation $\max$, own value $5$ and child aggregate $2$, the node aggregate is $5$, yet $5$ less $5$ is not $2$. $\square$

**Producer contracts.** The structure adopts:
- **A-O1.** No designated fold is performed on a state that stores a moving part at both its source and its destination. Derived quantities are not constrained.
- **A-O2.** At every publication boundary, every stored aggregate is current. Within a mutation, an aggregate is read as an operand only while it is current. An aggregate is made current either by recomputation from current operands, or, under both Exact Realised Addition and Exact Difference, by a stored change. For a stored change, the part's prior and new values are captured before the part is overwritten, and the update uses the aggregate's identified prior-state value. An aggregate is never changed by a requested amount the part did not receive. Each carrier follows its own stored change.
- **A-O3.** A partial range sum on a ledger meeting A-I1's premises uses the type's share under Bounded Share, and otherwise the lesser of a nonnegative share and the part.
- **A-O4.** A derived quantity is computed only in a carrier that represents every value it takes, or by arithmetic that reports undefined or unrepresentable results. The two contour quantities are computed only in the overlap carrier supplied by a provider keyed to the ledger and selected for the query; without a provider they are not computed.
- **A-O5.** An observation or non-bulk mutation computes each qualifying prospective total before its first write, with arithmetic that reports unrepresentable results, and refuses if any total is unrepresentable. Bulk insertion applies this per inner observation, not by prevalidating the whole input. Under both Exact Realised Addition and Exact Difference, the total may be computed by removing the replaced parts and adding their replacements.

**Lemma A.17.4 (A-O1).** For one nonnegative additive part transferred from source to destination, withdrawal first passes through the pointwise minimum of the endpoint states and redeposit restores their total. Several transfers or replacements need a schedule keeping every designated fold bounded; the single-transfer argument alone supplies no global intermediate bound. Publishing a fully built state has no visible intermediate state. $\square$

**Lemma A.17.5 (A-O2).** Under both Exact Realised Addition and Exact Difference, a successful combination of a captured prior-state aggregate with $d$, where $o \oplus d = o'$ (or with the inverse change for a decrease), yields the mathematical aggregate of the current parts. Cancellation establishes the represented remainder when the required difference succeeds; exact addition then establishes the replacement total. Neither declaration makes every intermediate of a separate refold representable. Successful recomputation from current operands also yields a current aggregate; an unfinished required fold publishes none. An update that is neither leaves an aggregate that Theorem A.17.2 does not bound. $\square$

**Lemma A.17.6 (A-O3).** For $x\geq0$, $0\leq p\leq t$ and $t>0$, the exact share $xp/t$ lies in $[0,x]$. Capping a nonnegative approximate share at x puts it in that interval and cannot increase its absolute error. An upper cap alone does not make a negative share nonnegative. Independent complementary caps need not sum to x; integer reconstruction instead assigns the exact remainder (§8.3). $\square$

**Proposition A.17.7 (overlap ranges, real-additive ledgers).** Let $A=\sum_g|x_g|$ be the absolute mass, $m_g$ the multiplicity of part $x_g$ among the selected individual plateau energies and $b_g\in\lbrace0,1\rbrace$ its membership in the joined range's counted parts. By §9.4's nesting, $m_g>0\Rightarrow b_g=1$, and $m_g\leq N+1$. Thus $-N\leq b_g-m_g\leq1$, giving $\lvert E_\times\rvert\leq\max(1,N)A$ and $\lvert\sum_jE(P_j)\rvert\leq(N+1)A$. For nonnegative parts $A=X$, hence $0\leq\sum_jE(P_j)\leq(N+1)X$ and $-NX\leq E_\times\leq X$. A one-child chain of depth N with all mass X at its tip attains the lower cross-energy bound: its N+1 plateaus each count X while the full range counts X once. Signed parts need absolute mass: for $N=2$, root and left semi-internal child own minus one, left grandchild and right child own plus one, root total is zero but the two plateau energies are one each. $\square$

**Corollary A.17.8 (sufficient exact carriers).** The following bounds supply magnitude headroom only. An exact carrier must also represent the input lattice and all required results; finite magnitude headroom does not give finite-bit exact resolution for arbitrary real inputs.
- If $R \subseteq [0, M]$ for a real $M$ that need not be representable, magnitudes up to $(N+1)M$ suffice. For an unsigned realisation of width $w$, $w + \lceil \log_2(N+1) \rceil + 1$ signed bits suffice, since $(N+1)(2^w - 1) < 2^{w + \lceil \log_2(N+1) \rceil}$.
- If $R$ is unbounded above, no finite magnitude suffices.
- For a signed real-additive ledger with absolute mass at most $A_{\max}$, magnitudes up to $(N+1)A_{\max}$ suffice. $\square$

**Lemma A.17.9 (A-O5).** If every prospective total lies in $R$, the observation's total update is representable. Otherwise its validation refuses without that observation's writes. An outer bulk mutation is unchanged only if no earlier item committed; a later refusal retains that prefix under interrupted ownership. $\square$

**Scope.**
- Theorem A.17.2 and the producer contracts do not cover signed carriers, carriers with rounded arithmetic, or images built outside the structure.
- Proposition A.17.7's signed bound concerns the overlap ranges only.
- A rounded overlap carrier has no range guarantee here.

Everything is stated for the sequential execution model (§A.18). Liveness and cost are not addressed.

---

## A.18 Interrupted-Mutation Aftermath

**Definitions.**
- **Sequential model.** One mutation at a time; nothing observes its intermediate states.
- **Mutation.** The outermost public observation, decay, bulk insertion, limit setting or explicit maintenance operation. Its phases are aftermath, validation (which writes nothing), and commit (from the first write to successful completion).
- **Guard.** The outermost mutation arms the guard at the start of its commit phase and disarms it on successful completion. After interruption, disarming requires successful certification followed by required maintenance before ordinary reuse; a realisation may offer no such transition.
- **Interruption.** The end of a commit phase before completion, with the graph still held.
- **Status.** At a call boundary, a graph is interrupted if its guard is armed and usable otherwise. A mutation beginning on an interrupted graph treats it as interrupted through its aftermath phase.
- **Copy.** An independent graph whose state, guard included, equals its source's at copying.
- **$U$, the usable-graph requirements.** An enclosing aggregate over unchanged represented parts may retain its current value under declared exact addition; replacing a captured part through stored arithmetic instead requires both exact declarations. A new or changed aggregate requires its designated fold, and retention does not promise that every alternative fold order is executable.
  - **(U1) Topology.** The G-Tree is a G-shape (§A.11) satisfying G-I3 (§2.4). The V-Tree satisfies V-I0, V-I2 and V-I5 (§2.4), with two-way links and every V-node reachable. Entries and G-nodes correspond both ways (V-I4, and G-I4 or copy coherence, §2.4).
  - **(U2) Flags.** V-I6, V-I6b and V-I7 (§2.4).
  - **(U3) Current aggregates and policy certificates (§3.2).** A permitted stored-change computation under both exact declarations establishes the mathematical current value without asserting that every realised refold is available. The consistency policy determines whether that value can be certified. A required fold that cannot complete does not publish an aggregate.
    - *Exact:* every stored aggregate is current and, under A-I1's premises (§A.17), representable.
    - *Rounded:* every stored aggregate is a fresh fold of the stored parts, and each certificate (§A.8.4) is valid or marked unavailable.
    - *Opaque:* every stored aggregate is a current fold of the stored parts or is retained under the declared exact-addition premise above, with no numerical certification claimed.
  - **(U4) Governance, by policy.** A completed nonnegative drain establishes the applicable V-I3 or V-I3-K relation under the closed-model, coverage and stopping premises. Signed repair may instead stop at its diagnostic iteration ceiling and return normally with live violated candidates still queued. Such a ready graph has coherent storage, not certified governance. The signed branch therefore imposes no global V-I3 postcondition.
  - **(U5) Plateaus.** P-I1 to P-I5 (§9.4) hold for the current G-Tree.
  - **(U6) Queue.** No candidate is in flight at publication. A completed nonnegative drain leaves the queue empty; signed diagnostic completion retains pending candidates for later repair attempts.
- **Certification.** It either establishes $U$ or fails and leaves the guard armed. Success alone does not disarm the guard for ordinary reuse; required maintenance must also complete.
**Selected ownership contract.** Interrupted storage is degraded, ordinary mutations refuse, and restricted degraded inspection/archive does not certify reuse. Signed diagnostic repair completion is not an interruption: ready ownership can retain a pending queue and does not certify governance. Explicit maintenance retries pending work when a target is present; with no target it returns without repair. No certification-to-ready transition is provided. The certification implications below are conditional extension results, not recovery guarantees.

- **M-I1.** A mutation proceeds on an interrupted graph only after a certification succeeds.
- **M-O1.** A refusal that validation can decide for an observation precedes that observation's first commit write. In bulk insertion, refusal before any inner observation commits leaves ready ownership unchanged; a later inner refusal after an earlier observation commits interrupts the outer operation and leaves the graph degraded. The bulk operation need not validate all observations before its first commit. Creation admission is decided at the creation boundary.
- **M-O2.** Only the outermost mutation arms and disarms the guard. After interruption, disarming requires successful certification followed by required maintenance before ordinary reuse; a realisation may offer no such transition.

Ordinary usable state and degraded retained state are distinct. An interruption after commit begins removes ordinary mutation capability and gives no graph-read guarantee; a realisation may offer no reads. Deliberate degradation also withdraws ordinary mutation capability. Serialization of degraded records does not certify them. Successful completion of a mutation still in progress is not restoration after interruption.

**Proposition A.18.1 (boundary).** Under M-O1 and M-O2:
1. A validation refusal before the outer operation's first commit leaves the state and the guard unchanged; a later inner refusal leaves the outer operation interrupted and degraded.
2. An interruption already means that the commit phase began; the guard then remains armed by M-O2.
3. No inner operation disarms the guard.
4. A copy carries the guard as it was when copied.

*Proof.* Validation writes nothing, but an earlier inner observation can already have committed and armed the outer guard. The guard is disarmed only on successful completion or after successful certification and required maintenance. $\square$

**Proposition A.18.2 (soundness under every provision).** Assume:
- (i) construction yields $U$;
- (ii) every successfully completed mutation preserves $U$;
- (iii) a successful certification establishes $U$.

Then, under M-I1, every mutation that enters validation does so on a graph satisfying $U$. If no certification is provided, every mutation on an interrupted graph refuses.

*Proof.* Induction over mutations. $\square$

**Lemma A.18.3 (coherence is not completion).** Different histories can yield the same state satisfying $U$.

*Proof.* An observation interrupted before its split becomes, after certification and required maintenance, the state of a completed observation whose split was declined. $\square$

**Lemma A.18.4 (prefix of indivisible blocks).** Suppose every mutation changes the G-shape and the stored own and importance values only in indivisible blocks, each mapping a G-shape to a G-shape. Then, after an interruption, those values equal the values after some prefix of the interrupted mutation's blocks. $\square$

**Scope.** These statements hold for the sequential execution model, and they select no provision of certification. A certification's drain stops only in the regimes of §A.8 and §A.8.6.

---

# Appendix B. The Information-Theoretic Invariants

These statements describe coherent usable boundaries under their respective premises; an in-progress or interrupted mutation need not satisfy them:

| Invariant                      | Statement                                                      | Origin                                    |
| --- | --- | --- |
| **Kraft Equality**             | $\sum_{\text{contour}} 2^{-d_i} = 1$                           | Structural: dyadic partition completeness |
| **Ledger accounting** | Root folds current own parts; add-only exact observation weights sum to it under §10.2 | G-I1; filters and absorption follow their own arithmetic |
| **Tournament Ordering** | At a governed boundary after a completed drain, $c.\text{int}\leq\max\lbrace u.\text{int}\rbrace$ for nodes with a grandparent; finite nonnegative rounded governance instead uses K | V-I3 / V-I3-K |
| **Depth Bound**                | $d_i \leq \log_\varphi(1/w_i) + 1$ (under §4.1's exact branching and value premises)              | Fibonacci recurrence from V-I3            |
| **Sampling Bound** | $E[d]\leq1+5H/(3\log_2 3)$ for sampling the coherent additive masses of §4.3 | Deficit/surplus accounting |
| **Budget Ceiling** | $\lvert G\rvert\leq\mu\leq H$ when H is present, for an admissible measure | Creation admission (§A.11) |
| **Bounded Parts** | Each designated fold is bounded by one carrier's represented total under §A.17's premises | Disjoint expansions and initial-segment representation |
| **Repair stopping** | Finite drains under the exact or selected finite nonnegative rounded premises and §A.8's closed-model and queue hypotheses; no universal height-based work bound | §§A.8–A.8.6 |
| **Coordinate substitution** | The structural operations retain their premises on valid mapped coordinates; physical history needs a fixed map (§11.1) | Coordinate semantics do not replace arithmetic or lifecycle premises |

The Kraft equality is structural for any complete dyadic partition. The accounting, governance, depth, sampling, ceiling, bounded-part and stopping rows each hold under their stated premises, including §A.8's open implementation-refinement obligation for repair; creation admission supplies the ceiling. The final row describes coordinate substitution in the model.

Together they describe a dynamic prefix-free code with entropy-bounded sampling, conserved energy, bounded resources and repair stopping under the stated premises. Chapters 10–11 add support-based physical enclosures in a restricted exact nonnegative scope.

---

_The code is the partition. The partition is the code. $\varphi$ lives in how efficiently the policy learns where to spend the code's precision budget._

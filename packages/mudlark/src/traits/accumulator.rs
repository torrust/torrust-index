// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

use std::fmt::Debug;

use super::{
    AdditionLaw, ConsistencyPolicy, DifferenceLaw, Exact, ExactCancellativeAddition, ExactRepresentedDifference, IeeeF32,
    IeeeF64, Unspecified, ValueDomain,
};

/// Intensity / accumulation type for the G-V Tree.
///
/// # Summary
///
/// Core bound on the `V` parameter in
/// [`GvGraph<C, V, N>`](crate::GvGraph).  Provides the arithmetic
/// surface needed by the internal tree machinery:
/// [`zero`](Self::zero) (additive identity), [`add`](Self::add),
/// and [`sub`](Self::sub).  Additional capabilities are gated
/// behind independent sub-traits — each unlocks specific
/// [`GvGraph`](crate::GvGraph) operations (§IDEA M-8.8):
///
/// | Sub-trait | Unlocks |
/// |-----------|---------|
/// | [`Attenuatable`](super::Attenuatable) | `decay()` — temporal scaling |
/// | [`Weighable`](super::Weighable) | `sample()` — proportional sampling |
/// | [`Proratable`](super::Proratable) | `range_sum()` — fractional range queries |
/// | [`Inspectable`](super::Inspectable) | `observe()`, `extract()`, `layers()` — core ops + diagnostics |
///
/// Built-in unsigned integers and floats implement these operation
/// capabilities. Optional [`NonnegativeOrder`](super::NonnegativeOrder),
/// [`ExactRealisedAddition`](super::ExactRealisedAddition),
/// [`ExactDifference`](super::ExactDifference) and
/// [`BoundedShare`](super::BoundedShare) are separate semantic assertions:
/// unsigned built-ins declare the exact addition and difference laws and
/// implement the direct properties, while floats and signed wrappers do not.
/// Custom accumulators implement only the capabilities and properties they
/// can support.
///
/// # Analogy
///
/// In the silver halide model ([ADR-M-032]), `Accumulator` *is* the
/// choice of crystal — `AgBr`, `AgCl`, `AgI`.  Different crystals
/// have different sensitivity profiles and combination rules;
/// likewise, different `Accumulator` implementations define
/// different zero elements and addition/subtraction semantics.
///
/// # Contract
///
/// Every carrier must make represented equality at zero compatible with
/// addition: if `x == Self::zero()`, then `Self::add(a, x) == a` for every
/// represented `a` for which that sum is representable. Terminal eviction
/// uses this equality to skip depositing a zero child (ADR-M-014).
///
/// ## Algebraic contract — the Standard configuration
///
/// Exact nonnegative implementations satisfy the Standard configuration from
/// the spec (§IDEA M-1.6.6) — properties P0 through P5. The
/// spec organises these as a base axiom set (P0, always required)
/// plus five optional properties (P1–P5) that each unlock specific
/// features in the V-Tree's competitive governance.  The Standard
/// configuration requires **all** of them.
///
/// ### P0 — Base axioms (always required)
///
/// P0 is not a single rule but a bundle of five base axioms:
///
/// | Axiom | Statement | Why it matters |
/// |-------|-----------|----------------|
/// | **Closure** | `add(a, b)` returns `Self` | Type system enforces this. |
/// | **Commutativity** | `add(a, b) == add(b, a)` | Rebalancing merges siblings in arbitrary order — without this, the same merge gives different results depending on rotation direction. |
/// | **Compatibility** | `a <= b` implies `add(a, c) <= add(b, c)` | The V-Tree uses ordering for governance and addition for aggregation.  Compatibility ensures coherence: if `a` is less important than `b`, then `a + c` is still less important than `b + c`. |
/// | **Totality** | `PartialOrd` gives a total order on all values | Required for threshold comparison and violation detection. |
/// | **Well-typing** | `zero()` returns `Self` | The ground element is in the carrier set. |
///
/// P0 alone is enough for governance: compare, aggregate, rebalance,
/// promote, and evict.
///
/// ### P1 — Bounded below
///
/// > There exists a smallest element ⊥ such that `⊥ <= x` for all `x`.
///
/// Enables **proportional sampling** (non-negative ratios give
/// well-defined probability weights) and, together with P5, the
/// **Fibonacci depth bound** on V-Tree height (§IDEA M-18.1).
///
/// ### P2 — Grounded (implies P1)
///
/// > `zero() <= v` for all `v` — the ground element is the minimum.
///
/// Enables **violation-free insertion**: a freshly created node at
/// `zero()` can never outrank an existing one, so catalytic splits
/// never create V-I3 violations (§IDEA M-10.4).
///
/// ### P3 — Idempotent ground
///
/// > `add(zero(), zero()) == zero()`
///
/// Enables **violation-free structural nodes after split**: a new
/// structural V-node initialised to `add(zero(), zero())` carries
/// ground importance, so it cannot violate any uncle constraint.
///
/// ### P4 — Identity element (implies P3)
///
/// > `add(a, zero()) == a` for all `a`.
///
/// The ground element is the additive identity.  Enables:
///
/// - **Ghost eviction fast path**: evicting a node at `zero()`
///   means the parent absorbs nothing, so importance-update + ancestor
///   violation walk can be skipped entirely — O(1) instead of O(hᵥ)
///   per ghost (§IDEA M-12.9.3(B)).
/// - **Sum-propagation early termination**: propagating a zero
///   delta is a no-op, so the walk stops immediately.
///
/// ### P5 — Associativity
///
/// > `add(a, add(b, c)) == add(add(a, b), c)` for all `a, b, c`.
///
/// Structural rearrangements (contraction, promotion) regroup
/// children under a parent.  With associativity, the regrouped sum
/// is algebraically identical. Rounded IEEE values instead refold changed
/// enclosing sums and compare exact represented-leaf keys for finite
/// nonnegative governance.
///
/// Together with P1, enables the **Fibonacci depth bound**: V-Tree
/// height is at most $\log_\varphi n$ (§IDEA M-18.1).
///
/// ### Property summary
///
/// | Property | What it says | What it enables |
/// |----------|-------------|-----------------|
/// | **P0** | Closure, commutativity, compatibility, totality, well-typing | Governance: compare, aggregate, rebalance, promote, evict |
/// | **P1** | Bounded below | Proportional sampling; with P5: Fibonacci depth bound |
/// | **P2** | Grounded: `zero() ≤ v` for all `v` (implies P1) | Violation-free insertion |
/// | **P3** | Idempotent ground: `add(zero(), zero()) == zero()` | Violation-free structural nodes after split |
/// | **P4** | Identity: `add(a, zero()) == a` (implies P3) | Ghost eviction fast path; sum-propagation early termination |
/// | **P5** | Associativity | Propagation-free structural rearrangement; with P1: Fibonacci depth bound |
///
/// The Standard configuration requires all of P0–P5. Unsigned built-ins
/// satisfy the addition laws on representable sums. IEEE addition is not
/// exactly associative; its policy carries per-derived-value error radii
/// relative to the currently represented leaves. Checked operation counts
/// and history flags remain companion evidence for supported finite
/// nonnegative assessments. Neither form certifies unknown arithmetic
/// history or a nonfinite real sum. Signed float wrappers admit
/// negative own values but do not inherit nonnegative governance guarantees.
/// Mixed-sign infinite decay may produce NaN stored sums; a copy relation
/// involving such a sum is indeterminate rather than a violation.
///
/// ## Overflow behaviour
///
/// The built-in unsigned impls use `checked_add` / `checked_sub` and
/// **always panic on overflow** — both debug and release builds.
/// This is stricter than native `+` / `-` (which wraps in release)
/// and a deliberate choice: silent wrapping would corrupt the
/// G-Tree's sum invariant (G-I1).  See ADR-M-011 for overflow policy;
/// custom newtype wrappers can opt into saturating or wrapping
/// semantics.
///
/// > **Note (spec divergence — `sub` in core):** The spec
/// > (§IDEA M-8.8) considers subtraction an independent opt-in
/// > capability — the core observation/split/rebalance cycle needs
/// > only `zero` + `add`.  This implementation bundles `sub` into
/// > `Accumulator` for ergonomics: scalar `Node::residual_refinement()`,
/// > reconstruction with hidden operands, and range queries use subtraction,
/// > while graph extraction folds current child sums for refinement.
/// > The fallible hidden-operand path uses `checked_sub`; every built-in type
/// > supports both operations. Custom
/// > types that logically lack subtraction can provide a panicking
/// > stub.
///
/// # Implementations
///
/// Provided for `u8`, `u16`, `u32`, `u64`, `u128`, `f32`, `f64`.
/// Primitive floats select a nonnegative domain and their IEEE policy.
/// Signed wrappers select the same numerical policy with a signed domain.
/// Custom types must choose a sealed consistency policy and a domain,
/// implement nonpanicking checked addition, and keep checked addition in
/// agreement with ordinary addition where it returns a value.
///
/// Signed integer types (`i8`–`i128`) violate **P2** (zero is not
/// their smallest value) and are therefore excluded — see ADR-M-033
/// for the full analysis, and §IDEA M-1.6 for the general property
/// hierarchy.
///
/// # Examples
///
/// A custom accumulator must declare its policy, domain and arithmetic laws:
///
/// ```compile_fail
/// use torrust_mudlark::{Accumulator, Unspecified, ValueDomain};
/// #[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
/// struct Missing(u64);
/// impl Accumulator for Missing {
///     type Addition = Unspecified;
///     type Difference = Unspecified;
///     const DOMAIN: ValueDomain = ValueDomain::NonNegative;
///     fn zero() -> Self { Self(0) }
///     fn add(self, other: Self) -> Self { Self(self.0 + other.0) }
///     fn checked_add(self, other: Self) -> Option<Self> { self.0.checked_add(other.0).map(Self) }
///     fn sub(self, other: Self) -> Self { Self(self.0 - other.0) }
///     fn checked_sub(self, other: Self) -> Option<Self> { self.0.checked_sub(other.0).map(Self) }
/// }
/// ```
///
/// A float carrier without `Eq` cannot select `Exact`:
///
/// ```compile_fail
/// use torrust_mudlark::{Accumulator, Exact, Unspecified, ValueDomain};
/// #[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
/// struct Rounded(f64);
/// impl Accumulator for Rounded {
///     type Addition = Unspecified;
///     type Difference = Unspecified;
///     type Consistency = Exact;
///     const DOMAIN: ValueDomain = ValueDomain::NonNegative;
///     fn zero() -> Self { Self(0.0) }
///     fn add(self, other: Self) -> Self { Self(self.0 + other.0) }
///     fn checked_add(self, other: Self) -> Option<Self> { Some(self.add(other)) }
///     fn sub(self, other: Self) -> Self { Self(self.0 - other.0) }
///     fn checked_sub(self, other: Self) -> Option<Self> { Some(self.sub(other)) }
/// }
/// ```
///
/// Omitting the two law associations is a missing-item error even when the
/// policy and every operation are otherwise valid:
///
/// ```compile_fail,E0046
/// use torrust_mudlark::{Accumulator, Opaque, ValueDomain};
/// #[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
/// struct NoLaws(u8);
/// impl Accumulator for NoLaws {
///     type Consistency = Opaque;
///     const DOMAIN: ValueDomain = ValueDomain::NonNegative;
///     fn zero() -> Self { Self(0) }
///     fn add(self, rhs: Self) -> Self { Self(self.0 + rhs.0) }
///     fn checked_add(self, rhs: Self) -> Option<Self> { self.0.checked_add(rhs.0).map(Self) }
///     fn sub(self, rhs: Self) -> Self { Self(self.0 - rhs.0) }
///     fn checked_sub(self, rhs: Self) -> Option<Self> { self.0.checked_sub(rhs.0).map(Self) }
/// }
/// # fn main() {}
/// ```
///
/// ```
/// use torrust_mudlark::Accumulator;
///
/// fn sum_all<V: Accumulator>(values: &[V]) -> V {
///     values.iter().copied().fold(V::zero(), V::add)
/// }
///
/// assert_eq!(sum_all(&[1u64, 2, 3, 4]), 10);
/// assert_eq!(sum_all::<u64>(&[]), 0);
///
/// // Subtraction for remainder computation.
/// let total = 100u64;
/// let part = 30u64;
/// assert_eq!(total.sub(part), 70);
/// ```
///
/// In context — `Accumulator` is the core bound on every `GvGraph`
/// value type:
///
/// ```
/// # use torrust_mudlark::{CheckedConfig, CreationDepth, GraphOwner, SplitThreshold};
/// # let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
/// // u64 implements all Accumulator sub-traits.
/// let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
/// g.observe(42, 10u64).unwrap();
/// assert_eq!(g.ready().unwrap().total_sum(), 10);
/// ```
///
/// # References
///
/// - [ADR-M-032] — Three-surface visibility model
///
/// [ADR-M-032]: https://github.com/torrust/torrust-index/blob/develop/packages/mudlark/adr/032-three-surface-model.md
pub trait Accumulator: Copy + PartialOrd + Debug + Default + Send + Sync + 'static {
    /// Library policy used to assess stored value relations.
    type Consistency: ConsistencyPolicy<Self>;

    /// Law asserted for represented addition; choose [`Unspecified`] when no
    /// exact-addition assertion is justified. The exact law does not guarantee
    /// that every intermediate of a fallback fold is representable.
    type Addition: AdditionLaw;

    /// Law asserted for represented subtraction; choose [`Unspecified`] when
    /// no exact-difference assertion is justified. A stored replacement needs
    /// this law together with exact addition, and a failed replacement may
    /// require a fresh fold that can itself refuse.
    type Difference: DifferenceLaw;

    /// Admissible sign of stored own values.
    const DOMAIN: ValueDomain;

    /// The additive identity (ground element).
    ///
    /// Under the Standard configuration, this is simultaneously the
    /// minimum value (P2), the identity for `add` (P4), and the
    /// idempotent `add(zero(), zero()) == zero()` (P3).
    fn zero() -> Self;

    /// Same-type addition for internal sum propagation (G-I1).
    ///
    /// Exact Standard values must be commutative (P0) and associative (P5).
    /// IEEE values use their sealed numerical policy for rounded sums.
    #[must_use]
    fn add(self, other: Self) -> Self;

    /// Adds without panicking on arithmetic nonrepresentability.
    ///
    /// A returned value must agree with [`add`](Self::add). An implementor
    /// must return `None` when the result cannot be represented.
    #[must_use]
    fn checked_add(self, other: Self) -> Option<Self>;

    /// Same-type subtraction for refinement and remainder computation.
    ///
    /// Built-in unsigned impls use `checked_sub` and always panic on
    /// underflow.  See the note on [overflow behaviour](Accumulator#overflow-behaviour)
    /// above.
    #[must_use]
    fn sub(self, other: Self) -> Self;

    /// Subtracts without panicking, returning `None` if subtraction is not representable.
    ///
    /// Built-in unsigned types return `None` on underflow. Built-in floats always
    /// return `Some`, including when IEEE arithmetic produces infinity or NaN.
    /// Implementations must agree with `sub` wherever this returns `Some`.
    ///
    /// # Examples
    ///
    /// ```
    /// use torrust_mudlark::Accumulator;
    /// assert_eq!(<u64 as Accumulator>::checked_sub(10, 3), Some(7));
    /// assert_eq!(<u64 as Accumulator>::checked_sub(3, 10), None);
    /// assert!(<f64 as Accumulator>::checked_sub(f64::INFINITY, f64::INFINITY).unwrap().is_nan());
    /// ```
    #[must_use]
    fn checked_sub(self, other: Self) -> Option<Self>;
}

// ── Unsigned integer implementations ────────────────────────────────

macro_rules! impl_accumulator_uint {
    ($($ty:ty),+) => {$(
        impl Accumulator for $ty {
            type Consistency = Exact;
            type Addition = ExactCancellativeAddition;
            type Difference = ExactRepresentedDifference;
            const DOMAIN: ValueDomain = ValueDomain::NonNegative;

            #[inline]
            fn zero() -> Self { 0 }

            #[inline]
            fn add(self, other: Self) -> Self {
                <$ty>::checked_add(self, other).expect("attempt to add with overflow")
            }

            #[inline]
            fn checked_add(self, other: Self) -> Option<Self> {
                <$ty>::checked_add(self, other)
            }

            #[inline]
            fn sub(self, other: Self) -> Self {
                self.checked_sub(other).expect("attempt to subtract with overflow")
            }

            #[inline]
            fn checked_sub(self, other: Self) -> Option<Self> {
                <$ty>::checked_sub(self, other)
            }
        }
    )+};
}

impl_accumulator_uint!(u8, u16, u32, u64, u128);

// ── Floating-point implementations ──────────────────────────────────

impl Accumulator for f32 {
    type Consistency = IeeeF32;
    type Addition = Unspecified;
    type Difference = Unspecified;
    const DOMAIN: ValueDomain = ValueDomain::NonNegative;

    #[inline]
    fn zero() -> Self {
        0.0
    }

    #[inline]
    fn add(self, other: Self) -> Self {
        crate::rounding_count::stage();
        self + other
    }

    #[inline]
    fn checked_add(self, other: Self) -> Option<Self> {
        Some(self + other)
    }

    #[inline]
    fn sub(self, other: Self) -> Self {
        self - other
    }

    #[inline]
    fn checked_sub(self, other: Self) -> Option<Self> {
        Some(self - other)
    }
}

impl Accumulator for f64 {
    type Consistency = IeeeF64;
    type Addition = Unspecified;
    type Difference = Unspecified;
    const DOMAIN: ValueDomain = ValueDomain::NonNegative;

    #[inline]
    fn zero() -> Self {
        0.0
    }

    #[inline]
    fn add(self, other: Self) -> Self {
        crate::rounding_count::stage();
        self + other
    }

    #[inline]
    fn checked_add(self, other: Self) -> Option<Self> {
        Some(self + other)
    }

    #[inline]
    fn sub(self, other: Self) -> Self {
        self - other
    }

    #[inline]
    fn checked_sub(self, other: Self) -> Option<Self> {
        Some(self - other)
    }
}

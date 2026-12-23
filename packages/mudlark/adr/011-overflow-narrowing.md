# ADR-M-011: Overflow and Narrowing Semantics

**Status:** Decided  
**Spec divergence:** Earlier sections preserve implementation and decision context. The selected 2.0 amendment below is implemented; earlier mechanism descriptions are historical.

**Date:** 2026-02-24  
**Updated:** 2026-12-22

**Relates to:** [ADR-M-010](010-observation-generics.md) (Observation
generics — cross-type table), [ADR-M-012](012-g-sum-recomputation.md)
(G-sum recomputation — no subtraction on hot-path),
[ADR-M-023](023-pewei-reconstruction.md) (PEWEI reconstruction — added
`sub` to `Accumulator`),
[ADR-M-024](024-decay-semantics.md) (decay — uses `to_f64`/`from_f64`
directly, not `Observation::scale`)  
**Spec:** §IDEA M-5.3 (accounting — G-I1), §IDEA M-8 (observation flow),
§PEWEI M-10 (reconstruction)  
**API:** [§API M-5.3](../docs/api.md#accumulator) (Accumulator),
[§API M-5.3](../docs/api.md#observationv) (Observation)  
**Surface:** 2 (Film)

## Context

1. **Integer overflow in `Accumulator::{add, sub}`:** What happens
   when `u64 + u64` exceeds `u64::MAX`, or `u64 - u64` underflows?
2. **Cross-type narrowing in `Observation`:** What happens when
   `f64 → u16` produces a value outside `u16`'s range?
3. **Lossy conversion in `Accumulator::from_f64`:** What happens when
   `f64 → u16` produces a fractional or out-of-range value?

## Decision

**The trait defines the operation; the type defines the policy.**

### Overflow

Provided integer `Accumulator` implementations use checked addition and subtraction. Their infallible methods panic on an unrepresentable result in every profile; `checked_add` and `checked_sub` return `None` instead. A caller of a fallible producer can refuse before committing a detectable invalid result. A panic after graph commit begins has the separate degraded-ownership consequence selected for 2.0.

### Narrowing

Provided `Observation` cross-type impls use Rust's `as` cast:
finite in-range fractional results truncate toward zero, and out-of-range
results saturate at the destination type's bounds. The selected 2.0
amendment below states the NaN exception before that cast.

Provided `Accumulator::from_f64` impls likewise use `as`: truncation
toward zero, saturating at type bounds.

### Customization

Users who need different semantics implement the traits on newtype wrappers. The tree calls `Accumulator::{add, checked_add, sub, checked_sub}`, `Proratable::prorate`, `Attenuatable::attenuate`, `Inspectable`'s diagnostic conversion and `Observation::accumulate` at their respective sites. The selected arithmetic properties refine these operations where a stronger promise is needed; the base operation does not silently acquire that property.

| Method | Current use | Policy concern |
| --- | --- | --- |
| `Accumulator::add` / `checked_add` | Observation, G/V folds, absorption and prospective totals | Representability of stored sums |
| `Accumulator::sub` / `checked_sub` | Detached refinement, range and reconstruction differences | Representability of derived differences |
| `Proratable::prorate` | Partial range contributions and reconstruction background | Fractional rounding or intermediate overflow |
| `Attenuatable::attenuate` | Uniform and selective decay of represented own values | Scaling and narrowing |
| `Inspectable::to_f64_approx` / `from_f64` | Diagnostics, explicit synthesis and workload helpers | Projection is not a conservation certificate |
| `Observation::accumulate` | Same-type and cross-type observation | Stored replacement can differ from supplied delta |
| `Weighable::weight` | Proportional sampling | Probability conversion is separate from diagnostics |

## Examples

### Saturating accumulator

```rust
#[derive(Clone, Copy, Eq, PartialEq, PartialOrd, Debug, Default)]
pub struct Saturating<T>(pub T);

impl Accumulator for Saturating<u64> {
    type Consistency = Exact;
    const DOMAIN: ValueDomain = ValueDomain::NonNegative;
    fn zero() -> Self { Saturating(0) }
    fn add(self, other: Self) -> Self {
        Saturating(self.0.saturating_add(other.0))
    }
    fn sub(self, other: Self) -> Self {
        Saturating(self.0.saturating_sub(other.0))
    }
    fn checked_add(self, other: Self) -> Option<Self> { self.0.checked_add(other.0).map(Saturating) }
    fn checked_sub(self, other: Self) -> Option<Self> { self.0.checked_sub(other.0).map(Saturating) }
}

let mut graph: GvGraph<u64, Saturating<u64>, 32> = GvGraph::new(config);
graph.observe(42, Saturating(10));
```

### Wrapping accumulator

Wrapping arithmetic has native modular equality, but ordinary unsigned
ordering is not compatible with modular addition. Selecting `Exact` for
the representation does not supply the Standard governance laws.

```rust
#[derive(Clone, Copy, Eq, PartialEq, PartialOrd, Debug, Default)]
pub struct Wrapping<T>(pub T);

impl Accumulator for Wrapping<u64> {
    type Consistency = Exact;
    const DOMAIN: ValueDomain = ValueDomain::NonNegative;
    fn zero() -> Self { Wrapping(0) }
    fn add(self, other: Self) -> Self {
        Wrapping(self.0.wrapping_add(other.0))
    }
    fn sub(self, other: Self) -> Self {
        Wrapping(self.0.wrapping_sub(other.0))
    }
    fn checked_add(self, other: Self) -> Option<Self> { Some(self.add(other)) }
    fn checked_sub(self, other: Self) -> Option<Self> { Some(self.sub(other)) }
}
```

### Rounding observation

```rust
#[derive(Clone, Copy, Debug)]
pub struct Rounded(pub f64);

impl Observation<u32> for Rounded {
    fn accumulate(current: u32, delta: Self) -> u32 {
        (current as f64 + delta.0).round() as u32
    }
    fn scale(current: u32, factor: Self) -> u32 {
        (current as f64 * factor.0).round() as u32
    }
}

graph.observe(42, Rounded(3.7));  // stores 4, not 3
```

### Clamping observation

```rust
#[derive(Clone, Copy, Debug)]
pub struct Clamped(pub f64);

impl Observation<u16> for Clamped {
    fn accumulate(current: u16, delta: Self) -> u16 {
        (current as f64 + delta.0).clamp(0.0, u16::MAX as f64) as u16
    }
    fn scale(current: u16, factor: Self) -> u16 {
        (current as f64 * factor.0).clamp(0.0, u16::MAX as f64) as u16
    }
}
```

## Consequences

- Default behavior matches Rust conventions — no surprises.
- Customization requires ~12 lines per newtype wrapper (6 methods).
- The tree internals never need to know about overflow/narrowing policy.
- Users can mix policies: `Saturating<u64>` accumulator with `Rounded`
  observations on the same tree.
- `sub` exists on `Accumulator` (added for PEWEI reconstruction,
  [ADR-M-023](023-pewei-reconstruction.md)) but is not on the observe
  hot-path — G-sum propagation uses recomputation from children
  ([ADR-M-012](012-g-sum-recomputation.md)), so custom `add` semantics
  are not undermined by a mismatched `sub`.
- `Observation::scale` is defined in the trait but not called by
  internal machinery — `decay()` uses `Accumulator::to_f64` /
  `Accumulator::from_f64` directly
  ([ADR-M-024](024-decay-semantics.md)). The method exists as a
  contract for custom observation types that need control over
  multiplicative narrowing.

## Selected 2.0 amendment

Built-in integer and floating operation behavior depends on the operation used at each site; overflow, narrowing and saturation are not interchangeable. Detectable refusal before the first graph write leaves the ready owner usable, whereas interruption after commit begins yields degraded ownership.

For float observations on unsigned integer storage, a NaN delta panics before conversion. Other results saturate at the type's bounds, and conversion can round large stored counts even for a zero delta.

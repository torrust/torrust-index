// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Contour overlap provider contracts.
//!
//! - `local_provider_covers_wide_unsigned_ledger` exercises downstream ownership.
//! - `built_in_exact_provider_crosses_ledger_range` exercises signed widening.
//! - `rounded_provider_preserves_entry_values_and_undefined_results` exercises floating conversion.

use torrust_mudlark::{ExactOverlapCarrier, F64Overlap, I128Overlap, RoundedOverlapCarrier, SignedF32, SignedF64};

/// A test-only signed 192-bit carrier. The conservative contour width bound
/// for a `u128` ledger and a `u32` resolution is 161 bits.
#[derive(Clone, Debug, PartialEq, Eq)]
struct WideSigned {
    negative: bool,
    high: u64,
    low: u128,
}

impl WideSigned {
    const fn new(negative: bool, high: u64, low: u128) -> Self {
        Self {
            negative: negative && (high != 0 || low != 0),
            high,
            low,
        }
    }

    fn magnitude_cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.high, self.low).cmp(&(other.high, other.low))
    }

    fn magnitude_add(&self, other: &Self) -> Option<(u64, u128)> {
        let (low, carry) = self.low.overflowing_add(other.low);
        let high = self.high.checked_add(other.high)?.checked_add(u64::from(carry))?;
        Some((high, low))
    }

    fn magnitude_sub(&self, other: &Self) -> Option<(u64, u128)> {
        let (low, borrow) = self.low.overflowing_sub(other.low);
        let high = self.high.checked_sub(other.high)?.checked_sub(u64::from(borrow))?;
        Some((high, low))
    }

    fn checked_add(&self, other: &Self) -> Option<Self> {
        if self.negative == other.negative {
            let (high, low) = self.magnitude_add(other)?;
            return Some(Self::new(self.negative, high, low));
        }
        match self.magnitude_cmp(other) {
            std::cmp::Ordering::Greater | std::cmp::Ordering::Equal => {
                let (high, low) = self.magnitude_sub(other)?;
                Some(Self::new(self.negative, high, low))
            }
            std::cmp::Ordering::Less => {
                let (high, low) = other.magnitude_sub(self)?;
                Some(Self::new(other.negative, high, low))
            }
        }
    }

    fn checked_sub(&self, other: &Self) -> Option<Self> {
        self.checked_add(&Self::new(!other.negative, other.high, other.low))
    }
}

#[derive(Clone, Copy)]
struct WideOverlap;

impl ExactOverlapCarrier<u128> for WideOverlap {
    type Carrier = WideSigned;

    fn zero(&self) -> Self::Carrier {
        WideSigned::new(false, 0, 0)
    }

    fn embed(&self, value: u128) -> Option<Self::Carrier> {
        Some(WideSigned::new(false, 0, value))
    }

    fn checked_add(&self, left: &Self::Carrier, right: &Self::Carrier) -> Option<Self::Carrier> {
        left.checked_add(right)
    }

    fn checked_sub(&self, left: &Self::Carrier, right: &Self::Carrier) -> Option<Self::Carrier> {
        left.checked_sub(right)
    }
}

#[test]
fn local_provider_covers_wide_unsigned_ledger() {
    let provider = WideOverlap;
    let largest = provider.embed(u128::MAX).expect("represented ledger value");
    let doubled = provider.checked_add(&largest, &largest).expect("192-bit capacity");
    assert_eq!(doubled, WideSigned::new(false, 1, u128::MAX - 1));
    let negative = provider.checked_sub(&provider.zero(), &largest).expect("signed difference");
    assert_eq!(negative, WideSigned::new(true, 0, u128::MAX));
}

#[test]
fn built_in_exact_provider_crosses_ledger_range() {
    let provider = I128Overlap;
    let largest = <I128Overlap as ExactOverlapCarrier<u64>>::embed(&provider, u64::MAX).unwrap();
    let doubled = <I128Overlap as ExactOverlapCarrier<u64>>::checked_add(&provider, &largest, &largest).unwrap();
    assert_eq!(doubled, i128::from(u64::MAX) * 2);
    let negative = <I128Overlap as ExactOverlapCarrier<u64>>::checked_sub(&provider, &0, &largest).unwrap();
    assert_eq!(negative, -i128::from(u64::MAX));
}

#[test]
fn rounded_provider_preserves_entry_values_and_undefined_results() {
    let provider = F64Overlap;
    let binary32 = f32::from_bits(0x3f80_0001);
    assert_eq!(
        <F64Overlap as RoundedOverlapCarrier<f32>>::embed(&provider, binary32),
        Some(f64::from(binary32))
    );
    assert_eq!(
        <F64Overlap as RoundedOverlapCarrier<f64>>::embed(&provider, f64::MAX),
        Some(f64::MAX)
    );
    assert_eq!(
        <F64Overlap as RoundedOverlapCarrier<SignedF32>>::embed(&provider, SignedF32(-binary32)),
        Some(-f64::from(binary32))
    );
    assert_eq!(
        <F64Overlap as RoundedOverlapCarrier<SignedF64>>::embed(&provider, SignedF64(-f64::MAX)),
        Some(-f64::MAX)
    );
    let undefined = <F64Overlap as RoundedOverlapCarrier<f64>>::checked_sub(&provider, &f64::INFINITY, &f64::INFINITY)
        .expect("built-in provider returns NaN");
    assert!(undefined.is_nan());
}

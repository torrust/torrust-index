// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! # Test index
//!
//! | Test | Area | Claim |
//! |------|------|-------|
//! | [`unordered_native_threshold_is_refused_without_panic`] (`test:integration:unordered-native-threshold-is-refused-without-panic`) | config | A positive diagnostic projection cannot admit an unordered threshold. |
//! | [`positive_native_threshold_is_accepted`] (`test:integration:positive-native-threshold-is-accepted`) | config | A zero diagnostic projection cannot refuse a positive threshold. |

use std::cmp::Ordering;

use torrust_mudlark::{Accumulator, Attenuatable, Inspectable, Opaque, SplitThreshold, Unspecified, ValueDomain};
use torrust_sentinel::{SentinelConfig, SpectralSentinel};

#[derive(Clone, Copy, Debug, Default)]
struct SplitValue {
    native: f64,
    display: f64,
}

impl PartialEq for SplitValue {
    fn eq(&self, other: &Self) -> bool {
        self.native == other.native
    }
}

impl PartialOrd for SplitValue {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.native.partial_cmp(&other.native)
    }
}

impl Accumulator for SplitValue {
    type Consistency = Opaque;
    type Addition = Unspecified;
    type Difference = Unspecified;
    const DOMAIN: ValueDomain = ValueDomain::NonNegative;

    fn zero() -> Self {
        Self::default()
    }

    fn add(self, other: Self) -> Self {
        Self {
            native: self.native + other.native,
            display: self.display + other.display,
        }
    }

    fn checked_add(self, other: Self) -> Option<Self> {
        Some(self.add(other))
    }

    fn sub(self, other: Self) -> Self {
        Self {
            native: self.native - other.native,
            display: self.display - other.display,
        }
    }

    fn checked_sub(self, other: Self) -> Option<Self> {
        Some(self.sub(other))
    }
}

impl Inspectable for SplitValue {
    fn to_f64_approx(self) -> f64 {
        self.display
    }

    fn from_f64(value: f64) -> Self {
        Self {
            native: value,
            display: value,
        }
    }
}

impl Attenuatable for SplitValue {
    fn attenuate(self, factor: f64) -> Self {
        if self.native == 0.0 || factor == 0.0 {
            return Self::zero();
        }
        Self {
            native: self.native * factor,
            display: self.display * factor,
        }
    }
}

#[test]
/// ´test:integration:unordered-native-threshold-is-refused-without-panic´
fn unordered_native_threshold_is_refused_without_panic() {
    let unordered = SplitValue {
        native: f64::NAN,
        display: 1.0,
    };
    assert!(SplitThreshold::new(unordered).is_err());
    let rejected = SentinelConfig::<SplitValue> {
        split_threshold: unordered,
        ..SentinelConfig::default()
    };
    assert!(
        matches!(
            rejected.validate().unwrap_err().0.as_slice(),
            [torrust_sentinel::ConfigError::SplitThresholdNotPositive(value)]
                if value.to_bits() == 1.0_f64.to_bits()
        ),
        "native unordered threshold must be refused with its diagnostic reading"
    );
    let result = std::panic::catch_unwind(|| SpectralSentinel::<u128, SplitValue, 128>::new(rejected));
    assert!(result.is_ok(), "invalid threshold must return an error, not panic");
    assert!(result.unwrap().is_err(), "invalid threshold must return ConfigErrors");
}

#[test]
/// ´test:integration:positive-native-threshold-is-accepted´
fn positive_native_threshold_is_accepted() {
    let positive = SplitValue {
        native: 0.5,
        display: 0.0,
    };
    assert!(SplitThreshold::new(positive).is_ok());
    let accepted = SentinelConfig::<SplitValue> {
        split_threshold: positive,
        ..SentinelConfig::default()
    };
    assert!(accepted.validate().is_ok(), "native positive threshold must be accepted");
    assert!(SpectralSentinel::<u128, SplitValue, 128>::new(accepted).is_ok());
}

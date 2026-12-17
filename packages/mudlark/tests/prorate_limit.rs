// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Integer proration at the accumulator limit.
//!
//! | Test | Focus |
//! | --- | --- |
//! | `u128_identity_ratio_avoids_product_overflow` | a representable identity needs no wider product |
//! | `u64_identity_ratio_keeps_existing_result` | narrower integer arithmetic stays unchanged |
//! | `unsigned_scale_by_caps_rounded_overshoot` | identity ratios cannot round a wide unsigned value upward |
//! | `unsigned_scale_by_preserves_zero_and_half` | other nonamplifying ratios retain their ordinary results |

use torrust_mudlark::Proratable;

#[test]
fn u128_identity_ratio_avoids_product_overflow() {
    let high_bit = 1u128 << 127;
    assert_eq!(high_bit.prorate(2, 2), high_bit);
    assert_eq!(u128::MAX.prorate(2, 2), u128::MAX);
    assert_eq!(u128::MAX.prorate(1, 2), u128::MAX / 2);
}

#[test]
fn u64_identity_ratio_keeps_existing_result() {
    assert_eq!(u64::MAX.prorate(u64::MAX, u64::MAX), u64::MAX);
}

#[test]
fn unsigned_scale_by_caps_rounded_overshoot() {
    let near_u64_limit = u64::MAX - 1;
    let near_u128_limit = u128::MAX - 1;
    assert_eq!(near_u64_limit.scale_by(1.0), near_u64_limit);
    assert_eq!(near_u128_limit.scale_by(1.0), near_u128_limit);
    let above_exact_float_range = (1u64 << 53) + 3;
    assert_eq!(above_exact_float_range.scale_by(1.0), above_exact_float_range);
}

#[test]
fn unsigned_scale_by_preserves_zero_and_half() {
    let near_u64_limit = u64::MAX - 1;
    let near_u128_limit = u128::MAX - 1;
    assert_eq!(near_u64_limit.scale_by(0.0), 0);
    assert_eq!(near_u128_limit.scale_by(0.0), 0);
    assert!(near_u64_limit.scale_by(0.5) <= near_u64_limit);
    assert!(near_u128_limit.scale_by(0.5) <= near_u128_limit);
    assert_eq!(8u64.scale_by(0.5), 4);
    assert_eq!(8u128.scale_by(0.5), 4);
}

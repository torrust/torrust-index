// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Integer proration at the accumulator limit.
//!
//! | Test | Focus |
//! | --- | --- |
//! | `u128_identity_ratio_avoids_product_overflow` | a representable identity needs no wider product |
//! | `u64_identity_ratio_keeps_existing_result` | narrower integer arithmetic stays unchanged |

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

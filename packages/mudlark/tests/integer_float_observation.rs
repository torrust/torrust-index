// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! # Test index
//!
//! | Test | Focus |
//! |------|-------|
//! | [`nan_f64_refuses_before_write_and_after_prefix`] | NaN refusal on an integer ledger keeps a single call ready and an armed batch degraded. |
//! | [`nan_f32_refuses_before_write_and_after_prefix`] | The same ownership boundary holds for the f32 conversion. |
//! | [`f32_conversion_rounds_large_stored_count`] | A zero delta can round an integer beyond the exact f32 range. |

mod support;

use std::panic::{AssertUnwindSafe, catch_unwind};

fn assert_nan_payload(payload: &(dyn std::any::Any + Send)) {
    let message = payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied());
    assert_eq!(message, Some("NaN observation on an integer accumulator"));
}

#[test]
fn nan_f64_refuses_before_write_and_after_prefix() {
    let mut owner = support::checked_owner::<u64, u64, 8>(100, 3, None);
    owner.observe(42, 10u64).unwrap();
    let refusal = catch_unwind(AssertUnwindSafe(|| owner.observe(42, f64::NAN)));
    assert_nan_payload(refusal.expect_err("NaN must panic").as_ref());
    assert_eq!(support::ready(&owner).total_sum(), 10);

    let batch = catch_unwind(AssertUnwindSafe(|| owner.extend_observations([(42, 1.0f64), (42, f64::NAN)])));
    assert_nan_payload(batch.expect_err("NaN after a committed prefix must panic").as_ref());
    assert!(owner.ready().is_none(), "armed batch must not publish ready storage");
    assert!(owner.degraded().is_some(), "armed batch must retain degraded storage");
}

#[test]
fn nan_f32_refuses_before_write_and_after_prefix() {
    let mut owner = support::checked_owner::<u64, u32, 8>(100, 3, None);
    owner.observe(42, 10u32).unwrap();
    let refusal = catch_unwind(AssertUnwindSafe(|| owner.observe(42, f32::NAN)));
    assert_nan_payload(refusal.expect_err("NaN must panic").as_ref());
    assert_eq!(support::ready(&owner).total_sum(), 10);

    let batch = catch_unwind(AssertUnwindSafe(|| owner.extend_observations([(42, 1.0f32), (42, f32::NAN)])));
    assert_nan_payload(batch.expect_err("NaN after a committed prefix must panic").as_ref());
    assert!(owner.ready().is_none(), "armed batch must not publish ready storage");
    assert!(owner.degraded().is_some(), "armed batch must retain degraded storage");
}

#[test]
fn f32_conversion_rounds_large_stored_count() {
    let mut owner = support::checked_owner::<u64, u32, 8>(u32::MAX, 3, None);
    owner.observe(42, 16_777_217u32).unwrap();
    owner.observe(42, 0.0f32).unwrap();
    assert_eq!(support::ready(&owner).total_sum(), 16_777_216);
}

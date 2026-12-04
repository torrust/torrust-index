// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Endpoint and extent value accessors and endpoint ordering.
//!
//! # Test index
//!
//! | Test | Focus |
//! |------|-------|
//! | [`endpoint_ordering`] | finite and above-maximum boundaries |
//! | [`unordered_finite_endpoints`] | float partial ordering |
//! | [`value_accessors`] | representable values and tags |
//! | [`interval_membership`] | tagged half-open membership |
//! | [`width_projection`] | full-domain numerical projection |

use crate::{Endpoint, Extent};

#[test]
fn endpoint_ordering() {
    assert!(Endpoint::Value(10u8) < Endpoint::Value(20));
    assert!(Endpoint::Value(u8::MAX) < Endpoint::AboveMax);
    assert_eq!(Endpoint::<u8>::AboveMax, Endpoint::AboveMax);
}

#[test]
fn unordered_finite_endpoints() {
    assert_eq!(Endpoint::Value(f64::NAN).partial_cmp(&Endpoint::Value(1.0)), None);
}

#[test]
fn value_accessors() {
    assert_eq!(Endpoint::Value(7u8).value(), Some(7));
    assert_eq!(Endpoint::<u8>::AboveMax.value(), None);
    assert_eq!(Extent::Value(8u8).value(), Some(8));
    assert_eq!(Extent::<u8>::Full.value(), None);
}

#[test]
fn interval_membership() {
    assert!(Endpoint::Value(10u8).contains_from(5, 9));
    assert!(!Endpoint::Value(10u8).contains_from(5, 10));
    assert!(Endpoint::AboveMax.contains_from(u8::MAX, u8::MAX));
    assert!(!Endpoint::Value(1.0).contains_from(0.0, f64::NAN));
}

#[test]
fn width_projection() {
    assert_eq!(Extent::Value(8u8).to_f64(), 8.0);
    assert_eq!(Extent::<u8>::Full.to_f64(), 256.0);
    assert_eq!(Extent::<u128>::Full.to_f64(), 2.0_f64.powi(128));
}

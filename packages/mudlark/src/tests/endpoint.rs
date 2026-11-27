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

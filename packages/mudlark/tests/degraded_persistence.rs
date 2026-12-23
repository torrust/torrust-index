// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Public bounded archive operations for inert degraded ownership.
//!
//! - `degraded_archive_round_trip_retains_records` checks both ownership forms and the cause.
//! - `public_archive_limits_refuse_before_output` checks byte, item and allocation bounds.
//! - `typed_import_refuses_mismatched_storage` checks that stored scalar roles and depth cannot be reinterpreted.
//! - `interrupted_owner_exports_only_degraded_storage` checks observation, contraction, extraction, interruption and retained archive.
//! - `public_decode_refuses_invalid_envelopes` checks declared version, schema, tag and framing errors.
//! - `custom_value_is_refused_before_encoding` checks unsupported carrier dispatch through the public operation.

use torrust_mudlark::{
    Accumulator, CheckedConfig, CodecAllowance, CodecError, CodecLimits, CreationDepth, DegradationCause, DegradedGraph,
    GraphOwner, Opaque, OwnerMutationError, PolicyLimit, RepairFailure, SplitThreshold, Unspecified, ValueDomain,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
struct CustomValue(u64);

impl Accumulator for CustomValue {
    type Consistency = Opaque;
    type Addition = Unspecified;
    type Difference = Unspecified;
    const DOMAIN: ValueDomain = ValueDomain::NonNegative;

    fn zero() -> Self {
        Self(0)
    }

    fn add(self, right: Self) -> Self {
        Self(self.0 + right.0)
    }

    fn checked_add(self, right: Self) -> Option<Self> {
        self.0.checked_add(right.0).map(Self)
    }

    fn sub(self, right: Self) -> Self {
        Self(self.0 - right.0)
    }

    fn checked_sub(self, right: Self) -> Option<Self> {
        self.0.checked_sub(right.0).map(Self)
    }
}

const DEPTH: u32 = 3;

const fn limits() -> CodecLimits {
    CodecLimits::new(1 << 20, 1_000, DEPTH, 1 << 20)
}

fn live() -> DegradedGraph<u64, u64, 8> {
    let checked = CheckedConfig::new(SplitThreshold::new(2).unwrap(), CreationDepth::new(3), None, None).unwrap();
    let mut owner = GraphOwner::<u64, u64, 8>::from_checked(checked);
    owner.observe(16, 5u64).unwrap();
    owner.observe(48, 7u64).unwrap();
    owner.degrade()
}

#[test]
fn degraded_archive_round_trip_retains_records() {
    let degraded = live();
    let bytes = degraded.encode_bytes(limits()).unwrap();
    let imported = DegradedGraph::<u64, u64, 8>::decode_bytes(&bytes, limits()).unwrap();
    assert_eq!(imported.cause(), DegradationCause::Requested);
    let owner = GraphOwner::from_degraded(imported);
    assert!(owner.ready().is_none(), "archive import restored a ready graph");
    let second = owner.degrade().encode_bytes(limits()).unwrap();
    let decoded = DegradedGraph::<u64, u64, 8>::decode_bytes(&second, limits()).unwrap();
    assert_eq!(decoded.cause(), DegradationCause::Requested);
    assert_eq!(bytes, second, "supported records changed on re-encoding");
}

#[test]
fn public_archive_limits_refuse_before_output() {
    let degraded = live();
    let bytes = degraded.encode_bytes(limits()).unwrap();
    for (reduced, allowance) in [
        (
            CodecLimits::new(bytes.len() - 1, 1_000, DEPTH, bytes.len()),
            CodecAllowance::Bytes,
        ),
        (CodecLimits::new(bytes.len(), 0, DEPTH, bytes.len()), CodecAllowance::Items),
        (
            CodecLimits::new(bytes.len(), 1_000, DEPTH, bytes.len() - 1),
            CodecAllowance::Allocation,
        ),
    ] {
        assert_eq!(degraded.encode_bytes(reduced), Err(CodecError::ResourceLimit { allowance }));
        assert!(matches!(
            DegradedGraph::<u64, u64, 8>::decode_bytes(&bytes, reduced),
            Err(CodecError::ResourceLimit { allowance: actual }) if actual == allowance
        ));
    }
    assert!(
        degraded
            .encode_bytes(CodecLimits::new(bytes.len(), 1_000, DEPTH, bytes.len()))
            .is_ok()
    );
    assert!(
        DegradedGraph::<u64, u64, 8>::decode_bytes(&bytes, CodecLimits::new(bytes.len(), 1_000, DEPTH, bytes.len() + 1024))
            .is_ok()
    );
    let too_shallow = CodecLimits::new(bytes.len(), 1_000, DEPTH - 1, bytes.len() + 1024);
    assert_eq!(
        degraded.encode_bytes(too_shallow),
        Err(CodecError::ResourceLimit {
            allowance: CodecAllowance::Nesting,
        }),
        "public encoding accepted insufficient format nesting"
    );
    assert!(matches!(
        DegradedGraph::<u64, u64, 8>::decode_bytes(&bytes, too_shallow),
        Err(CodecError::ResourceLimit {
            allowance: CodecAllowance::Nesting
        })
    ));
}

#[test]
fn typed_import_refuses_mismatched_storage() {
    let bytes = live().encode_bytes(limits()).unwrap();
    let before_copy = CodecLimits::new(bytes.len(), 0, DEPTH, bytes.len());
    assert!(
        matches!(
            DegradedGraph::<u32, u64, 8>::decode_bytes(&bytes, before_copy),
            Err(CodecError::IncompatibleType)
        ),
        "incompatible archive type was checked after validating or retaining section bytes"
    );
    assert!(matches!(
        DegradedGraph::<u32, u64, 8>::decode_bytes(&bytes, limits()),
        Err(CodecError::IncompatibleType)
    ));
    assert!(matches!(
        DegradedGraph::<u64, u32, 8>::decode_bytes(&bytes, limits()),
        Err(CodecError::IncompatibleType)
    ));
    assert!(matches!(
        DegradedGraph::<u64, u64, 4>::decode_bytes(&bytes, limits()),
        Err(CodecError::IncompatibleType)
    ));
}

#[test]
fn interrupted_owner_exports_only_degraded_storage() {
    let checked = CheckedConfig::new(SplitThreshold::new(2).unwrap(), CreationDepth::new(3), None, None).unwrap();
    let mut owner = GraphOwner::<f64, u64, 8>::from_checked(checked);
    owner.observe(1.0, 5u64).expect("first observation completes");
    let contraction = owner
        .set_policy_limit(Some(PolicyLimit::new(1).expect("positive target")))
        .expect("current-terminal contraction completes");
    assert!(contraction.removed > 0, "policy contraction removed no terminal");
    assert_eq!(owner.ready().expect("ready after contraction").node_count(), 1);
    let image = owner.ready().expect("ready after contraction").extract();
    assert_eq!(image.total_energy(), 5, "extraction lost the observed value");
    assert_eq!(
        owner.extend_observations([(1.0, 5u64), (f64::NAN, 1u64)]),
        Err(OwnerMutationError::Interrupted(RepairFailure::Validation {
            operation: "observe()",
            reason: "coordinate is NaN",
        })),
        "a committed bulk prefix must interrupt the owner",
    );
    assert!(owner.ready().is_none(), "interrupted mutation restored ready access");
    let degraded = owner.degrade();
    assert_eq!(degraded.cause(), DegradationCause::Interrupted);
    let bytes = degraded
        .encode_bytes(limits())
        .expect("interrupted retained storage must encode");
    assert_eq!(bytes[13], 2, "interrupted cause was not encoded");
    let imported = DegradedGraph::<f64, u64, 8>::decode_bytes(&bytes, limits()).unwrap();
    assert_eq!(imported.cause(), DegradationCause::Interrupted);
    assert!(GraphOwner::from_degraded(imported).ready().is_none());
}

#[test]
fn public_decode_refuses_invalid_envelopes() {
    let bytes = live().encode_bytes(limits()).unwrap();
    for (offset, replacement, expected) in [
        (0, 0, CodecError::MalformedEnvelope),
        (8, 0, CodecError::UnsupportedVersion),
        (8, 2, CodecError::UnsupportedVersion),
        (10, 0, CodecError::UnsupportedSchema),
        (10, 2, CodecError::UnsupportedSchema),
        (12, 0, CodecError::MalformedTag),
        (13, 0, CodecError::MalformedTag),
        (13, 3, CodecError::MalformedTag),
        (14, 0, CodecError::MalformedTag),
        (14, 2, CodecError::MalformedTag),
        (15, 255, CodecError::UnsupportedEncoding),
        (16, 10, CodecError::UnsupportedEncoding),
        (21, 2, CodecError::MalformedTag),
        (22, 0, CodecError::MalformedTag),
        (23, 9, CodecError::MalformedEnvelope),
        (24, 0, CodecError::MalformedTag),
    ] {
        let mut malformed = bytes.clone();
        malformed[offset] = replacement;
        assert!(
            matches!(
                DegradedGraph::<u64, u64, 8>::decode_bytes(&malformed, limits()),
                Err(error) if error == expected
            ),
            "public decode accepted or misclassified offset {offset}"
        );
    }
    assert!(
        matches!(
            DegradedGraph::<u64, u64, 8>::decode_bytes(&bytes[..24], limits()),
            Err(CodecError::Truncated)
        ),
        "public decode accepted declared sections without their frames"
    );
    let mut overlong = bytes.clone();
    overlong[25..33].copy_from_slice(&u64::MAX.to_le_bytes());
    assert!(
        matches!(
            DegradedGraph::<u64, u64, 8>::decode_bytes(&overlong, limits()),
            Err(CodecError::LengthOverflow)
        ),
        "public decode accepted an overflowing section length"
    );
    let mut truncated = bytes;
    truncated.pop();
    assert!(matches!(
        DegradedGraph::<u64, u64, 8>::decode_bytes(&truncated, limits()),
        Err(CodecError::SectionLength)
    ));
}

#[test]
fn custom_value_is_refused_before_encoding() {
    let checked = CheckedConfig::new(
        SplitThreshold::new(CustomValue(2)).unwrap(),
        CreationDepth::new(3),
        None,
        None,
    )
    .unwrap();
    let degraded = GraphOwner::<u64, CustomValue, 8>::from_checked(checked).degrade();
    assert_eq!(degraded.encode_bytes(limits()), Err(CodecError::UnsupportedEncoding));
    assert_eq!(degraded.cause(), DegradationCause::Requested);
}

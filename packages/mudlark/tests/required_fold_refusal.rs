// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Required production folds through the public mutation owner.
//!
//! - `public_observation_refuses_unrepresented_v_fold` checks the declared
//!   panic and degraded ownership after a V fold cannot represent its result.

use std::panic::{AssertUnwindSafe, catch_unwind};

use torrust_mudlark::{
    Accumulator, CheckedConfig, CreationDepth, Exact, ExactCancellativeAddition, ExactRepresentedDifference, GraphOwner,
    Inspectable, Observation, OwnerMutationError, SplitThreshold, ValueDomain,
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, PartialOrd)]
struct Sparse(u8);

const fn represented(value: u8) -> bool {
    value <= 20 && value != 6
}

impl Accumulator for Sparse {
    type Consistency = Exact;
    type Addition = ExactCancellativeAddition;
    type Difference = ExactRepresentedDifference;
    const DOMAIN: ValueDomain = ValueDomain::NonNegative;

    fn zero() -> Self {
        Self(0)
    }

    fn add(self, right: Self) -> Self {
        self.checked_add(right).expect("test sum is represented")
    }

    fn checked_add(self, right: Self) -> Option<Self> {
        self.0.checked_add(right.0).filter(|value| represented(*value)).map(Self)
    }

    fn sub(self, right: Self) -> Self {
        self.checked_sub(right).expect("test difference is represented")
    }

    fn checked_sub(self, right: Self) -> Option<Self> {
        self.0.checked_sub(right.0).filter(|value| represented(*value)).map(Self)
    }
}

impl Inspectable for Sparse {
    fn to_f64_approx(self) -> f64 {
        f64::from(self.0)
    }

    fn from_f64(value: f64) -> Self {
        (0..=20)
            .filter(|candidate| represented(*candidate))
            .find(|candidate| f64::from(*candidate).to_bits() == value.to_bits())
            .map(Self)
            .expect("test value has a sparse representation")
    }
}

#[derive(Clone, Copy, Debug)]
struct Replace(Sparse);

impl Observation<Sparse> for Replace {
    fn accumulate(_current: Sparse, replacement: Self) -> Sparse {
        replacement.0
    }
}

#[test]
fn public_observation_refuses_unrepresented_v_fold() {
    let config = CheckedConfig::<u64, Sparse, 8>::new(
        SplitThreshold::new(Sparse(3)).expect("positive threshold"),
        CreationDepth::new(4),
        None,
        None,
    )
    .expect("valid configuration");
    let mut owner = GraphOwner::from_checked(config);
    for (cell, value) in [
        (1, 3),
        (1, 3),
        (42, 1),
        (10, 4),
        (1, 1),
        (230, 4),
        (100, 3),
        (42, 1),
        (230, 5),
    ] {
        owner
            .observe(cell, Replace(Sparse(value)))
            .expect("setup observation must complete");
    }
    assert!(owner.ready().is_some(), "setup remains ready before the required fold");

    let panic = catch_unwind(AssertUnwindSafe(|| owner.observe(100, Replace(Sparse(2)))))
        .expect_err("unrepresented required V fold must panic");
    assert_eq!(
        panic.downcast_ref::<String>().map(String::as_str),
        Some("graph repair refused: required V fold is not representable")
    );
    assert!(
        owner.ready().is_none(),
        "a fold failure after arming cannot publish readiness"
    );
    assert!(
        owner.degraded().is_some(),
        "an unfinished public observation retains degraded ownership"
    );
    assert_eq!(owner.observe(1, Replace(Sparse(1))), Err(OwnerMutationError::AlreadyDegraded));
}

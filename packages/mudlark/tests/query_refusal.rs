// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Required query-fold refusal through public read methods.
//!
//! - `partial_range_refuses_unrepresentable_addition` keeps graph ownership usable.
//! - `contour_basis_refuses_unrepresentable_addition` reaches the distinct basis fold.

use std::any::Any;

use num_traits::ToPrimitive;
use torrust_mudlark::{
    Accumulator, BasisEdge, Endpoint, ExactCancellativeAddition, ExactRepresentedDifference, GraphOwner, Inspectable, Opaque,
    Proratable, ValueDomain,
};

/// A lawful exact signed carrier whose represented range is `[-8, 8]`.
/// A query can select a value outside that range while graph aggregates fit.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
struct Bounded(i16);

impl Accumulator for Bounded {
    type Consistency = Opaque;
    type Addition = ExactCancellativeAddition;
    type Difference = ExactRepresentedDifference;
    const DOMAIN: ValueDomain = ValueDomain::Signed;

    fn zero() -> Self {
        Self(0)
    }

    fn add(self, right: Self) -> Self {
        self.checked_add(right).expect("represented graph addition")
    }

    fn checked_add(self, right: Self) -> Option<Self> {
        self.0.checked_add(right.0).filter(|value| (-8..=8).contains(value)).map(Self)
    }

    fn sub(self, right: Self) -> Self {
        self.checked_sub(right).expect("represented graph subtraction")
    }

    fn checked_sub(self, right: Self) -> Option<Self> {
        self.0.checked_sub(right.0).filter(|value| (-8..=8).contains(value)).map(Self)
    }
}

impl Proratable for Bounded {
    fn prorate(self, portion: u64, total: u64) -> Self {
        if total == 0 {
            return Self::zero();
        }
        self.scale_by(portion.to_f64().expect("portion converts") / total.to_f64().expect("total converts"))
    }

    fn scale_by(self, ratio: f64) -> Self {
        Self((f64::from(self.0) * ratio).trunc().clamp(-8.0, 8.0).to_i16().unwrap_or(0))
    }
}

impl Inspectable for Bounded {
    fn to_f64_approx(self) -> f64 {
        f64::from(self.0)
    }

    fn from_f64(value: f64) -> Self {
        Self(value.trunc().clamp(-8.0, 8.0).to_i16().unwrap_or(0))
    }
}

mod support;

fn graph_with_observations(observations: &[(u64, i16)]) -> GraphOwner<u64, Bounded, 8> {
    let mut graph = support::checked_owner::<u64, Bounded, 8>(Bounded(1), 5, None);
    for &(coordinate, value) in observations {
        graph.observe(coordinate, Bounded(value)).expect("observation succeeds");
    }
    graph
}

fn panic_message(payload: &(dyn Any + Send)) -> String {
    if let Some(message) = payload.downcast_ref::<String>() {
        return message.clone();
    }
    payload.downcast_ref::<&str>().expect("string panic payload").to_string()
}

#[test]
fn partial_range_refuses_unrepresentable_addition() {
    let mut graph = graph_with_observations(&[(80, 2), (64, -4), (144, 2), (160, -1), (128, 4), (96, 2), (176, -1), (208, 4)]);
    assert_eq!(support::ready(&graph).total_sum(), Bounded(8));
    let before = support::ready(&graph).total_sum();
    let failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| support::ready(&graph).range_sum(96..256)))
        .expect_err("selected query sum exceeds the represented range");
    assert_eq!(panic_message(failure.as_ref()), "range_sum(): unrepresentable query addition");
    assert_eq!(support::ready(&graph).total_sum(), before);
    graph.observe(0, Bounded(0)).expect("zero observation succeeds");
    assert_eq!(support::ready(&graph).range_sum(..), before);
}

#[test]
fn contour_basis_refuses_unrepresentable_addition() {
    let mut graph = graph_with_observations(&[(48, 2), (144, 2), (64, 4), (192, -1), (192, -3), (32, 3), (224, -3), (160, 3)]);
    assert_eq!(support::ready(&graph).total_sum(), Bounded(7));
    let plateaus = support::ready(&graph).plateaus();
    let start = BasisEdge(Endpoint::Value(0));
    let end = BasisEdge(Endpoint::Value(192));
    assert_eq!(
        plateaus.range(start..end).map(|(_, plateau)| plateau.sum).collect::<Vec<_>>(),
        vec![Bounded(3), Bounded(0), Bounded(3)]
    );
    let plateau_fold = plateaus
        .range(start..end)
        .try_fold(Bounded::zero(), |total, (_, plateau)| total.checked_add(plateau.sum));
    assert_eq!(plateau_fold, Some(Bounded(6)), "plateau fold must not mask the basis refusal");
    drop(plateaus);
    let before = support::ready(&graph).total_sum();
    let failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        support::ready(&graph).contour_range(start, end)
    }))
    .expect_err("basis sum exceeds the represented range");
    assert_eq!(
        panic_message(failure.as_ref()),
        "contour_range(): unrepresentable basis addition"
    );
    assert_eq!(support::ready(&graph).total_sum(), before);
    graph.observe(0, Bounded(0)).expect("zero observation succeeds");
    assert_eq!(support::ready(&graph).range_sum(..), before);
}

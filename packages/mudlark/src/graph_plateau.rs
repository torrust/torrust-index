// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Plateau tracking `impl GvGraph` methods.
//!
//! This module contains all `dynamic-contour-tracking` feature code
//! and the non-feature `build_plateaus` fallback.  Separated from
//! `graph.rs` per ADR-M-030 Phase B to isolate the ~1,000 lines of
//! plateau bookkeeping from the core struct definition.
//!
//! All methods are `impl GvGraph<C, V, N>` — Rust resolves them
//! identically to methods defined in `graph.rs`.

type PlateauBasisEntry<C, V> = (BasisEdge<C>, u32, C, Endpoint<C>, V);
type PlateauReference<C, V> = (
    BTreeMap<BasisEdge<C>, Plateau<C, V>>,
    std::collections::BTreeSet<BasisEdge<C>>,
);
#[cfg(feature = "dynamic-contour-tracking")]
type TrackedBasisEntry<C, V> = (GSlotPointer, BasisEdge<C>, u32, C, Endpoint<C>, V);

#[cfg(feature = "dynamic-contour-tracking")]
pub struct AbsorptionPlateauSnapshot<C: Coordinate> {
    key: BasisEdge<C>,
    members: Vec<(GSlotPointer, u64)>,
    center_bits: u64,
    multiplicity: usize,
    finite: bool,
}

/// Prior plateau expressions captured before an observation changes a G value.
#[cfg(feature = "dynamic-contour-tracking")]
type PriorObservationBasis<V> = (crate::traits::consistency::Tracked<V>, Vec<(GSlotPointer, V)>);
#[cfg(feature = "dynamic-contour-tracking")]
pub struct ObservationPlateauSnapshot<C: Coordinate, V: Accumulator> {
    prior: BTreeMap<BasisEdge<C>, PriorObservationBasis<V>>,
}

use std::borrow::Cow;
use std::collections::BTreeMap;

use crate::Endpoint;
use crate::graph::{GvGraph, uniform_contour_depth_of};
use crate::handle::GSlotPointer;
#[cfg(feature = "dynamic-contour-tracking")]
use crate::plateau::PlateauBasis;
use crate::plateau::{BasisEdge, Plateau};
#[cfg(feature = "dynamic-contour-tracking")]
use crate::traits::consistency::RadiusMap;
#[cfg(feature = "dynamic-contour-tracking")]
use crate::traits::consistency::radius_permit;
use crate::traits::{Accumulator, Coordinate, Inspectable};

#[cfg(all(test, feature = "dynamic-contour-tracking"))]
thread_local! {
    static CONSISTENCY_FAULT: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
    static AFFECTED_PATH_VISITS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static ABSORPTION_TRANSLATIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static OBSERVATION_REPLACEMENTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static OBSERVATION_REFOLDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static BASIS_REFOLD_VISITS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(all(test, debug_assertions, feature = "dynamic-contour-tracking"))]
enum MirrorCapture {
    Idle,
    Armed,
    Captured(crate::invariants::InvariantReport),
}

#[cfg(all(test, debug_assertions, feature = "dynamic-contour-tracking"))]
thread_local! {
    static MIRROR_REPORT_CAPTURE: std::cell::RefCell<MirrorCapture> = const { std::cell::RefCell::new(MirrorCapture::Idle) };
}

#[cfg(all(test, feature = "dynamic-contour-tracking"))]
pub fn take_observation_paths() -> (usize, usize) {
    (
        OBSERVATION_REPLACEMENTS.with(|count| count.replace(0)),
        OBSERVATION_REFOLDS.with(|count| count.replace(0)),
    )
}

#[cfg(all(test, feature = "dynamic-contour-tracking"))]
pub fn take_basis_refold_visits() -> usize {
    BASIS_REFOLD_VISITS.with(|visits| visits.replace(0))
}

#[cfg(all(test, feature = "dynamic-contour-tracking"))]
pub fn take_affected_path_visits() -> usize {
    AFFECTED_PATH_VISITS.with(|visits| visits.replace(0))
}

#[cfg(all(test, feature = "dynamic-contour-tracking"))]
pub fn take_absorption_translations() -> usize {
    ABSORPTION_TRANSLATIONS.with(|count| count.replace(0))
}

#[cfg(all(test, debug_assertions, feature = "dynamic-contour-tracking"))]
pub fn inject_consistency_fault(site: u8) {
    CONSISTENCY_FAULT.with(|fault| fault.set(site));
}

#[cfg(all(test, feature = "dynamic-contour-tracking"))]
fn take_consistency_fault(site: u8) -> bool {
    CONSISTENCY_FAULT.with(|fault| {
        if fault.get() == site {
            fault.set(0);
            true
        } else {
            false
        }
    })
}

/// Corrupt a temporary normalization map without exposing a production write path.
#[cfg(all(test, debug_assertions, feature = "dynamic-contour-tracking"))]
fn set_temporary_plateau_center_for_test<C: Coordinate, V: Accumulator>(
    plateaus: &mut std::collections::BTreeMap<BasisEdge<C>, Plateau<C, V>>,
    key: BasisEdge<C>,
    sum: V,
) {
    plateaus.get_mut(&key).expect("assigned plateau").sum = sum;
}

impl<C: Coordinate, V: Accumulator + Inspectable, const N: u32> GvGraph<C, V, N> {
    // ── Plateau accessor ────────────────────────────────────────

    /// Return a maintained plateau sum with its evidence.
    ///
    /// # Panics
    ///
    /// Panics if the key does not name a maintained plateau.
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) fn plateau_sum_pair(&self, key: BasisEdge<C>) -> crate::traits::consistency::Tracked<V> {
        crate::traits::consistency::Tracked::from_plateau_maps(&self.plateaus, &self.plateau_radii, key)
    }

    /// Find plateau keys whose basis may contain a changed G-path contribution.
    ///
    /// Call before and after a structural transfer: the old and new basis
    /// memberships may name different keys, and either set can require a fold.
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) fn affected_plateau_keys_on_path(&self, start: GSlotPointer) -> std::collections::BTreeSet<BasisEdge<C>> {
        let mut keys = std::collections::BTreeSet::new();
        let mut cursor = Some(start);
        while let Some(id) = cursor {
            #[cfg(test)]
            AFFECTED_PATH_VISITS.with(|visits| visits.set(visits.get() + 1));
            if let Some(key) = self.plateau_basis.plateau_key(id) {
                keys.insert(key);
            }
            cursor = self.gnodes.get(id.index()).parent;
        }
        keys
    }

    /// Capture old memberships before absorption changes G sums or basis keys.
    ///
    /// Only IEEE callers use this representation: their finite binary32 and
    /// binary64 centers survive the diagnostic f64 projection bit for bit.
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) fn snapshot_absorption_plateaus(&self, start: GSlotPointer) -> Vec<AbsorptionPlateauSnapshot<C>> {
        let mut multiplicities = BTreeMap::new();
        let mut cursor = Some(start);
        while let Some(id) = cursor {
            #[cfg(test)]
            AFFECTED_PATH_VISITS.with(|visits| visits.set(visits.get() + 1));
            if let Some(key) = self.plateau_basis.plateau_key(id) {
                *multiplicities.entry(key).or_insert(0usize) += 1;
            }
            cursor = self.gnodes.get(id.index()).parent;
        }
        multiplicities
            .into_iter()
            .map(|(key, multiplicity)| {
                let center = self.plateaus[&key].sum.to_f64_approx();
                let mut finite = center.is_finite();
                let members = self
                    .plateau_basis
                    .basis_elements(&key)
                    .iter()
                    .map(|&id| {
                        let value = self.gnodes.get(id.index()).sum_value().to_f64_approx();
                        finite &= value.is_finite();
                        (id, value.to_bits())
                    })
                    .collect();
                AbsorptionPlateauSnapshot {
                    key,
                    members,
                    center_bits: center.to_bits(),
                    multiplicity,
                    finite,
                }
            })
            .collect()
    }

    /// Rebuild changed basis expressions and translate only unchanged ones.
    ///
    /// Membership and scalar-bit equality are checked against the captured
    /// old path. A newly placed key, a nonfinite operand, or an expression
    /// that cannot be shown unchanged takes the complete current fold.
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) fn reconcile_absorption_plateaus(
        &mut self,
        prior: Vec<AbsorptionPlateauSnapshot<C>>,
        start: GSlotPointer,
        old_own: V,
        child: crate::traits::consistency::Tracked<V>,
        new_own: V,
    ) {
        let mut old: BTreeMap<_, _> = prior.into_iter().map(|snapshot| (snapshot.key, snapshot)).collect();
        let mut keys: std::collections::BTreeSet<_> = old.keys().copied().collect();
        keys.extend(self.affected_plateau_keys_on_path(start));
        for key in keys {
            if !self.plateaus.contains_key(&key) {
                continue;
            }
            let Some(snapshot) = old.remove(&key) else {
                self.recompute_plateau(&key);
                continue;
            };
            let center = self.plateaus[&key].sum.to_f64_approx();
            let members: Vec<_> = self
                .plateau_basis
                .basis_elements(&key)
                .iter()
                .map(|&id| {
                    let value = self.gnodes.get(id.index()).sum_value().to_f64_approx();
                    (id, value)
                })
                .collect();
            let unchanged = snapshot.finite
                && center.is_finite()
                && center.to_bits() == snapshot.center_bits
                && members.iter().all(|(_, value)| value.is_finite())
                && members.len() == snapshot.members.len()
                && members
                    .iter()
                    .zip(&snapshot.members)
                    .all(|((id, value), (old_id, old_bits))| id == old_id && value.to_bits() == *old_bits);
            if unchanged {
                #[cfg(test)]
                ABSORPTION_TRANSLATIONS.with(|count| count.set(count.get() + 1));
                let mut pair = self.plateau_sum_pair(key);
                for _ in 0..snapshot.multiplicity {
                    pair = pair.after_absorption(old_own, child, new_own);
                }
                self.update_plateau_sum_pair(key, |_, _| pair);
            } else {
                self.recompute_plateau(&key);
            }
        }
    }

    /// Alter only one maintained scalar in an independent corruption fixture.
    #[cfg(all(test, feature = "dynamic-contour-tracking"))]
    pub(crate) fn set_plateau_center_for_test(&mut self, key: BasisEdge<C>, sum: V) {
        self.plateaus.get_mut(&key).expect("maintained plateau").sum = sum;
    }

    /// Remove one evidence key to exercise the independent mirror check.
    #[cfg(all(test, feature = "dynamic-contour-tracking"))]
    pub(crate) fn remove_plateau_radius_for_test(&mut self, key: BasisEdge<C>) {
        self.plateau_radii.remove_radius(radius_permit(), &key);
    }

    /// Check that every maintained value key has one evidence key.
    #[cfg(all(test, feature = "dynamic-contour-tracking"))]
    pub(crate) fn plateau_evidence_keys_match_for_test(&self) -> bool {
        self.plateau_radii
            .radius_len(radius_permit())
            .is_none_or(|len| len == self.plateaus.len())
            && self
                .plateaus
                .keys()
                .all(|key| self.plateau_radii.contains_radius(radius_permit(), key))
    }

    /// Install synthetic plateau values with unavailable evidence at the same keys.
    #[cfg(all(test, feature = "dynamic-contour-tracking"))]
    pub(crate) fn replace_plateau_values_for_test(&mut self, plateaus: std::collections::BTreeMap<BasisEdge<C>, Plateau<C, V>>) {
        let mut radii: <<V as Accumulator>::Consistency as crate::traits::consistency::private::SealedPolicy<V>>::PlateauRadii<
            C,
        > = RadiusMap::empty(radius_permit());
        for &key in plateaus.keys() {
            radii.put_radius(radius_permit(), key, crate::traits::consistency::unavailable_radius::<V>());
        }
        self.replace_plateau_maps(plateaus, radii);
    }

    /// Clear a synthetic mirror and its evidence before rebuilding it.
    #[cfg(all(test, feature = "dynamic-contour-tracking"))]
    pub(crate) fn clear_plateaus_for_test(&mut self) {
        self.replace_plateau_maps(std::collections::BTreeMap::new(), RadiusMap::empty(radius_permit()));
    }

    /// Apply a maintained plateau update while its value and evidence are held together.
    #[cfg(feature = "dynamic-contour-tracking")]
    fn update_plateau_sum_pair(
        &mut self,
        key: BasisEdge<C>,
        update: impl FnOnce(&mut Plateau<C, V>, crate::traits::consistency::Tracked<V>) -> crate::traits::consistency::Tracked<V>,
    ) {
        if self.plateaus.contains_key(&key) {
            let current = self.plateau_sum_pair(key);
            let plateau = self.plateaus.get_mut(&key).expect("maintained plateau");
            let (sum, radius) = update(plateau, current).parts();
            plateau.sum = sum;
            self.plateau_radii.put_radius(radius_permit(), key, radius);
        }
    }

    /// Insert a maintained plateau with its value and evidence.
    #[cfg(feature = "dynamic-contour-tracking")]
    fn insert_plateau_pair(
        &mut self,
        key: BasisEdge<C>,
        mut plateau: Plateau<C, V>,
        value: crate::traits::consistency::Tracked<V>,
    ) {
        let (sum, radius) = value.parts();
        plateau.sum = sum;
        self.plateaus.insert(key, plateau);
        self.plateau_radii.put_radius(radius_permit(), key, radius);
    }

    /// Insert a placeholder without changing evidence before its immediate refold.
    #[cfg(feature = "dynamic-contour-tracking")]
    fn insert_plateau_placeholder(&mut self, key: BasisEdge<C>, plateau: Plateau<C, V>) {
        self.plateaus.insert(key, plateau);
    }

    /// Replace the maintained plateau values and their evidence as one owner operation.
    #[cfg(feature = "dynamic-contour-tracking")]
    fn replace_plateau_maps(
        &mut self,
        plateaus: std::collections::BTreeMap<BasisEdge<C>, Plateau<C, V>>,
        radii: <<V as Accumulator>::Consistency as crate::traits::consistency::private::SealedPolicy<V>>::PlateauRadii<C>,
    ) {
        debug_assert!(plateaus.keys().all(|key| radii.contains_radius(radius_permit(), key)));
        debug_assert!(radii.radius_len(radius_permit()).is_none_or(|len| len == plateaus.len()));
        self.plateaus = plateaus;
        self.plateau_radii = radii;
    }

    /// Remove a maintained plateau and its evidence.
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) fn remove_plateau_pair(&mut self, key: BasisEdge<C>) {
        self.plateaus.remove(&key);
        self.plateau_radii.remove_radius(radius_permit(), &key);
    }

    /// The plateau mirror of the G-Tree bottom contour.
    ///
    /// Keys are `BasisEdge<C>` (P-I1) and tile the domain `[0, 2^N)`.
    /// Standard `BTreeMap` queries work directly on the returned map:
    ///
    /// - **Floor-key:** `plateaus.range(..=BasisEdge(x)).next_back()`
    /// - **Range:** `plateaus.range(BasisEdge(a)..BasisEdge(b))`
    /// - **Count:** `plateaus.len()`
    ///
    /// With `dynamic-contour-tracking` (default): O(1) borrow of the
    /// actively-maintained mirror when the consistency check is inactive.
    /// Debug builds, and release builds with DEBUG tracing enabled, rebuild
    /// the reference for that check before returning the borrow.
    ///
    /// Without `dynamic-contour-tracking`: O(G) on-demand build from
    /// the current G-tree state. Caller owns the returned map.
    ///
    /// # Panics
    ///
    /// Without `dynamic-contour-tracking`, panics if a required on-demand
    /// plateau fold has an unrepresentable intermediate. With tracking, the
    /// diagnostic mirror check reports an unavailable reference as indeterminate.
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
    /// # use torrust_mudlark::{CheckedConfig, GvGraph, BasisEdge};
    /// # let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
    /// # let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
    /// // Fresh graph has exactly one plateau covering the full domain.
    /// let p = g.ready().unwrap().plateaus();
    /// assert_eq!(p.len(), 1);
    ///
    /// // After enough observations the contour refines.
    /// for i in 0..10 {
    ///     g.observe(i * 25, 10u64).unwrap();
    /// }
    /// let p = g.ready().unwrap().plateaus();
    /// assert!(p.len() >= 1);
    ///
    /// // Floor-key lookup: find the plateau containing coordinate 42.
    /// let hit = p.range(..=BasisEdge(torrust_mudlark::Endpoint::Value(42u64))).next_back();
    /// assert!(hit.is_some());
    /// ```
    #[must_use]
    #[allow(clippy::missing_const_for_fn)] // Cow::Borrowed is not const-compatible
    pub fn plateaus(&self) -> Cow<'_, BTreeMap<BasisEdge<C>, Plateau<C, V>>> {
        #[cfg(feature = "dynamic-contour-tracking")]
        {
            self.debug_assert_plateau_mirror_consistency("plateaus()");
            Cow::Borrowed(&self.plateaus)
        }
        #[cfg(not(feature = "dynamic-contour-tracking"))]
        {
            Cow::Owned(self.build_plateaus())
        }
    }

    // ── Mirror consistency check ────────────────────────────────

    /// Assert that the dynamically-maintained plateau mirror matches
    /// a freshly-built version from the G-tree state.
    ///
    /// Compiled with `dynamic-contour-tracking`; runs when debug assertions are enabled or the subscriber enables DEBUG for Mudlark.
    /// The `label` argument is included in any panic message to help
    /// identify which mutation path caused divergence.
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) fn debug_assert_plateau_mirror_consistency(&self, label: &str) {
        let pause = crate::rounding_count::Pause::new();
        // Always run in debug builds (cargo test); optionally in
        // release when a tracing subscriber is active at DEBUG.
        if !cfg!(debug_assertions) && !tracing::enabled!(tracing::Level::DEBUG) {
            return;
        }

        let (rebuilt, unavailable) = self.build_plateau_reference();
        let (rebuilt_radii, radius_error) =
            if <V::Consistency as crate::traits::consistency::private::SealedPolicy<V>>::needs_restoration_scan(
                crate::traits::consistency::policy_permit(),
            ) {
                match self.build_plateau_radii() {
                    Ok(radii) => (Some(radii), None),
                    Err(reason) => (None, Some(reason)),
                }
            } else {
                (None, None)
            };
        let detached_stages = pause.stages().unwrap_or(u64::MAX);
        let mut report = crate::invariants::InvariantReport::default();
        if self.plateaus.keys().ne(rebuilt.keys()) {
            report.violations.push("C13: plateau keys differ".to_string());
        }
        for (&key, dynamic) in &self.plateaus {
            if let Some(static_plateau) = rebuilt.get(&key) {
                if dynamic.basis_edge != static_plateau.basis_edge
                    || dynamic.start != static_plateau.start
                    || dynamic.end != static_plateau.end
                    || dynamic.depth != static_plateau.depth
                {
                    report.violations.push(format!("C13: plateau geometry differs at {key:?}"));
                }
                if unavailable.contains(&key) || radius_error.is_some() {
                    report.assessments.push(crate::invariants::ConsistencyFinding {
                        site: "C13",
                        context: format!("independent plateau rebuild at {key:?}"),
                        outcome: crate::invariants::ConsistencyOutcome::Indeterminate(
                            radius_error.unwrap_or("checked addition is not representable").to_string(),
                        ),
                    });
                    continue;
                }
                let static_pair = rebuilt_radii
                    .as_ref()
                    .and_then(|radii| radii.get(&key).copied())
                    .filter(|pair| pair.parts().0 == static_plateau.sum)
                    .unwrap_or_else(|| crate::traits::consistency::Tracked::uncertified_plateau(static_plateau));
                crate::invariants::assess_tracked(
                    "C13",
                    self.plateau_sum_pair(key),
                    static_pair,
                    &self.consistency_evidence,
                    detached_stages,
                    crate::traits::consistency::RelationKind::Plateau,
                    &mut report,
                );
            }
        }
        if !report.violations.is_empty() {
            self.log_plateau_divergence(label, &rebuilt);
        }
        #[cfg(all(test, debug_assertions))]
        MIRROR_REPORT_CAPTURE.with(|slot| {
            let mut slot = slot.borrow_mut();
            if matches!(*slot, MirrorCapture::Armed) {
                *slot = MirrorCapture::Captured(report.clone());
            }
        });
        crate::invariants::emit_mutation_report(&report, label);
    }

    #[cfg(all(test, debug_assertions, feature = "dynamic-contour-tracking"))]
    pub(crate) fn inspect_plateau_mirror_for_test(&self) -> crate::invariants::InvariantReport {
        MIRROR_REPORT_CAPTURE.with(|slot| *slot.borrow_mut() = MirrorCapture::Armed);
        self.debug_assert_plateau_mirror_consistency("inspected mirror");
        MIRROR_REPORT_CAPTURE.with(|slot| {
            let captured = std::mem::replace(&mut *slot.borrow_mut(), MirrorCapture::Idle);
            match captured {
                MirrorCapture::Captured(report) => report,
                MirrorCapture::Idle | MirrorCapture::Armed => panic!("mirror report was not captured"),
            }
        })
    }

    #[cfg(feature = "dynamic-contour-tracking")]
    fn log_plateau_divergence(&self, label: &str, rebuilt: &BTreeMap<BasisEdge<C>, Plateau<C, V>>) {
        let dyn_keys: std::collections::BTreeSet<_> = self.plateaus.keys().collect();
        let stat_keys: std::collections::BTreeSet<_> = rebuilt.keys().collect();
        let only_dynamic: Vec<_> = dyn_keys.difference(&stat_keys).collect();
        let only_static: Vec<_> = stat_keys.difference(&dyn_keys).collect();
        let both: Vec<_> = dyn_keys.intersection(&stat_keys).collect();
        let differing: Vec<_> = both.iter().filter(|&&k| self.plateaus.get(k) != rebuilt.get(k)).collect();

        tracing::error!(
            label,
            only_dynamic = ?only_dynamic,
            only_static = ?only_static,
            differing = ?differing,
            "PLATEAU DIVERGENCE DETECTED",
        );

        for &&key in &only_dynamic {
            let p = &self.plateaus[key];
            let basis = self.plateau_basis.basis_elements(key);
            tracing::error!(
                key = ?key,
                depth = p.depth,
                start = ?p.start,
                end = ?p.end,
                sum = ?p.sum,
                basis = ?basis.iter().map(|g| g.index()).collect::<Vec<_>>(),
                "DYNAMIC-ONLY plateau",
            );
            for &gid in basis {
                if self.gnodes.is_occupied(gid.index()) {
                    let g = self.gnodes.get(gid.index());
                    tracing::error!(
                        gid = gid.index(),
                        state = ?g.state(),
                        lo = ?g.lo,
                        hi = ?g.end(N),
                        sum = ?g.sum_value(),
                        "  basis element",
                    );
                }
            }
        }

        for &&key in &only_static {
            let p = &rebuilt[key];
            tracing::error!(
                key = ?key,
                depth = p.depth,
                start = ?p.start,
                end = ?p.end,
                sum = ?p.sum,
                "STATIC-ONLY plateau",
            );
        }

        for &&&key in &differing {
            self.log_differing_plateau(*key, rebuilt);
        }

        tracing::error!(dump = %crate::invariants::dump_gtree::<C, V, N>(self), "G-TREE DUMP");
    }

    #[cfg(feature = "dynamic-contour-tracking")]
    fn build_plateau_radii(&self) -> Result<BTreeMap<BasisEdge<C>, crate::traits::consistency::Tracked<V>>, &'static str> {
        use crate::gnode::GState;
        use crate::plateau::basis_edge_of;

        let mut basis = Vec::new();
        let mut stack = vec![self.g_root];
        while let Some(gid) = stack.pop() {
            let g = self.gnodes.get(gid.index());
            let tracked = g.sum_pair();
            match g.state() {
                GState::Terminal => basis.push((BasisEdge(Endpoint::Value(g.lo)), g.depth, tracked)),
                GState::SemiInternal => {
                    basis.push((basis_edge_of(g, N), g.depth, tracked));
                    stack.extend([g.left, g.right].into_iter().flatten());
                }
                GState::Internal => {
                    if let Some(depth) = uniform_contour_depth_of(&self.gnodes, gid) {
                        basis.push((basis_edge_of(g, N), depth, tracked));
                    } else {
                        stack.extend([g.left, g.right].into_iter().flatten());
                    }
                }
            }
        }
        basis.sort_by_key(|entry| entry.0);

        let mut radii: BTreeMap<BasisEdge<C>, (u32, crate::traits::consistency::Tracked<V>)> = BTreeMap::new();
        for (key, depth, tracked) in basis {
            if let Some((_, (last_depth, total))) = radii.iter_mut().next_back()
                && *last_depth == depth
            {
                if total.parts().0.checked_add(tracked.parts().0).is_none() {
                    return Err("checked addition is not representable");
                }
                *total = total.add(tracked);
            } else {
                radii.insert(key, (depth, tracked));
            }
        }
        Ok(radii.into_iter().map(|(key, (_, tracked))| (key, tracked)).collect())
    }

    #[cfg(feature = "dynamic-contour-tracking")]
    fn log_differing_plateau(&self, key: BasisEdge<C>, rebuilt: &BTreeMap<BasisEdge<C>, Plateau<C, V>>) {
        let dyn_p = &self.plateaus[&key];
        let stat_p = &rebuilt[&key];
        let basis = self.plateau_basis.basis_elements(&key);
        tracing::error!(
            key = ?key,
            dyn_depth = dyn_p.depth,
            dyn_start = ?dyn_p.start,
            dyn_end = ?dyn_p.end,
            dyn_sum = ?dyn_p.sum,
            stat_depth = stat_p.depth,
            stat_start = ?stat_p.start,
            stat_end = ?stat_p.end,
            stat_sum = ?stat_p.sum,
            basis = ?basis.iter().map(|g| g.index()).collect::<Vec<_>>(),
            "DIFFERS",
        );
        for &gid in basis {
            if self.gnodes.is_occupied(gid.index()) {
                let g = self.gnodes.get(gid.index());
                let ud = uniform_contour_depth_of(&self.gnodes, gid);
                tracing::error!(
                    gid = gid.index(),
                    state = ?g.state(),
                    lo = ?g.lo,
                    hi = ?g.end(N),
                    sum = ?g.sum_value(),
                    uniform_depth = ?ud,
                    "  basis element",
                );
            }
        }
    }

    // ── Build plateaus (unconditional) ──────────────────────────

    /// Build the plateau contour from the current G-tree state.
    ///
    /// Produces an identical `BTreeMap` to the actively-maintained
    /// mirror by finding the **deterministic basis** for each plateau
    /// per §IDEA M-5.6.1:
    ///
    /// 1. **Terminal** nodes are basis elements of their plateau.
    /// 2. **Semi-internal** nodes are *always* basis elements; their
    ///    child subtree also contributes its own basis elements.
    /// 3. **One-level balanced internals** — internal nodes whose
    ///    both children are terminals at the same depth — are single
    ///    basis elements (matching `plateau_after_bootstrap_split`).
    ///    Deeper balanced subtrees are decomposed into their one-level
    ///    balanced children.
    ///
    /// After collecting basis elements, a left-to-right merge pass
    /// fuses adjacent same-depth entries — matching the semantics of
    /// `place_basis_element`.
    ///
    /// Cost: O(G + B log B) where G = total G-nodes, B = basis size.
    ///
    /// # Panics
    ///
    /// Panics if an `Internal` G-node is missing a child pointer or a required
    /// plateau fold has an unrepresentable intermediate.
    #[doc(hidden)]
    #[must_use]
    pub fn build_plateaus(&self) -> BTreeMap<BasisEdge<C>, Plateau<C, V>> {
        self.try_build_plateaus()
            .expect("build_plateaus: required plateau fold is not representable")
    }

    fn try_build_plateaus(&self) -> Result<BTreeMap<BasisEdge<C>, Plateau<C, V>>, &'static str> {
        let (rebuilt, unavailable) = self.build_plateau_reference();
        if unavailable.is_empty() {
            Ok(rebuilt)
        } else {
            Err("checked addition is not representable")
        }
    }

    fn build_plateau_reference(&self) -> PlateauReference<C, V> {
        use crate::gnode::GState;
        use crate::plateau::basis_edge_of;

        // 1. DFS collecting basis elements.
        //    One-level balanced internals (both children terminals at
        //    the same depth) are used as single basis elements.
        //    All other internals are recursed through.
        let mut basis: Vec<PlateauBasisEntry<C, V>> = Vec::new();
        let mut stack = vec![self.g_root];
        while let Some(gid) = stack.pop() {
            let g = self.gnodes.get(gid.index());
            match g.state() {
                GState::Terminal => {
                    let depth = g.depth;
                    basis.push((BasisEdge(Endpoint::Value(g.lo)), depth, g.lo, g.end(N), g.sum_value()));
                }
                GState::SemiInternal => {
                    // Semi-internal is always a basis element.
                    let depth = g.depth;
                    basis.push((basis_edge_of(g, N), depth, g.lo, g.end(N), g.sum_value()));
                    // Recurse into child subtree for its own basis elements.
                    if let Some(left) = g.left {
                        stack.push(left);
                    }
                    if let Some(right) = g.right {
                        stack.push(right);
                    }
                }
                GState::Internal => {
                    // Uniform-depth subtree: all leaves at the same
                    // depth → single basis element (P-I2 minimal).
                    // This matches consolidate_all_basis behaviour
                    // which merges multi-level balanced subtrees.
                    if let Some(ud) = uniform_contour_depth_of(&self.gnodes, gid) {
                        basis.push((basis_edge_of(g, N), ud, g.lo, g.end(N), g.sum_value()));
                    } else {
                        // Non-uniform: decompose into children.
                        if let Some(left) = g.left {
                            stack.push(left);
                        }
                        if let Some(right) = g.right {
                            stack.push(right);
                        }
                    }
                }
            }
        }

        // 2. Sort by basis edge (left-to-right spatial order).
        basis.sort_by_key(|a| a.0);

        Self::merge_plateau_entries(basis)
    }

    /// Merge a sorted reference basis without assuming its intermediate sums
    /// are represented. The caller treats an unavailable reference as
    /// indeterminate or declares a required build failure.
    pub(crate) fn merge_plateau_entries(basis: Vec<PlateauBasisEntry<C, V>>) -> PlateauReference<C, V> {
        let mut result: BTreeMap<BasisEdge<C>, Plateau<C, V>> = BTreeMap::new();
        let mut unavailable = std::collections::BTreeSet::new();
        for (be, depth, lo, hi, sum) in basis {
            let merged = if let Some((&key, prev)) = result.iter_mut().next_back() {
                if prev.depth == depth {
                    if hi.total_cmp(&prev.end) == std::cmp::Ordering::Greater {
                        prev.end = hi;
                    }
                    if lo.total_cmp(&prev.start) == std::cmp::Ordering::Less {
                        prev.start = lo;
                    }
                    // Insert probes whether this key was already unavailable.
                    // A represented fold removes the temporary marker.
                    if unavailable.insert(key)
                        && let Some(total) = prev.sum.checked_add(sum)
                    {
                        prev.sum = total;
                        unavailable.remove(&key);
                    }
                    true
                } else {
                    false
                }
            } else {
                false
            };
            if !merged {
                result.insert(
                    be,
                    Plateau {
                        basis_edge: be,
                        start: lo,
                        end: hi,
                        depth,
                        sum,
                    },
                );
            }
        }

        (result, unavailable)
    }

    // ── Basis accessors ─────────────────────────────────────────

    /// Crate-internal access to the plateau basis bookkeeping.
    #[cfg(feature = "dynamic-contour-tracking")]
    #[must_use]
    #[inline]
    pub(crate) const fn plateau_basis(&self) -> &PlateauBasis<C> {
        &self.plateau_basis
    }

    /// Diagnostic: for each plateau, return the `BasisEdge` key and
    /// the list of `(GSlotPointer_index, lo, hi, state, g_depth)` tuples
    /// for its basis elements.
    ///
    /// This exposes `pub(crate)` basis bookkeeping for integration
    /// tests that need to diagnose plateau invariant violations.
    #[doc(hidden)]
    #[cfg(feature = "dynamic-contour-tracking")]
    #[must_use]
    #[allow(clippy::type_complexity)]
    pub fn debug_plateau_basis(&self) -> Vec<(BasisEdge<C>, Vec<(usize, C, Endpoint<C>, &'static str, u32)>)> {
        let mut result = Vec::new();
        for &key in self.plateaus.keys() {
            let elements = self.plateau_basis.basis_elements(&key);
            let infos: Vec<_> = elements
                .iter()
                .map(|&gid| {
                    let g = self.gnodes.get(gid.index());
                    let state_str = match g.state() {
                        crate::gnode::GState::Terminal => "Terminal",
                        crate::gnode::GState::Internal => "Internal",
                        crate::gnode::GState::SemiInternal => "SemiInternal",
                    };
                    let g_depth = g.depth;
                    (gid.index(), g.lo, g.end(N), state_str, g_depth)
                })
                .collect();
            result.push((key, infos));
        }
        result
    }

    // ── Recompute + placement ───────────────────────────────────

    /// Recompute `start`, `end`, `sum`, `depth` for a plateau from
    /// its current basis elements.
    ///
    /// Called after basis-membership changes. Does NOT re-key the
    /// `BTreeMap` entry — the caller must handle key changes.
    ///
    /// No-op if the plateau has no basis elements (caller should
    /// remove the `BTreeMap` entry instead).
    ///
    /// # Panics
    ///
    /// Panics if a required current-basis fold has an unrepresentable
    /// intermediate. This function publishes no value or evidence for this
    /// key on that path; an armed mutation retains its interrupted state.
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) fn recompute_plateau(&mut self, key: &BasisEdge<C>) {
        let elements = self.plateau_basis.basis_elements(key);
        if elements.is_empty() {
            return;
        }

        let first = *elements.iter().next().unwrap();
        let mut min_lo = self.gnodes.get(first.index()).lo;
        let mut max_hi = self.gnodes.get(first.index()).end(N);
        let mut tracked: crate::traits::consistency::Tracked<V> = crate::traits::consistency::Tracked::zero();
        let mut depth = 0u32;

        for &gid in elements {
            #[cfg(test)]
            BASIS_REFOLD_VISITS.with(|visits| visits.set(visits.get() + 1));
            let g = self.gnodes.get(gid.index());
            if g.lo.total_cmp(&min_lo) == std::cmp::Ordering::Less {
                min_lo = g.lo;
            }
            if g.end(N).total_cmp(&max_hi) == std::cmp::Ordering::Greater {
                max_hi = g.end(N);
            }
            let contribution = g.sum_pair();
            assert!(
                tracked.parts().0.checked_add(contribution.parts().0).is_some(),
                "recompute_plateau: required current-basis fold is not representable"
            );
            // Retain the tracked operation after the representability check:
            // it records the rounding stage and carries both input radii.
            tracked = tracked.add(contribution);

            // Depth: contour depth contributed by this basis element.
            // Terminal / Semi-internal: own depth.
            // Internal (balanced): actual uniform contour depth of
            //   the subtree — may be deeper than own_depth + 1 after
            //   consolidation merges multi-level balanced subtrees.
            let d = match g.state() {
                crate::gnode::GState::Terminal | crate::gnode::GState::SemiInternal => g.depth,
                crate::gnode::GState::Internal => uniform_contour_depth_of(&self.gnodes, gid).unwrap_or_else(|| g.depth + 1),
            };
            depth = depth.max(d);
        }

        self.update_plateau_sum_pair(*key, |p, _| {
            p.start = min_lo;
            p.end = max_hi;
            p.depth = depth;
            tracked
        });
    }

    /// Place a G-node as a new basis element into the correct
    /// plateau, merging with same-depth neighbours when possible.
    ///
    /// | Left match | Right match | Action                          |
    /// |:---:|:---:|:---|
    /// | ✓ | ✓ | Merge element + right into left   |
    /// | ✓ | ✗ | Insert into left, recompute       |
    /// | ✗ | ✓ | Re-key right to our key, merge    |
    /// | ✗ | ✗ | Create a brand-new plateau        |
    ///
    /// Called by split / evict plateau maintenance (Step 2).
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) fn place_basis_element(&mut self, gnode: GSlotPointer, depth: u32) {
        use crate::plateau::{BasisEdge, Plateau, basis_edge_of};

        let g = self.gnodes.get(gnode.index());
        let key = basis_edge_of(g, N);
        let lo = g.lo;
        let hi = g.end(N);
        let sum = g.sum_value();
        let sum_pair = g.sum_pair();

        // Left neighbour at the same depth AND spatially adjacent.
        // Adjacent means: left_plateau.end >= our lo (they touch or overlap).
        // Also ensure no intervening plateau key exists between the
        // left plateau's key and ours — an intervening plateau at a
        // different depth (e.g. a SemiInternal's child) means the
        // merge would skip over it, producing a plateau that
        // `build_plateaus`'s strict sorted sweep would never create.
        let left_key = self
            .plateaus
            .range(..key)
            .next_back()
            .filter(|(_, p)| p.depth == depth && p.end.total_cmp(&Endpoint::Value(lo)) != std::cmp::Ordering::Less)
            .map(|(&k, _)| k)
            .filter(|lk| {
                // Check for intervening plateaus between lk and key.
                self.plateaus
                    .range((std::ops::Bound::Excluded(*lk), std::ops::Bound::Excluded(key)))
                    .next()
                    .is_none()
            });

        // Right neighbour at the same depth AND spatially adjacent.
        // Adjacent means: right_plateau.start <= our hi (they touch or overlap).
        // Same intervening-plateau guard as above.
        let right_key = self
            .plateaus
            .range(BasisEdge(hi)..)
            .next()
            .filter(|(_, p)| p.depth == depth && Endpoint::Value(p.start).total_cmp(&hi) != std::cmp::Ordering::Greater)
            .map(|(&k, _)| k)
            .filter(|rk| {
                // Check for intervening plateaus between key and rk.
                self.plateaus
                    .range((std::ops::Bound::Excluded(key), std::ops::Bound::Excluded(*rk)))
                    .next()
                    .is_none()
            });

        match (left_key, right_key) {
            (Some(lk), Some(rk)) => {
                // Merge: element joins left, right absorbed into left.
                self.plateau_basis.insert(lk, gnode);
                let rights: Vec<_> = self.plateau_basis.basis_elements(&rk).iter().copied().collect();
                for rid in rights {
                    self.plateau_basis.remove(rid);
                    self.plateau_basis.insert(lk, rid);
                }
                self.remove_plateau_pair(rk);
                self.recompute_plateau(&lk);
                tracing::trace!(gnode = gnode.index(), ?lk, ?rk, "place_basis_element: merge-both");
            }
            (Some(lk), None) => {
                self.plateau_basis.insert(lk, gnode);
                self.recompute_plateau(&lk);
                tracing::trace!(gnode = gnode.index(), ?lk, "place_basis_element: insert-left");
            }
            (None, Some(rk)) => {
                // Our element is left of the right neighbour → re-key.
                let rights: Vec<_> = self.plateau_basis.basis_elements(&rk).iter().copied().collect();
                for rid in rights {
                    self.plateau_basis.remove(rid);
                    self.plateau_basis.insert(key, rid);
                }
                self.plateau_basis.insert(key, gnode);
                self.remove_plateau_pair(rk);
                self.insert_plateau_placeholder(
                    key,
                    Plateau {
                        basis_edge: key,
                        start: lo,
                        end: Endpoint::Value(lo), // recomputed below
                        depth,
                        sum,
                    },
                );
                self.recompute_plateau(&key);
                tracing::trace!(gnode = gnode.index(), ?rk, "place_basis_element: rekey-right");
            }
            (None, None) => {
                self.plateau_basis.insert(key, gnode);
                if self.plateaus.contains_key(&key) {
                    // A plateau already exists at this key but at a
                    // different depth (the left/right neighbour checks
                    // skipped it because of the depth mismatch).
                    // Join the existing plateau and recompute.
                    self.recompute_plateau(&key);
                } else {
                    self.insert_plateau_pair(
                        key,
                        Plateau {
                            basis_edge: key,
                            start: lo,
                            end: hi,
                            depth,
                            sum,
                        },
                        sum_pair,
                    );
                }
                tracing::trace!(gnode = gnode.index(), "place_basis_element: new-plateau");
            }
        }

        // Consolidate: if gnode's tree-structural sibling is also a
        // basis element of the same plateau, merge both into the
        // parent — maintaining the minimal basis (§IDEA M-5.6.1 rule 2).
        self.consolidate_basis_up(gnode);

        // If the placed node is semi-internal, it may violate P-I4
        // (thatch one-hop).  Queue it for the drain in repair_p_i4.
        // (consolidation never removes semi-internals, so this is safe.)
        if self.gnodes.get(gnode.index()).state() == crate::gnode::GState::SemiInternal {
            let final_key = self.plateau_basis.plateau_key(gnode).expect("just placed");
            self.pending_p_i4.push((gnode, final_key));
        }
    }

    /// Collect `(GSlotPointer, u32)` pairs for a subtree's basis elements
    /// without placing them.  Read-only counterpart to
    /// `place_subtree_basis_elements`.
    ///
    /// # `SemiInternal` non-recursion
    ///
    /// For `SemiInternal` nodes this emits the SI itself but does
    /// **not** recurse into its child.  This is correct by
    /// construction: the SI at depth *d* and its child at depth
    /// *d + 1* always land in **different** plateaus (the merge
    /// rule only fuses adjacent same-depth entries).  In every
    /// production call-site the SI's child is already an
    /// independent basis element in another plateau, so recursing
    /// would double-count it and trigger a
    /// `PlateauBasis::insert` panic.
    ///
    /// Four structural invariants guarantee the child is always
    /// independently tracked:
    ///
    /// 1. `uniform_contour_depth_of` returns `None` for any
    ///    subtree containing an SI, so no ancestor can mask the
    ///    child as part of a uniform basis element.
    /// 2. `consolidate_basis_up` explicitly breaks at SI children,
    ///    preventing bottom-up consolidation from absorbing them.
    /// 3. The depth-difference invariant (child = parent + 1)
    ///    means the two are never merge-eligible.
    /// 4. `normalize_plateaus` (called at the end of every
    ///    `observe`) rebuilds from scratch with a `seen` set,
    ///    correcting any transient inconsistency.
    ///
    /// ADR-M-031 Phase 1a: enables callers to collect elements, sort by
    /// `BasisEdge`, and place left-to-right via `place_sorted`.
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) fn collect_subtree_basis_elements(&self, gid: GSlotPointer, out: &mut Vec<(GSlotPointer, u32)>) {
        use crate::gnode::GState;
        let g = self.gnodes.get(gid.index());
        match g.state() {
            GState::Terminal | GState::SemiInternal => {
                let depth = g.depth;
                out.push((gid, depth));
            }
            GState::Internal => {
                if let Some(ud) = uniform_contour_depth_of(&self.gnodes, gid) {
                    out.push((gid, ud));
                } else {
                    if let Some(l) = g.left {
                        self.collect_subtree_basis_elements(l, out);
                    }
                    if let Some(r) = g.right {
                        self.collect_subtree_basis_elements(r, out);
                    }
                }
            }
        }
    }

    /// Sort collected `(GSlotPointer, u32)` pairs by `BasisEdge` and place
    /// left-to-right.  With sorted placement the existing
    /// left-neighbour merge in `place_basis_element` is sufficient to
    /// produce the correct partition — no post-hoc normalize is needed.
    ///
    /// ADR-M-031 Phase 1b.
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) fn place_sorted(&mut self, elements: &mut [(GSlotPointer, u32)]) {
        use crate::plateau::basis_edge_of;
        elements.sort_by(|a, b| {
            let a_key = basis_edge_of(self.gnodes.get(a.0.index()), N);
            let b_key = basis_edge_of(self.gnodes.get(b.0.index()), N);
            a_key.cmp(&b_key)
        });
        for &(gid, depth) in elements.iter() {
            self.place_basis_element(gid, depth);
        }
    }

    /// Recursively place a subtree's basis elements.
    ///
    /// For Terminal/SemiInternal nodes, places them directly.
    /// For Internal nodes, checks if the subtree is uniform:
    /// - If uniform: places the node as a single basis element.
    /// - If non-uniform: recursively decomposes into children.
    ///
    /// This matches the logic in `build_plateaus()` and ensures
    /// Internal nodes with non-uniform subtrees are properly split.
    ///
    /// Note: after ADR-M-031, all callers use `collect_subtree_basis_elements`
    /// + `place_sorted` instead. Retained for potential future use.
    #[cfg(feature = "dynamic-contour-tracking")]
    #[allow(dead_code)]
    pub(crate) fn place_subtree_basis_elements(&mut self, gid: GSlotPointer) {
        use crate::gnode::GState;

        let g = self.gnodes.get(gid.index());
        match g.state() {
            GState::Terminal | GState::SemiInternal => {
                let depth = g.depth;
                self.place_basis_element(gid, depth);
            }
            GState::Internal => {
                // Check if subtree is uniform
                if let Some(ud) = uniform_contour_depth_of(&self.gnodes, gid) {
                    // Uniform subtree: place as single basis element
                    self.place_basis_element(gid, ud);
                } else {
                    // Non-uniform: decompose into children
                    let (left, right) = {
                        let g = self.gnodes.get(gid.index());
                        (g.left, g.right)
                    };
                    if let Some(l) = left {
                        self.place_subtree_basis_elements(l);
                    }
                    if let Some(r) = right {
                        self.place_subtree_basis_elements(r);
                    }
                }
            }
        }
    }

    /// No-op stub when plateau tracking is compiled out.
    #[cfg(not(feature = "dynamic-contour-tracking"))]
    #[inline(always)]
    #[allow(dead_code, clippy::unused_self, clippy::needless_pass_by_ref_mut)]
    pub(crate) const fn place_subtree_basis_elements(&mut self, _gid: GSlotPointer) {}

    // ── Consolidation + normalization ───────────────────────────

    /// Walk up from `gid`, consolidating pairs of sibling basis
    /// elements into their parent when the parent's entire subtree
    /// has uniform contour depth.
    ///
    /// This maintains the **minimal** basis per §IDEA M-5.6.1 rule 2:
    /// "No ancestor of R also satisfies condition 1 for P."
    ///
    /// The consolidation is safe because we verify
    /// `uniform_contour_depth_of(parent)` before merging.  Two
    /// children can be in the same plateau (via `own_depth + 1`)
    /// *without* the parent's full subtree being uniform — e.g. when
    /// a child is Internal with deeper descendants that feed other
    /// plateaus.  The uniform check catches this.
    #[cfg(feature = "dynamic-contour-tracking")]
    #[allow(clippy::too_many_lines)]
    fn consolidate_basis_up(&mut self, mut gid: GSlotPointer) {
        use crate::gnode::GState;

        loop {
            let Some(parent_id) = self.gnodes.get(gid.index()).parent else {
                tracing::trace!(from = gid.index(), "consolidate_basis_up: stop — no parent");
                break;
            };
            if self.gnodes.get(parent_id.index()).state() != GState::Internal {
                tracing::trace!(
                    from = gid.index(),
                    parent = parent_id.index(),
                    parent_state = ?self.gnodes.get(parent_id.index()).state(),
                    "consolidate_basis_up: stop — parent not Internal",
                );
                break;
            }
            let (left, right) = {
                let pg = self.gnodes.get(parent_id.index());
                match (pg.left, pg.right) {
                    (Some(l), Some(r)) => (l, r),
                    _ => break,
                }
            };

            // Semi-internals break uniformity — cannot consolidate.
            if self.gnodes.get(left.index()).state() == GState::SemiInternal
                || self.gnodes.get(right.index()).state() == GState::SemiInternal
            {
                tracing::trace!(
                    from = gid.index(),
                    parent = parent_id.index(),
                    "consolidate_basis_up: stop — semi-internal child"
                );
                break;
            }

            // Both children must be basis elements in the same plateau.
            let Some(left_key) = self.plateau_basis.plateau_key(left) else {
                tracing::trace!(
                    from = gid.index(),
                    parent = parent_id.index(),
                    left = left.index(),
                    "consolidate_basis_up: stop — left not in basis"
                );
                break;
            };
            let Some(right_key) = self.plateau_basis.plateau_key(right) else {
                tracing::trace!(
                    from = gid.index(),
                    parent = parent_id.index(),
                    right = right.index(),
                    "consolidate_basis_up: stop — right not in basis"
                );
                break;
            };
            if left_key != right_key {
                tracing::trace!(
                    from = gid.index(),
                    parent = parent_id.index(),
                    ?left_key,
                    ?right_key,
                    "consolidate_basis_up: stop — children in different plateaus"
                );
                break;
            }

            // Guard: parent's subtree must actually be uniform depth.
            let Some(uniform_depth) = uniform_contour_depth_of(&self.gnodes, parent_id) else {
                tracing::trace!(
                    from = gid.index(),
                    parent = parent_id.index(),
                    "consolidate_basis_up: stop — parent subtree not uniform"
                );
                break;
            };

            // Extra sanity: the uniform depth must match the plateau.
            let Some(p) = self.plateaus.get(&left_key) else { break };
            if p.depth != uniform_depth {
                tracing::trace!(
                    from = gid.index(),
                    parent = parent_id.index(),
                    plateau_depth = p.depth,
                    uniform_depth,
                    "consolidate_basis_up: stop — depth mismatch"
                );
                break;
            }

            // Consolidate: replace both children with the parent.
            tracing::debug!(
                left = left.index(),
                right = right.index(),
                parent = parent_id.index(),
                ?left_key,
                uniform_depth,
                "consolidate_basis_up: MERGING siblings into parent",
            );
            let key = left_key;
            self.plateau_basis.remove(left);
            self.plateau_basis.remove(right);
            self.plateau_basis.insert(key, parent_id);
            self.recompute_plateau(&key);

            gid = parent_id;
        }
    }

    /// Assess a collected key's sum against the sweep sum.
    #[cfg(all(feature = "dynamic-contour-tracking", debug_assertions))]
    pub(crate) fn normalization_key_report(
        &self,
        values: &[crate::traits::consistency::Tracked<V>],
        sweep: crate::traits::consistency::Tracked<V>,
    ) -> crate::invariants::InvariantReport {
        let mut report = crate::invariants::InvariantReport::default();
        crate::invariants::assess_tracked_fold(
            "C08",
            values.iter().copied(),
            sweep,
            &self.consistency_evidence,
            crate::traits::consistency::RelationKind::Plateau,
            &mut report,
        );
        report
    }

    /// Rebuild `self.plateaus` and `self.plateau_basis` key assignments
    /// from the existing basis elements, merging adjacent equal-depth runs.
    /// The dirty flag makes a clean call O(1) (ADR-M-031).
    #[cfg(feature = "dynamic-contour-tracking")]
    #[allow(clippy::too_many_lines)]
    pub(crate) fn normalize_plateaus(&mut self) {
        use crate::gnode::GState;
        use crate::plateau::{BasisEdge, Plateau, basis_edge_of};

        // ADR-M-031 Phase 4: early return when not dirty.
        if !self.plateaus_dirty {
            return;
        }
        self.plateaus_dirty = false;

        let _span = tracing::debug_span!("normalize_plateaus").entered();

        // ── Step 1: DFS collection ──────────────────────────────
        //    Internal nodes with non-uniform contour depth are
        //    decomposed into their descendant terminals / balanced
        //    internals (mirroring build_plateaus's DFS logic).
        //
        //    A `seen` set prevents double-collection when a
        //    SemiInternal's DFS recurses into a node that is also
        //    a top-level old basis element.
        let mut elems: Vec<TrackedBasisEntry<C, V>> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let basis_ids: Vec<GSlotPointer> = self.plateau_basis.back_map().keys().copied().collect();
        for gid in basis_ids {
            let mut stack = vec![gid];
            while let Some(nid) = stack.pop() {
                if !seen.insert(nid) {
                    continue; // already collected by an ancestor's DFS
                }
                let g = self.gnodes.get(nid.index());
                match g.state() {
                    GState::Terminal => {
                        let depth = g.depth;
                        elems.push((nid, basis_edge_of(g, N), depth, g.lo, g.end(N), g.sum_value()));
                    }
                    GState::SemiInternal => {
                        let depth = g.depth;
                        elems.push((nid, basis_edge_of(g, N), depth, g.lo, g.end(N), g.sum_value()));
                        // Recurse into child subtree for its own
                        // basis elements.
                        if let Some(left) = g.left {
                            stack.push(left);
                        }
                        if let Some(right) = g.right {
                            stack.push(right);
                        }
                    }
                    GState::Internal => {
                        if let Some(ud) = uniform_contour_depth_of(&self.gnodes, nid) {
                            // Uniform subtree: keep as single basis
                            // element.
                            elems.push((nid, basis_edge_of(g, N), ud, g.lo, g.end(N), g.sum_value()));
                        } else {
                            // Non-uniform subtree: decompose into
                            // children (like build_plateaus).
                            if let Some(left) = g.left {
                                stack.push(left);
                            }
                            if let Some(right) = g.right {
                                stack.push(right);
                            }
                        }
                    }
                }
            }
        }
        elems.sort_by_key(|e| e.1);

        // ── Step 1 assert: no duplicate GSlotPointers ────────────────
        #[cfg(debug_assertions)]
        {
            let mut ids: Vec<usize> = elems.iter().map(|e| e.0.index()).collect();
            ids.sort_unstable();
            for w in ids.windows(2) {
                debug_assert_ne!(
                    w[0], w[1],
                    "normalize_plateaus step 1: duplicate GSlotPointer({}) in DFS collection",
                    w[0],
                );
            }
        }

        // ── Step 2: left-to-right sweep ─────────────────────────
        let mut new_plateaus: std::collections::BTreeMap<BasisEdge<C>, Plateau<C, V>> = std::collections::BTreeMap::new();
        let mut new_radii: <<V as Accumulator>::Consistency as crate::traits::consistency::private::SealedPolicy<V>>::PlateauRadii<C> =
            crate::traits::consistency::RadiusMap::empty(radius_permit());
        let mut assignments: Vec<(BasisEdge<C>, GSlotPointer)> = Vec::with_capacity(elems.len());

        for (gid, be, depth, lo, hi, sum) in &elems {
            let sum_radius = self.gnodes.get(gid.index()).sum_pair().parts().1;
            let merge_key = new_plateaus
                .range(..*be)
                .next_back()
                .filter(|(_, p)| p.depth == *depth)
                .map(|(&k, _)| k);

            let key = if let Some(mk) = merge_key {
                let old_pair = crate::traits::consistency::Tracked::from_plateau_maps(&new_plateaus, &new_radii, mk);
                let contribution = self.gnodes.get(gid.index()).sum_pair();
                assert!(
                    old_pair.parts().0.checked_add(contribution.parts().0).is_some(),
                    "normalize_plateaus: required plateau fold is not representable"
                );
                let merged = old_pair.add(contribution);
                let p = new_plateaus.get_mut(&mk).unwrap();
                if hi.total_cmp(&p.end) == std::cmp::Ordering::Greater {
                    p.end = *hi;
                }
                if lo.total_cmp(&p.start) == std::cmp::Ordering::Less {
                    p.start = *lo;
                }
                let (center, radius) = merged.parts();
                p.sum = center;
                new_radii.put_radius(radius_permit(), mk, radius);
                mk
            } else {
                new_plateaus.insert(
                    *be,
                    Plateau {
                        basis_edge: *be,
                        start: *lo,
                        end: *hi,
                        depth: *depth,
                        sum: *sum,
                    },
                );
                new_radii.put_radius(radius_permit(), *be, sum_radius);
                *be
            };
            assignments.push((key, *gid));
        }

        // ── Step 2 assert: sweep sum == element sum per key ─────
        #[cfg(debug_assertions)]
        {
            // Group collected element sums by assigned plateau key.
            let mut key_sums: std::collections::BTreeMap<BasisEdge<C>, Vec<crate::traits::consistency::Tracked<V>>> =
                std::collections::BTreeMap::new();
            for (key, gid) in &assignments {
                let g = self.gnodes.get(gid.index());
                key_sums.entry(*key).or_default().push(g.sum_pair());
            }
            let mut report = crate::invariants::InvariantReport::default();
            for (key, values) in key_sums {
                #[cfg(test)]
                if values.iter().any(|value| value.parts().0 != V::zero()) && take_consistency_fault(8) {
                    set_temporary_plateau_center_for_test(&mut new_plateaus, key, V::zero());
                }
                let result = self.normalization_key_report(
                    &values,
                    crate::traits::consistency::Tracked::from_plateau_maps(&new_plateaus, &new_radii, key),
                );
                report.violations.extend(result.violations);
                report.assessments.extend(result.assessments);
            }
            crate::invariants::emit_mutation_report(&report, "normalize step 2");
        }

        // ── Step 3: swap maps ───────────────────────────────────
        self.replace_plateau_maps(new_plateaus, new_radii);
        self.plateau_basis.rebuild(assignments);

        // ── Step 3 assert: every plateau sum == Σ basis.sum ─────
        #[cfg(debug_assertions)]
        self.debug_check_plateau_sums("normalize step 3 (post-rebuild)");

        // ── Step 4: consolidation pass (P-I2 minimality) ────────
        self.consolidate_all_basis();

        // ── Step 4 assert: sums still consistent after merges ───
        #[cfg(debug_assertions)]
        self.debug_check_plateau_sums("normalize step 4 (post-consolidate)");
    }

    /// No-op stub when plateau tracking is compiled out.
    #[cfg(not(feature = "dynamic-contour-tracking"))]
    #[inline(always)]
    #[allow(clippy::unused_self, clippy::needless_pass_by_ref_mut)]
    pub(crate) const fn normalize_plateaus(&mut self) {}

    /// Sweep every basis element and attempt to consolidate upward
    /// (promote sibling pairs to their parent).  Enforces P-I2
    /// (minimal deterministic basis) after any pipeline stage that
    /// may have introduced new fine-grained basis elements.
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) fn consolidate_all_basis(&mut self) {
        let basis_snapshot: Vec<GSlotPointer> = self.plateau_basis.back_map().keys().copied().collect();
        let count = basis_snapshot.len();
        let mut merged = 0u32;
        for gid in basis_snapshot {
            // The element may have been consumed by a prior iteration's
            // consolidation (its sibling was processed first).
            if self.plateau_basis.plateau_key(gid).is_some() {
                let before = self.plateau_basis.basis_count();
                self.consolidate_basis_up(gid);
                let after = self.plateau_basis.basis_count();
                if after < before {
                    #[allow(clippy::cast_possible_truncation)]
                    {
                        merged += (before - after) as u32;
                    }
                }
            }
        }
        if merged > 0 {
            tracing::debug!(
                basis_before = count,
                basis_after = self.plateau_basis.basis_count(),
                merged,
                "consolidate_all_basis: completed",
            );
        }
    }

    /// No-op stub when plateau tracking is compiled out.
    #[cfg(not(feature = "dynamic-contour-tracking"))]
    #[inline(always)]
    #[allow(dead_code, clippy::unused_self, clippy::needless_pass_by_ref_mut)]
    pub(crate) const fn consolidate_all_basis(&mut self) {}

    // ── Diagnostics ─────────────────────────────────────────────

    /// Debug-only: assert that every plateau's tracked sum matches
    /// recomputed `Σ basis_elements.sum`. Panics with a labelled
    /// message identifying the offending plateau.
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) fn debug_check_plateau_sums(&self, label: &str) {
        // Always run in debug builds (cargo test); optionally in
        // release when a tracing subscriber is active at DEBUG.
        if !cfg!(debug_assertions) && !tracing::enabled!(tracing::Level::DEBUG) {
            return;
        }

        let _pause = crate::rounding_count::Pause::new();

        let mut report = crate::invariants::InvariantReport::default();
        for &key in self.plateaus.keys() {
            let mut values = Vec::new();
            for &gid in self.plateau_basis.basis_elements(&key) {
                if self.gnodes.is_occupied(gid.index()) {
                    let g = self.gnodes.get(gid.index());
                    values.push(g.sum_pair());
                } else {
                    report
                        .violations
                        .push(format!("C10 at {key:?}: unoccupied basis node {}", gid.index()));
                }
            }
            crate::invariants::assess_tracked_fold(
                "C10",
                values,
                self.plateau_sum_pair(key),
                &self.consistency_evidence,
                crate::traits::consistency::RelationKind::Plateau,
                &mut report,
            );
        }
        crate::invariants::emit_mutation_report(&report, label);
    }

    // ── Fixup + repair ──────────────────────────────────────────

    /// Repair a plateau after one of its basis elements was removed.
    ///
    /// - Empty → remove the `BTreeMap` entry.
    /// - Non-contiguous remainder → evacuate all elements and
    ///   re-place them via `place_sorted` so each contiguous
    ///   group forms its own plateau (or merges with a neighbour).
    /// - Min `BasisEdge` changed → re-key and recompute.
    /// - Otherwise → just recompute.
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) fn fixup_plateau(&mut self, old_key: crate::plateau::BasisEdge<C>) {
        use crate::plateau::{BasisEdge, Plateau, basis_edge_of};

        // Snapshot element IDs up-front so we can mutate `self` below.
        let element_ids: Vec<GSlotPointer> = self.plateau_basis.basis_elements(&old_key).iter().copied().collect();

        if element_ids.is_empty() {
            self.remove_plateau_pair(old_key);
            return;
        }

        // ── Non-contiguity guard ────────────────────────────────
        //
        // When a basis element is removed from a merged plateau the
        // remaining members may become non-contiguous.  A simple
        // bounding-box recompute (`recompute_plateau`) would produce
        // a bogus `end` that spans the gap, causing later
        // `place_basis_element` left-neighbour merges to
        // incorrectly absorb unrelated elements.
        //
        // Detect this by sorting the remaining elements by `lo` and
        // checking that each element's `lo` equals its predecessor's
        // `hi` (i.e. they tile without gaps).  When a gap is found,
        // evacuate every element and re-place the whole set via
        // `place_sorted` — this is O(k log P) where k is the
        // (typically small) number of co-basis members.
        if element_ids.len() > 1 {
            let mut intervals: Vec<(GSlotPointer, C, Endpoint<C>)> = element_ids
                .iter()
                .map(|&gid| {
                    let g = self.gnodes.get(gid.index());
                    (gid, g.lo, g.end(N))
                })
                .collect();
            intervals.sort_by(|a, b| a.1.total_cmp(&b.1));

            let contiguous = intervals
                .windows(2)
                .all(|w| w[0].2.total_cmp(&Endpoint::Value(w[1].1)) == std::cmp::Ordering::Equal);

            if !contiguous {
                tracing::debug!(
                    ?old_key,
                    n_elements = element_ids.len(),
                    "fixup_plateau: non-contiguous remainder, evacuating"
                );
                let mut displaced: Vec<(GSlotPointer, u32)> = Vec::with_capacity(element_ids.len());
                for &gid in &element_ids {
                    self.plateau_basis.remove(gid);
                    let g = self.gnodes.get(gid.index());
                    let d = match g.state() {
                        crate::gnode::GState::Terminal | crate::gnode::GState::SemiInternal => g.depth,
                        crate::gnode::GState::Internal => {
                            crate::graph::uniform_contour_depth_of(&self.gnodes, gid).unwrap_or_else(|| g.depth + 1)
                        }
                    };
                    displaced.push((gid, d));
                }
                self.remove_plateau_pair(old_key);
                self.place_sorted(&mut displaced);
                return;
            }
        }

        // ── Contiguous remainder — normal recompute / re-key ────
        let min_key: BasisEdge<C> = element_ids
            .iter()
            .map(|&gid| basis_edge_of(self.gnodes.get(gid.index()), N))
            .min()
            .unwrap();

        if min_key == old_key {
            self.recompute_plateau(&old_key);
        } else {
            // Re-key: move all elements to the new key.
            for &eid in &element_ids {
                self.plateau_basis.remove(eid);
            }
            self.remove_plateau_pair(old_key);
            for &eid in &element_ids {
                self.plateau_basis.insert(min_key, eid);
            }
            self.insert_plateau_placeholder(
                min_key,
                Plateau {
                    basis_edge: min_key,
                    start: C::zero(),
                    end: Endpoint::Value(C::zero()),
                    depth: 0,
                    sum: V::zero(),
                },
            );
            self.recompute_plateau(&min_key);
        }
    }

    /// Repair P-I4 thatch-one-hop violations.
    ///
    /// Two-phase approach:
    /// 1. **Collect** — merge the targeted work-list (from
    ///    `place_basis_element`) with a single scan of all
    ///    semi-internal basis elements.  The scan catches violations
    ///    introduced by tile boundary changes (fixup re-keying,
    ///    plateau removal) that `place_basis_element` cannot detect.
    /// 2. **Drain** — check each candidate at O(log P) and fix via
    ///    `split_for_p_i4`.  New candidates pushed by
    ///    `place_basis_element` during fixes are naturally drained.
    ///
    /// Total: O(`B_semi` + V × log P) where `B_semi` is the number of
    /// semi-internal basis elements and V is the violation count.
    /// Compared to the old O(V × `B_total`) fix-point loop, this
    /// replaces V full scans with one.
    ///
    /// Convergence: each fix adds exactly one new `BTreeMap` key
    /// (monotonically increasing plateau count, bounded by node
    /// count).
    ///
    /// Called after eviction batches and legacy promotes — any
    /// operation that can rearrange plateau boundaries.
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) fn repair_p_i4(&mut self) {
        use crate::gnode::GState;
        use crate::plateau::BasisEdge;

        let span = tracing::debug_span!(
            "repair_p_i4",
            pending = self.pending_p_i4.len(),
            candidates = tracing::field::Empty,
        )
        .entered();

        // Phase 1: one-time scan of all semi-internal basis elements
        // to catch violations from tile boundary changes not tracked
        // by the place_basis_element work-list.
        let mut candidates: Vec<(GSlotPointer, BasisEdge<C>)> = Vec::new();
        for (&key, elements) in self.plateau_basis.iter() {
            for &gid in elements {
                if self.gnodes.is_occupied(gid.index()) && self.gnodes.get(gid.index()).state() == GState::SemiInternal {
                    candidates.push((gid, key));
                }
            }
        }
        self.pending_p_i4.extend(candidates);
        span.record("candidates", self.pending_p_i4.len());

        // Phase 2: drain all candidates.  Each check is O(log P).
        // split_for_p_i4 may push new candidates via
        // pending_p_i4 — the while-let naturally drains them.
        while let Some((gid, pk)) = self.pending_p_i4.pop() {
            // Guard: a prior fix may have moved this node to a
            // different plateau or changed its state.
            if self.plateau_basis.plateau_key(gid) != Some(pk) {
                continue;
            }
            if !self.gnodes.is_occupied(gid.index()) {
                continue;
            }
            let g = self.gnodes.get(gid.index());
            if g.state() != GState::SemiInternal {
                continue;
            }

            let Some(child_id) = g.left.or(g.right) else {
                continue;
            };
            let child_lo = self.gnodes.get(child_id.index()).lo;
            let child_pk = self
                .plateaus
                .range(..=BasisEdge(Endpoint::Value(child_lo)))
                .next_back()
                .map(|(&k, _)| k);

            if child_pk == Some(pk) {
                self.split_for_p_i4(pk, child_id);
            }
        }
    }

    /// No-op stub when plateau tracking is compiled out.
    #[cfg(not(feature = "dynamic-contour-tracking"))]
    #[inline(always)]
    #[allow(clippy::unused_self, clippy::needless_pass_by_ref_mut)]
    pub(crate) const fn repair_p_i4(&mut self) {}

    /// Create a tile boundary to resolve a P-I4 violation.
    ///
    /// Finds a descendant of `child_id` whose `basis_edge` falls
    /// strictly after `parent_pk`.  If that descendant is already a
    /// basis element of a merged plateau, extracts it and
    /// re-inserts it as a standalone so the `BTreeMap` key sequence
    /// includes a key between the parent and the child's `lo`.
    #[cfg(feature = "dynamic-contour-tracking")]
    fn split_for_p_i4(&mut self, parent_pk: crate::plateau::BasisEdge<C>, child_id: GSlotPointer) {
        use crate::gnode::GState;
        use crate::plateau::{Plateau, basis_edge_of};

        // Find the node to use as a tile boundary. Walk leftmost
        // down the child subtree until we find a node whose
        // basis_edge > parent_pk.
        let boundary_id = self.find_boundary_node(child_id, parent_pk);
        let Some(boundary_id) = boundary_id else { return };

        let bg = self.gnodes.get(boundary_id.index());
        let boundary_key = basis_edge_of(bg, N);
        let boundary_depth = match bg.state() {
            GState::Terminal | GState::SemiInternal => bg.depth,
            GState::Internal => bg.depth + 1,
        };
        let b_lo = bg.lo;
        let b_hi = bg.end(N);
        let b_sum = bg.sum_value();

        // If the boundary node is already a basis element, extract it
        // from its current plateau.
        if let Some(old_pk) = self.plateau_basis.remove(boundary_id) {
            self.fixup_plateau(old_pk);
        }

        // Insert as a standalone plateau at boundary_key.
        // This creates a BTreeMap entry that splits the parent's tile.
        self.plateau_basis.insert(boundary_key, boundary_id);
        if !self.plateaus.contains_key(&boundary_key) {
            self.insert_plateau_placeholder(
                boundary_key,
                Plateau {
                    basis_edge: boundary_key,
                    start: b_lo,
                    end: b_hi,
                    depth: boundary_depth,
                    sum: b_sum,
                },
            );
        }
        self.recompute_plateau(&boundary_key);
    }

    /// Walk the subtree rooted at `gid` to find a node whose
    /// `basis_edge > parent_pk`.  Prefers the leftmost such node
    /// (to split as close to the parent as possible).
    #[cfg(feature = "dynamic-contour-tracking")]
    fn find_boundary_node(&self, gid: GSlotPointer, parent_pk: crate::plateau::BasisEdge<C>) -> Option<GSlotPointer> {
        use crate::plateau::basis_edge_of;

        let g = self.gnodes.get(gid.index());
        let key = basis_edge_of(g, N);
        if key > parent_pk {
            return Some(gid);
        }
        // The node's basis_edge <= parent_pk. Try children.
        if let Some(left) = g.left
            && let Some(found) = self.find_boundary_node(left, parent_pk)
        {
            return Some(found);
        }
        if let Some(right) = g.right
            && let Some(found) = self.find_boundary_node(right, parent_pk)
        {
            return Some(found);
        }
        None
    }

    // ── Plateau mutation hooks ──────────────────────────────────
    //
    // Each hook encapsulates the plateau bookkeeping for one
    // mutation path. When the `plateau` feature is disabled, the
    // compiler emits a no-op stub and dead-code-eliminates the
    // call site.

    #[cfg(all(feature = "dynamic-contour-tracking", debug_assertions))]
    pub(crate) fn plateau_value_report(
        &self,
        site: &'static str,
        key: crate::plateau::BasisEdge<C>,
        kind: crate::traits::consistency::RelationKind,
    ) -> crate::invariants::InvariantReport {
        let _pause = crate::rounding_count::Pause::new();
        let mut report = crate::invariants::InvariantReport::default();
        let values = self
            .plateau_basis
            .basis_elements(&key)
            .iter()
            .filter_map(|&node| {
                if self.gnodes.is_occupied(node.index()) {
                    let g = self.gnodes.get(node.index());
                    Some(g.sum_pair())
                } else {
                    report
                        .violations
                        .push(format!("{site}: unoccupied basis node {}", node.index()));
                    None
                }
            })
            .collect::<Vec<_>>();
        crate::invariants::assess_tracked_fold(
            site,
            values,
            self.plateau_sum_pair(key),
            &self.consistency_evidence,
            kind,
            &mut report,
        );
        report
    }

    /// Capture each old path contribution and its identified plateau before
    /// the first observation write changes the G sums.
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) fn snapshot_observation_plateaus(&self, g_id: GSlotPointer) -> ObservationPlateauSnapshot<C, V> {
        let mut prior = BTreeMap::new();
        let mut cur = Some(g_id);
        while let Some(id) = cur {
            if let Some(key) = self.plateau_basis.plateau_key(id) {
                prior
                    .entry(key)
                    .or_insert_with(|| (self.plateau_sum_pair(key), Vec::new()))
                    .1
                    .push((id, self.gnodes.get(id.index()).sum_value()));
            }
            cur = self.gnodes.get(id.index()).parent;
        }
        ObservationPlateauSnapshot { prior }
    }

    /// Replace the changed parts of each affected plateau from captured old
    /// values and current G pairs. Both exact laws permit checked replacement;
    /// every other declaration and unavailable replacement refolds the final
    /// basis, producing fresh value and evidence together. A key is visited
    /// once even if several path contributions belong to it.
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) fn plateau_after_observe(&mut self, g_id: GSlotPointer, mut snapshot: ObservationPlateauSnapshot<C, V>) {
        let mut keys = self.affected_plateau_keys_on_path(g_id);
        keys.extend(snapshot.prior.keys().copied());
        for key in &keys {
            if !self.plateaus.contains_key(key) {
                continue;
            }
            let replacement = snapshot.prior.remove(key).and_then(|(mut pair, members)| {
                for (id, old) in members {
                    if self.plateau_basis.plateau_key(id) != Some(*key) {
                        return None;
                    }
                    let new = self.gnodes.get(id.index()).sum_value();
                    pair = pair.checked_plateau_replacement(old, new)?;
                }
                Some(pair)
            });
            if let Some(pair) = replacement {
                #[cfg(test)]
                OBSERVATION_REPLACEMENTS.with(|count| count.set(count.get() + 1));
                self.update_plateau_sum_pair(*key, |_, _| pair);
            } else {
                #[cfg(test)]
                OBSERVATION_REFOLDS.with(|count| count.set(count.get() + 1));
                self.recompute_plateau(key);
            }
        }

        #[cfg(debug_assertions)]
        {
            #[cfg(test)]
            if take_consistency_fault(14)
                && let Some(key) = keys
                    .iter()
                    .find(|key| self.plateaus.get(*key).is_some_and(|plateau| plateau.sum != V::zero()))
            {
                self.set_plateau_center_for_test(*key, V::zero());
            }
            let mut report = crate::invariants::InvariantReport::default();
            for key in keys {
                if self.plateaus.contains_key(&key) {
                    let result = self.plateau_value_report("C14", key, crate::traits::consistency::RelationKind::Plateau);
                    report.violations.extend(result.violations);
                    report.assessments.extend(result.assessments);
                }
            }
            crate::invariants::emit_mutation_report(&report, "POST-OBSERVE");
        }
    }

    /// Post-bootstrap-split: parent was terminal → now balanced
    /// internal. Remove old basis element and re-place at child depth.
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) fn plateau_after_bootstrap_split(&mut self, g_id: GSlotPointer, left_id: GSlotPointer) {
        let _span = tracing::debug_span!("plateau_after_bootstrap_split", g_id = g_id.index(), left = left_id.index(),).entered();

        // ADR-M-031: mark dirty for trailing normalize in observe().
        self.plateaus_dirty = true;

        let old_key = self
            .plateau_basis
            .remove(g_id)
            .expect("bootstrap_split: g_id must be a basis element");
        self.fixup_plateau(old_key);

        let left_depth = self.gnodes.get(left_id.index()).depth;
        self.place_basis_element(g_id, left_depth);
    }

    /// No-op stub when plateau tracking is compiled out.
    #[cfg(not(feature = "dynamic-contour-tracking"))]
    #[inline(always)]
    #[allow(clippy::unused_self, clippy::needless_pass_by_ref_mut)]
    pub(crate) const fn plateau_after_bootstrap_split(&mut self, _g_id: GSlotPointer, _left_id: GSlotPointer) {}

    /// Post-catalytic-split: `g_id` was terminal → now balanced internal.
    /// Decompose covering ancestor (if any), place displaced siblings,
    /// then place `g_id` at the new child depth.
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) fn plateau_after_catalytic_split(&mut self, g_id: GSlotPointer, left_id: GSlotPointer) {
        let _span = tracing::debug_span!("plateau_after_catalytic_split", g_id = g_id.index(), left = left_id.index(),).entered();

        // ADR-M-031: mark dirty for trailing normalize in observe().
        self.plateaus_dirty = true;

        let left_depth = self.gnodes.get(left_id.index()).depth;

        // Step 1 — Find and remove the covering basis element.
        // For displaced siblings, we just collect IDs (not pre-computed depths)
        // because Internal nodes may need decomposition.
        //
        // After removing the covering element we also evacuate all
        // **remaining** co-basis elements of the same plateau.  Those
        // elements were contiguous while the removed node bridged
        // regions, but they may become non-contiguous after the
        // removal, producing a bogus bounding-box `end` that tricks
        // the left-neighbour merge in `place_basis_element`.
        // Re-placing every co-member via `place_sorted` guarantees
        // the rebuilt plateaus are correctly partitioned.
        let (old_key, displaced) = if let Some(key) = self.plateau_basis.remove(g_id) {
            // g_id was itself a basis element.  Evacuate all remaining
            // basis elements of the same plateau so they are re-placed.
            let co_members: Vec<GSlotPointer> = self.plateau_basis.basis_elements(&key).iter().copied().collect();
            for &m in &co_members {
                self.plateau_basis.remove(m);
            }
            (key, co_members)
        } else {
            let mut path: Vec<GSlotPointer> = vec![g_id];
            let mut parent_opt = self.gnodes.get(g_id.index()).parent;
            let mut result = None;

            while let Some(p_id) = parent_opt {
                if let Some(key) = self.plateau_basis.remove(p_id) {
                    let mut displaced: Vec<GSlotPointer> = Vec::new();
                    for &path_node in &path {
                        let par = self
                            .gnodes
                            .get(path_node.index())
                            .parent
                            .expect("path node must have a parent");
                        let pg = self.gnodes.get(par.index());
                        let sibling = if pg.left == Some(path_node) { pg.right } else { pg.left };
                        if let Some(sib_id) = sibling {
                            displaced.push(sib_id);
                        }
                    }
                    // Also evacuate remaining co-basis elements of the
                    // same plateau (they may become non-contiguous after
                    // the ancestor's removal).
                    let co_members: Vec<GSlotPointer> = self.plateau_basis.basis_elements(&key).iter().copied().collect();
                    for &m in &co_members {
                        self.plateau_basis.remove(m);
                    }
                    displaced.extend(co_members);
                    result = Some((key, displaced));
                    break;
                }
                path.push(p_id);
                parent_opt = self.gnodes.get(p_id.index()).parent;
            }

            result.expect("catalytic_split: no basis element covers g_id")
        };

        // Step 2 — Clean up the old plateau.
        self.fixup_plateau(old_key);

        // Step 3+4 combined — collect all displaced + target into one
        // vec, sort by BasisEdge, place left-to-right (ADR-M-031 §2a).
        let mut to_place = Vec::new();
        for &sib_id in &displaced {
            self.collect_subtree_basis_elements(sib_id, &mut to_place);
        }
        to_place.push((g_id, left_depth));
        self.place_sorted(&mut to_place);
    }

    /// No-op stub when plateau tracking is compiled out.
    #[cfg(not(feature = "dynamic-contour-tracking"))]
    #[inline(always)]
    #[allow(clippy::unused_self, clippy::needless_pass_by_ref_mut)]
    pub(crate) const fn plateau_after_catalytic_split(&mut self, _g_id: GSlotPointer, _left_id: GSlotPointer) {}

    /// Post-legacy-promote: parent transitioned semi-internal →
    /// internal. Remove parent from basis, place existing child and
    /// new child at their contour depths (sorted, ADR-M-031 §2b).
    /// Note: after ADR-M-031, `handle_legacy_promotes` uses
    /// `plateau_after_legacy_promotes_batched` instead. Retained for
    /// potential future single-promote callers.
    #[cfg(feature = "dynamic-contour-tracking")]
    #[allow(dead_code)]
    pub(crate) fn plateau_after_legacy_promote(&mut self, new_gid: GSlotPointer) {
        use crate::gnode::GState;

        let ng = self.gnodes.get(new_gid.index());
        let parent_id = ng.parent.expect("legacy_promote child must have a parent");
        let child_depth = ng.depth;

        let pg = self.gnodes.get(parent_id.index());
        let existing_child_id = if pg.left == Some(new_gid) { pg.right } else { pg.left };

        if let Some(old_key) = self.plateau_basis.remove(parent_id) {
            self.fixup_plateau(old_key);
        }

        // Collect both elements, sort, place left-to-right (ADR-M-031 §2b).
        let mut to_place = Vec::new();
        if let Some(ec_id) = existing_child_id {
            let ec = self.gnodes.get(ec_id.index());
            if ec.state() != GState::Internal && self.plateau_basis.plateau_key(ec_id).is_none() {
                let existing_depth = ec.depth;
                to_place.push((ec_id, existing_depth));
            }
        }
        to_place.push((new_gid, child_depth));
        self.place_sorted(&mut to_place);
    }

    /// No-op stub when plateau tracking is compiled out.
    #[cfg(not(feature = "dynamic-contour-tracking"))]
    #[inline(always)]
    #[allow(dead_code, clippy::unused_self, clippy::needless_pass_by_ref_mut)]
    pub(crate) const fn plateau_after_legacy_promote(&mut self, _new_gid: GSlotPointer) {}

    /// Batched legacy-promote plateau maintenance (ADR-M-031).
    ///
    /// Processes all promotes in two phases:
    /// 1. **Remove** each parent from the plateau basis and collect
    ///    displaced elements (existing child + new child) into one vec.
    /// 2. **Sort** all collected elements by `BasisEdge` and place
    ///    left-to-right in a single pass.
    ///
    /// This prevents cross-promote ordering issues when multiple
    /// legacy promotes occur within one `observe()` or `decay()` call.
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) fn plateau_after_legacy_promotes_batched(&mut self, new_gnodes: &[GSlotPointer]) {
        use crate::gnode::GState;

        if new_gnodes.is_empty() {
            return;
        }

        let _span = tracing::debug_span!("plateau_after_legacy_promotes_batched", count = new_gnodes.len(),).entered();

        // ADR-M-031: mark dirty for trailing normalize in observe().
        self.plateaus_dirty = true;

        let mut to_place = Vec::new();

        // Phase 1: remove parents from basis, collect displaced elements.
        for &new_gid in new_gnodes {
            let ng = self.gnodes.get(new_gid.index());
            let parent_id = ng.parent.expect("legacy_promote child must have a parent");
            let child_depth = ng.depth;

            let pg = self.gnodes.get(parent_id.index());
            let existing_child_id = if pg.left == Some(new_gid) { pg.right } else { pg.left };

            if let Some(old_key) = self.plateau_basis.remove(parent_id) {
                self.fixup_plateau(old_key);
            }

            if let Some(ec_id) = existing_child_id {
                let ec = self.gnodes.get(ec_id.index());
                if ec.state() != GState::Internal && self.plateau_basis.plateau_key(ec_id).is_none() {
                    let existing_depth = ec.depth;
                    to_place.push((ec_id, existing_depth));
                }
            }
            to_place.push((new_gid, child_depth));
        }

        // Phase 2: sort all collected elements and place left-to-right.
        self.place_sorted(&mut to_place);
    }

    /// No-op stub when plateau tracking is compiled out.
    #[cfg(not(feature = "dynamic-contour-tracking"))]
    #[inline(always)]
    #[allow(clippy::unused_self, clippy::needless_pass_by_ref_mut)]
    pub(crate) const fn plateau_after_legacy_promotes_batched(&mut self, _new_gnodes: &[GSlotPointer]) {}

    /// Post-decay: recompute plateau sums from authoritative g.sum
    /// values. Decay changes magnitudes only — no structural changes.
    ///
    /// # Panics
    ///
    /// Panics if a required plateau fold has an unrepresentable intermediate.
    /// An armed decay keeps its interrupted state, and this function does not
    /// publish a partial value or radius for the failing key.
    #[cfg(feature = "dynamic-contour-tracking")]
    #[cfg_attr(not(debug_assertions), allow(unused_variables))]
    pub(crate) fn plateau_recompute_sums(&mut self, label: &str) {
        let mut next_key = self.plateaus.keys().next().copied();
        while let Some(key) = next_key {
            next_key = self
                .plateaus
                .range((std::ops::Bound::Excluded(key), std::ops::Bound::Unbounded))
                .next()
                .map(|(&following, _)| following);
            let mut tracked: crate::traits::consistency::Tracked<V> = crate::traits::consistency::Tracked::zero();
            for &gid in self.plateau_basis.basis_elements(&key) {
                let contribution = self.gnodes.get(gid.index()).sum_pair();
                assert!(
                    tracked.parts().0.checked_add(contribution.parts().0).is_some(),
                    "plateau_recompute_sums: required plateau fold is not representable"
                );
                tracked = tracked.add(contribution);
            }
            self.update_plateau_sum_pair(key, |_, _| tracked);
            #[cfg(test)]
            if tracked.parts().0 != V::zero() && take_consistency_fault(15) {
                self.set_plateau_center_for_test(key, V::zero());
            }
        }

        #[cfg(debug_assertions)]
        {
            let mut report = crate::invariants::InvariantReport::default();
            for &key in self.plateaus.keys() {
                let result = self.plateau_value_report("C15", key, crate::traits::consistency::RelationKind::Replay);
                report.violations.extend(result.violations);
                report.assessments.extend(result.assessments);
            }
            crate::invariants::emit_mutation_report(&report, label);
        }
    }

    /// No-op stub when plateau tracking is compiled out.
    #[cfg(not(feature = "dynamic-contour-tracking"))]
    #[inline(always)]
    #[allow(clippy::unused_self, clippy::needless_pass_by_ref_mut)]
    pub(crate) const fn plateau_recompute_sums(&mut self, _label: &str) {}

    // ── Plateau Selection (§CR.12 — ADR-M-037) ──────────────────

    /// Plateau selection (§CR.12): given an arbitrary dyadic range
    /// `[lo, hi)`, find the contiguous run of overlapping plateaus
    /// and return their lattice-aligned endpoints.
    ///
    /// The returned pair `(start, end)` are valid [`BasisEdge`]s for
    /// [`contour_range()`](Self::contour_range) and
    /// [`contour_range_energy()`](Self::contour_range_energy).
    ///
    /// Returns `None` if:
    /// - The plateau map is empty (no observations).
    /// - `lo >= hi`.
    /// - No plateau overlaps `[lo, hi)`.
    /// - A float `lo` is negative, including negative zero; this method does
    ///   not clamp a negative start as `get()` and `range_sum()` do.
    ///
    /// Cost: $O(\log P)$ — two lookups in the plateau ordered map.
    ///
    /// # Panics
    ///
    /// Panics for NaN bounds or an `AboveMax` bound on a finite-end coordinate.
    ///
    /// # Examples
    ///
    /// ```
    /// use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
    /// use torrust_mudlark::{CheckedConfig, GvGraph, BasisEdge};
    ///
    /// let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(2u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
    /// let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
    /// for _ in 0..10 {
    ///     g.observe(16, 5u64).unwrap();
    ///     g.observe(48, 5u64).unwrap();
    /// }
    ///
    /// // Arbitrary coordinates → lattice-aligned contour range endpoints.
    /// if let Some((start, end)) = g.ready().unwrap().select_plateaus(10, torrust_mudlark::Endpoint::Value(60)) {
    ///     let cr = g.ready().unwrap().contour_range(start, end).unwrap();
    ///     assert!(cr.basis.len() >= 1);
    /// }
    /// ```
    #[must_use]
    pub fn select_plateaus(&self, lo: C, hi: Endpoint<C>) -> Option<(BasisEdge<C>, BasisEdge<C>)> {
        use std::ops::Bound;

        assert!(!lo.is_nan(), "select_plateaus: start is NaN");
        if let Endpoint::Value(value) = hi {
            assert!(!value.is_nan(), "select_plateaus: end is NaN");
        }
        assert!(
            hi != Endpoint::AboveMax || C::domain_end(C::BITS) == Endpoint::AboveMax,
            "AboveMax is invalid for this coordinate"
        );
        let domain_end = C::domain_end(N);
        let hi = if hi > domain_end { domain_end } else { hi };
        if Endpoint::Value(lo) >= hi {
            return None;
        }

        let plateaus = self.plateaus();
        if plateaus.is_empty() {
            return None;
        }

        // §CR.12: find the largest a_j ≤ lo  (floor index)
        let start_entry = plateaus
            .range(..=BasisEdge(Endpoint::Value(lo)))
            .next_back()
            .map(|(k, _)| *k)?;

        // §CR.12: find the last plateau whose basis edge is < hi.
        let last_plateau_key = plateaus.range(..BasisEdge(hi)).next_back().map(|(k, _)| *k)?;

        // The end endpoint is the next key after last_plateau_key,
        // or the domain sentinel 2^N.
        let end = plateaus
            .range((Bound::Excluded(last_plateau_key), Bound::Unbounded))
            .next()
            .map_or_else(|| BasisEdge(C::domain_end(N)), |(k, _)| *k);

        // Sanity: start < end (should always hold given the above logic).
        if start_entry >= end {
            return None;
        }

        Some((start_entry, end))
    }
}

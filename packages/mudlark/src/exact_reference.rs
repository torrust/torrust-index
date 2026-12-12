// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Exact sums of represented IEEE entry leaves for governance ties.

use std::cmp::Ordering;

use crate::arena::Arena;
use crate::handle::VSlotPointer;
use crate::traits::Accumulator;
use crate::vnode::{VKind, VNode};

/// A nonnegative integer in units of the smallest binary64 subnormal.
#[derive(Default)]
struct ExactSum {
    words: Vec<u64>,
}

impl ExactSum {
    fn add_word(&mut self, mut index: usize, mut value: u64) -> Option<()> {
        while value != 0 {
            if index >= self.words.len() {
                let new_len = index.checked_add(1)?;
                self.words.try_reserve(new_len - self.words.len()).ok()?;
                self.words.resize(new_len, 0);
            }
            let (sum, carry) = self.words[index].overflowing_add(value);
            self.words[index] = sum;
            value = u64::from(carry);
            index = index.checked_add(1)?;
        }
        Some(())
    }

    fn add_leaf(&mut self, value: f64) -> Option<()> {
        if !value.is_finite() || value < 0.0 {
            return None;
        }
        let bits = value.to_bits();
        let exponent = usize::try_from((bits >> 52) & 0x7ff).ok()?;
        let fraction = bits & ((1u64 << 52) - 1);
        let (significand, shift) = if exponent == 0 {
            (fraction, 0)
        } else {
            ((1u64 << 52) | fraction, exponent - 1)
        };
        if significand == 0 {
            return Some(());
        }
        let word = shift / 64;
        let encoded = u128::from(significand) << (shift % 64);
        self.add_word(word, u64::try_from(encoded & u128::from(u64::MAX)).ok()?)?;
        self.add_word(word.checked_add(1)?, u64::try_from(encoded >> 64).ok()?)
    }

    fn compare(&self, other: &Self) -> Ordering {
        let left_len = self.words.iter().rposition(|&word| word != 0).map_or(0, |index| index + 1);
        let right_len = other.words.iter().rposition(|&word| word != 0).map_or(0, |index| index + 1);
        match left_len.cmp(&right_len) {
            Ordering::Equal => self.words[..left_len].iter().rev().cmp(other.words[..right_len].iter().rev()),
            order => order,
        }
    }
}

fn subtree_sum<V: Accumulator>(vnodes: &Arena<VNode<V>>, root: VSlotPointer) -> Result<Option<ExactSum>, ()> {
    let mut sum = ExactSum::default();
    let mut stack = vec![root];
    let mut visits = 0usize;
    let limit = usize::try_from(vnodes.count()).map_err(|_| ())?;
    while let Some(id) = stack.pop() {
        visits = visits.checked_add(1).ok_or(())?;
        if visits > limit || !vnodes.is_occupied(id.index()) {
            return Err(());
        }
        let node = vnodes.get(id.index());
        match &node.kind {
            VKind::Entry { .. } => {
                if node
                    .intensity_value()
                    .partial_cmp(&V::zero())
                    .is_none_or(|order| order == Ordering::Less)
                {
                    return Err(());
                }
                let Some(leaf) = crate::traits::consistency::exact_leaf(node.intensity_value()) else {
                    return Ok(None);
                };
                sum.add_leaf(leaf).ok_or(())?;
            }
            VKind::Structural { children, .. } => {
                for i in (0..children.len()).rev() {
                    stack.push(children.get(i).0);
                }
            }
        }
    }
    Ok(Some(sum))
}

pub fn compare_subtrees<V: Accumulator>(
    vnodes: &Arena<VNode<V>>,
    left: VSlotPointer,
    right: VSlotPointer,
) -> Result<Option<Ordering>, ()> {
    let left = subtree_sum(vnodes, left)?;
    let right = subtree_sum(vnodes, right)?;
    Ok(left.zip(right).map(|(left, right)| left.compare(&right)))
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicU32;

    use super::{ExactSum, Ordering};
    use crate::arena::Arena;
    use crate::handle::{GSlotPointer, VSlotPointer};
    use crate::vnode::{DEPTH_STALE, PackedChildren, VKind, VNode};

    fn entry(vnodes: &mut Arena<VNode<f64>>, intensity: f64) -> VSlotPointer {
        let node = VNode {
            intensity: crate::traits::consistency::Tracked::stored_for_test(
                intensity,
                crate::traits::consistency::leaf_radius(intensity),
            ),
            parent: None,
            cached_depth: AtomicU32::new(DEPTH_STALE),
            kind: VKind::Entry {
                gnode: GSlotPointer::from_index(0),
                is_exposed: true,
                is_evictable: true,
            },
        };
        VSlotPointer::from_index(vnodes.alloc(node).0)
    }

    fn pair(vnodes: &mut Arena<VNode<f64>>, left: VSlotPointer, right: VSlotPointer) -> VSlotPointer {
        let a = vnodes.get(left.index()).intensity_value();
        let b = vnodes.get(right.index()).intensity_value();
        let node = VNode {
            intensity: crate::traits::consistency::Tracked::stored_for_test(
                a + b,
                crate::traits::consistency::unavailable_radius::<f64>(),
            ),
            parent: None,
            cached_depth: AtomicU32::new(DEPTH_STALE),
            kind: VKind::Structural {
                children: PackedChildren::new_2((left, a), (right, b)),
                has_evictable: true,
            },
        };
        let id = VSlotPointer::from_index(vnodes.alloc(node).0);
        vnodes.get_mut(left.index()).parent = Some(id);
        vnodes.get_mut(right.index()).parent = Some(id);
        id
    }

    fn triple(vnodes: &mut Arena<VNode<f64>>, a: VSlotPointer, b: VSlotPointer, c: VSlotPointer) -> VSlotPointer {
        let av = vnodes.get(a.index()).intensity_value();
        let bv = vnodes.get(b.index()).intensity_value();
        let cv = vnodes.get(c.index()).intensity_value();
        let node = VNode {
            intensity: crate::traits::consistency::Tracked::stored_for_test(
                (av + bv) + cv,
                crate::traits::consistency::unavailable_radius::<f64>(),
            ),
            parent: None,
            cached_depth: AtomicU32::new(DEPTH_STALE),
            kind: VKind::Structural {
                children: PackedChildren::new_3((a, av), (b, bv), (c, cv)),
                has_evictable: true,
            },
        };
        let id = VSlotPointer::from_index(vnodes.alloc(node).0);
        for child in [a, b, c] {
            vnodes.get_mut(child.index()).parent = Some(id);
        }
        id
    }

    fn binary_expansion_cost(vnodes: &Arena<VNode<f64>>, id: VSlotPointer, depth: u128) -> (u128, u128) {
        let node = vnodes.get(id.index());
        match &node.kind {
            VKind::Entry { .. } => {
                let unit = 1u128 << 53;
                let weight = if node.intensity_value().to_bits() == 1.0f64.to_bits() {
                    unit
                } else if node.intensity_value().to_bits() == 2f64.powi(-53).to_bits() {
                    1
                } else {
                    assert_eq!(node.intensity_value(), 0.0);
                    0
                };
                (weight, weight * depth)
            }
            VKind::Structural { children, .. } => {
                let parts = (0..children.len())
                    .map(|index| binary_expansion_cost(vnodes, children.get(index).0, depth + 1))
                    .collect::<Vec<_>>();
                let weight = parts.iter().map(|part| part.0).sum();
                let leaf_cost = parts.iter().map(|part| part.1).sum::<u128>();
                let correction = if parts.len() == 3 {
                    weight - parts.iter().map(|part| part.0).max().expect("three children")
                } else {
                    0
                };
                (weight, leaf_cost + correction)
            }
        }
    }

    fn balanced_entries(vnodes: &mut Arena<VNode<f64>>, values: &[f64]) -> VSlotPointer {
        if let [value] = values {
            return entry(vnodes, *value);
        }
        let half = values.len() / 2;
        let left = balanced_entries(vnodes, &values[..half]);
        let right = balanced_entries(vnodes, &values[half..]);
        pair(vnodes, left, right)
    }

    #[test]
    fn represented_near_tie_has_equal_exact_keys() {
        let q = 2f64.powi(-53);
        let direct = (1.0 + q) + q;
        let grouped = 1.0 + (q + q);
        assert_ne!(direct.to_bits(), grouped.to_bits());

        let mut leaves = ExactSum::default();
        for value in [1.0, q, q] {
            leaves.add_leaf(value).expect("finite leaf");
        }
        let mut nephew = ExactSum::default();
        nephew.add_leaf(grouped).expect("finite leaf");
        assert_eq!(leaves.compare(&nephew), Ordering::Equal);

        let q32 = 2f32.powi(-24);
        let direct32 = (1.0f32 + q32) + q32;
        let grouped32 = 1.0f32 + (q32 + q32);
        assert_ne!(direct32.to_bits(), grouped32.to_bits());
        let mut leaves32 = ExactSum::default();
        for value in [1.0f32, q32, q32] {
            leaves32.add_leaf(f64::from(value)).expect("finite binary32 leaf");
        }
        let mut nephew32 = ExactSum::default();
        nephew32.add_leaf(f64::from(grouped32)).expect("finite binary32 leaf");
        assert_eq!(leaves32.compare(&nephew32), Ordering::Equal);
    }

    #[test]
    fn native_heaviest_tie_would_raise_exact_expansion_cost() {
        let mut vnodes = Arena::new();
        let q = 2f64.powi(-53);
        let outer_zero = entry(&mut vnodes, 0.0);
        let first = entry(&mut vnodes, 1.0);
        let tiny = entry(&mut vnodes, q);
        let second = entry(&mut vnodes, 1.0);
        let target = pair(&mut vnodes, tiny, second);
        let inner_zero = entry(&mut vnodes, 0.0);
        let parent = triple(&mut vnodes, first, target, inner_zero);
        let root = pair(&mut vnodes, outer_zero, parent);
        crate::vtree::refold_to_root(&mut vnodes, target);

        let VKind::Structural { children, .. } = &vnodes.get(parent.index()).kind else {
            panic!("ternary parent");
        };
        assert_eq!(
            children.heaviest_child_index(),
            0,
            "native centers tie and choose the first child"
        );
        assert_eq!(
            vnodes.get(first.index()).intensity_value(),
            vnodes.get(target.index()).intensity_value()
        );
        assert_eq!(super::compare_subtrees(&vnodes, target, first), Ok(Some(Ordering::Greater)));
        assert!(crate::rebalance::is_violated(&vnodes, target));
        let before = binary_expansion_cost(&vnodes, root, 0).1;
        assert_eq!(before, 6 * (1u128 << 53) + 3);

        let mut exact = vnodes.clone();
        crate::rebalance::contract(&mut exact, parent);
        let VKind::Structural { children, .. } = &exact.get(parent.index()).kind else {
            panic!("contracted parent");
        };
        assert_eq!(children.get(0).0, target, "exact key isolates the heavier target");
        assert_eq!(binary_expansion_cost(&exact, root, 0).1, before);

        // Model the native tie choice: merge the target with the zero child.
        // The selected exact-key contraction instead isolates the target.
        let merged = pair(&mut vnodes, target, inner_zero);
        vnodes.get_mut(merged.index()).parent = Some(parent);
        let merged_center = vnodes.get(merged.index()).intensity_value();
        vnodes.get_mut(parent.index()).kind = VKind::Structural {
            children: PackedChildren::new_2((first, 1.0), (merged, merged_center)),
            has_evictable: true,
        };
        crate::vtree::refold_to_root(&mut vnodes, parent);
        assert_eq!(
            vnodes.get(target.index()).intensity_value(),
            vnodes.get(first.index()).intensity_value()
        );
        assert!(
            crate::rebalance::is_violated(&vnodes, target),
            "exact key remains violated after the native return"
        );
        let after = binary_expansion_cost(&vnodes, root, 0).1;
        assert_eq!(after, 6 * (1u128 << 53) + 4);
        assert!(after > before);
    }

    #[test]
    fn exact_fallback_handles_leaf_counts() {
        for leaves in [2, 32, 256] {
            let mut vnodes = Arena::new();
            let left_values = vec![1.0; leaves];
            let mut right_values = left_values.clone();
            right_values[leaves - 1] = 1.0 + f64::EPSILON;
            let left = balanced_entries(&mut vnodes, &left_values);
            let right = balanced_entries(&mut vnodes, &right_values);
            assert_eq!(super::compare_subtrees(&vnodes, left, right), Ok(Some(Ordering::Less)));
        }
    }

    #[test]
    fn exponent_boundary_carry_is_exact() {
        let mut left = ExactSum::default();
        left.add_leaf(f64::from_bits(1)).expect("smallest subnormal");
        left.add_leaf(f64::from_bits(1)).expect("smallest subnormal");
        let mut right = ExactSum::default();
        right.add_leaf(f64::from_bits(2)).expect("next subnormal");
        assert_eq!(left.compare(&right), Ordering::Equal);

        let mut larger = ExactSum::default();
        larger.add_leaf(f64::MAX).expect("largest finite leaf");
        larger.add_leaf(f64::MAX).expect("largest finite leaf");
        assert_eq!(larger.compare(&right), Ordering::Greater);
    }

    #[test]
    fn initial_queue_uses_represented_leaves() {
        let mut vnodes = Arena::new();
        let q = 2f64.powi(-53);
        let one = entry(&mut vnodes, 1.0);
        let tiny = entry(&mut vnodes, q);
        let v = pair(&mut vnodes, one, tiny);
        let sibling = entry(&mut vnodes, 1.0);
        let p = pair(&mut vnodes, v, sibling);
        let uncle = entry(&mut vnodes, 1.0);
        let _root = pair(&mut vnodes, p, uncle);

        assert_eq!(
            vnodes.get(v.index()).intensity_value().to_bits(),
            vnodes.get(uncle.index()).intensity_value().to_bits()
        );
        assert_eq!(super::compare_subtrees(&vnodes, v, uncle), Ok(Some(Ordering::Greater)));
        assert!(crate::rebalance::is_violated(&vnodes, v));
        vnodes
            .get_mut(v.index())
            .set_intensity_radius_for_test(crate::traits::consistency::leaf_radius(1.0f64));
        assert!(!crate::rebalance::is_violated(&vnodes, v));
        assert!(
            crate::rebalance::check_key_violation(&vnodes, v).expect("valid represented leaves"),
            "public key inspection must ignore an understated stored radius"
        );
    }

    #[test]
    fn stale_grandparent_cache_does_not_hide_violation() {
        let mut vnodes = Arena::new();
        let candidate = entry(&mut vnodes, 2.0);
        let sibling = entry(&mut vnodes, 0.0);
        let parent = pair(&mut vnodes, candidate, sibling);
        let uncle = entry(&mut vnodes, 3.0);
        let root = pair(&mut vnodes, parent, uncle);
        crate::vtree::refold_to_root(&mut vnodes, parent);
        assert!(!crate::rebalance::may_need_repair(&vnodes, candidate));

        vnodes.get_mut(uncle.index()).set_intensity_center_for_test(1.0);
        vnodes
            .get_mut(uncle.index())
            .set_intensity_radius_for_test(crate::traits::consistency::leaf_radius(1.0));
        let VKind::Structural { children, .. } = &vnodes.get(root.index()).kind else {
            panic!("grandparent must be structural");
        };
        let uncle_index = children.find_index(uncle).expect("uncle cache exists");
        assert_eq!(children.intensity_value(uncle_index), 3.0);
        assert!(crate::rebalance::may_need_repair(&vnodes, candidate));
        crate::vtree::update_parent_cached_intensity(&mut vnodes, uncle, 1.0);
        let VKind::Structural { children, .. } = &vnodes.get(root.index()).kind else {
            panic!("grandparent must be structural");
        };
        assert_eq!(children.intensity_value(uncle_index), 1.0);
        assert_eq!(
            children.intensity_pair(uncle_index).parts().1,
            vnodes.get(uncle.index()).intensity_pair().parts().1
        );
        assert!(crate::rebalance::is_violated(&vnodes, candidate));
    }

    #[test]
    fn initial_queue_is_established_from_exact_keys() {
        let mut vnodes = Arena::new();
        let q = 2f64.powi(-53);
        let one = entry(&mut vnodes, 1.0);
        let tiny = entry(&mut vnodes, q);
        let candidate = pair(&mut vnodes, one, tiny);
        let sibling = entry(&mut vnodes, 1.0);
        let parent = pair(&mut vnodes, candidate, sibling);
        let uncle = entry(&mut vnodes, 1.0);
        let _root = pair(&mut vnodes, parent, uncle);
        let mut gnodes: Arena<crate::gnode::GNode<u64, f64>> = Arena::new();
        // A detached fixture has no mutation producer; establish its initial
        // queue from exact keys before the incremental repair drain.
        let mut queue = crate::rebalance::find_violated_nodes(&vnodes);

        assert!(crate::rebalance::is_violated(&vnodes, candidate));
        assert!(queue.contains(&candidate));
        crate::rebalance::rebalance(&mut vnodes, &mut gnodes, &mut queue, u32::MAX, 8);
        assert_eq!(queue, Vec::new());
        assert_eq!(crate::rebalance::find_violated_nodes(&vnodes), Vec::new());
    }
}

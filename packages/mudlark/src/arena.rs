// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Vec-backed arena with free-list reuse and bitset occupancy tracking.
//!
//! Provides O(1) allocation, deallocation, and indexed access.
//! `debug_assert!` guards catch stale internal-slot bugs in development.

use std::fmt;

/// Maximum physical slots supported by the arena's count and slot index.
pub const MAX_ADDRESSABLE_SLOTS: u32 = u32::MAX;

/// A dense, reusable arena for cache-line-sized node types.
///
/// Reusable slots are held on a free list; exhausted public-handle slots
/// remain physical but are never reused. A separate `Vec<u64>` bitset
/// tracks occupancy — cold data, never touched on the hot read/write
/// path. A parallel `Vec<u32>` tracks the generation counter for each
/// slot, allowing generational handle validation (ADR-M-040).
pub struct Arena<T: Default> {
    slots: Vec<T>,
    /// Bitset: bit `i` is set iff slot `i` is occupied.
    occupied: Vec<u64>,
    /// Stack of freed 0-based indices available for reuse.
    free: Vec<u32>,
    /// Number of live entries.
    count: u32,
    /// Generation counter for each slot (incremented on dealloc).
    /// Enables generational handle validation.
    generations: Vec<u32>,
    /// Public identities retire when their final generation is removed.
    retire_exhausted: bool,
    #[cfg(test)]
    slot_limit_for_test: Option<usize>,
}

/// Borrowed physical storage for the archive's independent arena sections.
///
/// No field is derived from occupancy or a recorded count.
pub struct PhysicalArena<'a, T: Default> {
    pub(crate) slots: &'a [T],
    pub(crate) occupied: &'a [u64],
    pub(crate) free: &'a [u32],
    pub(crate) count: u32,
    pub(crate) generations: &'a [u32],
    pub(crate) retire_exhausted: bool,
}

impl<T: Default> Arena<T> {
    /// Create an empty arena.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            slots: Vec::new(),
            occupied: Vec::new(),
            free: Vec::new(),
            count: 0,
            generations: Vec::new(),
            retire_exhausted: false,
            #[cfg(test)]
            slot_limit_for_test: None,
        }
    }

    /// Create an arena whose slots issue public generational handles.
    #[must_use]
    pub const fn with_public_handles() -> Self {
        Self {
            slots: Vec::new(),
            occupied: Vec::new(),
            free: Vec::new(),
            count: 0,
            generations: Vec::new(),
            retire_exhausted: true,
            #[cfg(test)]
            slot_limit_for_test: None,
        }
    }

    /// Number of physical slots, including unoccupied and retired slots.
    #[must_use]
    pub const fn slot_len(&self) -> usize {
        self.slots.len()
    }

    /// Number of live (occupied) entries.
    #[must_use]
    #[inline]
    pub const fn count(&self) -> u32 {
        self.count
    }

    /// Borrow every physical array without interpreting slot identities.
    pub(crate) fn physical(&self) -> PhysicalArena<'_, T> {
        PhysicalArena {
            slots: &self.slots,
            occupied: &self.occupied,
            free: &self.free,
            count: self.count,
            generations: &self.generations,
            retire_exhausted: self.retire_exhausted,
        }
    }

    /// Capacities of the physical arrays, including unused backing storage.
    #[cfg(test)]
    pub(crate) const fn capacities_for_test(&self) -> (usize, usize, usize, usize) {
        (
            self.slots.capacity(),
            self.occupied.capacity(),
            self.free.capacity(),
            self.generations.capacity(),
        )
    }

    /// Allocate a slot, returning its 0-based index and current generation.
    ///
    /// Reuses a previously freed slot if available, otherwise grows
    /// the backing `Vec`.
    ///
    /// # Panics
    ///
    /// Panics with `graph allocation refused: …` if the next count or slot
    /// cannot be represented, or backing storage cannot be reserved.
    pub fn alloc(&mut self, value: T) -> (usize, u32) {
        self.try_alloc(value).unwrap_or_else(|failure| failure.panic_legacy())
    }

    /// Reserve and install a slot, retaining the reason for a normal refusal.
    pub fn try_alloc(&mut self, value: T) -> Result<(usize, u32), crate::rebalance::RepairFailure> {
        use crate::rebalance::RepairFailure;
        let next_count = self
            .count
            .checked_add(1)
            .ok_or(RepairFailure::Allocation("live count exhausted"))?;
        if self.free.is_empty() {
            let index = self.slots.len();
            let max_slots = MAX_ADDRESSABLE_SLOTS as usize;
            #[cfg(test)]
            let max_slots = self.slot_limit_for_test.map_or(max_slots, |limit| limit.min(max_slots));
            if index >= max_slots {
                return Err(RepairFailure::Allocation("slot index exhausted"));
            }
            self.slots
                .try_reserve(1)
                .map_err(|_| RepairFailure::Allocation("slot capacity unavailable"))?;
            self.generations
                .try_reserve(1)
                .map_err(|_| RepairFailure::Allocation("generation capacity unavailable"))?;
            if index / 64 >= self.occupied.len() {
                self.occupied
                    .try_reserve(1)
                    .map_err(|_| RepairFailure::Allocation("occupancy capacity unavailable"))?;
            }
        }
        let index = if let Some(idx) = self.free.pop() {
            let i = idx as usize;
            self.slots[i] = value;
            i
        } else {
            let i = self.slots.len();
            self.slots.push(value);
            // Grow bitset if needed.
            let word = i / 64;
            if word >= self.occupied.len() {
                self.occupied.resize(word + 1, 0);
            }
            // Grow generations; new slots start at generation 0.
            if i >= self.generations.len() {
                self.generations.resize(i + 1, 0);
            }
            i
        };
        self.set_occupied(index, true);
        self.count = next_count;
        let generation = self.generations[index];
        Ok((index, generation))
    }

    /// Deallocate the slot at `index`, returning the stored value
    /// and replacing it with `T::default()`.
    ///
    /// Advances the generation for reusable slots. A public-handle slot at
    /// the final generation is retired instead of wrapping or joining the
    /// free list; internal-only arenas continue to wrap.
    ///
    /// # Panics
    ///
    /// Panics on an allocation failure returned by [`try_dealloc`](Self::try_dealloc),
    /// and on the debug or index checks documented there.
    #[cfg(test)]
    pub fn dealloc(&mut self, index: usize) -> T {
        self.try_dealloc(index).unwrap_or_else(|failure| failure.panic_legacy())
    }

    /// Remove a slot after checking the required free-list capacity.
    ///
    /// # Panics
    ///
    /// Panics if `index` is outside the arena, or if its slot is not occupied
    /// in debug builds. The index conversion panics only if an allocated
    /// index exceeds `u32`, which allocation cannot arrange.
    pub fn try_dealloc(&mut self, index: usize) -> Result<T, crate::rebalance::RepairFailure> {
        debug_assert!(self.is_occupied(index), "Arena::dealloc: slot {index} is not occupied");
        let retire = self.retire_exhausted && self.generations[index] == u32::MAX;
        if !retire {
            self.free
                .try_reserve(1)
                .map_err(|_| crate::rebalance::RepairFailure::Allocation("free-list capacity unavailable"))?;
        }
        let removed = std::mem::take(&mut self.slots[index]);
        self.set_occupied(index, false);
        self.count -= 1;
        if !retire {
            self.generations[index] = self.generations[index].wrapping_add(1);
            self.free.push(u32::try_from(index).expect("allocated arena index fits u32"));
        }
        Ok(removed)
    }

    /// Immutable access to the slot at `index`.
    ///
    /// # Panics (debug only)
    ///
    /// `debug_assert`s that the slot is currently occupied.
    #[must_use]
    #[inline]
    pub fn get(&self, index: usize) -> &T {
        debug_assert!(self.is_occupied(index), "Arena::get: slot {index} is not occupied");
        &self.slots[index]
    }

    /// Mutable access to the slot at `index`.
    ///
    /// # Panics (debug only)
    ///
    /// `debug_assert`s that the slot is currently occupied.
    #[inline]
    pub fn get_mut(&mut self, index: usize) -> &mut T {
        debug_assert!(self.is_occupied(index), "Arena::get_mut: slot {index} is not occupied");
        &mut self.slots[index]
    }

    /// Whether the slot at `index` is currently occupied.
    #[must_use]
    #[inline]
    pub fn is_occupied(&self, index: usize) -> bool {
        let word = index / 64;
        let bit = index % 64;
        word < self.occupied.len() && (self.occupied[word] & (1u64 << bit)) != 0
    }

    /// Current generation counter for slot at `index`.
    ///
    /// Returns 0 for slots that have never been allocated (or whose
    /// internal-only generation has wrapped). Useful for validating generational
    /// handles.
    #[must_use]
    #[inline]
    pub fn generation(&self, index: usize) -> u32 {
        self.generations.get(index).copied().unwrap_or(0)
    }

    #[cfg(test)]
    pub(crate) fn set_generation_for_test(&mut self, index: usize, generation: u32) {
        self.generations[index] = generation;
    }

    #[cfg(test)]
    pub(crate) const fn limit_new_slots_for_test(&mut self, limit: usize) {
        self.slot_limit_for_test = Some(limit);
    }

    /// Iterate over all occupied `(index, &T)` pairs.
    ///
    /// Useful for invariant checking and diagnostics. The iteration
    /// order is by slot index (ascending), not insertion order.
    pub fn iter_occupied(&self) -> impl Iterator<Item = (usize, &T)> + '_ {
        (0..self.slots.len())
            .filter(move |&i| self.is_occupied(i))
            .map(move |i| (i, &self.slots[i]))
    }

    // ── internal helpers ──────────────────────────────────────────

    fn set_occupied(&mut self, index: usize, value: bool) {
        let word = index / 64;
        let bit = index % 64;
        if value {
            self.occupied[word] |= 1u64 << bit;
        } else {
            self.occupied[word] &= !(1u64 << bit);
        }
    }
}

impl<T: Default> Default for Arena<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Default + fmt::Debug> fmt::Debug for Arena<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Arena")
            .field("count", &self.count)
            .field("capacity", &self.slots.len())
            .field("free_list_len", &self.free.len())
            .field("retire_exhausted", &self.retire_exhausted)
            .finish_non_exhaustive()
    }
}

impl<T: Default + Clone> Clone for Arena<T> {
    fn clone(&self) -> Self {
        Self {
            slots: self.slots.clone(),
            occupied: self.occupied.clone(),
            free: self.free.clone(),
            count: self.count,
            generations: self.generations.clone(),
            retire_exhausted: self.retire_exhausted,
            #[cfg(test)]
            slot_limit_for_test: self.slot_limit_for_test,
        }
    }
}

#[cfg(test)]
mod tests {}

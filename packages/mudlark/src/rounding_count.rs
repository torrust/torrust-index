// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Mutation-scoped count of accumulator additions.
//!
//! Each mutation owns a counter frame. A callback may mutate another graph
//! on the same thread; its frame restores the enclosing count even on unwind.
//! Internal eviction steps share their batch frame without opening another.

use std::cell::Cell;

thread_local! {
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
    static COUNT: Cell<Option<u64>> = const { Cell::new(Some(0)) };
    static SUPPRESSED: Cell<u32> = const { Cell::new(0) };
    static DETACHED: Cell<Option<u64>> = const { Cell::new(Some(0)) };
}

pub fn stage() {
    SUPPRESSED.with(|suppressed| {
        if suppressed.get() > 0 {
            DETACHED.with(|count| count.set(count.get().and_then(|current| current.checked_add(1))));
        } else if ACTIVE.with(Cell::get) {
            COUNT.with(|count| count.set(count.get().and_then(|current| current.checked_add(1))));
        }
    });
}

pub fn observation<T>(stages: Option<u32>, compute: impl FnOnce() -> T) -> T {
    let active = ActivePause(ACTIVE.with(|active| active.replace(false)));
    let value = compute();
    let was_active = active.0;
    drop(active);
    if was_active && let Some(stages) = stages {
        COUNT.with(|count| {
            count.set(count.get().and_then(|current| current.checked_add(u64::from(stages))));
        });
    }
    value
}

struct ActivePause(bool);

impl Drop for ActivePause {
    fn drop(&mut self) {
        ACTIVE.with(|active| active.set(self.0));
    }
}

pub struct Scope {
    active: bool,
    count: Option<u64>,
    suppressed: u32,
    detached: Option<u64>,
}

pub struct Pause {
    #[cfg(feature = "dynamic-contour-tracking")]
    start: Option<u64>,
}

impl Pause {
    pub fn new() -> Self {
        SUPPRESSED.with(|suppressed| {
            if suppressed.get() == 0 {
                DETACHED.with(|count| count.set(Some(0)));
            }
            suppressed.set(suppressed.get() + 1);
        });
        Self {
            #[cfg(feature = "dynamic-contour-tracking")]
            start: DETACHED.with(Cell::get),
        }
    }

    #[cfg(feature = "dynamic-contour-tracking")]
    pub fn stages(&self) -> Option<u64> {
        self.start
            .zip(DETACHED.with(Cell::get))
            .and_then(|(start, end)| end.checked_sub(start))
    }
}

impl Drop for Pause {
    fn drop(&mut self) {
        SUPPRESSED.with(|suppressed| suppressed.set(suppressed.get() - 1));
    }
}

pub enum PendingCount {
    Inactive,
    Count(u64),
    Overflow,
}

pub fn pending() -> PendingCount {
    if !ACTIVE.with(Cell::get) {
        PendingCount::Inactive
    } else if let Some(count) = COUNT.with(Cell::get) {
        PendingCount::Count(count)
    } else {
        PendingCount::Overflow
    }
}

impl Scope {
    pub fn begin() -> Self {
        Self {
            active: ACTIVE.with(|active| active.replace(true)),
            count: COUNT.with(|count| count.replace(Some(0))),
            suppressed: SUPPRESSED.with(|suppressed| suppressed.replace(0)),
            detached: DETACHED.with(|detached| detached.replace(Some(0))),
        }
    }

    pub fn finish(self) -> Option<u64> {
        let count = COUNT.with(Cell::get);
        drop(self);
        count
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        COUNT.with(|count| count.set(self.count));
        SUPPRESSED.with(|suppressed| suppressed.set(self.suppressed));
        DETACHED.with(|detached| detached.set(self.detached));
        ACTIVE.with(|active| active.set(self.active));
    }
}

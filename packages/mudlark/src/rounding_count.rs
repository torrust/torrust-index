// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Mutation-scoped count of accumulator additions.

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
    let active = ACTIVE.with(|active| active.replace(false));
    let value = compute();
    ACTIVE.with(|flag| flag.set(active));
    if active && let Some(stages) = stages {
        COUNT.with(|count| {
            count.set(count.get().and_then(|current| current.checked_add(u64::from(stages))));
        });
    }
    value
}

pub struct Scope;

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
    pub fn begin_if_idle() -> Option<Self> {
        if ACTIVE.with(Cell::get) { None } else { Some(Self::begin()) }
    }

    pub fn begin() -> Self {
        ACTIVE.with(|active| active.set(true));
        COUNT.with(|count| count.set(Some(0)));
        Self
    }

    pub fn finish(self) -> Option<u64> {
        drop(self);
        COUNT.with(Cell::get)
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        ACTIVE.with(|active| active.set(false));
    }
}

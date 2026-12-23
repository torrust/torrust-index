// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Background warming thread (S1 async, §ALGO S-11.6).
//!
//! Runs the deferred cell warm-up loop on a dedicated thread, moving
//! cell-tracker noise injection off the `ingest()` path.
//!
//! # Design
//!
//! The thread owns its own `SmallRng` seeded from `noise_seed + 1`
//! (offset to avoid colliding with the main sentinel's RNG sequence).
//! It takes cells out of the staging area one at a time via
//! [`StagingArea::take_highest_priority`], does the expensive noise
//! injection *without holding the lock*, then returns the cell via
//! [`StagingArea::finish_warming`] or [`StagingArea::return_warming`].
//!
//! The main thread notifies the condvar after enqueueing new cells.
//! The thread sleeps on the condvar when there is nothing to warm.
//!
//! # Shutdown
//!
//! The sentinel sets `shutdown` to `true` **under the staging lock** and
//! notifies the condvar. The thread finishes any in-progress batch, then
//! exits. An explicit [`WarmingThreadHandle::shutdown`] joins the worker
//! and records a failed join through `tracing`. Destruction uses the same
//! non-panicking policy, because a destructor must not add a second panic to an
//! unwind already in progress.
//!
//! A worker can also stop without being asked to, by panicking. Nothing about
//! the handle changes when it does, so the owner reaps it at the point where it
//! would otherwise hand the worker more work:
//! [`WarmingThreadHandle::reap_if_finished`] joins a thread that has already
//! stopped, records the failure the same way, and empties the handle so the
//! owner can see that there is no worker left to dispatch to.
//!
//! The lock is what makes the transition observable. The worker holds the
//! staging mutex from the moment it reads the two predicates until
//! `Condvar::wait` releases it, so a writer that stores the flag without
//! that lock can land its store and its notification inside that window:
//! the sleep begins after a notification that has already been delivered
//! to nobody, and nothing wakes the thread again because the predicate it
//! would re-read only changes once. Performing the store under the same
//! mutex places it either before the worker reads the predicate — in which
//! case the worker sees it and never sleeps — or after the worker is
//! already sleeping and the notification can reach it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::JoinHandle;

use rand::SeedableRng;
use rand::rngs::SmallRng;
use torrust_mudlark::Coordinate;

use super::generate_noise_batch;
use super::staging::StagingArea;

// ─── Public handle ──────────────────────────────────────────

/// Handle to the background warming thread.
///
/// Owns the shutdown flag, condvar, and `JoinHandle`, and holds the same
/// staging `Arc<Mutex<StagingArea>>` the sentinel and the worker share.
///
/// # Thread safety
///
/// All fields are `Send + Sync`:
/// - `Arc<AtomicBool>`, `Arc<Condvar>`: trivially `Send + Sync`.
/// - `Arc<Mutex<StagingArea<C>>>`: `Send + Sync` for `C: Coordinate`,
///   and the same allocation the worker waits on.
/// - `Mutex<Option<JoinHandle<()>>>`: `Send + Sync` because
///   `JoinHandle<()>: Send`.
pub struct WarmingThreadHandle<C: Coordinate> {
    shutdown: Arc<AtomicBool>,
    condvar: Arc<Condvar>,
    /// The mutex the worker's `wait` is paired with. The handle keeps it so
    /// the shutdown transition can be made under the lock that governs the
    /// predicate, which is what stops the notification from being lost.
    staging: Arc<Mutex<StagingArea<C>>>,
    /// The join handle is behind a `Mutex` so that `WarmingThreadHandle`
    /// is `Sync` (ADR-S-005 — `SpectralSentinel: Send + Sync`).
    handle: Mutex<Option<JoinHandle<()>>>,
}

impl<C: Coordinate> WarmingThreadHandle<C> {
    /// Spawn the background warming thread.
    ///
    /// # Arguments
    ///
    /// - `staging` — shared staging area (same `Arc` as the sentinel).
    /// - `batch_size` — number of synthetic samples per noise batch.
    /// - `noise_seed` — if `Some`, the thread's RNG is seeded
    ///   deterministically from `seed + 1`. If `None`, seeded from
    ///   system entropy.
    ///
    /// # Errors
    ///
    /// Returns the operating system's own error when it refuses the thread.
    /// A thread is granted by the environment rather than implied by the
    /// arguments, so the refusal reaches callers whose parameters are
    /// entirely sound — a process or user thread limit already reached, an
    /// address space with no room for another stack — and it is handed back
    /// rather than raised, because the caller is the only party that knows
    /// what a sentinel without a warming thread is worth to it.
    pub fn spawn(staging: &Arc<Mutex<StagingArea<C>>>, batch_size: usize, noise_seed: Option<u64>) -> std::io::Result<Self> {
        let shutdown = Arc::new(AtomicBool::new(false));
        let condvar = Arc::new(Condvar::new());

        let thread_staging = Arc::clone(staging);
        let thread_shutdown = Arc::clone(&shutdown);
        let thread_condvar = Arc::clone(&condvar);

        // Offset seed by 1 to avoid colliding with the main RNG.
        let rng = noise_seed.map_or_else(
            || SmallRng::from_rng(&mut rand::rng()),
            |s| SmallRng::seed_from_u64(s.wrapping_add(1)),
        );

        let handle = std::thread::Builder::new().name("sentinel-warming".into()).spawn(move || {
            warming_loop(thread_staging, thread_condvar, thread_shutdown, batch_size, rng);
        })?;

        Ok(Self {
            shutdown,
            condvar,
            staging: Arc::clone(staging),
            handle: Mutex::new(Some(handle)),
        })
    }

    /// Wake the background thread (call after enqueueing new cells).
    pub fn notify(&self) {
        self.condvar.notify_one();
    }

    /// Signal the worker through the predicate guarded by the staging lock.
    fn request_shutdown(&self) {
        {
            let _staging = self.staging.lock().unwrap_or_else(PoisonError::into_inner);
            self.shutdown.store(true, Ordering::Release);
        }
        self.condvar.notify_one();
    }

    /// Signal the thread to stop and wait for it to exit.
    ///
    /// Safe to call multiple times (subsequent calls are no-ops).
    ///
    /// The flag is stored under the staging lock, because that lock is what
    /// the worker's `Condvar::wait` releases: a store made outside it can
    /// fall between the worker reading the predicate and the worker going to
    /// sleep, and the wake-up that followed the store then reaches a thread
    /// that is not yet waiting. The notification itself is sent after the
    /// guard is dropped, so the woken thread does not immediately block on a
    /// mutex this call still holds.
    ///
    /// A poisoned staging mutex is taken as it stands rather than refused.
    /// The lock is poisoned only when the worker panicked while holding it.
    /// A failed join is recorded through `tracing` rather than raised, matching
    /// the sentinel's policy that a background resource failure must not abort
    /// its host.
    pub fn shutdown(&self) {
        self.request_shutdown();

        let handle = self.handle.lock().expect("warming handle poisoned").take();
        let Some(handle) = handle else {
            return;
        };
        if handle.join().is_err() {
            tracing::error!("warming thread panicked during sentinel shutdown");
        }
    }

    /// Join the worker if it has already stopped, reporting whether it had.
    ///
    /// `false` means the worker is still running and the handle is still worth
    /// notifying. `true` means the thread is gone and nothing will serve the
    /// staging area again through this handle, so the owner must stop treating
    /// it as a live worker; the handle is left empty, so a later
    /// [`shutdown`](Self::shutdown) or destruction finds nothing to join and
    /// records nothing twice.
    ///
    /// A failed join is recorded through `tracing` and not raised, the same
    /// policy [`shutdown`](Self::shutdown) and the destructor follow: the
    /// caller is an ingest on the host's own thread, and a background failure
    /// must not take that thread down with it. A clean exit is silent, because
    /// the only way to reach one is a shutdown the owner asked for.
    ///
    /// # Panics
    ///
    /// Panics only if the mutex guarding the join handle is poisoned, which
    /// this type cannot arrange: every one of its own accesses holds that lock
    /// across a `take` and nothing else, and the handle it moves has no
    /// destructor that can unwind.
    pub(crate) fn reap_if_finished(&self) -> bool {
        let finished = {
            let mut slot = self.handle.lock().expect("warming handle poisoned");
            if slot.as_ref().is_some_and(JoinHandle::is_finished) {
                slot.take()
            } else {
                None
            }
        };

        let Some(handle) = finished else {
            return false;
        };
        if handle.join().is_err() {
            tracing::error!("warming thread panicked — the sentinel is warming cells synchronously from here");
        }
        true
    }

    /// Make the worker fail through its ordinary poisoned-staging path and
    /// wait until the failed thread can be joined by the owner.
    #[cfg(test)]
    pub(crate) fn fail_worker_for_test(&self) {
        let staging = Arc::clone(&self.staging);
        let poisoner = std::thread::spawn(move || {
            let _guard = staging.lock().expect("test staging lock must start healthy");
            panic!("test-requested staging poison");
        });
        assert!(poisoner.join().is_err(), "the staging poisoner must fail");
        self.notify();

        loop {
            let finished = self
                .handle
                .lock()
                .expect("warming handle poisoned")
                .as_ref()
                .is_none_or(JoinHandle::is_finished);
            if finished {
                break;
            }
            std::thread::yield_now();
        }

        // The poison made the worker fail, but it is not the condition these
        // tests exercise after that failure. Clearing it isolates the failed
        // join so reset and destruction can follow their ordinary paths.
        self.staging.clear_poison();
    }
}

impl<C: Coordinate> Drop for WarmingThreadHandle<C> {
    fn drop(&mut self) {
        self.request_shutdown();

        let Some(handle) = self.handle.get_mut().unwrap_or_else(PoisonError::into_inner).take() else {
            return;
        };
        if handle.join().is_err() {
            tracing::error!("warming thread panicked during sentinel destruction");
        }
    }
}

// ─── Thread loop ────────────────────────────────────────────

/// Main loop of the background warming thread.
///
/// 1. Wait on the condvar until there is warming work or shutdown.
/// 2. Take the highest-priority cell **out** of the staging area.
/// 3. Release the lock.
/// 4. Perform one noise batch (the expensive part).
/// 5. Re-acquire the lock and put the cell back (or move to ready).
/// 6. Repeat.
///
/// The lock is held only for O(|warming|) queue operations, never
/// during the SVD / noise injection. This keeps contention with the
/// main thread minimal.
#[allow(clippy::needless_pass_by_value)] // Arcs are moved from the thread closure
fn warming_loop<C: Coordinate>(
    staging: Arc<Mutex<StagingArea<C>>>,
    condvar: Arc<Condvar>,
    shutdown: Arc<AtomicBool>,
    batch_size: usize,
    mut rng: SmallRng,
) {
    loop {
        // ── Step 1: Wait for work ───────────────────────
        let work = {
            let mut guard = staging.lock().expect("staging mutex poisoned");

            while !guard.has_warming_work() && !shutdown.load(Ordering::Acquire) {
                guard = condvar.wait(guard).expect("staging condvar poisoned");
            }

            if shutdown.load(Ordering::Acquire) {
                // Shutdown requested — exit immediately. Any remaining
                // warming cells will be discarded by `reset()` / `Drop`.
                break;
            }

            // ── Step 2: Take a cell out ─────────────────
            guard.take_highest_priority()
        };
        // Lock released here.

        // ── Step 3: Do one batch of noise injection ─────
        let Some((gnode, mut wc)) = work else {
            // Spurious wake or concurrent take — loop back.
            continue;
        };

        let noise = generate_noise_batch(wc.cell.width, batch_size, &mut rng);
        let slices: Vec<&[f64]> = noise.iter().map(Vec::as_slice).collect();
        #[allow(clippy::cast_possible_truncation)] // depth ≤ 128, fits u8
        wc.cell.tracker.observe(&slices, wc.cell.depth as u8, true);
        wc.completed_rounds += 1;

        // ── Step 4: Return the cell ─────────────────────
        let mut guard = staging.lock().expect("staging mutex poisoned");

        if wc.is_ready() {
            wc.cell.tracker.seed_cusum_slow_from_baselines();
            wc.cell.tracker.reset_cusum();
            wc.cell.tracker.reset_clip_pressure();
            guard.finish_warming(gnode, wc.cell);
        } else {
            guard.return_warming(gnode, wc);
        }

        drop(guard);
    }
}

// ─── Compile-time safety ────────────────────────────────────

/// Verify `WarmingThreadHandle` is `Send + Sync` so it can live
/// inside `SpectralSentinel` without breaking the sentinel's own
/// `Send + Sync` obligation.
const _: () = {
    const fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<WarmingThreadHandle<u128>>();
};

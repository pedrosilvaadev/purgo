//! Progress reporting for clean plans (PLAN.md step 8.5).
//!
//! Deletion primitives report every removed file through a small callback. [`ProgressTracker`]
//! sums those reports and forwards a [`CleanProgress`] snapshot to the UI, at most once per
//! interval; step changes and the final snapshot are never dropped. The clock is injected so the
//! throttling is testable without real time.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};
use std::time::{Duration, Instant};

use crate::cleaner::{CleanProgress, CleanStep};

/// Default minimum time between two progress events.
pub const EMIT_INTERVAL: Duration = Duration::from_millis(100);

/// Decides whether an event may be sent now. Times are offsets from an arbitrary start.
#[derive(Debug, Clone)]
pub struct Throttle {
    interval: Duration,
    last: Option<Duration>,
}

impl Throttle {
    pub fn new(interval: Duration) -> Self {
        Self {
            interval,
            last: None,
        }
    }

    /// True when an event should be sent at `now`. `force` always allows it. The first call is
    /// always allowed.
    pub fn ready(&mut self, now: Duration, force: bool) -> bool {
        let due = force
            || self
                .last
                .is_none_or(|last| now.saturating_sub(last) >= self.interval);
        if due {
            self.last = Some(now);
        }
        due
    }
}

struct State {
    throttle: Throttle,
    category_id: Option<String>,
    name_key: Option<String>,
    name: Option<String>,
    step: CleanStep,
}

/// Shared by the plan runner and the deletion callbacks (which may run on rayon threads).
pub struct ProgressTracker<'a> {
    sink: &'a (dyn Fn(CleanProgress) + Sync),
    clock: &'a (dyn Fn() -> Duration + Sync),
    total: u32,
    bytes_total: u64,
    done: AtomicU32,
    /// Planned bytes of the targets already finished.
    bytes_base: AtomicU64,
    /// Planned bytes of the target being processed.
    target_bytes: AtomicU64,
    /// Bytes removed so far from the target being processed.
    inflight: AtomicU64,
    files_done: AtomicU64,
    /// Bytes freed before the current target started.
    freed_base: AtomicU64,
    state: Mutex<State>,
}

impl<'a> ProgressTracker<'a> {
    pub fn new(
        total: u32,
        bytes_total: u64,
        interval: Duration,
        clock: &'a (dyn Fn() -> Duration + Sync),
        sink: &'a (dyn Fn(CleanProgress) + Sync),
    ) -> Self {
        Self {
            sink,
            clock,
            total,
            bytes_total,
            done: AtomicU32::new(0),
            bytes_base: AtomicU64::new(0),
            target_bytes: AtomicU64::new(0),
            inflight: AtomicU64::new(0),
            files_done: AtomicU64::new(0),
            freed_base: AtomicU64::new(0),
            state: Mutex::new(State {
                throttle: Throttle::new(interval),
                category_id: None,
                name_key: None,
                name: None,
                step: CleanStep::Deleting,
            }),
        }
    }

    /// Starts a plan item (category or user-picked item).
    pub fn begin_item(
        &self,
        category_id: Option<&str>,
        name_key: Option<&str>,
        name: Option<&str>,
    ) {
        {
            let mut state = self.lock_state();
            state.category_id = category_id.map(str::to_owned);
            state.name_key = name_key.map(str::to_owned);
            state.name = name.map(str::to_owned);
        }
    }

    /// Starts a target: `name` is shown while it is being deleted.
    pub fn begin_target(&self, name: Option<&str>, bytes: u64, freed: u64) {
        self.target_bytes.store(bytes, Ordering::Relaxed);
        self.inflight.store(0, Ordering::Relaxed);
        self.freed_base.store(freed, Ordering::Relaxed);
        {
            let mut state = self.lock_state();
            state.name = name.map(str::to_owned);
        }
    }

    /// Changes the step and always reports it, so the UI never shows a stale one.
    pub fn set_step(&self, step: CleanStep) {
        {
            let mut state = self.lock_state();
            state.step = step;
        }
        self.emit(true);
    }

    /// One or more files were removed (called from deletion primitives, any thread).
    pub fn files_removed(&self, bytes: u64, files: u64) {
        self.inflight.fetch_add(bytes, Ordering::Relaxed);
        self.files_done.fetch_add(files, Ordering::Relaxed);
        self.emit(false);
    }

    /// Files accounted without going through the deletion callback (dry-run, Recycle Bin).
    pub fn add_files(&self, files: u64) {
        self.files_done.fetch_add(files, Ordering::Relaxed);
    }

    /// The current target is over; `freed` is the report total so far.
    pub fn end_target(&self, freed: u64) {
        self.bytes_base.fetch_add(
            self.target_bytes.swap(0, Ordering::Relaxed),
            Ordering::Relaxed,
        );
        self.inflight.store(0, Ordering::Relaxed);
        self.freed_base.store(freed, Ordering::Relaxed);
        self.done.fetch_add(1, Ordering::Relaxed);
        // Leaving a blocking step is always reported.
        let left_step = {
            let mut state = self.lock_state();
            let left = state.step != CleanStep::Deleting;
            state.step = CleanStep::Deleting;
            left
        };
        self.emit(left_step);
    }

    /// Last event of the run: never throttled.
    pub fn finish(&self) {
        {
            let mut state = self.lock_state();
            state.step = CleanStep::Deleting;
        }
        self.emit(true);
    }

    /// A panic in the sink must not silence later events (the final one included).
    fn lock_state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn emit(&self, force: bool) {
        let guard = if force {
            Some(self.lock_state())
        } else {
            // Another thread is already reporting: this event would be dropped anyway.
            match self.state.try_lock() {
                Ok(state) => Some(state),
                Err(TryLockError::Poisoned(err)) => Some(err.into_inner()),
                Err(TryLockError::WouldBlock) => None,
            }
        };
        let Some(mut state) = guard else { return };
        if !state.throttle.ready((self.clock)(), force) {
            return;
        }
        let inflight = self.inflight.load(Ordering::Relaxed);
        let target_bytes = self.target_bytes.load(Ordering::Relaxed);
        let bytes_done = (self.bytes_base.load(Ordering::Relaxed) + inflight.min(target_bytes))
            .min(self.bytes_total);
        (self.sink)(CleanProgress {
            category_id: state.category_id.clone(),
            name_key: state.name_key.clone(),
            current_name: state.name.clone(),
            step: state.step,
            done: self.done.load(Ordering::Relaxed),
            total: self.total,
            freed_bytes: self.freed_base.load(Ordering::Relaxed) + inflight,
            bytes_done,
            bytes_total: self.bytes_total,
            files_done: self.files_done.load(Ordering::Relaxed),
        });
    }
}

/// Wall clock for production use.
pub fn instant_clock() -> impl Fn() -> Duration + Sync {
    let start = Instant::now();
    move || start.elapsed()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn throttle_allows_first_then_waits_for_the_interval() {
        let mut t = Throttle::new(ms(100));
        assert!(t.ready(ms(0), false));
        assert!(!t.ready(ms(50), false));
        assert!(!t.ready(ms(99), false));
        assert!(t.ready(ms(100), false));
        assert!(!t.ready(ms(150), false));
    }

    #[test]
    fn forced_events_pass_and_restart_the_interval() {
        let mut t = Throttle::new(ms(100));
        assert!(t.ready(ms(0), false));
        assert!(t.ready(ms(10), true));
        assert!(!t.ready(ms(100), false));
        assert!(t.ready(ms(110), false));
    }
}

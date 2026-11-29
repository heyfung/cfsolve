//! CPU stage timings, printed when the `CFSOLVE_PROFILE` environment variable is set.

use std::cell::{Cell, RefCell};
use std::cmp::Reverse;
use std::env;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use rustc_hash::FxHashMap;

#[derive(Default)]
struct Timing {
    calls: usize,
    total: Duration,
}

thread_local! {
    static TIMINGS: RefCell<FxHashMap<String, Timing>> = RefCell::default();
    static NATIVE_BYTES: Cell<usize> = const { Cell::new(0) };
}

static ENABLED: LazyLock<bool> = LazyLock::new(|| env::var_os("CFSOLVE_PROFILE").is_some());

/// Returns the current time if profiling is enabled.
pub(crate) fn start() -> Option<Instant> {
    ENABLED.then(Instant::now)
}

/// Counts successful fused byte expressions without timing each byte separately.
pub(crate) fn native_byte() {
    if *ENABLED {
        NATIVE_BYTES.with(|count| count.set(count.get() + 1));
    }
}

/// Adds the time since `started` to `name`'s total. `name` is only called when profiling.
pub(crate) fn record(started: Option<Instant>, name: impl FnOnce() -> String) {
    let Some(started) = started else {
        return;
    };
    let elapsed = started.elapsed();
    TIMINGS.with_borrow_mut(|timings| {
        let timing = timings.entry(name()).or_default();
        timing.calls += 1;
        timing.total += elapsed;
    });
}

/// Prints the slowest timings recorded on this thread for `stage`, then clears them.
pub(crate) fn report(stage: &str) {
    let native_bytes = NATIVE_BYTES.with(|count| count.replace(0));
    if native_bytes > 0 {
        eprintln!("{stage}: native byte expressions: {native_bytes}");
    }
    let mut timings: Vec<(String, Timing)> =
        TIMINGS.with_borrow_mut(|timings| timings.drain().collect());
    timings.sort_unstable_by_key(|(_, timing)| Reverse(timing.total));
    timings.truncate(30);
    for (name, Timing { calls, total }) in timings {
        eprintln!("{stage}: {name}: {calls} calls, {total:?}");
    }
}

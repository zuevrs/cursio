//! A bound of wall time around every test that draws a window (fix139, b405 b).
//!
//! A window that is drawn again at every frame never comes back from a step of the stepped clock: `TestScheduler::advance_clock` runs every
//! task that is ready until none is left, and each draw of such a window is a task that makes the next, so the step has no end, the test
//! stands, and the gate cuts EVERY shard after half an hour with "a test hung" and no name (b382, the model walk; fix131 r4, the strip).
//! `Walk::park` and the `park` of `rest_asks_window_tests` bound the steps that they take themselves, but 135 files step the clock with
//! `cx.executor().advance_clock` and a bound that each of them had to remember would be remembered by the ones that were written after the
//! loop. So the draw itself looks: every element that a window names for the scripts (`probe::mark`, which every window of the app has, in every
//! frame) asks `on_draw`; the first ask of a test starts its clock, and a draw that comes more than `AT_MOST` after it, by the wall clock AND by the CPU
//! clock of the thread, ends the test with a plain message that names the test. The bound is generous (a window test takes seconds, the slowest minutes
//! under the gate's load, and the gate itself gives a test 180 s alone).
//!
//! Mended to the new fact (b2852): the bound was the wall clock alone, "on purpose, since it is the wait that the gate cuts". But a window test stands behind
//! every other window test of the process at the lock of the windows (`probe::lock_window`, taken at each window that it opens), and in a run of the whole crate
//! on a machine that builds beside it a test that opens two dozen windows waited 606 s against 600 and was ended for it (`panel_foot_tests`). A window that is
//! drawn again at every frame RUNS the whole time, and a test that waits does not: the time that the thread ran, from the same first draw, is what has to be over
//! the bound too (`mutate::thread_cpu_time`), and the wall clock is asked first and only decides in favour of the test, since a thread cannot have run longer
//! than the wall says. The gate's own cut of a run is not moved by this: a hang that waits for ever is the gate's, and a loop that draws is this bound's.
//!
//! A test that has a guard of its own, which watches PROGRESS and not the time since the first draw, says so with `own_guard` (the model walk:
//! a night's walk is long on purpose and its watchdog ends it when a step does not end).
//!
//! What it does not see, and must not: the library's scrollbar (`gpui-base-0.7.3/src/scrollbar.rs`, near line 1300) reads `Instant::now` for
//! when its list last moved and runs its idle timer on the executor's clock, so in a stepped test that takes less than 2 s of real time the
//! hold never ends and the timer is set again at each end: one frame every 1.7 s of the stepped clock, for ever (`rest_asks_window_tests`
//! leaves the screens out of its count for this). That is a fault of the two clocks that a test has, not of the window: it asks for a frame
//! and does not draw in a loop, and the step comes back from it each time. It costs no wall time, so this bound is not moved by it.

use super::mutate::thread_cpu_time;
use std::cell::Cell;
use std::time::{Duration, Instant};

/// How much time a test may take from its first draw of a window to a draw that is too late, by the wall clock and by the CPU clock of its thread (see above).
pub const AT_MOST: Duration = Duration::from_secs(600);

std::thread_local! {
    /// When this thread (a test runs on its own) first drew a window.
    static FIRST_DRAW: Cell<Option<Instant>> = const { Cell::new(None) };
    /// What the CPU clock of this thread said at that draw.
    static FIRST_CPU: Cell<Option<Duration>> = const { Cell::new(None) };
    /// CPU time that this thread is taken to have run before the draw that is its first (a test of the bound says so: `move_bound`).
    static CPU_BEFORE: Cell<Duration> = const { Cell::new(Duration::ZERO) };
    /// The bound of this thread: `AT_MOST` unless a test of the bound says otherwise.
    static LIMIT: Cell<Duration> = const { Cell::new(AT_MOST) };
}

/// The test on this thread watches its own progress and is long on purpose, so the bound is not asked of it. The model walk says it (its
/// watchdog ends the process when a walk makes no headway for five minutes): a night's walk of 50,000 steps takes an hour and more, and a
/// bound of the time since its first draw would end it for being long and not for being stuck.
pub fn own_guard() {
    LIMIT.with(|cell| cell.set(Duration::MAX));
}

/// A window is being drawn: ends the test if it has gone on for longer than the bound, by the wall clock and by what its thread ran.
pub fn on_draw() {
    let began = FIRST_DRAW.with(|first| match first.get() {
        Some(at) => at,
        None => {
            let now = Instant::now();
            first.set(Some(now));
            FIRST_CPU.with(|cpu| cpu.set(Some(thread_cpu_time())));
            now
        }
    });
    let (waited, limit) = (began.elapsed(), LIMIT.with(Cell::get));
    // A thread cannot have run for longer than the wall clock says, so a test that is inside the bound by it is in time, and this costs one look at the clock for every draw.
    if waited <= limit {
        return;
    }
    let ran = ran_since_the_first_draw();
    if ran > limit {
        panic!("{}", too_late(std::thread::current().name().unwrap_or("this test"), ran, waited, limit));
    }
}

/// How long this thread has run since its first draw (the CPU clock of the thread), and what it is taken to have run before it.
fn ran_since_the_first_draw() -> Duration {
    let now = thread_cpu_time();
    let first = FIRST_CPU.with(Cell::get).unwrap_or(now);
    now.saturating_sub(first) + CPU_BEFORE.with(Cell::get)
}

/// What a test that is ended says: which test, for how long it ran and how long it was since its first draw, and where to look.
fn too_late(test: &str, ran: Duration, waited: Duration, limit: Duration) -> String {
    format!(
        "{test} has drawn windows for {:.0} s of CPU time since its first draw ({:.0} s of wall time), and its bound is {:.0} s: a window that is drawn again at every \
         frame never comes back from a step of the stepped clock, so the test ends here with this and not at the gate's cut of every shard. \
         Look for a view that asks for a frame at each frame (`notify` in a task that makes the next); `rest_asks_window_tests::park` counts \
         the tasks of one step",
        ran.as_secs_f64(),
        waited.as_secs_f64(),
        limit.as_secs_f64()
    )
}

/// For a test of the bound: gives the thread another bound, and an earlier first draw, until it is dropped.
pub struct Moved {
    limit: Duration,
    first: Option<Instant>,
    first_cpu: Option<Duration>,
    cpu_before: Duration,
}

/// The bound of this thread is `limit` and its first draw was `ago` ago, a time that its thread ran for all of.
pub fn move_bound(limit: Duration, ago: Duration) -> Moved {
    let was = Moved {
        limit: LIMIT.with(|cell| cell.replace(limit)),
        first: FIRST_DRAW.with(Cell::get),
        first_cpu: FIRST_CPU.with(Cell::get),
        cpu_before: CPU_BEFORE.with(Cell::get),
    };
    FIRST_DRAW.with(|first| first.set(Instant::now().checked_sub(ago)));
    FIRST_CPU.with(|cpu| cpu.set(Some(thread_cpu_time())));
    CPU_BEFORE.with(|before| before.set(ago));
    was
}

impl Drop for Moved {
    fn drop(&mut self) {
        LIMIT.with(|cell| cell.set(self.limit));
        FIRST_DRAW.with(|first| first.set(self.first));
        FIRST_CPU.with(|cpu| cpu.set(self.first_cpu));
        CPU_BEFORE.with(|before| before.set(self.cpu_before));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::panic::catch_unwind;

    /// What a panic said, as text.
    fn said(result: std::thread::Result<()>) -> Option<String> {
        let why = result.err()?;
        Some(why.downcast_ref::<String>().cloned().or_else(|| why.downcast_ref::<&str>().map(|text| text.to_string())).unwrap_or_default())
    }

    #[test]
    fn a_draw_in_time_goes_on_and_one_past_the_bound_ends_the_test_with_a_plain_message_that_names_it() {
        let _moved = move_bound(Duration::from_secs(60), Duration::from_secs(59));
        assert_eq!(said(catch_unwind(on_draw)), None, "59 s of 60 is in time");
        let _moved = move_bound(Duration::from_secs(60), Duration::from_secs(61));
        let message = said(catch_unwind(on_draw)).expect("61 s of 60 is too late");
        assert!(message.contains(std::thread::current().name().expect("a test has a name")), "the message names the test: {message}");
        assert!(message.contains("bound is 60 s"), "{message}");
        assert!(message.contains("61 s of wall time"), "{message}");
    }

    #[test]
    fn a_test_that_has_a_guard_of_its_own_is_not_asked_for_the_bound_however_long_it_has_drawn() {
        let _moved = move_bound(Duration::from_secs(60), Duration::from_secs(3 * 3600));
        assert!(said(catch_unwind(on_draw)).is_some(), "three hours is too late for a test that has no guard of its own");
        own_guard();
        assert_eq!(said(catch_unwind(on_draw)), None, "and is nothing to one that watches its own progress");
    }

    #[test]
    fn the_first_draw_of_a_test_starts_its_clock_and_a_second_one_does_not_start_it_again() {
        let _moved = move_bound(Duration::from_secs(60), Duration::ZERO);
        FIRST_DRAW.with(|first| first.set(None));
        FIRST_CPU.with(|cpu| cpu.set(None));
        on_draw();
        let (first, first_cpu) = (FIRST_DRAW.with(Cell::get).expect("the first draw started the clock"), FIRST_CPU.with(Cell::get).expect("and the clock of the thread"));
        on_draw();
        assert_eq!((FIRST_DRAW.with(Cell::get), FIRST_CPU.with(Cell::get)), (Some(first), Some(first_cpu)), "the second draw left them where they were");
    }

    #[test]
    fn what_a_test_moved_is_put_back_when_it_is_done() {
        let state = || (LIMIT.with(Cell::get), FIRST_DRAW.with(Cell::get), FIRST_CPU.with(Cell::get), CPU_BEFORE.with(Cell::get));
        let before = state();
        {
            let _moved = move_bound(Duration::from_secs(1), Duration::from_secs(5));
            assert_eq!(LIMIT.with(Cell::get), Duration::from_secs(1));
            assert_eq!(CPU_BEFORE.with(Cell::get), Duration::from_secs(5), "the five seconds are taken to have been run");
        }
        assert_eq!(state(), before);
    }

    #[test]
    fn a_test_that_waited_past_the_bound_and_drew_for_a_moment_is_in_time_and_one_that_drew_for_all_of_it_is_not() {
        // b2852: a window test stands behind every other window test of the process at the lock of the windows, and a run of the whole crate on a machine that builds beside it made a test wait
        // for most of the bound (`panel_foot_tests`: 606 s against 600). The bound is for a window that is drawn again at every frame, which runs the whole time: what a test waits is not what
        // it draws, so it is the time that its thread ran that is held to the bound.
        let _moved = move_bound(Duration::from_secs(60), Duration::ZERO);
        FIRST_DRAW.with(|first| first.set(Instant::now().checked_sub(Duration::from_secs(61))));
        assert_eq!(said(catch_unwind(on_draw)), None, "61 s since the first draw, and the thread ran for a moment of them: it waited");
        let _moved = move_bound(Duration::from_secs(60), Duration::from_secs(61));
        assert!(said(catch_unwind(on_draw)).is_some(), "61 s since the first draw, and the thread ran for all of them: it drew");
    }

    #[test]
    fn the_bound_is_what_the_gate_waits_for_and_less_than_its_cut_of_a_whole_run() {
        // The gate cuts every shard after 1,800 s and gives a test alone 180 s: the bound lies between, so a loop is named before the cut.
        assert!(AT_MOST > Duration::from_secs(180) && AT_MOST < Duration::from_secs(1800), "{AT_MOST:?}");
    }
}

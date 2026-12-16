//! A readout of the frames for profiling, on request (b2026, F48 of the study of the Thread's feel): started with `CURSIO_FRAME_LOG=<file>` in the
//! environment, the window appends one line for each second in which it drew, so that "it is slow while the Thread streams" is told in numbers:
//!
//! `open -n --env CURSIO_FRAME_LOG=/tmp/cursio-frames.log Cursio.app`
//!
//! `18:41:07 frames=58 main=7.2% late_ms=9 by=workspace:58,thread:40,terminal:12`
//!
//! - `frames` is how many times the window's root view was drawn in the second (`count(FRAMES)`, which `Shell::render` calls): a frame that changed nothing
//!   is not drawn, and the cached views are not drawn again in a frame that draws the window.
//! - `main` is the share of one processor that the window's thread used in the second, the number to keep low.
//! - `late_ms` is the longest that the window's thread came late, in milliseconds, in the second, to a wake that was due: the time that something kept it from its own work.
//!   A window that is hidden has its timers slowed by the system, and says the same: a line of a hidden window is not a stall.
//! - `by` names the other views that were drawn in the second and how many times (`view:times`), the most drawn first (`count`, which the views call when they render), or `none`.
//!   A list of rows counts under `rows-built` each row that it builds in a frame (the rows that it builds over and under its box too), so a second of a scroll says how many rows a frame cost.
//! - `load` is the machine's load average over the last minute at the end of the second, where the system says it: a second that was measured is read with it.
//!
//! GPUI has its own profiler, with the time inside each draw, behind the feature `profiler` of `gpui-kit`; it needs a crate that is not in the lock file,
//! so this is what a build as it ships can tell. Without the variable nothing here runs: a view that counts looks at one cell and goes on.

use gpui_kit::App;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Write as _;
use std::time::{Duration, Instant};

/// The name that counts the frames: the window's root view.
pub const FRAMES: &str = "shell";

/// How often the line is written, and how often the task looks at how late it is (the longest of the ticks in a second is what `late_ms` says).
const PERIOD: Duration = Duration::from_secs(1);
const TICK: Duration = Duration::from_millis(100);

/// How many of the other views a line names.
const NAMED: usize = 6;

thread_local! {
    /// What the views have counted since the last line, and none where the log was not asked for. The window is one thread, so a count is one look at
    /// this cell and an increment, or one look and nothing.
    static COUNTS: RefCell<Option<BTreeMap<&'static str, u32>>> = const { RefCell::new(None) };
}

/// A view says that it was drawn: called from its `render`. Nothing happens where the log was not asked for.
pub fn count(view: &'static str) {
    COUNTS.with(|counts| {
        if let Some(counts) = counts.borrow_mut().as_mut() {
            *counts.entry(view).or_default() += 1;
        }
    });
}

/// What one second was.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Second {
    pub counts: BTreeMap<&'static str, u32>,
    /// The share of one processor that the window's thread used, where the system tells it.
    pub main: Option<f64>,
    /// The longest that a wake came after it was due.
    pub late: Duration,
    /// The machine's load average over the last minute, where the system says it.
    pub load: Option<f64>,
}

/// The line for a second, or none where the window drew nothing in it: a still window writes nothing, so a file that is left running does not grow.
pub(crate) fn line(clock: &str, second: &Second) -> Option<String> {
    let frames = *second.counts.get(FRAMES).filter(|frames| **frames > 0)?;
    let mut named: Vec<(&&str, &u32)> = second.counts.iter().filter(|(view, _)| **view != FRAMES).collect();
    // The most drawn first, and the names in order among the ones drawn as often.
    named.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    let by = named.iter().take(NAMED).map(|(view, times)| format!("{view}:{times}")).collect::<Vec<_>>().join(",");
    let by = if by.is_empty() { "none".to_string() } else { by };
    let main = second.main.map_or_else(|| "?".to_string(), |main| format!("{main:.1}%"));
    // One `key=value` for each part, so that a line is read by splitting it at the blanks.
    let mut parts = vec![clock.to_string(), format!("frames={frames}"), format!("main={main}"), format!("late_ms={}", second.late.as_millis()), format!("by={by}")];
    parts.extend(second.load.filter(|load| load.is_finite()).map(|load| format!("load={load:.2}")));
    Some(parts.join(" "))
}

/// The machine's load average over the last minute, where the system says it (a call that is made, not a program that is started). Windows keeps no such
/// number, so a line of the log has no `load` there and keeps all the rest: the answer is none, which is what the system says, not a guess.
pub(crate) fn machine_load() -> Option<f64> {
    #[cfg(unix)]
    {
        let mut average = [0.0_f64];
        // SAFETY: `getloadavg` writes at most as many numbers as it is asked for, and one is asked for into a buffer of one.
        let got = unsafe { libc::getloadavg(average.as_mut_ptr(), 1) };
        (got == 1).then_some(average[0])
    }
    #[cfg(windows)]
    {
        None
    }
}

/// The share of one processor that a thread used between two readings of its CPU time, over `wall` seconds, or none where either reading is missing.
pub(crate) fn share(before: Option<Duration>, now: Option<Duration>, wall: Duration) -> Option<f64> {
    let used = now?.saturating_sub(before?);
    Some(100.0 * used.as_secs_f64() / wall.as_secs_f64().max(f64::EPSILON))
}

/// The CPU time that the calling thread has used.
#[cfg(unix)]
fn thread_cpu() -> Option<Duration> {
    // SAFETY: `ts` is zeroed and the call writes it in place.
    let mut ts: libc::timespec = unsafe { std::mem::zeroed() };
    // SAFETY: `ts` is a `timespec` that lives for the call.
    let told = unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    (told == 0).then(|| Duration::new(ts.tv_sec.max(0) as u64, ts.tv_nsec.clamp(0, 999_999_999) as u32))
}

/// The same on Windows, which counts it in the kernel and in the program together (`os_query::thread_cpu`).
#[cfg(windows)]
fn thread_cpu() -> Option<Duration> {
    crate::os_query::thread_cpu()
}

/// Takes what has been counted since the last call.
fn take() -> BTreeMap<&'static str, u32> {
    COUNTS.with(|counts| counts.borrow_mut().as_mut().map(std::mem::take)).unwrap_or_default()
}

/// Tests: the views begin to count the frames they draw, as they do where the log is asked for, so that a test of a window can read how many frames a
/// stretch of seconds cost each view. The counts are of this thread, which is the test's own.
#[cfg(test)]
pub(crate) fn count_in_test() {
    COUNTS.with(|counts| *counts.borrow_mut() = Some(BTreeMap::new()));
}

/// Tests: what the views drew since the last call (or since `count_in_test`); the counting goes on.
#[cfg(test)]
pub(crate) fn drawn_in_test() -> BTreeMap<&'static str, u32> {
    take()
}

/// Tests: the views count no more, so that the next test on this thread begins with a log that was not asked for.
#[cfg(test)]
pub(crate) fn stop_counting_in_test() {
    COUNTS.with(|counts| *counts.borrow_mut() = None);
}

/// Appends a line to the file. A line that cannot be written is let go: a log never stops the window.
fn append(path: &std::path::Path, text: &str) {
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{text}");
    }
}

/// What the environment says under `name`, when it says something. The name of a variable is not a text of the window, and a call that takes one is how the
/// scan of the window's texts knows it.
fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

/// Starts the log when the environment asks for it: from now the views' counts are kept, and a task of the window's own thread writes them once a second.
pub fn start(cx: &mut App) {
    let Some(path) = env("CURSIO_FRAME_LOG").map(std::path::PathBuf::from) else {
        return;
    };
    COUNTS.with(|counts| *counts.borrow_mut() = Some(BTreeMap::new()));
    cx.spawn(async move |cx| {
        // The task runs on the window's thread, so this is the thread whose time is measured.
        let mut cpu = thread_cpu();
        let mut began = Instant::now();
        let mut due = began + TICK;
        let mut late = Duration::ZERO;
        loop {
            cx.background_executor().timer(TICK).await;
            let now = Instant::now();
            late = late.max(now.saturating_duration_since(due));
            due = now + TICK;
            let wall = now.saturating_duration_since(began);
            if wall < PERIOD {
                continue;
            }
            let used = thread_cpu();
            let second = Second { counts: take(), main: share(cpu, used, wall), late: std::mem::take(&mut late), load: machine_load() };
            cpu = used;
            began = now;
            if let Some(text) = line(&crate::loadmeter::clock_hms(crate::loadmeter::now_unix()), &second) {
                append(&path, &text);
            }
        }
    })
    .detach();
}

#[cfg(all(test, windows))]
mod cpu_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn second(counts: &[(&'static str, u32)], main: Option<f64>, late_ms: u64) -> Second {
        Second { counts: counts.iter().copied().collect(), main, late: Duration::from_millis(late_ms), load: None }
    }

    #[test]
    fn a_second_with_frames_is_one_line_with_the_views_most_drawn_first() {
        let busy = second(&[("shell", 58), ("workspace", 58), ("thread", 40), ("terminal", 12)], Some(7.24), 9);
        assert_eq!(line("18:41:07", &busy).as_deref(), Some("18:41:07 frames=58 main=7.2% late_ms=9 by=workspace:58,thread:40,terminal:12"));
    }

    #[test]
    fn a_line_ends_with_the_load_where_the_machine_says_it_and_with_nothing_else_where_it_does_not() {
        let mut busy = second(&[("shell", 58), ("rows-built", 700)], Some(7.24), 9);
        busy.load = Some(3.456);
        assert_eq!(line("18:41:07", &busy).as_deref(), Some("18:41:07 frames=58 main=7.2% late_ms=9 by=rows-built:700 load=3.46"));
        busy.load = Some(f64::NAN);
        assert_eq!(line("18:41:07", &busy).as_deref(), Some("18:41:07 frames=58 main=7.2% late_ms=9 by=rows-built:700"), "a load that is no number is left out");
    }

    #[test]
    fn views_drawn_as_often_are_in_the_order_of_their_names_and_the_line_names_six() {
        let many = second(&[("shell", 10), ("a", 3), ("b", 3), ("c", 3), ("d", 2), ("e", 2), ("f", 2), ("g", 1)], Some(1.0), 0);
        assert_eq!(line("t", &many).as_deref(), Some("t frames=10 main=1.0% late_ms=0 by=a:3,b:3,c:3,d:2,e:2,f:2"));
    }

    #[test]
    fn a_second_with_no_frame_writes_nothing_and_a_frame_with_no_other_view_says_none() {
        assert_eq!(line("t", &second(&[], Some(0.1), 0)), None, "a still window writes nothing, so a file that is left running does not grow");
        assert_eq!(line("t", &second(&[("thread", 4)], Some(0.1), 0)), None, "views that were drawn with no frame of the root are no frames");
        assert_eq!(line("t", &second(&[("shell", 3)], None, 250)).as_deref(), Some("t frames=3 main=? late_ms=250 by=none"));
    }

    #[test]
    fn the_share_is_the_cpu_time_used_over_the_wall_time_and_none_where_a_reading_is_missing() {
        let ms = Duration::from_millis;
        // 72 ms of 1000 is 7.2 up to the last digit of a float (100 * 0.072 is 7.199999999999999).
        assert!(share(Some(ms(100)), Some(ms(172)), ms(1000)).is_some_and(|share| (share - 7.2).abs() < 1e-9));
        assert_eq!(share(None, Some(ms(172)), ms(1000)), None);
        assert_eq!(share(Some(ms(100)), None, ms(1000)), None);
        assert_eq!(share(Some(ms(200)), Some(ms(100)), ms(1000)), Some(0.0), "a clock that went back is no negative share");
    }

    #[test]
    fn a_view_counts_only_where_the_log_was_asked_for() {
        count("thread");
        assert!(take().is_empty(), "no log, nothing kept");
        COUNTS.with(|counts| *counts.borrow_mut() = Some(BTreeMap::new()));
        count("thread");
        count("thread");
        count(FRAMES);
        let kept = take();
        assert_eq!(kept.get("thread"), Some(&2));
        assert_eq!(kept.get(FRAMES), Some(&1));
        assert!(take().is_empty(), "what was taken is not counted twice");
        count("thread");
        assert_eq!(take().get("thread"), Some(&1), "and the log goes on counting after a take");
    }

    #[test]
    fn a_line_is_appended_and_a_place_that_cannot_be_written_is_let_go() {
        let scratch = crate::testkit::scratch::Scratch::new("frame_log");
        let folder = scratch.create();
        let file = folder.join("frames.log");
        append(&file, "first");
        append(&file, "second");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "first\nsecond\n");
        append(&folder.join("no/such/folder/frames.log"), "lost");
    }
}

//! A readout of how the window starts, on request: with `CURSIO_START_LOG=<file>` in the environment, each step that a person waits for at the start
//! (the first frame, the tabs, the list of sessions, the listening to a project's folder) appends one line, so that "it is slow to open with a big home"
//! is told in milliseconds and not by feel:
//!
//! `1796905000123 412 first_frame`
//!
//! - the first number is the wall clock in milliseconds since 1970, so that whoever started the program can take the moment it began from it (the time
//!   before `main` is theirs to count);
//! - the second is the time since this program first looked at the clock, at the head of `app::run`;
//! - then the name of the step and, where it counted something, what it counted (`sessions_read 200 rows`).
//!
//! A step that can happen more than once (a folder listened to, a list read again) says `note` and is written each time; one that is only the first of
//! its kind says `once`. Without the variable nothing here runs: a step looks at one cell and goes on, and a line that cannot be written is let go, as the
//! readout of the frames does (`frame_log.rs`).

use std::fmt::Display;
use std::io::Write as _;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The open file, the moment the program first looked at the clock, and the steps that were said `once` already.
struct Log {
    file: Mutex<std::fs::File>,
    began: Instant,
    seen: Mutex<Vec<&'static str>>,
}

static LOG: OnceLock<Option<Log>> = OnceLock::new();

/// What the environment says under `name`, when it says something. The name of a variable is not a text of the window, and a call that takes one is how the
/// scan of the window's texts knows it.
fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

/// The log, opened at the first look and never again: none where the environment does not ask for one or the file cannot be opened.
fn log() -> Option<&'static Log> {
    LOG.get_or_init(|| {
        let path = env("CURSIO_START_LOG")?;
        let file = std::fs::OpenOptions::new().create(true).append(true).open(path).ok()?;
        Some(Log { file: Mutex::new(file), began: Instant::now(), seen: Mutex::new(Vec::new()) })
    })
    .as_ref()
}

fn held<T>(slot: &Mutex<T>) -> MutexGuard<'_, T> {
    slot.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The line for a step at the given moments: the wall clock in milliseconds, the milliseconds since the first look, the step and what it counted.
fn line(wall_ms: u128, since_ms: u128, step: &str, detail: &str) -> String {
    if detail.is_empty() { format!("{wall_ms} {since_ms} {step}") } else { format!("{wall_ms} {since_ms} {step} {detail}") }
}

fn write(log: &Log, step: &str, detail: &str) {
    let wall = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
    let text = line(wall, log.began.elapsed().as_millis(), step, detail);
    let _ = writeln!(held(&log.file), "{text}");
}

/// The moment the program began its own work, whether or not a readout was asked for.
static BEGAN: OnceLock<Instant> = OnceLock::new();

/// Starts the clock where the program begins its own work. Called once at the head of `app::run`; a later step that comes first starts it as well, a little late.
pub fn begin() {
    BEGAN.get_or_init(Instant::now);
    let _ = log();
}

/// How long ago the program began its own work. A test, and a program that never began, are old: nothing that waits for the start waits for it there.
pub fn age() -> Duration {
    if cfg!(test) {
        return Duration::from_secs(3600);
    }
    BEGAN.get().map_or(Duration::from_secs(3600), Instant::elapsed)
}

/// How much of `calm` is left before the program is that old: what is not needed for the first frame waits that long, and nothing waits once it has passed.
pub fn calm_left(calm: Duration) -> Duration {
    calm.saturating_sub(age())
}

/// Says that a step happened, each time it does, and what it counted.
pub fn note(step: &'static str, detail: impl Display) {
    if let Some(log) = log() {
        write(log, step, &detail.to_string());
    }
}

/// Says that a step happened the first time it does, and nothing after.
pub fn once(step: &'static str) {
    once_with(step, "");
}

/// `once`, with what the step counted.
pub fn once_with(step: &'static str, detail: impl Display) {
    let Some(log) = log() else { return };
    {
        let mut seen = held(&log.seen);
        if seen.contains(&step) {
            return;
        }
        seen.push(step);
    }
    write(log, step, &detail.to_string());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_the_two_clocks_the_step_and_what_it_counted() {
        assert_eq!(line(1796905000123, 412, "first_frame", ""), "1796905000123 412 first_frame");
        assert_eq!(line(1796905000999, 1000, "sessions_read", "200 rows"), "1796905000999 1000 sessions_read 200 rows");
    }

    #[test]
    fn a_step_with_no_log_asked_for_does_nothing_and_costs_no_panic() {
        // No test sets the variable, so the log is none for the whole process and every call here goes by.
        begin();
        note("watch", "/some/folder");
        once("first_frame");
        once_with("tabs_drawn", 3);
    }
}

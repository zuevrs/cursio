//! What the libraries under the window have to say, for whoever asks. Two places may hear it, each its own way:
//!
//! - standard error, with `CURSIO_LOG=1` in the environment: their warnings and notes, as they are said. The macOS notification code, for one,
//!   reports there whether the user allowed notifications.
//! - the window's own log (`window.log`, `window_log.rs`), from the level that the config's `log_level` names (b3638; the row `Log level` of Settings,
//!   Diagnostics). It is `off` unless a person chose another, so a window keeps nothing that a library says by itself. A line is made safe before it is
//!   kept, as the words of a panic are (`window_log::clean`: what stands between quotes, a path, an address or a long token is left out), and the file
//!   stays within its bound.

use crate::config::LogLevel;
use log::{Level, LevelFilter, Log, Metadata, Record};
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

struct Router;

/// Whether `CURSIO_LOG` asked for the lines on standard error.
static TO_STDERR: AtomicBool = AtomicBool::new(false);

/// How many levels of the `log` crate the window's log keeps, from the most serious down: none, errors, warnings and errors, or those and notes.
static KEPT: AtomicU8 = AtomicU8::new(0);

thread_local! {
    /// Whether this thread is writing a line of the log now: a line that the writing itself would make is let go, never written in its turn.
    static WRITING: Cell<bool> = const { Cell::new(false) };
}

/// The number of levels that a choice keeps (`KEPT`).
fn depth(level: LogLevel) -> u8 {
    match level {
        LogLevel::Off => 0,
        LogLevel::Error => 1,
        LogLevel::Warn => 2,
        LogLevel::Info => 3,
    }
}

/// Whether a line of this level is kept when the log keeps `levels` of them: the levels of the `log` crate run from 1 (an error) up, and the log keeps the first `levels`.
fn kept_at(levels: u8, level: Level) -> bool {
    levels > 0 && level as usize <= usize::from(levels)
}

/// The most that any hearer wants of the libraries, which is what the `log` crate lets through to `Router` at all.
fn most_wanted() -> LevelFilter {
    let kept = match KEPT.load(Ordering::Relaxed) {
        0 => LevelFilter::Off,
        1 => LevelFilter::Error,
        2 => LevelFilter::Warn,
        _ => LevelFilter::Info,
    };
    if TO_STDERR.load(Ordering::Relaxed) { kept.max(LevelFilter::Info) } else { kept }
}

/// A library's line as the window's log keeps it: the level, where it was said (the first two parts of the module's path, which is the program's own and never a person's) and the
/// words, made safe.
fn kept_words(level: Level, target: &str, said: &str) -> String {
    let place: Vec<&str> = target.split("::").take(2).collect();
    format!("{} {}: {}", level.as_str().to_lowercase(), place.join("::"), crate::window_log::clean(said, 300))
}

impl Log for Router {
    fn enabled(&self, metadata: &Metadata) -> bool {
        (TO_STDERR.load(Ordering::Relaxed) && metadata.level() <= Level::Info) || kept_at(KEPT.load(Ordering::Relaxed), metadata.level())
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        if TO_STDERR.load(Ordering::Relaxed) && record.level() <= Level::Info {
            // Where it was said, when the library says where: a message with no
            // target is of little use without it.
            match (record.file(), record.line()) {
                (Some(file), Some(line)) if record.target().is_empty() => {
                    eprintln!("cursio: {} ({file}:{line}): {}", record.level(), record.args())
                }
                _ => eprintln!("cursio: {} {}: {}", record.level(), record.target(), record.args()),
            }
        }
        if kept_at(KEPT.load(Ordering::Relaxed), record.level()) && !WRITING.replace(true) {
            crate::window_log::note(&kept_words(record.level(), record.target(), &record.args().to_string()));
            WRITING.set(false);
        }
    }

    fn flush(&self) {}
}

/// Starts reporting: the lines on standard error when asked to, and whatever level the window's log is told to keep (`keep`) after this.
pub fn init() {
    TO_STDERR.store(std::env::var_os("CURSIO_LOG").is_some_and(|value| !value.is_empty()), Ordering::Relaxed);
    if log::set_logger(&Router).is_ok() {
        log::set_max_level(most_wanted());
    }
}

/// The window's log keeps what the libraries say from this level on: the config's `log_level`, read at the start and again when the file changes. `off` keeps nothing.
pub fn keep(level: LogLevel) {
    KEPT.store(depth(level), Ordering::Relaxed);
    log::set_max_level(most_wanted());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_kept_when_its_level_is_among_the_ones_that_the_choice_keeps_and_off_keeps_none() {
        let choices = [LogLevel::Off, LogLevel::Error, LogLevel::Warn, LogLevel::Info];
        for (level, kept) in [
            (Level::Error, [false, true, true, true]),
            (Level::Warn, [false, false, true, true]),
            (Level::Info, [false, false, false, true]),
            (Level::Debug, [false; 4]),
            (Level::Trace, [false; 4]),
        ] {
            for (choice, want) in choices.into_iter().zip(kept) {
                assert_eq!(kept_at(depth(choice), level), want, "{level:?} with {choice:?}");
            }
        }
    }

    #[test]
    fn a_library_line_is_kept_as_one_short_line_with_nothing_private_in_it() {
        let said = "could not open \"/Users/anna/notes.txt\": /Users/anna/x is gone for anna@example.com with token=abc\nand a second line";
        let line = kept_words(Level::Warn, "gpui_kit::input::keys", said);
        assert!(line.starts_with("warn gpui_kit::input: could not open"), "{line}");
        for gone in ["/Users", "anna", "notes.txt", "token=abc", "second line"] {
            assert!(!line.contains(gone), "{gone} is kept in {line:?}");
        }
        assert!(!line.contains('\n'), "{line:?}");
        // A line that says nothing private is kept as it is, so it can be read.
        assert_eq!(kept_words(Level::Error, "wgpu", "device lost"), "error wgpu: device lost");
    }
}

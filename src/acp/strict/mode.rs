//! What strict mode does with a verdict (`strict`, fix135 `s2`): nothing, a line in the log, or a panic.
//!
//! `CURSIO_ACP_STRICT=off|warn|fail` says which. The default is `fail` in a unit test and `warn` in the offscreen app, which the scripts, the
//! end to end suite and the golden check run. Two more variables are for a script that reads what happened:
//!
//! * `CURSIO_ACP_STRICT_LOG=FILE`: each violation is one line `acp-strict: METHOD: reason`, appended to the file. Without it the line goes to
//!   the standard error of the program that built the request, which is a pane's terminal.
//! * `CURSIO_ACP_STRICT_TALLY=FILE`: each message that was checked is one line `METHOD<TAB>kind<TAB>verdict` (the kind is `request`, `answer`,
//!   `notice` or `refusal`; the verdict `valid`, `unstable`, `extension`, `invalid` or `unmatched`: an answer to a request that was not heard),
//!   so that a run can say how many lines it checked and of which methods, and not only that it had no violation.
//!
//! The counts and the lines of a unit test are those of its own thread (the tests run on many threads at once), so a test can say what it did.

use super::table::Verdict;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// What a violation does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Nothing is checked.
    Off,
    /// A violation is written down and counted, and the program goes on.
    Warn,
    /// A violation is a panic that names the line.
    Fail,
}

impl Mode {
    /// The mode that a variable's words name; no words, or words that are none of the three, give `otherwise`.
    pub(crate) fn named(words: Option<&str>, otherwise: Mode) -> Mode {
        match words.map(str::trim) {
            Some("off") => Mode::Off,
            Some("warn") => Mode::Warn,
            Some("fail") => Mode::Fail,
            _ => otherwise,
        }
    }

    /// The mode of a variable's words in this build: a unit test fails at once, the scripted app writes the violation down and goes on.
    pub(crate) fn from_words(words: Option<&str>) -> Mode {
        Mode::named(words, if cfg!(test) { Mode::Fail } else { Mode::Warn })
    }
}

#[cfg(test)]
pub(crate) use self::seen::{Counts, counts, with_mode, written};

fn from_env() -> Mode {
    static MODE: OnceLock<Mode> = OnceLock::new();
    *MODE.get_or_init(|| Mode::from_words(std::env::var("CURSIO_ACP_STRICT").ok().as_deref()))
}

/// The mode of this thread: the one a test asked for with `with_mode`, or the environment's.
pub(crate) fn mode() -> Mode {
    #[cfg(test)]
    if let Some(mode) = seen::INSTEAD.with(std::cell::Cell::get) {
        return mode;
    }
    from_env()
}

fn sinks() -> &'static (Option<PathBuf>, Option<PathBuf>) {
    static SINKS: OnceLock<(Option<PathBuf>, Option<PathBuf>)> = OnceLock::new();
    SINKS.get_or_init(|| {
        let file = |name: &str| std::env::var_os(name).filter(|path| !path.is_empty()).map(PathBuf::from);
        (file("CURSIO_ACP_STRICT_LOG"), file("CURSIO_ACP_STRICT_TALLY"))
    })
}

/// Appends a line to a file, whole in one write; a file that cannot be written is not a reason to stop the program that is checked.
fn append(path: &Path, line: &str) {
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(format!("{line}\n").as_bytes());
    }
}

/// Says what became of one message: writes it in the tally, and writes the violation down or stops, as the mode says.
pub(crate) fn report(mode: Mode, kind: &str, method: &str, verdict: &Verdict) {
    let (log, tally) = sinks();
    report_to(mode, kind, method, verdict, log.as_deref(), tally.as_deref());
}

/// `report` with the two files given, so that a test can ask for its own.
pub(crate) fn report_to(mode: Mode, kind: &str, method: &str, verdict: &Verdict, log: Option<&Path>, tally: Option<&Path>) {
    let word = match verdict {
        Verdict::Valid => "valid",
        Verdict::Unstable => "unstable",
        Verdict::Extension => "extension",
        Verdict::Invalid(_) => "invalid",
    };
    #[cfg(test)]
    seen::COUNTS.with(|counts| {
        let mut counts = counts.borrow_mut();
        match verdict {
            Verdict::Valid => counts.valid += 1,
            Verdict::Unstable => counts.unstable += 1,
            Verdict::Extension => counts.extension += 1,
            Verdict::Invalid(_) => counts.invalid += 1,
        }
    });
    if let Some(path) = tally {
        append(path, &format!("{method}\t{kind}\t{word}"));
    }
    let Verdict::Invalid(why) = verdict else { return };
    let line = format!("acp-strict: {method}: {why}");
    match mode {
        Mode::Off => {}
        Mode::Fail => panic!("{line}"),
        Mode::Warn => {
            #[cfg(test)]
            seen::LINES.with(|lines| {
                let mut lines = lines.borrow_mut();
                if lines.len() >= 64 {
                    lines.remove(0);
                }
                lines.push(line.clone());
            });
            match log {
                Some(path) => append(path, &line),
                None if cfg!(test) => {}
                None => eprintln!("{line}"),
            }
        }
    }
}

/// An answer whose request was not heard: said in the tally, and judged by nothing.
pub(crate) fn unmatched() {
    #[cfg(test)]
    seen::COUNTS.with(|counts| counts.borrow_mut().unmatched += 1);
    if let Some(path) = &sinks().1 {
        append(path, "(an answer)\tanswer\tunmatched");
    }
}

/// What a unit test reads back: its own thread's counts and lines, and a way to ask for a mode for a while.
#[cfg(test)]
mod seen {
    use super::Mode;
    use std::cell::{Cell, RefCell};

    thread_local! {
        pub(super) static INSTEAD: Cell<Option<Mode>> = const { Cell::new(None) };
        pub(super) static COUNTS: RefCell<Counts> = RefCell::new(Counts::default());
        pub(super) static LINES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    /// How many messages this thread checked, by what the check said.
    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub(crate) struct Counts {
        pub(crate) valid: usize,
        pub(crate) unstable: usize,
        pub(crate) extension: usize,
        pub(crate) invalid: usize,
        /// Answers to a request that was not heard, so that nothing could be said of them.
        pub(crate) unmatched: usize,
    }

    /// Runs `run` with `mode` on this thread, for a test of what a mode does and for a test that builds a line on purpose that no agent takes.
    /// The count and the lines begin again at its start, so that what `counts` and `written` say inside is what `run` did.
    pub(crate) fn with_mode<T>(mode: Mode, run: impl FnOnce() -> T) -> T {
        struct Restore(Option<Mode>);
        impl Drop for Restore {
            fn drop(&mut self) {
                INSTEAD.with(|slot| slot.set(self.0));
            }
        }
        let _restore = Restore(INSTEAD.with(|slot| slot.replace(Some(mode))));
        COUNTS.with(|counts| *counts.borrow_mut() = Counts::default());
        LINES.with(|lines| lines.borrow_mut().clear());
        run()
    }

    /// What this thread has checked since it began.
    pub(crate) fn counts() -> Counts {
        COUNTS.with(|counts| counts.borrow().clone())
    }

    /// The violations that this thread wrote down, oldest first (the last 64).
    pub(crate) fn written() -> Vec<String> {
        LINES.with(|lines| lines.borrow().clone())
    }
}

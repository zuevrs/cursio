//! The line of OpenCode that is on this computer (`Line::here`), and what its 2 line changes about how its own screen is begun and joined.
//!
//! OpenCode 2 keeps the protocol that a Thread talks and changes the program around it. Its top-level `--help` (2.4.4) lists `--standalone`, `--server URL`, `--auto`, `--continue`,
//! `--session` and `--prompt` and nothing else: `--model` and `--agent` belong to `opencode run`, so a screen begun with either printed an error and ended; and `opencode attach` is
//! gone, a second screen onto a server being `--server URL --session ID`. The card is a table of facts and cannot say which of the two programs a person has, so it says the 1 line and
//! this file sets it aside where the program that is on the computer is of the 2 line, the way `cursor::kind` does for Cursor Agent: read from the program's own `--version` line, kept
//! for the file that said it, and never asked on the window's thread.
//!
//! What a start of the 2 line leaves behind is not ours to take away: its own screen begins a service of its own (`opencode serve --service`, on 127.0.0.1 port 49374) when none runs,
//! and the service stays after the pane is closed, until `opencode service stop`, shared by every screen of one home. A second program under ANOTHER home cannot begin while it runs
//! (the port is fixed). Cursio stops none of it and puts no `--standalone` on a line, which would keep a screen from sharing what the service keeps.

use super::{Line, SPEC};
use crate::chat::Setting;
use crate::vendors::join::Door;
use crate::vendors::{VendorId, VendorSpec};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// How long what `Line::here` found is trusted without looking at the program's file again: the window asks while it builds a line or a menu, and the answer changes only when the
/// program does.
const MEMO_FOR: Duration = Duration::from_secs(60);

/// What `Line::here` found, and when.
static MEMO: Mutex<Option<(Instant, Line)>> = Mutex::new(None);

/// Whether a thread is asking the program now: one at a time, however often `Line::here` is asked while it runs.
static ASKING: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// What a test says the program is, for its own thread (`forced`); nothing outside a test ever sets it.
    static FORCED: std::cell::Cell<Option<Line>> = const { std::cell::Cell::new(None) };
}

/// The door of a second screen onto a session that a server holds, on the 2 line: `opencode --server URL --session ID`. What is NOT known is whether the program's `serve` can be
/// given a password at all (its `--help` lists `--hostname`, `--port`, `--cors`, `--service` and `--stdio`, and no password flag) and so which variable a screen would read one from:
/// the door names none, and a server that asks for a password is met by a screen that asks for it itself. The door was written from the program's help and was not run: no test
/// starts a real program.
pub(crate) const JOIN_TWO: Door = Door::Server { attach: &["--server", "{address}", "--session", "{id}"], password: None };

impl VendorSpec {
    /// Whether this is OpenCode's card and the program on this computer is of its 2 line: the one place where the card's table of the 1 line is set aside.
    fn on_the_two_line(&self) -> bool {
        self.id == VendorId::OpenCode && Line::here().is_two()
    }

    /// The flag that starts this agent's own screen with a model: the card's, but none for OpenCode's 2 line, whose screen has no `--model` (it is a flag of `opencode run`). A helper
    /// started in a Terminal pane with a model is then told the card has no flag for it, which is true of the program that is on the computer.
    pub fn terminal_model_flag_here(&self) -> Option<&'static str> {
        if self.on_the_two_line() { None } else { self.terminal_model_flag }
    }

    /// The words after the program that begin this agent's own screen with what the Thread picked: the model and the level (`terminal_picks`) and the mode (`session_picks`).
    /// `here` says the screen begins on THIS computer, whose program can be asked; a screen on another computer is written for the card as it stands, its program being out of
    /// reach. On the 2 line neither the model nor the mode goes on the line (it has no `--model` and no `--agent`), so the screen takes the agent's own picker, and the session that
    /// it goes on with (`--session ID`) holds the model and the agent that were in force.
    pub fn screen_words(&self, picks: &[Setting], level_forced: bool, here: bool) -> Vec<String> {
        self.screen_words_on(picks, level_forced, here, crate::vendors::cursor::kind::here())
    }

    /// `screen_words` for a screen on the computer whose `cursor-agent` is the program of `kind` (`vendors::cursor::kind::on`).
    pub fn screen_words_on(&self, picks: &[Setting], level_forced: bool, here: bool, kind: crate::vendors::cursor::kind::ProgramKind) -> Vec<String> {
        let two = here && self.on_the_two_line();
        let flag = if two { None } else { self.terminal_model_flag };
        let mut words = self.terminal_picks.words_in(flag, picks, level_forced);
        if !two {
            // The mode comes in the words of the program that is on the computer that runs the screen (Cursor Agent has two: `vendors::cursor::kind`).
            words.extend(self.mode_words_for(kind, picks));
        }
        words
    }

    /// The door of a second screen onto a session that runs: the card's, but OpenCode's 2 line has the door of `JOIN_TWO`.
    pub fn join_here(&self) -> Door {
        if self.on_the_two_line() { JOIN_TWO } else { self.join }
    }
}

// ---- the line that is on this computer ------------------------------------------------------------

/// Where the line that the program said is kept between two runs (Cursio's own folder; `CURSIO_HOME` moves it), for the file that said it: its path, its size and its time of
/// change, and a day at the most (`catalogue::said_once`).
fn kept_in() -> PathBuf {
    crate::config::data_dir().join("opencode-program-line.json")
}

/// The program that `opencode` names on this computer, where it is.
fn program() -> Option<PathBuf> {
    crate::agents::find(SPEC.tui_binary, &crate::agents::search_dirs())
}

/// What the version kept for `program` in `file` says its line is, and none where nothing is kept for the file as it is now. `ask` is run for a program that has no answer kept
/// (and its answer is kept); where it says none nothing is run and nothing is kept, which is how the kept line is looked at and nothing more.
fn kept_with(file: &Path, program: &Path, ask: impl FnOnce() -> Option<String>) -> Option<Line> {
    crate::catalogue::said_once(file, program, ask).map(|said| Line::of(Some(&said)))
}

/// What the line of `program` is, asking it for its version where no answer is kept for the file as it is now. Never run on the window's thread.
fn learn(file: &Path, program: &Path) -> Line {
    let args = SPEC.version_args.unwrap_or(&["--version"]);
    kept_with(file, program, || crate::catalogue::version_of_binary_within(program, args, crate::catalogue::VERSION_WITHIN)).unwrap_or(Line::One)
}

fn remember(line: Line) {
    if let Ok(mut memo) = MEMO.lock() {
        *memo = Some((Instant::now(), line));
    }
}

/// Asks the program in the background and remembers what it said, one ask at a time: a window never waits for a program to say its version.
fn ask_in_the_background(program: PathBuf) {
    // A test starts no program and reads no folder of Cursio's own: what `Line::here` says in a test is what the test forced (`forced`).
    if cfg!(test) || ASKING.swap(true, Ordering::AcqRel) {
        return;
    }
    let started = std::thread::Builder::new().name("opencode-program-line".into()).spawn(move || {
        remember(learn(&kept_in(), &program));
        ASKING.store(false, Ordering::Release);
    });
    if started.is_err() {
        ASKING.store(false, Ordering::Release);
    }
}

impl Line {
    /// The line of the OpenCode that is on this computer, as far as it is known now and without waiting: what the kept version says for the file as it is, and while nothing is kept
    /// what this window knew last, or the 1 line (what Cursio was made for) where it knew nothing, with the question put to the program in the background so that the next time has an
    /// answer. Nothing is run on the caller's thread.
    pub(crate) fn here() -> Line {
        if cfg!(test) {
            return FORCED.with(|forced| forced.get()).unwrap_or(Line::One);
        }
        let last = MEMO.lock().ok().and_then(|memo| *memo);
        if let Some((at, line)) = last
            && at.elapsed() < MEMO_FOR
        {
            return line;
        }
        // While the program is asked again (a kept answer is trusted for a day, and a window that stood open longer finds it gone) what was known goes on being said: a screen that is
        // begun in those seconds is not given the 1 line's words for a program that was of the 2 line a moment ago. Only a window that knew nothing says the 1 line.
        let known = last.map_or(Line::One, |(_, line)| line);
        if ASKING.load(Ordering::Acquire) {
            return known;
        }
        let Some(program) = program() else {
            remember(Line::One);
            return Line::One;
        };
        match kept_with(&kept_in(), &program, || None) {
            Some(line) => {
                remember(line);
                line
            }
            None => {
                ask_in_the_background(program);
                known
            }
        }
    }
}

/// What a test says the program is, on its own thread, until the guard is dropped (`forced`).
#[cfg(test)]
pub(crate) struct Forced;

/// A test says which line is on the computer for its own thread, so that what is built for it is asked of the line and no real program, file or clock is.
#[cfg(test)]
pub(crate) fn forced(line: Line) -> Forced {
    FORCED.with(|forced| forced.set(Some(line)));
    Forced
}

#[cfg(test)]
impl Drop for Forced {
    fn drop(&mut self) {
        FORCED.with(|forced| forced.set(None));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a real OpenCode 2 prints for `--version` (`opencode v2.4.5`: its whole first line, read from a pane on 2026-12-05) is what is kept for the program, and the line that is read out of
    /// it is the 2 line. It was the 1 line while `Line::of` took only a bare number, so no real program was ever told to be of the 2 line and a screen begun for it was given `--model`.
    #[test]
    fn what_a_real_program_prints_for_its_version_is_kept_and_read_as_its_line() {
        let dir = crate::testkit::scratch::fresh("opencode-here");
        let program = dir.join("opencode");
        std::fs::write(&program, b"not run").unwrap();
        let file = dir.join("opencode-program-line.json");
        assert_eq!(kept_with(&file, &program, || Some("opencode v2.4.5".to_string())), Some(Line::Two));
        // What is kept answers the next ask, and nothing is run for it.
        assert_eq!(kept_with(&file, &program, || panic!("the kept answer is used")), Some(Line::Two));
        // A program of the 1 line, and one that says nothing, are the 1 line; one that says nothing keeps nothing.
        let old = dir.join("opencode-old");
        std::fs::write(&old, b"not run either").unwrap();
        assert_eq!(kept_with(&file, &old, || Some("1.19.6".to_string())), Some(Line::One));
        let mute = dir.join("opencode-mute");
        std::fs::write(&mute, b"not run at all").unwrap();
        assert_eq!(kept_with(&file, &mute, || None), None);
    }
}

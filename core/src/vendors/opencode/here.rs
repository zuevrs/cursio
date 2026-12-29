//! The line of OpenCode that is on this computer (`Line::here`, and `Line::known_here` where it is read), and what its 2 line changes about how its own screen is begun and joined.
//!
//! OpenCode 2 keeps the protocol that a Thread talks and changes the program around it. Its top-level `--help` (2.4.4) lists `--standalone`, `--server URL`, `--auto`, `--continue`,
//! `--session` and `--prompt` and nothing else: `--model` and `--agent` belong to `opencode run`, so a screen begun with either printed an error and ended; and `opencode attach` is
//! gone, a second screen onto a server being `--server URL --session ID`. The card is a table of facts and cannot say which of the two programs a person has, so it says the 1 line and
//! this file sets it aside, the way `cursor::kind` does for Cursor Agent: read from the program's own `--version` line, kept for the file that said it, and never asked on the window's thread.
//! Where the program is comes from the kept answer of the folders (`agents::kept_find`) for the window, for a walk of the PATH is held for half a minute by a folder on a share that is gone:
//! only a thread that is not the window's and may wait walks the folders (`Line::asked`).
//!
//! The words that only the 1 line takes (`--model`, the mode's `--agent`) go on a screen's line only where the program that will run is READ as the 1 line (`flags_go_on_the_line`). A
//! program that is not read (nothing kept for the file as it is now, a program that says no version, or none that reads, or none in time, one that is not found, a screen on another computer)
//! is given the session's line, `--session ID`, which both lines take and which goes on with the model and the agent that the session had: a line that names a flag the program does not
//! know prints its help and ends.
//!
//! What a start of the 2 line leaves behind is not ours to take away: its own screen begins a service of its own (`opencode serve --service`, on 127.0.0.1 port 49374) when none runs,
//! and the service stays after the pane is closed, until `opencode service stop`, shared by every screen of one home. A second program under ANOTHER home cannot begin while it runs
//! (the port is fixed). Cursio stops none of it and puts no `--standalone` on a line, which would keep a screen from sharing what the service keeps.

use super::{Line, SPEC};
use crate::agents::Seen;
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

/// What `Line::here` found, when, and for which word of the person's shell about the copy (`agents::copies::generation`): the line that the program is READ as, and none where it was not (no program, or
/// one that said no version that reads). A shell that names another copy since is another question, whatever the minute says.
static MEMO: Mutex<Option<(Instant, u64, Option<Line>)>> = Mutex::new(None);

/// Whether a thread is asking the program now: one at a time, however often `Line::here` is asked while it runs. The thread that asks clears it however it ends (`Asking`).
static ASKING: AtomicBool = AtomicBool::new(false);

/// Clears `ASKING` when it is dropped, which a thread that panics does as it unwinds: an ask that failed that way must not leave the window believing for the rest of the run that one is still on its
/// way, for nothing would ask the program again and the line would stay what it was.
struct Asking;

impl Drop for Asking {
    fn drop(&mut self) {
        ASKING.store(false, Ordering::Release);
    }
}

thread_local! {
    /// What a test says the program is, for its own thread (`forced`); nothing outside a test ever sets it.
    static FORCED: std::cell::Cell<Option<Line>> = const { std::cell::Cell::new(None) };
}

/// The door of a second screen onto a session that a server holds, on the 2 line: `opencode --server URL --session ID`. What is NOT known is whether the program's `serve` can be
/// given a password at all (its `--help` lists `--hostname`, `--port`, `--cors`, `--service` and `--stdio`, and no password flag) and so which variable a screen would read one from:
/// the door names none, and a server that asks for a password is met by a screen that asks for it itself. The door was written from the program's help and was not run: no test
/// starts a real program.
pub const JOIN_TWO: Door = Door::Server { attach: &["--server", "{address}", "--session", "{id}"], password: None };

/// THE RULE for the words of OpenCode's own screen that the 2 line's top-level help does not list (`--model`, the mode's `--agent`, and any other flag that the card's tables would add):
/// they go on a line only where the program that will run is READ as the 1 line. `known` is what the window read of the program for the file as it is now (`Line::known_here`), and none
/// while that is not known: nothing kept yet and the question out, the file changed since it was kept, a program that says no version, or none that reads, or none in time, a program that
/// is not found, a screen on another computer. For all of those the line is the session's (`--session ID`) and nothing else: both lines take it, and the session goes on with the model and
/// the agent that it had. A line that says less costs the person a menu; a line that names a flag the program does not know prints the program's help and ends.
pub(super) fn flags_go_on_the_line(known: Option<Line>) -> bool {
    known == Some(Line::One)
}

impl VendorSpec {
    /// Whether this is OpenCode's card and the program on this computer is of its 2 line, as far as the window knows or takes it to be (`Line::here`): where the card's table of the 1
    /// line is set aside for the door of a second screen and for the model of a Thread that is begun.
    fn on_the_two_line(&self) -> bool {
        self.id == VendorId::OpenCode && Line::here().is_two()
    }

    /// Whether the words that only the 1 line takes are kept off this card's line: it is OpenCode's, and the program that will run is not READ as the 1 line (`flags_go_on_the_line`).
    /// `here` says the screen begins on THIS computer, whose program can be asked; the program on another computer is out of reach and is never read from here.
    fn keeps_the_flags_of_the_1_line_off(&self, here: bool) -> bool {
        self.id == VendorId::OpenCode && !flags_go_on_the_line(if here { Line::known_here() } else { None })
    }

    /// The flag that puts a model on the line of this agent's own screen: the card's, but none for OpenCode wherever the program that will run is not READ as the 1 line
    /// (`flags_go_on_the_line`). A helper started in a Terminal pane with a model is then told the card has no flag for it, and its line is the program alone. The words of a screen's line
    /// are `screen_words_on`'s.
    pub fn terminal_model_flag_read(&self) -> Option<&'static str> {
        if self.keeps_the_flags_of_the_1_line_off(true) { None } else { self.terminal_model_flag }
    }

    /// The words after the program that begin this agent's own screen with what the Thread picked: the model and the level (`terminal_picks`) and the mode (`session_picks`).
    /// `here` says the screen begins on THIS computer, whose program can be asked; the program of a screen on another computer is out of reach and is never read. OpenCode's model and
    /// mode go on the line only where its program is READ as the 1 line (`flags_go_on_the_line`): else the screen takes the agent's own picker, and the session that it goes on with
    /// (`--session ID`) holds the model and the agent that were in force.
    pub fn screen_words(&self, picks: &[Setting], level_forced: bool, here: bool) -> Vec<String> {
        self.screen_words_on(picks, level_forced, here, crate::vendors::cursor::kind::here())
    }

    /// `screen_words` for a screen on the computer whose `cursor-agent` is the program of `kind` (`vendors::cursor::kind::on`).
    pub fn screen_words_on(&self, picks: &[Setting], level_forced: bool, here: bool, kind: crate::vendors::cursor::kind::ProgramKind) -> Vec<String> {
        if self.keeps_the_flags_of_the_1_line_off(here) {
            return Vec::new();
        }
        let mut words = self.terminal_picks.words_in(self.terminal_model_flag, picks, level_forced);
        // The mode comes in the words of the program that is on the computer that runs the screen (Cursor Agent has two: `vendors::cursor::kind`).
        words.extend(self.mode_words_for(kind, picks));
        words
    }

    /// The door of a second screen onto a session that runs: the card's, but OpenCode's 2 line has the door of `JOIN_TWO`. It puts no pick of a Thread on a line, and a program that is
    /// not read has no line that both lines take, so it follows what the window knows or takes the program to be (`Line::here`).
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

/// The program that `opencode` names on this computer, where it is: the folders of the PATH are walked for it, so only a thread that is not the window's asks this (`Line::asked`).
pub fn program() -> Option<PathBuf> {
    crate::agents::find(SPEC.tui_binary, &crate::agents::search_dirs())
}

/// What the version kept for `program` in `file` is READ as, and none where nothing is kept for the file as it is now or what is kept does not read as a version. `ask` is run for a
/// program that has no answer kept (and its answer is kept); where it says none nothing is run and nothing is kept, which is how the kept line is looked at and nothing more.
pub(super) fn kept_with(file: &Path, program: &Path, ask: impl FnOnce() -> Option<String>) -> Option<Line> {
    crate::catalogue::said_once(file, program, ask).and_then(|said| Line::read(Some(&said)))
}

/// What `program` is READ as, asking it for its version for up to `within` where no answer is kept for the file as it is now: none where it said none in time, or said what does not read as a
/// version (a program that prints its help for a flag it does not know says `USAGE`). Never run on the window's thread.
pub(super) fn learn(file: &Path, program: &Path, within: Duration) -> Option<Line> {
    let args = SPEC.version_args.unwrap_or(&["--version"]);
    kept_with(file, program, || crate::catalogue::version_of_binary_within(program, args, within))
}

/// The line kept for `program` as its file is now, asked for a blink at the most (`stuck_disk::looked_in`): the file of the lines is in Cursio's own folder and the program's file is looked at,
/// and either may be on a share that is gone. None where the look did not answer, else what `kept_with` says (none where nothing is kept).
fn kept_line_within(program: &Path) -> Option<Option<Line>> {
    let (file, program) = (kept_in(), program.to_path_buf());
    let asked = file.clone();
    crate::stuck_disk::looked_in("opencode_program", &file, move || kept_with(&asked, &program, || None))
}

fn remember(line: Option<Line>) {
    if let Ok(mut memo) = MEMO.lock() {
        *memo = Some((Instant::now(), crate::agents::copies::generation(), line));
    }
}

/// Runs `ask` on a thread of its own, which has set `ASKING` before it is started and clears it when `ask` is over, whether `ask` returns or panics (`Asking`).
fn spawn_asking(ask: impl FnOnce() + Send + 'static) -> std::io::Result<std::thread::JoinHandle<()>> {
    std::thread::Builder::new().name("opencode-program-line".into()).spawn(move || {
        let _asking = Asking;
        ask();
    })
}

/// Asks the program in the background and remembers what it said, one ask at a time: a window never waits for a program to say its version.
fn ask_in_the_background(program: PathBuf) {
    // A test starts no program and reads no folder of Cursio's own: what `Line::here` says in a test is what the test forced (`forced`).
    if cfg!(any(test, test_support)) || ASKING.swap(true, Ordering::AcqRel) {
        return;
    }
    let started = spawn_asking(move || remember(learn(&kept_in(), &program, crate::catalogue::VERSION_WITHIN)));
    // A thread that could not be started has no end to clear the flag at.
    if started.is_err() {
        ASKING.store(false, Ordering::Release);
    }
}

/// What the window makes of the facts it has about the program, before the program has said anything.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Known {
    /// Settled for now: the line the program is READ as for the file as it is, and none where every folder that is looked in has answered and none has the program.
    Is(Option<Line>),
    /// The program is there and nothing is kept for the file as it is now (the first look, a kept answer that is a day old, a file that changed since it was kept, a program that said
    /// nothing last time): it is asked in the background, and nothing is read of it until it has said.
    Ask(PathBuf),
    /// The program is being asked now, by an ask that was begun before: nothing new is known, and no second ask is begun.
    Asking,
    /// The folders of the PATH, or the file that keeps the line, have not answered yet: nothing is read, no program is run and nothing is kept, so that the next look asks again. It is not
    /// "no program": nobody has said that it is not there.
    NotYet,
}

impl Known {
    /// The line that is READ: none for every state in which it is not known.
    pub(super) fn read(&self) -> Option<Line> {
        match self {
            Known::Is(line) => *line,
            Known::Ask(_) | Known::Asking | Known::NotYet => None,
        }
    }
}

/// The facts that the window has about the program, as what it makes of them: `asking` says whether a thread is asking the program now, `seen` says where the program is (it is not looked for
/// while it is asked) and `kept` is what the answer kept for that file is READ as: none where the file that keeps it did not answer, else the line, or none where nothing is kept for the file as
/// it is now. A plain function of what it is handed, so that a test says every state and no folder is read and no program is started.
pub(super) fn known_of(asking: bool, seen: impl FnOnce() -> Seen, kept: impl FnOnce(&Path) -> Option<Option<Line>>) -> Known {
    if asking {
        return Known::Asking;
    }
    match seen() {
        Seen::Missing => Known::Is(None),
        Seen::NotKnownYet => Known::NotYet,
        Seen::At(program) => match kept(&program) {
            Some(Some(line)) => Known::Is(Some(line)),
            Some(None) => Known::Ask(program),
            None => Known::NotYet,
        },
    }
}

/// What this window knows of the program now, and what it knew last.
struct Look {
    /// The line the program is READ as for the file as it is now: none while that is not known.
    now: Option<Line>,
    /// What was read of it last, which `Line::here` goes on saying while the program is asked again.
    last: Option<Line>,
}

impl Look {
    /// The line for a question that is asked of every window (`Line::here`): the line that is READ now, else what was read last, else the 1 line. While the program is asked again (a kept answer
    /// is trusted for a day, and a window that stood open longer finds it gone) what was known goes on being said: a door that is begun in those seconds is not given the 1 line's words for a
    /// program that was of the 2 line a moment ago. Only a window that knew nothing says the 1 line.
    fn line(&self) -> Line {
        self.now.or(self.last).unwrap_or(Line::One)
    }
}

/// Looks at what is known of the program without waiting for the program: what was found a minute ago, or else what `known_of` makes of where it is (`seen`) and of the line kept for its file
/// (`kept`). Where nothing is kept the question is put to the program in the background so that the next look has an answer; where the folders or the file did not answer nothing is kept at all,
/// and the next look asks them again.
fn look_by(seen: impl FnOnce() -> Seen, kept: impl FnOnce(&Path) -> Option<Option<Line>>) -> Look {
    let memo = MEMO.lock().ok().and_then(|memo| *memo);
    if let Some((at, copy, line)) = memo
        && at.elapsed() < MEMO_FOR
        && copy == crate::agents::copies::generation()
    {
        return Look { now: line, last: line };
    }
    let last = memo.and_then(|(_, _, line)| line);
    let known = known_of(ASKING.load(Ordering::Acquire), seen, kept);
    let now = known.read();
    match known {
        Known::Is(_) => {
            remember(now);
            Look { now, last: now }
        }
        Known::Ask(program) => {
            ask_in_the_background(program);
            Look { now, last }
        }
        Known::Asking | Known::NotYet => Look { now, last },
    }
}

/// What the window knows of the program now, for the thread that draws it: where the program is comes from the kept answer of the folders (`agents::kept_find`), which a folder on a share that is
/// gone cannot hold, and the line kept for its file is looked at for a blink at the most (`kept_line_within`). No folder of the PATH is walked and no program is run on the caller's thread.
fn look() -> Look {
    look_by(|| crate::agents::kept_find(SPEC.tui_binary), kept_line_within)
}

/// `look` for a thread that is not the window's and may wait for the folders of the PATH (`Line::asked`): they are walked for the program and the file that keeps its line is read in `file`, as the
/// window's own look was made before it was made from memory.
fn look_walking(file: &Path) -> Look {
    look_by(|| program().map_or(Seen::Missing, Seen::At), |program| Some(kept_with(file, program, || None)))
}

impl Line {
    /// The line of the OpenCode that is on this computer, as far as it is READ now and without waiting, and none while it is not known (`Known`): nothing kept for the file as it is now
    /// and the question out, the folders or the file of lines not answering yet, a program that says no version that reads, or none in time, one that is not found. What decides whether the words
    /// of the 1 line go on a screen's line (`flags_go_on_the_line`), beside `here`, which says a line for every question. Nothing is run on the caller's thread, and no folder of the PATH is walked by it.
    pub fn known_here() -> Option<Line> {
        if cfg!(any(test, test_support)) {
            return FORCED.with(|forced| forced.get());
        }
        look().now
    }

    /// The line of the OpenCode that is on this computer, as far as it is known now and without waiting: what the kept version says for the file as it is, and while that is not known
    /// what this window knew last, or the 1 line (what Cursio was made for) where it knew nothing, with the question put to the program in the background so that the next time has an
    /// answer. It is a line for every question, and so no proof of what a program is: what goes on a screen's line only for the 1 line asks `known_here`. Nothing is run on the caller's thread,
    /// and no folder of the PATH is walked by it: a share that is gone would hold the window for as long as it takes to answer (`Line::asked` is for a thread that may wait).
    pub fn here() -> Line {
        if cfg!(any(test, test_support)) {
            return FORCED.with(|forced| forced.get()).unwrap_or(Line::One);
        }
        look().line()
    }

    /// `here` for a thread that is not the window's and may wait for the folders of the PATH: the program that starts an agent (`acp::cli::agent_env`) is one of its own for each Thread, so
    /// nothing has asked the folders before it does, and what it needs in its first moments is the line kept for the program's file. The folders are walked here and the kept line is read, as the
    /// window did before its look was made from memory; a program that has none kept is asked in the background, and what was known is said meanwhile. Nothing in a test: it is what the test
    /// forced (`forced`).
    pub fn asked() -> Line {
        if cfg!(any(test, test_support)) {
            return Line::here();
        }
        look_walking(&kept_in()).line()
    }
}

/// What a test says the program is, on its own thread, until the guard is dropped (`forced`).
#[cfg(any(test, test_support))]
pub struct Forced;

/// A test says which line is on the computer for its own thread, so that what is built for it is asked of the line and no real program, file or clock is.
#[cfg(any(test, test_support))]
pub fn forced(line: Line) -> Forced {
    FORCED.with(|forced| forced.set(Some(line)));
    Forced
}

#[cfg(any(test, test_support))]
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
        // A program of the 1 line is the 1 line. One that says nothing is read as none, not as the 1 line, and keeps nothing, so it is asked again.
        let old = dir.join("opencode-old");
        std::fs::write(&old, b"not run either").unwrap();
        assert_eq!(kept_with(&file, &old, || Some("1.19.6".to_string())), Some(Line::One));
        let mute = dir.join("opencode-mute");
        std::fs::write(&mute, b"not run at all").unwrap();
        assert_eq!(kept_with(&file, &mute, || None), None);
        assert_eq!(kept_with(&file, &mute, || Some("1.19.6".to_string())), Some(Line::One), "nothing was kept for it, so it was asked again");
        // What does not read as a version is read as none, and is kept as it was said: a program that prints its help page for `--version` is not asked again for a day.
        let helpful = dir.join("opencode-helpful");
        std::fs::write(&helpful, b"not run, but it prints its help").unwrap();
        assert_eq!(kept_with(&file, &helpful, || Some("USAGE".to_string())), None);
        assert_eq!(kept_with(&file, &helpful, || panic!("the kept answer is used")), None);
    }

    /// What `look` and `look_walking` keep is the process's, and a test that calls them reads and writes it: it holds this lock and clears what is kept first, so that a test beside it that calls
    /// them too neither fills it nor finds it filled (what is kept is not looked for again, and the walk that a test counts would never be made). Nothing outside these tests touches it:
    /// `Line::here` says what a test forced.
    fn own_memory() -> std::sync::MutexGuard<'static, ()> {
        static HELD: Mutex<()> = Mutex::new(());
        let held = HELD.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        *MEMO.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        held
    }

    fn something_is_kept() -> bool {
        MEMO.lock().unwrap_or_else(std::sync::PoisonError::into_inner).is_some()
    }

    /// The window asks which line is here when it draws a pane of OpenCode, builds a screen's line and opens a card, and it never walks the folders of the PATH on its own thread: a folder on a
    /// share that is gone holds the walk for as long as the share does, and the window stands still. Where the program is comes from the kept answer of the folders (`agents::kept_find`), and
    /// `look` is what `Line::here` and `Line::known_here` run (a test of them says what it forced).
    #[test]
    fn the_window_reads_the_line_with_no_walk_of_the_folders_on_its_own_thread() {
        use crate::testkit::agents::kept_programs::stand_in::{DeadFolder, HELD_FOR};
        use crate::testkit::programs_first::asked_by_this_thread;
        let _own = own_memory();
        // The folders of the PATH hold their question for seconds, as a share that is gone does: the thread that reads is told nothing of the program until they have said.
        let _dead = DeadFolder::in_path();
        let before = asked_by_this_thread();
        let began = Instant::now();
        for _ in 0..20 {
            assert_eq!(look().now, None, "nothing is known of the program yet, and that is no line");
            assert_eq!(look().line(), Line::One, "while nothing is known the line is the 1 line, which is what Cursio was made for");
        }
        let took = began.elapsed();
        assert!(took < crate::testkit::slack_below(Duration::from_secs(2), HELD_FOR), "forty looks waited {took:?} for folders that hold their question for {HELD_FOR:?}");
        assert_eq!(asked_by_this_thread(), before, "the folders of the PATH were walked on the thread that reads");
        assert!(!something_is_kept(), "what is not known yet is not kept as an answer, so that the next look asks again");

        // The folders say that none has the program: that is settled, kept like any answer, and read with no walk either.
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
        while !something_is_kept() {
            assert!(Instant::now() < until, "the answer of the folders never reached the look");
            let _ = look();
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!((look().now, look().line()), (None, Line::One), "a program that is not there is read as no line, and said as the 1 line");
        assert_eq!(asked_by_this_thread(), before, "the folders of the PATH were walked on the thread that reads, once they had answered");
    }

    /// The program that starts an agent is one of its own for each Thread and no window waits on it (`Line::asked`): it walks the folders for the program (the stand-in is a program that a test
    /// puts first, and the walk is counted), and it is given the line that is kept for the file that it found, which a read from memory has not got in the first moments of such a program.
    #[test]
    fn a_thread_that_may_wait_walks_the_folders_and_is_given_the_line_kept_for_the_program_it_finds() {
        use crate::testkit::programs_first::{asked_by_this_thread, with};
        let _own = own_memory();
        let stand_in = with(&["opencode"]);
        let found = program().expect("the stand-in is the first program of that name that this thread finds");
        assert!(found.starts_with(stand_in.folder()), "{found:?}");
        let file = crate::testkit::scratch::fresh("opencode-asked").join("opencode-program-line.json");
        // What a real run kept for the file (`opencode v2.4.5` is what OpenCode 2 prints for its version): nothing is run for it now.
        assert_eq!(kept_with(&file, &found, || Some("opencode v2.4.5".to_string())), Some(Line::Two));
        let before = asked_by_this_thread();
        let said = look_walking(&file);
        assert!(asked_by_this_thread() > before, "the thread that may wait is the one that walks the folders for the program");
        assert_eq!((said.now, said.line()), (Some(Line::Two), Line::Two), "it is told the line that is kept for the file that its walk found");
    }

    /// The flag that says a program is being asked is cleared however the ask ends. An ask that panics left it set, and from then on the window took one to be on its way for as long as it ran: the
    /// program was never asked again, and the line stayed what it was.
    #[test]
    fn the_flag_of_an_ask_that_is_on_its_way_is_cleared_when_the_asker_panics_as_when_it_returns() {
        let _own = own_memory();
        // However this test ends, the flag is not left set for a test beside it (`own_memory` holds the others off while it runs, and the guard clears it).
        ASKING.store(true, Ordering::Release);
        let _clear = Asking;
        let failed = spawn_asking(|| panic!("the ask failed")).expect("a thread is started").join();
        assert!(failed.is_err(), "the asker ended in its panic");
        assert!(!ASKING.load(Ordering::Acquire), "an ask that panicked is no ask on its way");
        ASKING.store(true, Ordering::Release);
        spawn_asking(|| {}).expect("a thread is started").join().expect("the asker returned");
        assert!(!ASKING.load(Ordering::Acquire), "an ask that returned is none either");
    }

    #[test]
    fn the_look_at_the_kept_line_is_held_for_a_blink_by_a_folder_that_does_not_answer_and_not_after() {
        let folder = kept_in().parent().expect("the file of lines is in a folder").to_path_buf();
        let place = crate::stuck_disk::place_of("opencode_program", &folder);
        let release = crate::testkit::stuck_disk::hold_out(&place);
        let began = Instant::now();
        for _ in 0..20 {
            assert_eq!(kept_line_within(Path::new("/usr/local/bin/opencode")), None, "a folder that does not answer says nothing");
        }
        let took = began.elapsed();
        assert!(took < crate::testkit::slack_for(Duration::from_secs(2)), "twenty looks waited {took:?} for a folder that does not answer");
        drop(release);
        crate::testkit::stuck_disk::until_back(&place);
    }
}

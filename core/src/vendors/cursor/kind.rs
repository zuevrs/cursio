//! Which program the name `cursor-agent` runs on this computer, and the words that its two kinds do not share.
//!
//! On 2026-12-04 the updater of Grok Build made `cursor-agent`, `agent` and `grok` one program, the unified Grok CLI. Its `--version` line reads
//! `grok 2.0.9 (a43f92cc35ed, public 1.0.100) [unified]`; Cursor's own program printed a build named by its day and the start of its commit, `2026.12.02-5c6ebdc`. A person who has not
//! been updated still has the old one, and so does every computer that is reached over ssh, so a card, which is a table of facts, cannot say which of the two it is looking at: that is a fact
//! of the computer, read from the program's own line (`ProgramKind::of_line`) and kept for the file that said it (`here`). A screen or a Thread that runs on another computer takes the words of the
//! program that is THERE, which that computer is asked for by ssh (`on`); the engine of a Thread runs where its agent does and asks its own computer's program for the line as it starts (`asked`).
//!
//! The cards of Cursor Agent and of Grok both stay as they are, one for each name that a person knows the program by, and on an updated computer both run the same program, so both read
//! this same line (a test holds the two readings together). What the kinds do NOT share is in `Words`, one place for each thing, and every consumer asks it by the kind: a start line is never
//! built with a word that the program on the computer does not know. What a person is OFFERED is another matter: where the two names are one file (`is_grok_here`), the lists that offer an agent
//! show it once, as Grok, and a Thread or a profile that names Cursor Agent keeps working.
//!
//! What is known of the unified program is its `--help` of 2.0.9 and what its `acp` answered with no sign-in (`initialize`, then `session/new` refused with `Authentication required`); no
//! output of its `models`, `persist` or `login` was read. A fact that is still owed says `?` in the doc of the field that needs it.

use super::SPEC;
use crate::chat::Setting;
use crate::config::MachineConfig;
use crate::vendors::draft_frame::DraftFrame;
use crate::vendors::model_list::{ModelList, Parse};
use crate::vendors::session_facts::ForkOnScreen;
use crate::vendors::session_picks::{ModeFlag, SessionPicks};
use crate::vendors::{VendorId, VendorSpec};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Which program `cursor-agent` is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgramKind {
    /// Cursor's own program: its line is a build named by its day (`2026.12.02-5c6ebdc`).
    Legacy,
    /// The unified Grok CLI: its line begins with `grok ` and ends with `[unified]`.
    Unified,
    /// A line that is neither (nothing, a program that said another thing, one that was not asked yet). It is read as `Legacy`, so that nothing that works breaks for want of knowing.
    Unknown,
}

impl ProgramKind {
    /// What the first line of the program's `--version` says it is. Both marks of the unified one are asked together: a line that has `[unified]` and does not begin with `grok ` is some other
    /// program's, and a line that begins with `grok ` and has no `[unified]` (`grok 1.0.89 (28be5bb1bf65) [stable]`) is the program of the Grok card from before the two were one.
    pub fn of_line(line: &str) -> ProgramKind {
        let line = line.trim();
        if line.starts_with("grok ") && line.ends_with("[unified]") {
            ProgramKind::Unified
        } else if crate::update_version::is_dated_build(line) {
            ProgramKind::Legacy
        } else {
            ProgramKind::Unknown
        }
    }

    /// Whether the program is the unified one, and nothing less: an `Unknown` is not.
    pub fn is_unified(self) -> bool {
        self == ProgramKind::Unified
    }

    /// The words of this kind: those of the unified program for it, and Cursor's own for the other two.
    pub const fn words(self) -> &'static Words {
        match self {
            ProgramKind::Unified => &UNIFIED,
            ProgramKind::Legacy | ProgramKind::Unknown => &LEGACY,
        }
    }
}

/// The words that the two kinds of the program do not share. The words of power are not here: they are the one table of the card (`POWER`), which holds the words of both kinds, because a word of
/// either that raises a start is read as raising, whichever program is on the computer (a program that does not know a word does not start with it, so reading it costs nothing, and not reading
/// it is how a helper would get more than its Manager).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Words {
    /// The flag that starts the program's own screen in the mode of a Thread (`SessionPicks::mode`), with the modes of a Thread that it takes: only words that the program's own help lists.
    pub mode: ModeFlag,
    /// How its models are listed with no Thread of it.
    pub model_list: ModelList,
    /// The command of its own program that its help names for listing the models and that Cursio never ran (`MenuNotes::list_command`): said by the tab only where no list is read, which is
    /// where this is set.
    pub list_command: Option<&'static str>,
    /// How the program's own screen forks a session (`handoff::fork_route`): the unified program has `--fork-session` beside `--resume` in its help, the flag that Grok's card has held since 1.0.89, and
    /// Cursor's own program has no word that anything read for it (`No`). Its handshake says it does not fork over ACP, so a Thread of either forks from a brief and this is the way of the
    /// program's own screen and of the row of a session that is over.
    pub fork: ForkOnScreen,
    /// How the program's own screen draws the box that holds what is typed and not sent (`VendorSpec::draft_frame`). The unified program is Grok's own screen under either name, so Grok's frame reads it
    /// (`?`: that frame was read on the real screens of Grok 1.0.89 only, and a capture of the 2.x screen is owed); Cursor's own draws `→ words` with no box at all, which no frame of a box can read.
    pub draft_frame: Option<&'static DraftFrame>,
}

/// Cursor's own program. `--mode <plan|ask>` is in its help (the agent's own mode is the default), and `cursor-agent --list-models` lists the models and exits (its own `--help`); a session made over ACP
/// would be a chat in Cursor's own store, so no one-shot is made. The format of the list (`id - Name`) is from a rival's fixture and not from a run of the agent: a line that is not that is no model.
pub const LEGACY: Words = Words {
    mode: ModeFlag { flag: "--mode", words: &[("plan", "plan"), ("ask", "ask")], any_word: false },
    model_list: ModelList::Command { argv: &["--list-models"], parse: Parse::IdDashName },
    list_command: None,
    fork: ForkOnScreen::No,
    draft_frame: None,
};

/// The unified Grok CLI, from its `--help` of 2.0.9: no `--mode`, but `--permission-mode <default|acceptEdits|auto|dontAsk|bypassPermissions|plan>`, of which only `plan` is a mode of a Thread that
/// goes on a line (`default` is the program's own, the others raise power, and `ask` is no word of it); no `--list-models`, but a subcommand `models` whose output was never read (`?`), so no
/// list is read and the models come as they do for an agent with no command for them, in the answer to `session/new` of a Thread (`small_jobs::seen`, shown by the first menu's tab of another agent).
pub const UNIFIED: Words = Words {
    mode: ModeFlag { flag: "--permission-mode", words: &[("plan", "plan")], any_word: false },
    model_list: ModelList::None {
        why: "its help (2.0.9) names a subcommand `models` and no `--list-models`, and what `models` prints was never read, so nothing reads it; the models are those that a Thread's `session/new` says",
    },
    list_command: Some("cursor-agent models"),
    fork: ForkOnScreen::ResumeFlag(&["--resume", "{id}", "--fork-session"]),
    draft_frame: Some(&crate::vendors::grok::DRAFT_FRAME),
};

/// The ways of the sign-in of the unified program whose page ends in a code to paste (the `grok.com` of Grok 1.0.89's real `initialize`, `acp/tests/grok_real_wire.rs`; the real one of 2.0.9 was
/// not read: `?`), which a Thread has no place for, so the card's own `login` line is run at the terminal of the pane for them. The key of the person's own (`xai.api_key`) has no page and stays
/// the agent's. Cursor's own ways have other ids, so this changes nothing for the program that was there before.
pub const UNIFIED_WAYS_AT_TERMINAL: &[&str] = &["grok.com"];

impl VendorSpec {
    /// The words that start this agent's screen in the mode of a Thread: the card's, but where the card is Cursor Agent's and says Cursor's own flag, those of the program that is on this computer
    /// (`here`). A card that says another flag (a test's copy) is left as it says.
    #[cfg(any(test, test_support))]
    pub fn mode_words_here(&self, picks: &[Setting]) -> Vec<String> {
        self.mode_words_for(here(), picks)
    }

    /// `mode_words_here` for the program of `kind`, which is the one on the computer that runs the screen: the one on this computer (`here`) or on another (`on`), whose own program is the one that
    /// reads the words that begin its screen.
    pub fn mode_words_for(&self, kind: ProgramKind, picks: &[Setting]) -> Vec<String> {
        if self.id == VendorId::Cursor && self.session_picks.mode == Some(LEGACY.mode) {
            return SessionPicks { mode: Some(kind.words().mode), ..self.session_picks }.mode_words(picks);
        }
        self.session_picks.mode_words(picks)
    }

    /// How this agent's models are listed with no Thread of it: the card's, but where the card is Cursor Agent's and says Cursor's own command, that of the program on this computer.
    pub fn model_list_here(&self) -> ModelList {
        if self.id == VendorId::Cursor && self.model_list == LEGACY.model_list {
            return here().words().model_list;
        }
        self.model_list
    }

    /// How this agent's own screen forks a session: the card's, but where the card is Cursor Agent's and says Cursor's own (no word for it), that of the program on this computer (`here`).
    #[cfg(any(test, test_support))]
    pub fn fork_here(&self) -> ForkOnScreen {
        self.fork_for(here())
    }

    /// `fork_here` for the program of `kind`, which is the one on the computer that runs the session: the one on this computer (`here`) or on another (`on`), whose own program is the one that forks it.
    pub fn fork_for(&self, kind: ProgramKind) -> ForkOnScreen {
        if self.id == VendorId::Cursor && self.session.fork == LEGACY.fork {
            return kind.words().fork;
        }
        self.session.fork
    }

    /// How this agent's own screen draws the box of what is typed and not sent: the card's, but where the card is Cursor Agent's and has no frame (Cursor's own program draws none), that of the program on
    /// this computer (`here`).
    #[cfg(any(test, test_support))]
    pub fn draft_frame_here(&self) -> Option<&'static DraftFrame> {
        self.draft_frame_for(here())
    }

    /// `draft_frame_here` for the program of `kind`, which is the one on the computer that runs the screen: the one on this computer (`here`) or on another (`on`), whose own program draws the box.
    pub fn draft_frame_for(&self, kind: ProgramKind) -> Option<&'static DraftFrame> {
        if self.id == VendorId::Cursor && self.draft_frame == LEGACY.draft_frame {
            return kind.words().draft_frame;
        }
        self.draft_frame
    }

    /// Whether `Sign in` of a Thread for the way `way` (an id from `initialize`) runs the card's own line at the terminal of the pane: the card's route (`sign_in_route`), and for Cursor Agent the ways
    /// of the unified program whose page ends in a code (`UNIFIED_WAYS_AT_TERMINAL`). The way's id says which program answered, so no read of the program is needed here, and the engine, which
    /// is a process of its own for each Thread, stays free of one.
    pub fn signs_in_at_terminal(&self, way: &str) -> bool {
        self.sign_in_route.at_terminal(way) || (self.id == VendorId::Cursor && UNIFIED_WAYS_AT_TERMINAL.contains(&way))
    }
}

// ---- the kind that is on this computer ------------------------------------------------------------

/// How long what `here` found is trusted without looking at the file again: the window asks at every draw of a menu, and the answer changes only when the program does.
const MEMO_FOR: Duration = Duration::from_secs(60);

/// What `here` found, and when.
static MEMO: Mutex<Option<(Instant, ProgramKind)>> = Mutex::new(None);

/// Whether a thread is asking the program now: one at a time, however often `here` is asked while it runs.
static ASKING: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// What a test says the program is, for its own thread (`forced`); nothing outside a test ever sets it.
    static FORCED: std::cell::Cell<Option<ProgramKind>> = const { std::cell::Cell::new(None) };
}

/// Where the line that the program said is kept between two runs (Cursio's own folder; `CURSIO_HOME` moves it), for the file that said it: its path, its size and its time of change, and a day at
/// the most (`catalogue::said_once`).
fn kept_in() -> PathBuf {
    crate::config::data_dir().join("cursor-program-line.json")
}

/// The program that `cursor-agent` names on this computer, where it is.
fn program() -> Option<PathBuf> {
    crate::agents::find(SPEC.tui_binary, &crate::agents::search_dirs())
}

/// What the line kept for `program` in `file` says it is, and none where nothing is kept for the file as it is now. `ask` is run for a program that has no answer kept (and its answer is kept);
/// where it says none nothing is run and nothing is kept, which is how the kept line is looked at and nothing more.
fn kept_with(file: &Path, program: &Path, ask: impl FnOnce() -> Option<String>) -> Option<ProgramKind> {
    crate::catalogue::said_once(file, program, ask).map(|line| ProgramKind::of_line(&line))
}

/// What `program` is, asking it for its version where no answer is kept for the file as it is now. Never run on the window's thread.
fn learn(file: &Path, program: &Path) -> ProgramKind {
    let args = SPEC.version_args.unwrap_or(&["--version"]);
    kept_with(file, program, || crate::catalogue::version_of_binary_within(program, args, crate::catalogue::VERSION_WITHIN)).unwrap_or(ProgramKind::Unknown)
}

fn remember(kind: ProgramKind) {
    if let Ok(mut memo) = MEMO.lock() {
        *memo = Some((Instant::now(), kind));
    }
}

/// Asks the program in the background and remembers what it said, one ask at a time: a window never waits for a program to say its version.
fn ask_in_the_background(program: PathBuf) {
    // A test starts no program and reads no folder of Cursio's own: what `here` says in a test is what the test forced (`forced`).
    if cfg!(any(test, test_support)) || ASKING.swap(true, Ordering::AcqRel) {
        return;
    }
    let started = std::thread::Builder::new().name("cursor-program-line".into()).spawn(move || {
        remember(learn(&kept_in(), &program));
        ASKING.store(false, Ordering::Release);
    });
    if started.is_err() {
        ASKING.store(false, Ordering::Release);
    }
}

/// What `here` knows of the program on this computer.
#[derive(Debug, PartialEq, Eq)]
enum Known {
    /// This is its kind (`Unknown` where there is no such program), and it is kept for `MEMO_FOR`.
    Is(ProgramKind),
    /// The program is there and no line is kept for the file as it is now: it is asked in the background, and nothing is kept until it has said.
    Ask(PathBuf),
    /// The folders of the PATH, or the file that keeps the line, have not answered: nothing is kept, so that the next look asks again, and it reads as `Unknown`, which is Cursor's own.
    NotYet,
}

/// What `here` makes of where the program is (`seen`, as the window reads it: from memory) and of the line that is kept for it (`kept`: none where the file has not answered, else the line or none).
fn known_of(seen: crate::agents::Seen, kept: impl FnOnce(&Path) -> Option<Option<ProgramKind>>) -> Known {
    use crate::agents::Seen;
    match seen {
        Seen::Missing => Known::Is(ProgramKind::Unknown),
        Seen::NotKnownYet => Known::NotYet,
        Seen::At(program) => match kept(&program) {
            Some(Some(kind)) => Known::Is(kind),
            Some(None) => Known::Ask(program),
            None => Known::NotYet,
        },
    }
}

/// The line kept for `program` as its file is now, asked for a blink at the most (`stuck_disk::looked_in`): the file of the lines is in Cursio's own folder and the program's file is looked at, and
/// either may be on a share that is gone. A look that did not answer is none.
fn kept_line_within(program: &Path) -> Option<Option<ProgramKind>> {
    let (file, program) = (kept_in(), program.to_path_buf());
    let asked = file.clone();
    crate::stuck_disk::looked_in("cursor_program", &file, move || kept_with(&asked, &program, || None))
}

/// The program that is on this computer, as far as it is known now and without waiting: what the kept line says for the file as it is, and `Unknown` (which is read as Cursor's own) while nothing is
/// kept, with the question put to the program in the background so that the next time has an answer. Nothing is run on the caller's thread, and no folder of the PATH is looked in by it: where the
/// program is comes from the kept answer of the folders (`agents::kept_find`), which a share that is gone cannot hold.
pub fn here() -> ProgramKind {
    if cfg!(any(test, test_support)) {
        return FORCED.with(|forced| forced.get()).unwrap_or(ProgramKind::Unknown);
    }
    if let Ok(memo) = MEMO.lock()
        && let Some((at, kind)) = *memo
        && at.elapsed() < MEMO_FOR
    {
        return kind;
    }
    match known_of(crate::agents::kept_find(SPEC.tui_binary), kept_line_within) {
        Known::Is(kind) => {
            remember(kind);
            kind
        }
        Known::Ask(program) => {
            ask_in_the_background(program);
            ProgramKind::Unknown
        }
        Known::NotYet => ProgramKind::Unknown,
    }
}

/// Asks the program for its line now and keeps what it said, for a thread that already runs off the window's (the reader of the sessions that run, which asks once a minute at the most), so that
/// a program that was updated while a window stayed open is read again. Nothing in a test.
pub fn refresh() {
    if cfg!(any(test, test_support)) {
        return;
    }
    if let Some(program) = program() {
        remember(learn(&kept_in(), &program));
    }
}

/// The program that is on this computer, for the engine of a Thread, which runs off the window's thread and may wait for it: what `here` says where a line is kept for the file as it is, and where
/// none is kept (the first Thread on a computer, or the first after the program was updated, which makes it another file) the program is asked now and what it said is kept. A Thread that began
/// with `here` was read as Cursor's own for the seconds that the question took, and kept that for as long as it lived. The engine of a Thread on another computer runs there, so it is the program of
/// that computer that it asks. Nothing in a test: it is what the test forced (`forced`).
pub fn asked() -> ProgramKind {
    if cfg!(any(test, test_support)) {
        return here();
    }
    if let Ok(memo) = MEMO.lock()
        && let Some((at, kind)) = *memo
        && at.elapsed() < MEMO_FOR
    {
        return kind;
    }
    let Some(program) = program() else {
        remember(ProgramKind::Unknown);
        return ProgramKind::Unknown;
    };
    let kind = learn(&kept_in(), &program);
    remember(kind);
    kind
}

// ---- the kind that is on another computer ------------------------------------------------------------

/// How long what `on` found of a computer that is reached over ssh is trusted without asking it again: the program there changes only when it is updated, and the question is a connection of its own.
/// A computer that said nothing that is known (it could not be reached, or has no such program) is asked again after `MEMO_FOR`.
const THERE_FOR: Duration = Duration::from_secs(600);

/// What `on` found for each computer that is reached over ssh, by the name that the settings give it, and when.
static THERE: Mutex<BTreeMap<String, (Instant, ProgramKind)>> = Mutex::new(BTreeMap::new());

/// The computers that are being asked now: a computer is asked by one thread at a time, however often `on` is asked while it runs.
static ASKING_THERE: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

thread_local! {
    /// What a test says the program is on a computer over ssh, by its name, for its own thread (`forced_there`); nothing outside a test ever sets it.
    static FORCED_THERE: std::cell::RefCell<BTreeMap<String, ProgramKind>> = const { std::cell::RefCell::new(BTreeMap::new()) };
}

/// What the answer of `cursor-agent --version`, run on another computer, says the program there is: the first line of it that is one of the two that are known, and `Unknown` for an answer that ended
/// with an error or has none (a computer that has no such program says it by the shell's own words, which are neither). A login that prints words before the program does is not taken for it.
fn kind_of_said(done: &crate::remote::Executed) -> ProgramKind {
    if done.code != 0 {
        return ProgramKind::Unknown;
    }
    done.stdout.lines().map(ProgramKind::of_line).find(|kind| *kind != ProgramKind::Unknown).unwrap_or(ProgramKind::Unknown)
}

/// Asks the program on a computer that is reached over ssh which it is: its own `--version`, run by the ssh that reaches that computer, with the words of the Computer (`command` names what ssh runs
/// there, and for this one question that is the agent's program and not Cursio). Never run on the window's thread. A computer that cannot be reached is `Unknown`.
fn ask_there(machine: &MachineConfig) -> ProgramKind {
    let program = MachineConfig { command: Some(SPEC.tui_binary.to_string()), ..machine.clone() };
    let args: Vec<String> = SPEC.version_args.unwrap_or(&["--version"]).iter().map(|word| word.to_string()).collect();
    match crate::remote::exec(&program, &args, false) {
        Ok(done) => kind_of_said(&done),
        Err(_) => ProgramKind::Unknown,
    }
}

/// Asks a computer in the background and keeps what it said, one ask at a time for each computer: a window never waits for a connection to be made.
fn ask_there_in_the_background(machine: MachineConfig) {
    // A test makes no connection: what `on` says in a test is what the test forced (`forced_there`).
    if cfg!(any(test, test_support)) {
        return;
    }
    let name = machine.name.clone();
    let Ok(mut asking) = ASKING_THERE.lock() else {
        return;
    };
    if !asking.insert(name.clone()) {
        return;
    }
    drop(asking);
    let started = std::thread::Builder::new().name("cursor-program-line-there".into()).spawn({
        let name = name.clone();
        move || {
            let kind = ask_there(&machine);
            if let Ok(mut there) = THERE.lock() {
                there.insert(name.clone(), (Instant::now(), kind));
            }
            if let Ok(mut asking) = ASKING_THERE.lock() {
                asking.remove(&name);
            }
        }
    });
    if started.is_err()
        && let Ok(mut asking) = ASKING_THERE.lock()
    {
        asking.remove(&name);
    }
}

/// The program that `cursor-agent` names on the computer that runs a pane or a Thread, as far as it is known now and without waiting: this computer's where `machine` is none (`here`), and for a
/// computer that is reached over ssh (`machine` is its name, `machines` are the Computers of the settings) what that computer's own program said, with the question put in the background so that the
/// next time has an answer. What a computer has said goes on being said while it is asked again; one that has said nothing is `Unknown`, which is read as Cursor's own, as everywhere. It is never the
/// program of THIS computer: that one's fork word, box and mode flag are not those that a screen on another computer needs.
pub fn on(machine: Option<&str>, machines: &[MachineConfig]) -> ProgramKind {
    let Some(name) = machine else {
        return here();
    };
    if cfg!(any(test, test_support)) {
        return FORCED_THERE.with(|forced| forced.borrow().get(name).copied()).unwrap_or(ProgramKind::Unknown);
    }
    let last = THERE.lock().ok().and_then(|there| there.get(name).copied());
    if let Some((at, kind)) = last {
        let trusted_for = if kind == ProgramKind::Unknown { MEMO_FOR } else { THERE_FOR };
        if at.elapsed() < trusted_for {
            return kind;
        }
    }
    if let Some(spec) = machines.iter().find(|spec| spec.name == name) {
        ask_there_in_the_background(spec.clone());
    }
    last.map_or(ProgramKind::Unknown, |(_, kind)| kind)
}

// ---- the two names of one program --------------------------------------------------------------

/// What `is_grok_here` found, and when: read from memory by whoever asks, and asked of the disk on a thread of its own, one question at a time, about once a minute.
pub struct Twins {
    /// What was found last, and when.
    found: Mutex<Option<(Instant, bool)>>,
    /// How old what was found may be before the next look is asked for.
    kept_for: Duration,
    /// A thread is asking the disk now.
    asking: AtomicBool,
    /// The first read has been made: the one wait for a first look is paid once, and no read after it waits.
    looked: AtomicBool,
    /// Called, off the window's thread, when what was found is not what the readers had.
    changed: fn(),
}

impl Twins {
    pub const fn new(changed: fn()) -> Twins {
        Twins { found: Mutex::new(None), kept_for: MEMO_FOR, asking: AtomicBool::new(false), looked: AtomicBool::new(false), changed }
    }

    /// The memory that keeps what it found for `kept_for`: a test that counts the questions says a time that no stall of a loaded machine reaches.
    #[cfg(any(test, test_support))]
    pub const fn remembering(mut self, kept_for: Duration) -> Twins {
        self.kept_for = kept_for;
        self
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<(Instant, bool)>> {
        self.found.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Whether the two names are one file, as far as it is known now and without waiting for a disk: what was found last, however old (the next look is asked for at once when it is older than
    /// `kept_for`), and where nothing was found yet, no: the two names are two programs until a look says that they are one. The first read of all asks now and waits for the answer for `first_within`
    /// at the most, once, so that a window that draws before it has heard of its programs says what the computer says where the disk is well; a disk that is not answering is waited for that once only.
    pub fn read(&'static self, ask: fn() -> bool, first_within: Duration) -> bool {
        let found = *self.lock();
        match found {
            Some((at, same)) => {
                if at.elapsed() >= self.kept_for {
                    self.ask_in_the_background(ask, None);
                }
                same
            }
            None => {
                if self.looked.swap(true, Ordering::AcqRel) {
                    self.ask_in_the_background(ask, None);
                } else {
                    let (tell, hear) = std::sync::mpsc::channel::<()>();
                    if self.ask_in_the_background(ask, Some(tell)) {
                        let _ = hear.recv_timeout(first_within);
                    }
                }
                self.lock().is_some_and(|(_, same)| same)
            }
        }
    }

    /// Asks the disk on a thread of its own and keeps what it said, one question at a time however often this is called while it runs. Whether a thread was started. `first` is told when the answer is in.
    fn ask_in_the_background(&'static self, ask: fn() -> bool, first: Option<std::sync::mpsc::Sender<()>>) -> bool {
        if self.asking.swap(true, Ordering::AcqRel) {
            return false;
        }
        let started = std::thread::Builder::new().name("cursor-twins".into()).spawn(move || {
            let same = ask();
            let had = {
                let mut found = self.lock();
                let had = found.map(|(_, same)| same);
                *found = Some((Instant::now(), same));
                had
            };
            self.asking.store(false, Ordering::Release);
            if let Some(tell) = first {
                let _ = tell.send(());
            }
            // A reader that had nothing took it for no: it is told only when it is yes.
            if same != had.unwrap_or(false) {
                (self.changed)();
            }
        });
        if started.is_err() {
            self.asking.store(false, Ordering::Release);
        }
        started.is_ok()
    }
}

static TWINS: Twins = Twins::new(crate::os_exec::tell_windows);

thread_local! {
    /// What a test says of the two names, for its own thread (`forced_twins`); nothing outside a test ever sets it.
    static FORCED_TWINS: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// Whether two paths are one file as a person's shell sees it: the same file once every link on the way is followed. A path that is not there is no file, so two missing names are not one.
pub fn same_file(a: &Path, b: &Path) -> bool {
    matches!((std::fs::canonicalize(a), std::fs::canonicalize(b)), (Ok(a), Ok(b)) if a == b)
}

/// Whether the program that `cursor-agent` names on this computer is the file that `grok` names too. Cursor is Grok Build since 2026-11-30, and the updater that brings the new program makes the old name
/// and the new one links to the same file (`~/.local/bin/cursor-agent` and `grok` both lead to `~/.grok/bin/agent-host`), so what a person runs under either name is one agent. Where it is so, the window
/// lists that one agent once, under the name Grok (`catalogue::is_folded`); where the two names lead to two files (an old Grok next to Cursor's own program), or one of them is not here, nothing is folded.
/// Read from memory, with nothing run and no disk waited for: it is asked of the disk on a thread of its own, one question at a time, about once a minute (`Twins`), and the windows are told to draw again
/// when the answer is not what was read. The window asks this when it draws a list of agents, and a folder or a program on a share that is gone holds a look for half a minute and more. In a test it
/// is what the test said (`forced_twins`).
pub fn is_grok_here() -> bool {
    if cfg!(any(test, test_support)) {
        return FORCED_TWINS.with(|forced| forced.get()).unwrap_or(false);
    }
    TWINS.read(twins_on_the_disk, crate::os_exec::dirs_within())
}

/// What the disk says of the two names: where `cursor-agent` and `grok` lead to. It is asked on the thread of `Twins`, which may wait for a disk as long as it likes: the window never does.
fn twins_on_the_disk() -> bool {
    let dirs = crate::agents::search_dirs();
    match (crate::agents::find(SPEC.tui_binary, &dirs), crate::agents::find(VendorId::Grok.spec().tui_binary, &dirs)) {
        (Some(cursor), Some(grok)) => same_file(&cursor, &grok),
        _ => false,
    }
}

/// What a test says of the two names, on its own thread, until the guard is dropped (`forced_twins`).
#[cfg(any(test, test_support))]
pub struct ForcedTwins;

/// A test says whether `cursor-agent` and `grok` are one file on the computer, for its own thread, so that no real program or folder is asked.
#[cfg(any(test, test_support))]
pub fn forced_twins(same: bool) -> ForcedTwins {
    FORCED_TWINS.with(|forced| forced.set(Some(same)));
    ForcedTwins
}

#[cfg(any(test, test_support))]
impl Drop for ForcedTwins {
    fn drop(&mut self) {
        FORCED_TWINS.with(|forced| forced.set(None));
    }
}

/// What a test says the program is, on its own thread, until the guard is dropped (`forced`).
#[cfg(any(test, test_support))]
pub struct Forced;

/// A test says which program is on the computer for its own thread, so that what is built for it is asked of the kind and no real program, file or clock is.
#[cfg(any(test, test_support))]
pub fn forced(kind: ProgramKind) -> Forced {
    FORCED.with(|forced| forced.set(Some(kind)));
    Forced
}

#[cfg(any(test, test_support))]
impl Drop for Forced {
    fn drop(&mut self) {
        FORCED.with(|forced| forced.set(None));
    }
}

/// What a test says the program is on a computer over ssh, on its own thread, until the guard is dropped (`forced_there`).
#[cfg(any(test, test_support))]
pub struct ForcedThere(String);

/// A test says which program is on a computer over ssh, by the name of the computer, for its own thread, so that no connection is made and what is built for it is asked of the kind.
#[cfg(any(test, test_support))]
pub fn forced_there(machine: &str, kind: ProgramKind) -> ForcedThere {
    FORCED_THERE.with(|forced| forced.borrow_mut().insert(machine.to_string(), kind));
    ForcedThere(machine.to_string())
}

#[cfg(any(test, test_support))]
impl Drop for ForcedThere {
    fn drop(&mut self) {
        FORCED_THERE.with(|forced| forced.borrow_mut().remove(&self.0));
    }
}

#[cfg(test)]
#[path = "kind_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "kind_fold_tests.rs"]
mod fold_tests;

#[cfg(test)]
#[path = "kind_fork_frame_tests.rs"]
mod fork_frame_tests;

#[cfg(test)]
#[path = "kind_there_tests.rs"]
mod there_tests;

#[cfg(all(test, feature = "gui"))]
#[path = "bounded_presses_tests.rs"]
mod bounded_presses_tests;

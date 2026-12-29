//! What macOS lets this copy of Cursio do about recording the screen, asked afresh, and what stands behind a "no".
//!
//! The system has one yes and one no for "may this program record the screen?", and the no is five different things for the person who meets it, each with its own step:
//! - `Restart`: the system says no to the program that is running and yes to a program of the same code that is started now. A leave that is given after a program began is not
//!   always told to it (macOS asks the person to reopen the app), while the picture of a window is made by a program that is started for it (`screencapture`), which is let. So the windows can be
//!   offered, and the one step left is to reopen Cursio.
//! - `NoList`: the system gives no list of windows at all, so there is nothing to ask a leave for. What it said is in the variant.
//! - `OtherCopy`: nothing else is found, and this is a copy that macOS may not know as the entry that Settings shows as on: a trial window (a data folder of its own) beside the installed
//!   app, a program that does not run from an app folder (a build in a terminal is counted as the terminal), or an app that is signed ad hoc or not at all (each build of it is a new program
//!   to macOS, and the leave that was given to the one before is not this one's). Settings can list Cursio as on while this copy is not what is on.
//! - `Refused`: none of that is found; the person has not given the leave to this app, or has taken it away.
//! - `Unknown`: the system says no to this program and the new program that would tell which of these it is could not be asked, or did not answer in time. It is neither a yes nor a no, and
//!   it is never worded as a refusal: the person is told that it could not be checked, and the next call asks once more.
//!
//! `Refused` and `OtherCopy` are a leave that is denied (`window_capture` says `Refusal::NeedsRecording` and `Refusal::OtherCopy`); `NoList` is a capture that cannot be made
//! (`Refusal::Failed`, in the system's words), and no step of Settings mends it; `Unknown` is a capture that is not made because it could not be told whether it may be (`Refusal::Unchecked`).
//!
//! A yes is `Given` (the system says yes to this very program) or `Restart`. `Unasked` is the yes of nobody: an offscreen run and a system that is not macOS say that everything is allowed
//! (`screen::access`) and ask nothing, so it proves nothing about the leave of a copy that is installed and is never to be read as `Given`.
//!
//! Both yeses answer a question that costs nothing. The leave is proven by a picture that is made now, and the system decides each picture (`window_capture::take`): a picture that it refuses is a
//! capture that cannot be made, and it is asked again then, with no yes believed (`screen::leave_after_a_refusal`), whether the leave is gone or the window is: a leave that was taken away while the app
//! ran is told as that, and a window that is not there is told in the system's words. No picture, new or kept, is ever read to decide.
//!
//! The check is made anew at every call. What is kept is only what takes a moment to get, and so is got off the window's thread and read by the next call: the answer of the new program
//! (`Second`, kept 30 seconds where it was yes and 2 where it was not, so that a person who comes back from Settings and asks again is always answered anew), and how the app is signed, which cannot
//! change while it runs. What is kept is forgotten at once where it may be old: when the window comes back to the front (the person may have been in Settings) and when a picture is refused
//! (`forget_second`). The window's thread never waits for either (`second_kept`, `build_kept`: what is kept, or nothing, and a look is begun where there is none); a thread that has a moment to spare
//! waits for the look to be done (`second_waiting`, `build_waiting`), so that a program that is slow to answer is not taken for one that said no. A look that is under way when what was kept is
//! forgotten is not kept when it is done: a leave that is taken away while it is asked about is not told as given by an answer that was made before.
//!
//! Nothing is bypassed. A leave that the system does not give is not given: `Given` is the system's own yes to this program, `Restart` stands only where the system says yes to the program that makes the
//! pictures (and it is asked again at every picture), and `NoList`, `OtherCopy`, `Refused` and `Unknown` keep the list and the capture shut. The new program asks the system the question that `cursio screen check`
//! asks, which shows nothing to the person and makes no picture. What the windows show of other apps is never read to decide.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// How long the answer of the new program is kept when it said yes: a leave that is given does not go away while the app runs, and a person who has just been told to reopen it should not see the list shut again.
pub const SECOND_LIFE: Duration = Duration::from_secs(30);
/// How long a no, or no answer, is kept: only so that two requests in one breath do not start two programs. A person who comes back from Settings is always answered anew.
pub const SECOND_RETRY: Duration = Duration::from_secs(2);
/// How long a thread that has a moment to spare waits for a look that it began or that is under way (the new program, the signature of the app): more than a program that is started to look is given
/// (`SECOND_WITHIN`), so that a look has been told by then, or has been stopped.
pub const SECOND_WAIT: Duration = Duration::from_secs(5);
/// How long a program that is started to look is given before it is stopped.
#[cfg(target_os = "macos")]
const SECOND_WITHIN: Duration = Duration::from_secs(3);

/// What macOS lets this copy of Cursio do about recording the screen, and where it does not, why. What a variant carries is for the words that the window says about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Leave {
    /// The system says yes to this very program.
    Given,
    /// The system says no to this program and yes to one of the same code that was started now: the leave was given after this one began. The step is to reopen Cursio.
    Restart,
    /// The system gives no list of windows; what it said.
    NoList(String),
    /// The system says no to this program and to one started now, and this copy is one that macOS may not know as the entry that Settings shows as on.
    OtherCopy(Build),
    /// The system says no, and nothing else is found: the leave is not given.
    Refused,
    /// Nothing was asked of the system: an offscreen run, or a system that is not macOS, says that everything is allowed (what `screen::access` says there) or what the run said. It lets, so that a
    /// script that is not about this sees no row, and it is the yes of nobody: it proves nothing about the leave of any copy that is installed.
    Unasked,
    /// The system says no to this program and the new program that would tell why could not be asked or did not answer in time: whether the leave was given after this one began, was taken away or
    /// was never given is not known. It lets nothing, and it is told as what it is: a check that could not be made, which the next call makes once more.
    Unknown,
}

impl Leave {
    /// Whether the windows are offered and a picture is asked for: where the system says yes to this program, or to the program that makes the pictures, or is not asked at all (`Unasked`). The
    /// system still decides at each picture, which is made by a program that is started for it, so nothing that it refuses is passed.
    pub fn lets(&self) -> bool {
        matches!(self, Leave::Given | Leave::Restart | Leave::Unasked)
    }
}

/// Which copy of Cursio this is, as far as it decides which entry of Settings macOS means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Build {
    /// A trial window: it has a data folder of its own and runs beside the installed app.
    pub trial: bool,
    /// The program runs from an app folder. One that does not (a build in a terminal) is counted by macOS as the terminal that started it.
    pub bundled: bool,
    /// How the app is signed: every build that is signed ad hoc or not at all is a new program to macOS.
    pub signature: Signature,
}

/// What kind of copy a `Build` is, as far as the person has a different thing to do about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A trial window beside the installed app: macOS lists the installed app, and this copy is another.
    Trial,
    /// A program that runs from no app folder: macOS counts it as the program that started it.
    NoApp,
    /// An app that is signed ad hoc or not at all: each build of it is a new program, so the entry that Settings shows as on may be the one of the build before.
    Rebuilt,
    /// An app with an identity of a person or a company, in an app folder: nothing about the copy says that macOS knows it by another entry.
    Plain,
}

impl Build {
    /// What kind of copy this is: a trial first, then a program that runs from no app, then one that is signed with no identity.
    pub fn kind(&self) -> Kind {
        if self.trial {
            Kind::Trial
        } else if !self.bundled {
            Kind::NoApp
        } else if matches!(self.signature, Signature::AdHoc | Signature::Unsigned) {
            Kind::Rebuilt
        } else {
            Kind::Plain
        }
    }

    /// Whether macOS may keep the leave of this copy under an entry other than the one that Settings shows as on.
    pub fn may_be_unlisted(&self) -> bool {
        self.kind() != Kind::Plain
    }
}

/// How an app is signed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signature {
    /// Not read yet, or the system did not say.
    Unknown,
    /// Not signed at all.
    Unsigned,
    /// Signed with no identity (`codesign -s -`): the leave belongs to this very build.
    AdHoc,
    /// Signed with an identity of a person or a company: the leave stays with the app from one build to the next.
    Identified,
}

impl Signature {
    /// What the text that `codesign -dvv` prints says of how the app is signed.
    pub fn read(text: &str) -> Signature {
        let line = |start: &str| text.lines().any(|line| line.trim_start().starts_with(start));
        if line("Signature=adhoc") {
            Signature::AdHoc
        } else if text.contains("not signed at all") {
            Signature::Unsigned
        } else if line("Authority=") {
            Signature::Identified
        } else {
            Signature::Unknown
        }
    }
}

/// What a new program of this code said to "may you record the screen?".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// It is let: the leave was given after the program that asks began.
    Yes,
    /// It is not let either.
    No,
    /// It could not be asked, or did not answer in time, or said what is not read: neither a yes nor a no.
    Lost,
}

/// What macOS lets this copy do, from what is asked of it now. Each fact is asked only when the ones before it have not decided, and the ones that cost something are given as calls for that reason:
/// where the system says yes to this program nothing else is asked, and a list that the system does not give is the whole answer. A call says none where a fact that it needs is not there yet (what
/// is kept of the new program, or of the signature, for the caller that does not wait); one that waits always has an answer.
pub fn judge(
    asked: bool,
    no_list: impl FnOnce() -> Option<String>,
    second: impl FnOnce() -> Option<Look>,
    build: impl FnOnce() -> Option<Build>,
) -> Option<Leave> {
    if asked {
        return Some(Leave::Given);
    }
    if let Some(why) = no_list() {
        return Some(Leave::NoList(why));
    }
    match second()? {
        Look::Yes => Some(Leave::Restart),
        Look::Lost => Some(Leave::Unknown),
        Look::No => {
            let build = build()?;
            Some(if build.may_be_unlisted() { Leave::OtherCopy(build) } else { Leave::Refused })
        }
    }
}

/// What a run that does not ask the system says (`Leave::Unasked`): a yes that is the yes of nobody, and a no that is a plain refusal.
pub fn unasked(allowed: bool) -> Leave {
    if allowed { Leave::Unasked } else { Leave::Refused }
}

/// Whether the system is the one that is asked: the shipped app on macOS. An offscreen run and a system that is not macOS say what is allowed themselves (`screen::access`).
pub fn asks_the_system(offscreen: bool, macos: bool) -> bool {
    !offscreen && macos
}

/// What a program of this code that is started now says to "may you record the screen?", as it prints it (`cursio screen check`, the line that begins `screen recording`).
/// None where no line says it.
pub fn recording_word(text: &str) -> Option<bool> {
    text.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        if words.next() != Some("screen") || words.next() != Some("recording") {
            return None;
        }
        match words.next() {
            Some("yes") => Some(true),
            Some("NO") => Some(false),
            _ => None,
        }
    })
}

/// The app folder that a program runs from, none for a program that is not in one: the nearest `.app` above it.
pub fn bundle_of(program: &Path) -> Option<PathBuf> {
    program.ancestors().skip(1).find(|folder| folder.extension().is_some_and(|ending| ending == "app")).map(Path::to_path_buf)
}

/// The answer of the new program, kept so that the call after the one that asked for it reads it without waiting.
pub struct Second {
    said: Mutex<Said>,
    /// Told at every change of `Said::epoch`, to the threads that wait for a look.
    changed: Condvar,
}

struct Said {
    /// What the last look found, and when it was done.
    last: Option<(Look, Instant)>,
    /// A look is under way: nobody begins another.
    asking: bool,
    /// Counted up where what was kept is forgotten: a look that began in an earlier one is not kept when it is done.
    generation: u64,
    /// Counted up at every change (a look that is done, what is forgotten), so that a thread that waits is told that something is to be read, whatever the moment.
    epoch: u64,
}

/// The right of one caller to make the look, and to say that it is done: it belongs to the generation that it began in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket(u64);

/// What a caller is told when it asks whether there is something to read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Begin {
    /// The answer of a look that is still good.
    Kept(Look),
    /// Nothing good is kept and nobody is looking: the caller makes the look and says `done` with this ticket. Nobody else is told this until it has.
    Ask(Ticket),
    /// A look is under way.
    Under,
}

/// The answer that is still good at `now`, none where there is none or it has gone stale.
fn good(said: &Said, now: Instant) -> Option<Look> {
    let (look, at) = said.last?;
    let life = if look == Look::Yes { SECOND_LIFE } else { SECOND_RETRY };
    (now.saturating_duration_since(at) < life).then_some(look)
}

fn begin_in(said: &mut Said, now: Instant) -> Begin {
    if let Some(look) = good(said, now) {
        return Begin::Kept(look);
    }
    if said.asking {
        return Begin::Under;
    }
    said.asking = true;
    Begin::Ask(Ticket(said.generation))
}

impl Second {
    pub const fn new() -> Second {
        Second { said: Mutex::new(Said { last: None, asking: false, generation: 0, epoch: 0 }), changed: Condvar::new() }
    }

    fn state(&self) -> MutexGuard<'_, Said> {
        self.said.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A forgotten recording permission also invalidates pending captures.
    fn generation(&self) -> u64 {
        self.state().generation
    }

    /// The answer that is still good at `now`, none where there is none or it has gone stale. Nothing is begun: this is for the call that does not wait.
    pub fn kept(&self, now: Instant) -> Option<Look> {
        good(&self.state(), now)
    }

    /// The answer that is still good at `now`, or the right to make the look where there is none and nobody is looking, or that a look is under way. A caller that waits asks it through `look`;
    /// a test asks it by itself, at a moment of its own.
    #[cfg(any(test, test_support))]
    pub fn begin(&self, now: Instant) -> Begin {
        begin_in(&mut self.state(), now)
    }

    /// What was kept is not good any more: the next call looks anew. A look that is under way goes on, but what it finds is not kept (its ticket is of the generation before), and the call
    /// that comes next is told to look, so that a leave that is taken away while it is asked about is not told as given by an answer that was made before.
    pub fn forget(&self) {
        let mut said = self.state();
        said.last = None;
        said.asking = false;
        said.generation += 1;
        said.epoch += 1;
        drop(said);
        self.changed.notify_all();
    }

    /// What the look found: kept for the calls after, and told to the ones that wait. A look that began before the last `forget` is not kept, and does not end the look that began after it.
    pub fn done(&self, ticket: Ticket, look: Look, now: Instant) {
        let mut said = self.state();
        if ticket.0 != said.generation {
            return;
        }
        said.last = Some((look, now));
        said.asking = false;
        said.epoch += 1;
        drop(said);
        self.changed.notify_all();
    }

    /// The answer, waited for up to `wait`: what is kept, or the look that this call begins (`start` is given its ticket and makes the look anywhere, and says `done`), or the look that is under way;
    /// none where it is not done in time. A look that is forgotten while it is waited for is made again. For a thread that has a moment to spare, never the window's.
    pub fn look(&self, wait: Duration, start: impl Fn(Ticket)) -> Option<Look> {
        let until = Instant::now() + wait;
        loop {
            let (begin, epoch) = {
                let mut said = self.state();
                (begin_in(&mut said, Instant::now()), said.epoch)
            };
            match begin {
                Begin::Kept(look) => return Some(look),
                Begin::Ask(ticket) => start(ticket),
                Begin::Under => {}
            }
            // The epoch was read with the state that the call was told: a look that is done after that, even before this waits, is seen as a change and read by the next turn.
            let mut said = self.state();
            while said.epoch == epoch {
                let left = until.checked_duration_since(Instant::now())?;
                said = self.changed.wait_timeout(said, left).unwrap_or_else(PoisonError::into_inner).0;
            }
        }
    }
}

#[cfg(not(any(test, test_support)))]
static SECOND: Second = Second::new();

#[cfg(any(test, test_support))]
std::thread_local! {
    /// What a test keeps of the new program's answer: its own, so that tests that run side by side do not read each other's.
    static SECOND_OF_A_TEST: &'static Second = Box::leak(Box::new(Second::new()));
    /// What a test says the new program answers (for the thread of that test); a program that could not be asked while it says nothing.
    static SECOND_SAID: std::cell::Cell<Option<Look>> = const { std::cell::Cell::new(None) };
    /// The build that a test says this is (for the thread of that test); a plain app while it says nothing.
    static BUILD_SAID: std::cell::Cell<Option<Build>> = const { std::cell::Cell::new(None) };
}

/// What is kept of the answer of the new program.
fn second() -> &'static Second {
    #[cfg(not(any(test, test_support)))]
    {
        &SECOND
    }
    #[cfg(any(test, test_support))]
    {
        SECOND_OF_A_TEST.with(|second| *second)
    }
}

/// What was kept is not to be trusted any more: the next call looks anew. Said where a picture was refused and where the window comes back to the front (the person may have been in Settings).
pub fn forget_second() {
    second().forget();
}

/// A test says what the new program answers (`Some(true)`: it is let; `Some(false)`: it is not), or (None) that it could not be asked: a test starts no program. What was kept of an earlier
/// answer is forgotten, as a person's step in Settings forgets it.
#[cfg(any(test, test_support))]
pub fn pretend_second(answer: Option<bool>) {
    SECOND_SAID.with(|said| said.set(answer.map(|yes| if yes { Look::Yes } else { Look::No })));
    second().forget();
}

/// A test says which build this is, or (None) that it is a plain app: installed, no trial, its signature not known.
#[cfg(any(test, test_support))]
pub fn pretend_build(build: Option<Build>) {
    BUILD_SAID.with(|said| said.set(build));
}

/// What a test says the new program answers; a build that is no test says nothing.
fn second_said_by_a_test() -> Look {
    #[cfg(any(test, test_support))]
    {
        SECOND_SAID.with(std::cell::Cell::get).unwrap_or(Look::Lost)
    }
    #[cfg(not(any(test, test_support)))]
    {
        Look::Lost
    }
}

/// What a test says this build is: a plain app, whatever the test run is (it may have `CURSIO_HOME` set, which would make every test a trial).
fn build_said_by_a_test() -> Build {
    #[cfg(any(test, test_support))]
    {
        BUILD_SAID.with(std::cell::Cell::get).unwrap_or(Build { trial: false, bundled: true, signature: Signature::Unknown })
    }
    #[cfg(not(any(test, test_support)))]
    {
        Build { trial: false, bundled: true, signature: Signature::Unknown }
    }
}

/// Makes the look that `ticket` is the right to: a new program of this code is asked "may you record the screen?" (the answer of the system for the program that makes the pictures) on a thread
/// of its own, and says what it found with `done`. A test starts nothing: it says the answer itself, at once.
fn start_a_look(ticket: Ticket) {
    if cfg!(any(test, test_support)) {
        second().done(ticket, second_said_by_a_test(), Instant::now());
        return;
    }
    let began = std::thread::Builder::new().name("leave-second-look".to_string()).spawn(move || {
        let look = ask_a_new_program();
        second().done(ticket, look, Instant::now());
    });
    if began.is_err() {
        second().done(ticket, Look::Lost, Instant::now());
    }
}

/// What is kept of what a new program of this code says to "may you record the screen?", where it is still good: none where nothing is kept. Nothing is waited for and no program is started, so
/// that the window's thread may ask it; the look is begun by `second_waiting`.
pub fn second_kept() -> Option<Look> {
    second().kept(Instant::now())
}

/// What a new program of this code says to "may you record the screen?": what is kept where it is good, or the answer of a program that is started for the purpose, waited for (at most `SECOND_WAIT`).
/// A look that is not done by then, or that could not be made, is `Lost`. For a thread that has a moment to spare, never the window's.
pub fn second_waiting() -> Look {
    second().look(SECOND_WAIT, start_a_look).unwrap_or(Look::Lost)
}

static SIGNATURE: OnceLock<Signature> = OnceLock::new();
static SIGNATURE_ASKED: AtomicBool = AtomicBool::new(false);
static BUNDLE: OnceLock<Option<PathBuf>> = OnceLock::new();

fn bundle_here() -> Option<PathBuf> {
    BUNDLE.get_or_init(|| std::env::current_exe().ok().and_then(|program| bundle_of(&program))).clone()
}

/// How the app is signed, where it has been read: the read is begun here, on a thread of its own, the first time it is asked for, and nothing is waited for. A program that does not run from an
/// app folder has none to read, and a test starts nothing.
fn signature_kept() -> Option<Signature> {
    if let Some(known) = SIGNATURE.get() {
        return Some(*known);
    }
    if cfg!(any(test, test_support)) {
        return Some(Signature::Unknown);
    }
    let Some(bundle) = bundle_here() else { return Some(Signature::Unknown) };
    if !SIGNATURE_ASKED.swap(true, Ordering::SeqCst) {
        let began = std::thread::Builder::new().name("leave-signature".to_string()).spawn(move || {
            let read = ask_the_signature(&bundle).map_or(Signature::Unknown, |text| Signature::read(&text));
            let _ = SIGNATURE.set(read);
        });
        if began.is_err() {
            let _ = SIGNATURE.set(Signature::Unknown);
        }
    }
    SIGNATURE.get().copied()
}

/// How the app is signed, waited for (at most `SECOND_WAIT`; a signature that is not read by then is not known). For a thread that has a moment to spare, never the window's.
fn signature_waiting() -> Signature {
    let until = Instant::now() + SECOND_WAIT;
    loop {
        if let Some(known) = signature_kept() {
            return known;
        }
        if Instant::now() >= until {
            return Signature::Unknown;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Which copy of Cursio this is, where how it is signed has been read: none where it has not (the read is begun). Nothing is waited for, so that the window's thread may ask it. A test says it itself.
pub fn build_kept() -> Option<Build> {
    if cfg!(any(test, test_support)) {
        return Some(build_said_by_a_test());
    }
    Some(Build { trial: crate::remarks::is_trial(), bundled: bundle_here().is_some(), signature: signature_kept()? })
}

/// Which copy of Cursio this is, waiting for how it is signed to be read. For a thread that has a moment to spare, never the window's. A test says it itself.
pub fn build_waiting() -> Build {
    if cfg!(any(test, test_support)) {
        return build_said_by_a_test();
    }
    Build { trial: crate::remarks::is_trial(), bundled: bundle_here().is_some(), signature: signature_waiting() }
}

/// What a new program of this code says to "may you record the screen?", asked of a program that is started now and stopped if it is not done in time.
#[cfg(target_os = "macos")]
fn ask_a_new_program() -> Look {
    let Some(mut command) = std::env::current_exe().ok().map(crate::os_exec::command) else { return Look::Lost };
    command.args(["screen", "check"]);
    match run_within(command, SECOND_WITHIN).and_then(|(said, _)| recording_word(&said)) {
        Some(true) => Look::Yes,
        Some(false) => Look::No,
        None => Look::Lost,
    }
}

#[cfg(not(target_os = "macos"))]
fn ask_a_new_program() -> Look {
    Look::Lost
}

#[cfg(target_os = "macos")]
fn ask_the_signature(bundle: &Path) -> Option<String> {
    let mut command = crate::os_exec::command("/usr/bin/codesign");
    command.arg("-dvv").arg(bundle);
    let (said, complained) = run_within(command, SECOND_WITHIN)?;
    // The tool says what it found on its error output.
    Some(format!("{said}\n{complained}"))
}

#[cfg(not(target_os = "macos"))]
fn ask_the_signature(_bundle: &Path) -> Option<String> {
    None
}

/// What a program prints on its output and on its error output when it is done within `within`; none where it could not be started or was not done in time (it is stopped).
#[cfg(target_os = "macos")]
fn run_within(mut command: std::process::Command, within: Duration) -> Option<(String, String)> {
    use std::io::Read as _;
    use std::process::Stdio;
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().ok()?;
    let until = Instant::now() + within;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let (mut said, mut complained) = (Vec::new(), Vec::new());
    child.stdout.take()?.read_to_end(&mut said).ok()?;
    child.stderr.take()?.read_to_end(&mut complained).ok()?;
    Some((String::from_utf8_lossy(&said).into_owned(), String::from_utf8_lossy(&complained).into_owned()))
}

/// Resolve the exact window again after the AX walk. The general inspector can
/// choose a nearby sibling, which is unsafe for an attachment.
#[cfg(target_os = "macos")]
pub fn attachment_tree(window: &super::Window) -> Option<Vec<super::AxNode>> {
    super::tree::mac::read_shared_tree(window, super::MOST_TREE_DEPTH).ok()
}

#[cfg(target_os = "macos")]
pub fn capture_png(id: u32, out: &Path) -> Result<(), String> {
    use std::process::Stdio;
    let mut child = crate::os_exec::command("/usr/sbin/screencapture")
        .args(["-x", "-o", "-t", "png", "-l", &id.to_string()])
        .arg(out).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .spawn().map_err(|error| crate::io_words::why(&error))?;
    let until = Instant::now() + SECOND_WITHIN;
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(_)) => return Err(format!("the window {id} could not be pictured")),
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(10)),
            result => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(result.err().map_or_else(|| "window capture timed out".into(), |error| crate::io_words::why(&error)));
            }
        }
    }
}

#[cfg(any(target_os = "macos", any(test, test_support)))]
pub use super::tree::AxNode as AttachmentNode;

pub fn recording_generation() -> u64 {
    second().generation()
}

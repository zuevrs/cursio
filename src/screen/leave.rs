//! What macOS lets this copy of Cursio do about recording the screen, asked afresh, and what stands behind a "no".
//!
//! The system has one yes and one no for "may this program record the screen?", and the no is four different things for the person who meets it, each with its own step:
//! - `Restart`: the system says no to the program that is running and yes to a program of the same code that is started now. A leave that is given after a program began is not
//!   always told to it (macOS asks the person to reopen the app), while the picture of a window is made by a program that is started for it (`screencapture`), which is let. So the windows can be
//!   offered, and the one step left is to reopen Cursio.
//! - `NoList`: the system gives no list of windows at all, so there is nothing to ask a leave for. What it said is in the variant.
//! - `OtherCopy`: nothing else is found, and this is a copy that macOS may not know as the entry that Settings shows as on: a trial window (a data folder of its own) beside the installed
//!   app, a program that does not run from an app folder (a build in a terminal is counted as the terminal), or an app that is signed ad hoc or not at all (each build of it is a new program
//!   to macOS, and the leave that was given to the one before is not this one's). Settings can list Cursio as on while this copy is not what is on.
//! - `Refused`: none of that is found; the person has not given the leave to this app, or has taken it away.
//!
//! `Refused` and `OtherCopy` are a leave that is denied (`window_capture` says `Refusal::NeedsRecording`); `NoList` is a capture that cannot be made (`Refusal::Failed`, in the system's words), and
//! no step of Settings mends it.
//!
//! A yes is `Given` (the system says yes to this very program) or `Restart`. `Unasked` is the yes of nobody: an offscreen run and a system that is not macOS say that everything is allowed
//! (`screen::access`) and ask nothing, so it proves nothing about the leave of a copy that is installed and is never to be read as `Given`.
//!
//! Both yeses answer a question that costs nothing. The leave is proven by a picture that is made now, and the system decides each picture (`window_capture::take`): a picture that it refuses is a
//! capture that cannot be made, not a leave, and what was kept of a yes is not trusted after it (`forget_second`). No picture, new or kept, is ever read to decide.
//!
//! The check is made anew at every call. What is kept is only what takes a moment to get, and so is got off the window's thread and read by the next call: the answer of the new program
//! (`Second`, kept 30 seconds where it was yes and 2 where it was not, so that a person who comes back from Settings and asks again is always answered anew), and how the app is signed,
//! which cannot change while it runs. A call that has to look waits at most `SECOND_WAIT` for it; a look that is not done by then is read by the next call.
//!
//! Nothing is bypassed. A leave that the system does not give is not given: `Given` is the system's own yes to this program, `Restart` stands only where the system says yes to the program that makes the
//! pictures (and it is asked again at every picture), and `NoList`, `OtherCopy` and `Refused` keep the list and the capture shut. The new program asks the system the question that `cursio screen check`
//! asks, which shows nothing to the person and makes no picture. What the windows show of other apps is never read to decide.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError, mpsc};
use std::time::{Duration, Instant};

/// How long the answer of the new program is kept when it said yes: a leave that is given does not go away while the app runs, and a person who has just been told to reopen it should not see the list shut again.
pub const SECOND_LIFE: Duration = Duration::from_secs(30);
/// How long a no, or no answer, is kept: only so that two requests in one breath do not start two programs. A person who comes back from Settings is always answered anew.
pub const SECOND_RETRY: Duration = Duration::from_secs(2);
/// How long a call waits for a look that it began (the new program, the signature of the app): a look that is not done by then is read by the next call.
pub const SECOND_WAIT: Duration = Duration::from_millis(400);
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

impl Build {
    /// Whether macOS may keep the leave of this copy under an entry other than the one that Settings shows as on.
    pub fn may_be_unlisted(&self) -> bool {
        self.trial || !self.bundled || matches!(self.signature, Signature::AdHoc | Signature::Unsigned)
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

/// What macOS lets this copy do, from what is asked of it now. Each fact is asked only when the ones before it have not decided, and the ones that cost something are given as calls for that reason:
/// where the system says yes to this program nothing else is asked, and a list that the system does not give is the whole answer.
pub fn judge(
    asked: bool,
    no_list: impl FnOnce() -> Option<String>,
    second: impl FnOnce() -> Option<bool>,
    build: impl FnOnce() -> Build,
) -> Leave {
    if asked {
        return Leave::Given;
    }
    if let Some(why) = no_list() {
        return Leave::NoList(why);
    }
    if second() == Some(true) {
        return Leave::Restart;
    }
    let build = build();
    if build.may_be_unlisted() { Leave::OtherCopy(build) } else { Leave::Refused }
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
}

struct Said {
    /// What the last look found: None where it could not be made.
    answer: Option<bool>,
    /// When the last look was done.
    at: Option<Instant>,
    /// A look is under way: nobody begins another.
    asking: bool,
}

impl Second {
    pub const fn new() -> Second {
        Second { said: Mutex::new(Said { answer: None, at: None, asking: false }) }
    }

    /// The answer that is still good at `now` (none where there is none, or it has gone stale) and whether the caller is to look now: it is told so once, and nobody else until it has said `done`.
    pub fn take(&self, now: Instant) -> (Option<bool>, bool) {
        let mut said = self.said.lock().unwrap_or_else(PoisonError::into_inner);
        let life = if said.answer == Some(true) { SECOND_LIFE } else { SECOND_RETRY };
        let fresh = said.at.is_some_and(|at| now.saturating_duration_since(at) < life);
        let ask = !fresh && !said.asking;
        if ask {
            said.asking = true;
        }
        (if fresh { said.answer } else { None }, ask)
    }

    /// What was kept is not good any more: the next call looks anew. A look that is under way goes on and says its answer when it is done.
    pub fn forget(&self) {
        let mut said = self.said.lock().unwrap_or_else(PoisonError::into_inner);
        said.answer = None;
        said.at = None;
    }

    /// What the look found, none where it could not be made. The answer before it is not kept: a look that found nothing is no longer a yes.
    pub fn done(&self, answer: Option<bool>, now: Instant) {
        let mut said = self.said.lock().unwrap_or_else(PoisonError::into_inner);
        said.answer = answer;
        said.at = Some(now);
        said.asking = false;
    }
}

static SECOND: Second = Second::new();

/// A picture that the system refused to make says that a yes that was kept is not to be trusted: the next call to `second_look` asks anew.
pub fn forget_second() {
    SECOND.forget();
}

#[cfg(test)]
std::thread_local! {
    /// What a test says the new program answers (for the thread of that test); nothing while it says nothing.
    static SECOND_SAID: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    /// The build that a test says this is (for the thread of that test); a plain app while it says nothing.
    static BUILD_SAID: std::cell::Cell<Option<Build>> = const { std::cell::Cell::new(None) };
}

/// A test says what the new program answers, or (None) that it is not known: a test starts no program.
#[cfg(test)]
pub fn pretend_second(answer: Option<bool>) {
    SECOND_SAID.with(|said| said.set(answer));
}

/// A test says which build this is, or (None) that it is a plain app: installed, no trial, its signature not known.
#[cfg(test)]
pub fn pretend_build(build: Option<Build>) {
    BUILD_SAID.with(|said| said.set(build));
}

/// What a test says the new program answers; a build that is no test says nothing.
#[cfg(test)]
fn second_said_by_a_test() -> Option<bool> {
    SECOND_SAID.with(std::cell::Cell::get)
}

#[cfg(not(test))]
fn second_said_by_a_test() -> Option<bool> {
    None
}

/// What a test says this build is: a plain app, whatever the test run is (it may have `CURSIO_HOME` set, which would make every test a trial).
#[cfg(test)]
fn build_said_by_a_test() -> Build {
    BUILD_SAID.with(std::cell::Cell::get).unwrap_or(Build { trial: false, bundled: true, signature: Signature::Unknown })
}

#[cfg(not(test))]
fn build_said_by_a_test() -> Build {
    Build { trial: false, bundled: true, signature: Signature::Unknown }
}

/// What a new program of this code says to "may you record the screen?": the answer of the system for the program that makes the pictures. It is asked of a program started for the purpose, on a thread of its own
/// (the first call waits up to `SECOND_WAIT` for it), and its answer is read by the calls after. None where it is not known (not made yet, or it could not be). A test starts nothing: it says the answer itself.
pub fn second_look() -> Option<bool> {
    if cfg!(test) {
        return second_said_by_a_test();
    }
    let (said, ask) = SECOND.take(Instant::now());
    if !ask {
        return said;
    }
    let (send, receive) = mpsc::channel();
    let began = std::thread::Builder::new().name("leave-second-look".to_string()).spawn(move || {
        let answer = ask_a_new_program();
        SECOND.done(answer, Instant::now());
        let _ = send.send(answer);
    });
    if began.is_err() {
        SECOND.done(None, Instant::now());
        return None;
    }
    receive.recv_timeout(SECOND_WAIT).ok().flatten()
}

static SIGNATURE: OnceLock<Signature> = OnceLock::new();
static SIGNATURE_ASKED: AtomicBool = AtomicBool::new(false);
static BUNDLE: OnceLock<Option<PathBuf>> = OnceLock::new();

fn bundle_here() -> Option<PathBuf> {
    BUNDLE.get_or_init(|| std::env::current_exe().ok().and_then(|program| bundle_of(&program))).clone()
}

/// How the app is signed: read once, by the system's own tool, on a thread of its own (the first call waits up to `SECOND_WAIT` for it, and a signature that is not there by then is read by the
/// next call). A program that does not run from an app folder has none to read, and a test starts nothing.
fn signature_here() -> Signature {
    if let Some(known) = SIGNATURE.get() {
        return *known;
    }
    if cfg!(test) {
        return Signature::Unknown;
    }
    let Some(bundle) = bundle_here() else { return Signature::Unknown };
    if SIGNATURE_ASKED.swap(true, Ordering::SeqCst) {
        return Signature::Unknown;
    }
    let (send, receive) = mpsc::channel();
    let began = std::thread::Builder::new().name("leave-signature".to_string()).spawn(move || {
        let read = ask_the_signature(&bundle).map_or(Signature::Unknown, |text| Signature::read(&text));
        let _ = SIGNATURE.set(read);
        let _ = send.send(read);
    });
    if began.is_err() {
        let _ = SIGNATURE.set(Signature::Unknown);
        return Signature::Unknown;
    }
    receive.recv_timeout(SECOND_WAIT).unwrap_or(Signature::Unknown)
}

/// Which copy of Cursio this is. A test says it itself, and is a plain app where it says nothing.
pub fn build_here() -> Build {
    if cfg!(test) {
        return build_said_by_a_test();
    }
    Build { trial: crate::remarks::is_trial(), bundled: bundle_here().is_some(), signature: signature_here() }
}

#[cfg(target_os = "macos")]
fn ask_a_new_program() -> Option<bool> {
    let mut command = crate::os_exec::command(std::env::current_exe().ok()?);
    command.args(["screen", "check"]);
    let (said, _) = run_within(command, SECOND_WITHIN)?;
    recording_word(&said)
}

#[cfg(not(target_os = "macos"))]
fn ask_a_new_program() -> Option<bool> {
    None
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

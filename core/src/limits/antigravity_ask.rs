//! Asking Antigravity for its quotas (as `codex_ask` asks Codex). Antigravity writes its quotas into no file that Cursio reads, so nothing is known of them until it is asked: by the window itself
//! (`at_hand::by_itself`) or by a press on the sign of its line or card; then `agy -p /usage` is run once, with no terminal. That is a slash command that the CLI answers itself, and it prints a text report of what is left of each model's quota
//! (the CLI's own words for running one of those in a script: "run it as its own `--print /usage` invocation"). The report is read for the lines that say how much is used and when it resets, and what it said goes
//! where `limits::read` takes what the agents said, so the card, the rail and the chip all show it.
//!
//! What it is NOT: no network of Cursio's own (it is Antigravity that asks its account), no credential read or kept here (the CLI reads its own), nothing written to disk, nothing started in a test, a script
//! or a picture. Never in a test: a build for a test starts no program (`ask` there answers what the test said, or that Antigravity is not installed), the report is read by plain functions of its text (`quotas_in`, `read_report`),
//! and `run` is tried with a stand-in that is a few lines of `sh`.
//!
//! What a line of the report must hold to be read. What the CLI answers in print mode is a record to a line (`record_of`, read from a real answer): four fields parted by tabs, the group of models, the name of the
//! quota (`Five Hour Limit Remaining`, `Weekly Limit Remaining`), how much of it is left (`99%`) and when it resets, a time in UTC (`2026-11-28T00:49:10Z`); a group that was not used says the first day of 1970
//! for its reset, which is no time to wait for, so it has no window to show. A report worded as a sentence is read too (`quota_of`): a percentage (`42%`) with the word `used` or `remaining` (or `left`) near it, and a
//! reset after the words `resets in` (or `refreshes in`, `renews in`) written as days, hours, minutes and seconds (`3h 12m`, `2 days 4 hours`). A line that holds less is not a quota that can be put in a window, and
//! is skipped. A report with no such line is told for what it is (the quotas that were all idle, or the first line it said, masked), never as a number that was guessed. The quotas are folded into the windows of the
//! card by their own names where they have one (a weekly quota is the week, whenever it resets) and by when they reset where they have not: what resets within five hours is the five-hour window, within a week the
//! week, later the month; within each model group the most used quota of a period is the one shown.

use super::codex_ask::Launch;
use super::{Ask, Limits, Period, PoolLimits, Window};
use crate::vendors::VendorId;
use std::io::{BufRead as _, BufReader, Read as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
#[cfg(not(any(test, test_support)))]
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long the whole question may take: the start of the CLI and its answer, which it asks of its account.
#[cfg(not(any(test, test_support)))]
const WITHIN: Duration = Duration::from_secs(30);
/// How much of what the CLI prints is read: a report is a few lines, and what comes before it (notices) is short.
const MOST_PRINTED: u64 = 256 * 1024;
/// How long what went wrong is said after it: the card says it where its age stands, and it is not for ever (a person who signed in meanwhile presses again).
const FAILURE_STAYS: Duration = Duration::from_secs(30);
const DAY: i64 = 86_400;
/// How much of what the CLI said the card tells: one quiet line of the head.
const SAID_SHOWN: usize = 40;
/// How much of a line of the answer is looked at for it: a little more than the card tells, so that a word that the cut falls in is judged by more than its first letters, and a line of a megabyte costs what a short one does.
const SAID_READ: usize = 200;
/// The longest run of letters and digits that is told as a word: what is longer is a key, an id or a path, which says nothing to a person and may be a secret.
const LONGEST_WORD: usize = 20;
/// Where the card's three windows stand in the list that the quotas are folded into: the five hours, the week and the month.
const AT_FIVE_HOURS: usize = 0;
const AT_WEEK: usize = 1;
const AT_MONTH: usize = 2;

/// Why the answer did not come, in the words the card says in the place of its age.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// There is no `agy` where Cursio looks for programs.
    NotInstalled,
    /// Antigravity said that there is no account signed in, or that its sign-in is no good.
    SignIn,
    /// It did not answer in time, or ended without a word.
    Silent,
    /// It answered, and no line of the answer says how much of a quota is used and when it resets. What it said first is kept as the card may tell it (`said_of`: masked, one line), so that the
    /// head shows what could not be read and not only that something could not; empty where there is nothing to show.
    NoQuotas(String),
    /// It ended with an error, in these words (its own, masked, cut).
    Refused(String),
    /// It answered with quotas and none of them is counting: each resets at no time (a group that was not used says the first day of 1970) or at a time that has passed. Nothing is wrong, and there is no window to show.
    NothingUsed,
}

impl Failure {
    /// The words of the card: short, for one quiet line of the head.
    pub fn words(&self) -> String {
        match self {
            Failure::NotInstalled => tr!("Antigravity is not installed").to_string(),
            Failure::SignIn => tr!("Sign in to Antigravity to refresh").to_string(),
            Failure::Silent => tr!("Antigravity did not answer").to_string(),
            Failure::NoQuotas(said) if said.trim().is_empty() => tr!("Antigravity told no quotas").to_string(),
            Failure::NoQuotas(said) => tr_f!("Unreadable answer: {said}", said = crate::graphemes::head(said.trim(), SAID_SHOWN)),
            Failure::Refused(said) if said.trim().is_empty() => tr!("Antigravity would not say").to_string(),
            Failure::Refused(said) => tr_f!("Antigravity said: {said}", said = crate::graphemes::head(said.trim(), SAID_SHOWN)),
            Failure::NothingUsed => tr!("No quota used yet in Antigravity").to_string(),
        }
    }
}

impl Failure {
    /// What a place that says a plan needs of this failure (`at_hand::Outcome`), with `words` as the agent that was asked says it. An answer with nothing in it is an account with no plan to tell; an answer
    /// with quotas that are all idle is a plan that nothing has used yet.
    pub fn outcome(&self, words: String) -> super::at_hand::Outcome {
        use super::at_hand::Outcome;
        match self {
            Failure::NotInstalled => Outcome::NotHere,
            Failure::SignIn => Outcome::SignIn,
            Failure::NoQuotas(said) if said.trim().is_empty() => Outcome::NoPlan,
            Failure::NothingUsed => Outcome::NothingCounted,
            Failure::Silent | Failure::NoQuotas(_) | Failure::Refused(_) => Outcome::Could(words),
        }
    }
}

enum Standing {
    Idle,
    Asking,
    Failed(String, Instant),
}

/// Where asking stands and what Antigravity last said.
struct Book {
    standing: Standing,
    asked: Option<Limits>,
}

impl Book {
    const fn new() -> Book {
        Book { standing: Standing::Idle, asked: None }
    }
}

// Where asking stands and what was said are the process's own, and a test's own thread's in a build for a test: a test that asks must not put words on the card of another one that draws
// an Antigravity card at the same time (the shared feed and this book are never written by a test).
#[cfg(not(any(test, test_support)))]
static BOOK: Mutex<Book> = Mutex::new(Book::new());

#[cfg(any(test, test_support))]
thread_local! {
    static BOOK: std::cell::RefCell<Book> = const { std::cell::RefCell::new(Book::new()) };
}

#[cfg(not(any(test, test_support)))]
fn with_book<R>(what: impl FnOnce(&mut Book) -> R) -> R {
    what(&mut BOOK.lock().unwrap_or_else(|poisoned| poisoned.into_inner()))
}

#[cfg(any(test, test_support))]
fn with_book<R>(what: impl FnOnce(&mut Book) -> R) -> R {
    BOOK.with(|book| what(&mut book.borrow_mut()))
}

/// Whether the agent of this name can be asked for its quotas: Antigravity.
pub fn can_ask(name: &str) -> bool {
    matches!(crate::vendors::by_name(name), Some(crate::vendors::VendorId::Antigravity))
}

/// Whether the `agy` that the sign starts is on this computer: only then has the card of Antigravity anything to press. A build for a test is told by the test (`present_in_test`), so that a page that is
/// drawn is the same on a computer that has Antigravity and on one that has not. The program is where the window last heard of it (`agents::kept_there`): the sign is drawn, and the folders of the PATH
/// are not walked on the thread that draws it.
#[cfg(not(any(test, test_support)))]
pub fn installed() -> bool {
    crate::agents::kept_there(VendorId::Antigravity.spec().tui_binary)
}

#[cfg(any(test, test_support))]
pub fn installed() -> bool {
    PRESENT.with(|present| present.get())
}

#[cfg(any(test, test_support))]
thread_local! {
    /// Whether a test has said that Antigravity is here: the test's own thread only.
    static PRESENT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// What `present_in_test` hands back: while it is held, `installed` says yes.
#[cfg(any(test, test_support))]
pub struct Present;

#[cfg(any(test, test_support))]
impl Drop for Present {
    fn drop(&mut self) {
        PRESENT.with(|present| present.set(false));
    }
}

/// For a test of a page that has Antigravity on this computer: `installed` is true while what this returns is held.
#[cfg(any(test, test_support))]
pub fn present_in_test() -> Present {
    PRESENT.with(|present| present.set(true));
    Present
}

/// Where asking stands now. A failure is said for `FAILURE_STAYS`, and then the sign is as it was.
pub fn ask_state() -> Ask {
    with_book(|book| match &book.standing {
        Standing::Idle => Ask::Idle,
        Standing::Asking => Ask::Asking,
        Standing::Failed(words, at) if at.elapsed() < FAILURE_STAYS => Ask::Failed(words.clone()),
        Standing::Failed(..) => {
            book.standing = Standing::Idle;
            Ask::Idle
        }
    })
}

/// What Antigravity said when it was asked, while it has not reset: what `limits::read` takes for it.
pub(super) fn asked(now: i64) -> Option<Limits> {
    with_book(|book| book.asked.clone()).and_then(|told| told.live(now))
}

/// Lets go of what Antigravity said when it was asked, and of a failure that was said of the asking, for the login that was left (`limits::forget_asked`). A question that is out is let alone: its answer
/// is of the login it was asked on, and `settle` says whether that is still the one in use.
pub(super) fn forget() {
    with_book(|book| {
        book.asked = None;
        if matches!(book.standing, Standing::Failed(..)) {
            book.standing = Standing::Idle;
        }
    });
}

/// What Antigravity said when it was asked, beside what is shown from the feed: in a build for a test the feed is never written, so what a test asked for is put on top of it here, for that test's own thread.
#[cfg(any(test, test_support))]
pub(super) fn beside(shown: super::Shown) -> super::Shown {
    let said = with_book(|book| book.asked.clone());
    super::Shown { antigravity: said.or(shown.antigravity.clone()), ..shown }
}

/// Starts asking Antigravity, in a thread of its own so that the window goes on; the card reads `ask_state` at each frame and says what it finds. False when the agent cannot be asked or a
/// question is already out.
pub fn ask_now(name: &str) -> bool {
    if !can_ask(name) {
        return false;
    }
    let out = with_book(|book| {
        let out = matches!(book.standing, Standing::Asking);
        if !out {
            book.standing = Standing::Asking;
        }
        out
    });
    if out {
        return false;
    }
    in_the_background(|| {
        let on = super::login::on(crate::sessions::Product::Antigravity);
        let program = super::source::selected(VendorId::Antigravity);
        finish(ask(&on, &program), super::now(), &on.login, &program)
    });
    true
}

#[cfg(not(any(test, test_support)))]
fn in_the_background(job: impl FnOnce() + Send + 'static) {
    std::thread::spawn(job);
}

/// A test is answered where it stands: its `answer_in_test` is of its own thread, and the job is short.
#[cfg(any(test, test_support))]
fn in_the_background(job: impl FnOnce() + Send + 'static) {
    job();
}

/// What follows the end of a question that was put to the copy `program` of Antigravity on the login `asked_on`: where another copy is the selected one by now, the answer is let go of, with nothing said of it,
/// and the selected copy is asked at the next tick of the window (`source::left_behind`, `codex_ask::finish`); else `settle` takes it.
pub(super) fn finish(outcome: Result<Limits, Failure>, now: i64, asked_on: &str, program: &Path) {
    if super::source::left_behind(VendorId::Antigravity, "Antigravity", program) {
        with_book(|book| book.standing = Standing::Idle);
        return;
    }
    settle(outcome, now, asked_on);
}

/// What follows an answer: what Antigravity said goes where `read` and the feed take it from, and what went wrong is kept for the card to say. The question was put to the login that was in use when it began
/// (`asked_on`): where the account moved while it was out, the answer is the other login's and is let go of, with nothing said of it and nothing asked again for it (`codex_ask::settle`).
pub(super) fn settle(outcome: Result<Limits, Failure>, now: i64, asked_on: &str) {
    if super::login::on(crate::sessions::Product::Antigravity).login != asked_on {
        with_book(|book| book.standing = Standing::Idle);
        return;
    }
    super::at_hand::note("Antigravity", match &outcome {
        Ok(_) => super::at_hand::Outcome::Told,
        Err(failure) => failure.outcome(failure.words()),
    });
    let told = match outcome {
        Ok(told) => Limits { seen_at: if told.seen_at > 0 { told.seen_at } else { now }, ..told },
        // A successful report with only idle groups supersedes the last usage.
        // Keep its timestamp so an older poll cannot restore a live-looking ring.
        Err(Failure::NothingUsed) => Limits { seen_at: now, ..Limits::default() },
        Err(failure) => {
            with_book(|book| book.standing = Standing::Failed(failure.words(), Instant::now()));
            return;
        }
    };
    with_book(|book| {
        book.asked = Some(told.clone());
        book.standing = Standing::Idle;
    });
    put_in_the_feed(told);
}

/// The shared feed (the rail, the card and the chips read it) takes it at once, so that nothing waits for the next read.
#[cfg(not(any(test, test_support)))]
fn put_in_the_feed(told: Limits) {
    let idle = !told.has_a_window();
    super::feed().shown.antigravity = Some(told.clone());
    if idle {
        // A restart before the next poll must not bring the old windows back.
        let shown = super::Shown { antigravity: Some(told), ..Default::default() };
        let _ = super::last::keep(&super::usage_dir(), &shown, &super::login::Logins::now());
    }
}

/// A test never writes the shared feed (`beside` puts what it asked for on top of it, for its own thread).
#[cfg(any(test, test_support))]
fn put_in_the_feed(_: Limits) {}

/// The question, as the CLI is asked it: its print mode, with the slash command that it answers itself.
fn asking(program: PathBuf) -> Launch {
    Launch { program, args: vec!["-p".to_string(), "/usage".to_string()] }
}

/// The question, to the copy of Antigravity that is selected (`program`, from `source::selected`), on the account that is in use (`on`).
#[cfg(not(any(test, test_support)))]
fn ask(on: &super::login::On, program: &Path) -> Result<Limits, Failure> {
    run_on(&asking(program.to_path_buf()), WITHIN, super::now(), on.env.as_ref())
}

/// A build for a test starts nothing: the question is answered what the test said (`answer_in_test`), or that there is no Antigravity.
#[cfg(any(test, test_support))]
fn ask(_: &super::login::On, _: &Path) -> Result<Limits, Failure> {
    ANSWER.with(|answer| answer.borrow().clone()).unwrap_or(Err(Failure::NotInstalled))
}

#[cfg(any(test, test_support))]
thread_local! {
    /// What `ask` says in a test, in the place of a program that is run: the test's own thread only.
    static ANSWER: std::cell::RefCell<Option<Result<Limits, Failure>>> = const { std::cell::RefCell::new(None) };
}

/// What `answer_in_test` hands back: while it is held, a press of the sign is answered as the test said; when it is dropped, Antigravity is "not installed" again, and the state of asking and what was
/// asked are as they were at the start.
#[cfg(any(test, test_support))]
pub struct Answering {
    before: Option<Limits>,
}

#[cfg(any(test, test_support))]
impl Drop for Answering {
    fn drop(&mut self) {
        super::at_hand::forget_all();
        ANSWER.with(|answer| *answer.borrow_mut() = None);
        with_book(|book| {
            book.asked = self.before.take();
            book.standing = Standing::Idle;
        });
    }
}

/// For a test of the sign: `ask_now("Antigravity")` finds `outcome` while what this returns is held, and starts no program.
#[cfg(any(test, test_support))]
pub fn answer_in_test(outcome: Result<Limits, Failure>) -> Answering {
    let before = with_book(|book| {
        book.standing = Standing::Idle;
        book.asked.clone()
    });
    ANSWER.with(|answer| *answer.borrow_mut() = Some(outcome));
    Answering { before }
}

/// Starts the program with no terminal and in a group of its own, reads what it prints (what it says to its error stream too: where it says that no account is signed in is its own choice) and ends it with what it
/// started, whatever the answer was. Gives up after `within`.
pub fn run_on(launch: &Launch, within: Duration, now: i64, account: Option<&(&'static str, PathBuf)>) -> Result<Limits, Failure> {
    let (text, success) = run_text_on(launch, within, account)?;
    answer_of(&text, success, now)
}

/// `run_on` on the person's own login, which is what the program has when nothing is said: the tests of `run_on` start a stand-in so.
#[cfg(any(test, test_support))]
pub fn run(launch: &Launch, within: Duration, now: i64) -> Result<Limits, Failure> {
    run_on(launch, within, now, None)
}

/// The start and the reading of `run`, with what the program printed handed back as it is: the text of both its streams, and how it ended when that is known. A program that prints a document (`usage_ask`
/// reads a JSON one) is read by its own reader and not by the report's.
pub fn run_text_on(launch: &Launch, within: Duration, account: Option<&(&'static str, PathBuf)>) -> Result<(String, Option<bool>), Failure> {
    let deadline = Instant::now() + within;
    let mut command = crate::os_exec::command(&launch.program);
    command
        .args(&launch.args)
        .current_dir(std::env::temp_dir())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("TERM", "dumb")
        .env("NO_COLOR", "1")
        .env("PATH", crate::catalogue::path_for_agents());
    if let Some((var, dir)) = account {
        command.env(var, dir);
    }
    // A program with no terminal of its own cannot disturb ours, and its group can be ended whole.
    crate::os_process::lead_session(&mut command);
    let mut child = match crate::catalogue::spawn_until(&mut command, deadline) {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Err(Failure::NotInstalled),
        Err(error) => return Err(Failure::Refused(crate::io_words::why(&error))),
    };
    let pid = child.id() as crate::os_process::Pid;
    let (Some(stdout), Some(stderr)) = (child.stdout.take(), child.stderr.take()) else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(Failure::Silent);
    };
    // Both streams are read into one list of lines: the report is on the first, and what a CLI says of a sign-in that is missing may be on the second.
    let (tx, heard) = mpsc::channel::<Option<String>>();
    for stream in [Box::new(stdout) as Box<dyn std::io::Read + Send>, Box::new(stderr)] {
        let tx = tx.clone();
        std::thread::spawn(move || {
            // A line is read as bytes: a line that is not text (a letter of the system's own code page in a notice) is read as far as it is text, and the lines after it are read still.
            for line in BufReader::new(stream.take(MOST_PRINTED)).split(b'\n') {
                let Ok(line) = line else { break };
                if tx.send(Some(String::from_utf8_lossy(&line).trim_end_matches('\r').to_string())).is_err() {
                    break;
                }
            }
            let _ = tx.send(None);
        });
    }
    drop(tx);
    let (text, ended) = listen(&heard, deadline);
    // The exit is looked at once the streams are closed: a program that closes them and goes on running is ended below, and its exit is not known.
    let success = if ended { exit_of(&mut child, deadline.min(Instant::now() + Duration::from_secs(2))) } else { None };
    let _ = crate::os_process::kill_hard_group(pid);
    let _ = child.kill();
    let _ = child.wait();
    Ok((text, success))
}

/// What the program printed until both its streams closed (true), or until the time was out (false).
fn listen(heard: &Receiver<Option<String>>, deadline: Instant) -> (String, bool) {
    let (mut text, mut open) = (String::new(), 2);
    while open > 0 {
        let Some(left) = deadline.checked_duration_since(Instant::now()) else { return (text, false) };
        match heard.recv_timeout(left) {
            Ok(Some(line)) => {
                text.push_str(&line);
                text.push('\n');
            }
            Ok(None) => open -= 1,
            Err(RecvTimeoutError::Timeout) => return (text, false),
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    (text, true)
}

/// Whether the program ended well, when it has ended by the deadline; none when it has not (it is ended by the caller).
fn exit_of(child: &mut Child, deadline: Instant) -> Option<bool> {
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status.success()),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => return None,
        }
    }
}

/// What the CLI printed, as an answer: the quotas it names, or why there are none. `success` is how the program ended, when that is known.
pub fn answer_of(text: &str, success: Option<bool>, now: i64) -> Result<Limits, Failure> {
    read_report(text, now).ok_or_else(|| failure_of(text, success, now))
}

/// Other agents share the report syntax but do not share Antigravity's model groups.
pub(super) fn ungrouped_answer(text: &str, success: Option<bool>, now: i64) -> Result<Limits, Failure> {
    let quotas = quotas_in(text, now).into_iter().map(|quota| Quota { pool: None, ..quota });
    fold(quotas, now).ok_or_else(|| failure_of(text, success, now))
}

fn failure_of(text: &str, success: Option<bool>, now: i64) -> Failure {
    // Quotas that were read and none of which is counting: nothing is wrong and nothing is used, which is not the same as a report that could not be read.
    if success == Some(true) {
        let quotas = quotas_in(text, now);
        if !quotas.is_empty() && quotas.iter().all(|quota| quota.resets_in <= 0) {
            return Failure::NothingUsed;
        }
    }
    let lower = text.to_lowercase();
    let wants_signing_in = ["sign in", "signed in", "log in", "login", "not authenticated", "authentication", "unauthorized"].iter().any(|word| lower.contains(word));
    if wants_signing_in {
        return Failure::SignIn;
    }
    match (said_of(text), success) {
        (None, _) => Failure::Silent,
        (Some(said), Some(false)) => Failure::Refused(said),
        (Some(said), _) => Failure::NoQuotas(said),
    }
}

/// The first line of what the CLI printed that says anything, as the card may tell it: no colour codes, a run of blanks (a tab too) is one space, and a word that is an address of mail is `<email>` and
/// one that is too long to be a word (a key, an id, a path) is `<token>`, so that no account and no secret is put on a card or kept in a failure. None where nothing is there to say.
fn said_of(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let words: Vec<String> = without_codes(crate::graphemes::head(line, SAID_READ)).split_whitespace().map(masked).collect();
        (!words.is_empty()).then(|| words.join(" "))
    })
}

/// A word as the card may tell it: an address of mail and a run too long to be a word are masked.
fn masked(word: &str) -> String {
    if word.contains('@') {
        "<email>".to_string()
    } else if word.chars().count() > LONGEST_WORD {
        "<token>".to_string()
    } else {
        word.to_string()
    }
}

/// A report read as the card's windows: none when no line of it is a quota that is counting.
pub fn read_report(text: &str, now: i64) -> Option<Limits> {
    fold(quotas_in(text, now), now)
}

fn fold(quotas: impl IntoIterator<Item = Quota>, now: i64) -> Option<Limits> {
    let mut gemini = [None; 3];
    let mut other = [None; 3];
    let mut unnamed = [None; 3];
    for quota in quotas {
        let Some(resets_at) = now.checked_add(quota.resets_in) else { continue };
        if quota.resets_in <= 0 || resets_at > crate::asked::LAST_SECOND as i64 {
            continue;
        }
        let windows = match quota.pool {
            Some(Pool::Gemini) => &mut gemini,
            Some(Pool::Other) => &mut other,
            None => &mut unnamed,
        };
        let at = quota.window.unwrap_or(match Period::by_reach(quota.resets_in) {
            Period::Five => AT_FIVE_HOURS,
            Period::Week => AT_WEEK,
            Period::Month => AT_MONTH,
        });
        // Only quotas that share a budget compete. Break a tie by the earlier reset.
        let better = |held: Window| quota.used > held.used || (quota.used == held.used && resets_at < held.resets_at);
        if windows[at].is_none_or(better) {
            windows[at] = Some(Window { used: quota.used, resets_at });
        }
    }
    let pools = [(Pool::Gemini, gemini), (Pool::Other, other)].into_iter().filter_map(|(pool, [five_hour, week, month])| {
        let group = PoolLimits { name: pool.name().to_string(), five_hour, week, month };
        group.has_a_window().then_some(group)
    }).collect();
    let [five_hour, week, month] = unnamed;
    Limits { five_hour, week, month, pools, seen_at: now, plan: None }.live(now)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pool {
    Gemini,
    Other,
}

impl Pool {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Gemini => "Gemini",
            Self::Other => "Other models",
        }
    }

    /// The report can name a whole group or just one of its models. The label is already lower case.
    fn of(label: &str) -> Option<Self> {
        let has = |names: &[&str]| names.iter().any(|name| label.contains(name));
        if has(&["claude", "gpt", "opus", "sonnet", "haiku", "third-party", "third party", "openai", "anthropic", "other"]) {
            Some(Self::Other)
        } else if has(&["gemini", "neon", "argon", "helium", "carbon", "hydrogen", "flash"]) {
            Some(Self::Gemini)
        } else {
            None
        }
    }
}

/// One quota of the report: how much is used, from 0 to 100, in how many seconds it resets (nought or less where it resets at no time ahead), and the window that its own name says it is, if it says one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quota {
    pub pool: Option<Pool>,
    pub used: f32,
    pub resets_in: i64,
    /// The place of the window in the card's list (`AT_FIVE_HOURS`, `AT_WEEK`, `AT_MONTH`): none where the name of the quota says no window, and its reset tells.
    pub window: Option<usize>,
}

/// The CLI's four columns use remaining by default. Some tables put the
/// direction in the heading instead. Never carry it across a blank line.
pub fn quotas_in(text: &str, now: i64) -> Vec<Quota> {
    let mut heading = None;
    text.lines().filter_map(|line| {
        if !line.contains('%') && !line.to_ascii_lowercase().contains("reset") {
            if line.trim().is_empty() { heading = None }
            return None;
        }
        let line = without_codes(line);
        let line = line.trim();
        if line.is_empty() {
            heading = None;
            return None;
        }
        let table = line.contains(['\t', '|', '│', '┃']);
        let fields: Vec<_> = if table {
            line.trim_matches(['|', '│', '┃']).split(['\t', '|', '│', '┃']).map(str::trim).collect()
        } else {
            line.split("  ").map(str::trim).filter(|s| !s.is_empty()).collect()
        };
        if let [.., share, reset] = fields.as_slice()
            && reset.to_ascii_lowercase().contains("reset") && percent_in(line).is_none()
        {
            let column = plain(share);
            heading = left_is_said(&column, column.len(), column.len());
            return None;
        }
        // Only the CLI's four-field tab record has an implicit direction.
        // In compact tables, the first column can be the period or the model.
        let record = match fields.as_slice() {
            [group, name, share, reset] => record_of(group, name, share, reset, now, heading.or(line.contains('\t').then_some(true))),
            [name, share, reset] => record_of("", name, share, reset, now, heading),
            _ if table && fields.len() > 4 => return None,
            _ => None,
        };
        if record.is_some() {
            return record;
        }
        quota_of(line).or_else(|| {
            let (label, stamp) = line.rsplit_once(char::is_whitespace)?;
            let label = plain(label);
            let resets_in = absolute_reset(stamp, now)?;
            labelled_quota(&label, resets_in)
        })
    }).collect()
}

/// Only look for a period in the label. "Resets in 5 hours" says nothing
/// about the length of the quota.
fn labelled_quota(label: &str, resets_in: i64) -> Option<Quota> {
    let (percent, from, to) = percent_in(label)?;
    let left = left_is_said(label, from, to)?;
    let words: Vec<_> = words_of(label).into_iter().map(|(_, word)| word).collect();
    Some(quota(Pool::of(&label[..from]), percent, left, resets_in, window_named(&words)))
}

fn quota(pool: Option<Pool>, percent: f32, left: bool, resets_in: i64, window: Option<usize>) -> Quota {
    let used = if left { 100.0 - percent } else { percent };
    Quota { pool, used: used.clamp(0.0, 100.0), resets_in, window }
}

fn quota_of(line: &str) -> Option<Quota> {
    let line = plain(line);
    let at = reset_start(&line)?;
    labelled_quota(&line[..at], reset_in(&line[at..])?)
}

fn absolute_reset(reset: &str, now: i64) -> Option<i64> {
    let stamp = reset.trim().trim_end_matches([')', ']']);
    let stamp = stamp.strip_prefix("resets at ").unwrap_or(stamp);
    if stamp == "1970-01-01" { return Some(0) }
    super::rfc3339(stamp)?.checked_sub(now)
}

fn record_of(group: &str, name: &str, share: &str, reset: &str, now: i64, heading: Option<bool>) -> Option<Quota> {
    let (name, share, reset) = (plain(name), plain(share), plain(reset));
    let (percent, from, to) = percent_in(&share)?;
    let resets_in = absolute_reset(&reset, now).or_else(|| reset_in(&reset))?;
    let words: Vec<_> = words_of(&name).into_iter().map(|(_, word)| word).collect();
    // A unit beside the figure overrides the column heading or the quota name.
    let left = left_is_said(&share, from, to)
        .or_else(|| left_is_said(&name, name.len(), name.len()))
        .or(heading)?;
    let pool = Pool::of(&plain(group)).or_else(|| Pool::of(&name));
    Some(quota(pool, percent, left, resets_in, window_named(&words)))
}

/// The window of the card that the words of a quota's name say: the week (`Weekly Limit Remaining`), the month, or the five hours (`Five Hour Limit Remaining`, `5h`). None where the name says no window.
fn window_named(words: &[&str]) -> Option<usize> {
    let has = |wanted: &[&str]| words.iter().any(|word| wanted.contains(word));
    if has(&["weekly", "week"]) {
        Some(AT_WEEK)
    } else if has(&["monthly", "month"]) {
        Some(AT_MONTH)
    } else if has(&["5h", "5hr", "5hrs"]) || words.windows(2).any(|pair| {
        matches!(pair[0], "five" | "5") && matches!(pair[1], "hour" | "hours" | "hourly" | "hr" | "hrs")
    }) {
        Some(AT_FIVE_HOURS)
    } else {
        None
    }
}

/// The line as plain lower-case words: no colour codes, and the bars and boxes that a report is drawn with (block and box-drawing characters) are blanks.
fn plain(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\u{1b}' => skip_code(&mut chars),
            '\u{2500}'..='\u{259f}' | '\u{25cf}' | '\u{25cb}' | '\u{2022}' | '\u{b7}' => out.push(' '),
            _ => out.extend(ch.to_lowercase()),
        }
    }
    out
}

/// The line as it was written, less its colour and cursor codes.
fn without_codes(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\u{1b}' {
            skip_code(&mut chars);
        } else {
            out.push(ch);
        }
    }
    out
}

/// What follows an escape sign, up to the end of its code: `[` up to its final byte, and `]` up to a bell or `ESC \`. An escape sign with neither after it is a code of no length.
fn skip_code(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) {
    match chars.peek() {
        Some('[') => {
            chars.next();
            for next in chars.by_ref() {
                if ('\u{40}'..='\u{7e}').contains(&next) {
                    break;
                }
            }
        }
        Some(']') => {
            chars.next();
            while let Some(next) = chars.next() {
                if next == '\u{7}' || (next == '\u{1b}' && chars.next_if_eq(&'\\').is_some()) {
                    break;
                }
            }
        }
        _ => {}
    }
}

/// The first percentage of a line: its value and where it stands (the bytes from the first digit to the sign).
fn percent_in(line: &str) -> Option<(f32, usize, usize)> {
    for (sign, _) in line.match_indices('%') {
        let before = line[..sign].trim_end_matches(' ');
        let digits = before.len() - before.trim_end_matches(|ch: char| ch.is_ascii_digit() || ch == '.').len();
        if digits == 0 {
            continue;
        }
        let from = before.len() - digits;
        if let Ok(value) = before[from..].parse::<f32>() && value.is_finite() {
            return Some((value, from, sign + 1));
        }
    }
    None
}

/// Whether the line says what is LEFT of the quota (`remaining`, `left`) and not what is used, by the word that stands nearest the percentage; none where it holds neither.
fn left_is_said(line: &str, from: usize, to: usize) -> Option<bool> {
    let mut nearest: Option<(usize, bool)> = None;
    for (at, word) in words_of(line) {
        let left = match word {
            "used" | "consumed" | "spent" => false,
            "remaining" | "remains" | "left" | "available" => true,
            _ => continue,
        };
        let end = at + word.len();
        let away = if at >= to { at - to } else if end <= from { from - end } else { continue };
        if nearest.is_none_or(|(held, _)| away < held) {
            nearest = Some((away, left));
        }
    }
    nearest.map(|(_, left)| left)
}

/// The words of a line (runs of letters and digits) with where each begins.
fn words_of(line: &str) -> Vec<(usize, &str)> {
    let mut words = Vec::new();
    let mut begin = None;
    for (at, ch) in line.char_indices() {
        match (ch.is_alphanumeric(), begin) {
            (true, None) => begin = Some(at),
            (false, Some(from)) => {
                words.push((from, &line[from..at]));
                begin = None;
            }
            _ => {}
        }
    }
    if let Some(from) = begin {
        words.push((from, &line[from..]));
    }
    words
}

fn is_reset(word: &str) -> bool {
    matches!(word, "reset" | "resets" | "refresh" | "refreshes" | "renew" | "renews" | "replenishes")
}

fn reset_start(line: &str) -> Option<usize> {
    words_of(line).into_iter().find(|(_, word)| is_reset(word)).map(|(at, _)| at)
}

/// In how many seconds the line says the quota resets: the length of time after `resets in` (or `refreshes in`, `renews in`). Nothing where the line names no such length, or names it with
/// a fraction (`1.5 hours`), or with more than a calendar holds.
fn reset_in(line: &str) -> Option<i64> {
    let words = words_of(line);
    let at = words.iter().position(|(_, word)| is_reset(word))?;
    let mut rest = words[at + 1..].iter().map(|(_, word)| *word).peekable();
    // The words go `in` and then the length; a line that says `at 3:45 pm` or `on monday` is not one that is read.
    rest.next_if_eq(&"in")?;
    let (mut total, mut waiting, mut any) = (0i64, None::<i64>, false);
    for word in rest {
        let digits: String = word.chars().take_while(char::is_ascii_digit).collect();
        let unit = &word[digits.len()..];
        match (digits.is_empty(), unit.is_empty(), waiting) {
            (true, false, None) if matches!(word, "and") => {}
            // `3h`, and `3` that waits for its `hours`. A number that waits is followed by its unit and by nothing else: `1.5 hours` and `1,5 hours` are the numbers `1` and `5` to these words,
            // and read as one that was not written (five hours), so a number that comes while another waits ends the reading.
            (false, false, None) => {
                let Some(seconds) = unit_seconds(unit) else { break };
                total = total.checked_add(digits.parse::<i64>().ok()?.checked_mul(seconds)?)?;
                any = true;
                waiting = None;
            }
            (false, true, None) => waiting = Some(digits.parse().ok()?),
            (true, false, Some(count)) => {
                let Some(seconds) = unit_seconds(unit) else { break };
                total = total.checked_add(count.checked_mul(seconds)?)?;
                any = true;
                waiting = None;
            }
            _ => break,
        }
    }
    // A length that no calendar holds (past the year 9999, as `limits::seconds` has it) is none, and so is a sum that does not fit in a number: the time it would make is one that no clock can say.
    (any && (1..=crate::asked::LAST_SECOND as i64).contains(&total)).then_some(total)
}

/// How many seconds a unit of time written in a report stands for.
fn unit_seconds(unit: &str) -> Option<i64> {
    match unit {
        "d" | "day" | "days" => Some(DAY),
        "h" | "hr" | "hrs" | "hour" | "hours" => Some(3_600),
        "m" | "min" | "mins" | "minute" | "minutes" => Some(60),
        "s" | "sec" | "secs" | "second" | "seconds" => Some(1),
        _ => None,
    }
}

#[cfg(all(test, windows))]
mod windows_tests;

// A program that is not there, in a test that a PC runs too (`run` is started by no other test of a system with no `sh`).
#[cfg(test)]
mod not_there_tests;

// The numbers of a sentence of the report that are not the ones a person writes: one that does not fit, one that no calendar holds, and one with a fraction.
#[cfg(test)]
mod odd_numbers_tests;

#[cfg(test)]
mod report_tests;

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_790_000_000;

    /// A report as the CLI could word it: a heading, the quotas of three models (one with a bar drawn of blocks, one in colour), and a line that is no quota.
    const REPORT: &str = "Model quota usage\n\
        \n\
        Gemini 3.8 Pro       \u{2588}\u{2588}\u{2588}\u{2588}\u{2588}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}  45% used  resets in 3h 12m\n\
        \u{1b}[32mGemini 3.8 Flash\u{1b}[0m     80% remaining, resets in 4h 5m\n\
        Claude Sonnet 5.5    10% used - resets in 2 days 4 hours\n\
        Context window: 12% used\n";

    #[test]
    fn a_line_with_a_percentage_a_word_of_use_and_a_reset_is_a_quota_and_any_line_with_less_is_not() {
        let quota = |line: &str| quota_of(line).map(|quota| (quota.used, quota.resets_in));
        assert_eq!(quota("Gemini 3.8 Pro   45% used  resets in 3h 12m"), Some((45.0, 3 * 3600 + 12 * 60)));
        assert_eq!(quota("Gemini 3.8 Flash  80% remaining, resets in 4h 5m"), Some((20.0, 4 * 3600 + 5 * 60)), "what is left is turned to what is used");
        assert_eq!(quota("remaining: 58%  resets in 2d"), Some((42.0, 2 * 86_400)), "the word may stand before the figure");
        assert_eq!(quota("Pro: 12.5% used (resets in 45 minutes)"), Some((12.5, 45 * 60)), "a fraction, a length in words and a bracket");
        assert_eq!(quota("QUOTA 7% LEFT, RESETS IN 1 HOUR 30 MINUTES"), Some((93.0, 5400)), "capitals are no matter");
        assert_eq!(quota("5-hour quota: 42%, resets in 3h"), None, "a figure with no word of use or of what is left is not read");
        assert_eq!(quota("Context window: 12% used"), None, "no reset: it cannot be a window of the card");
        assert_eq!(quota("45% used, resets at 3:45 PM"), None, "a clock time is not a length");
        assert_eq!(quota("45% used, resets on Monday"), None);
        assert_eq!(quota("45% used, resets in soon"), None);
        assert_eq!(quota("Model quota usage"), None);
        assert_eq!(quota(""), None);
    }

    #[test]
    fn the_nearest_word_of_use_to_the_figure_says_what_it_is() {
        // Both words stand in the line, and the one beside the first figure is the figure's.
        assert_eq!(quota_of("42% used (58% remaining) resets in 1h").map(|quota| quota.used), Some(42.0));
        assert_eq!(quota_of("remaining 58% (42% used) resets in 1h").map(|quota| quota.used), Some(42.0));
        // A figure that is out of range is what the CLI meant at its end.
        assert_eq!(quota_of("140% used resets in 1h").map(|quota| quota.used), Some(100.0));
    }

    #[test]
    fn colours_bars_and_boxes_are_no_part_of_a_line() {
        let drawn = "\u{2502} \u{1b}[1mPro\u{1b}[0m \u{2503}\u{2588}\u{2588}\u{2588}\u{2588}\u{2591}\u{2591}\u{2591}\u{2591} 50% used \u{b7} resets in 2h \u{2502}";
        assert_eq!(quota_of(drawn).map(|quota| (quota.used, quota.resets_in)), Some((50.0, 7200)));
        assert_eq!(plain("\u{1b}]0;title\u{7}ok \u{1b}[2K"), "ok ");
        // What is left of the drawn line is its words: the box lines, the bars and the dot between two words are blanks.
        assert_eq!(plain(drawn).split_whitespace().collect::<Vec<_>>(), ["pro", "50%", "used", "resets", "in", "2h"]);
    }

    #[test]
    fn the_quotas_of_the_models_are_folded_into_the_windows_by_when_they_reset_and_the_most_used_is_the_windows() {
        let told = read_report(REPORT, NOW).expect("a report with quotas");
        // 3h 12m (45% used) and 4h 5m (20% used) are both of the five hours: the 45 is the window's. 2 days 4 hours is of the week.
        assert_eq!(told.five_hour, Some(Window { used: 45.0, resets_at: NOW + 3 * 3600 + 12 * 60 }));
        assert_eq!(told.week, Some(Window { used: 10.0, resets_at: NOW + 2 * 86_400 + 4 * 3600 }));
        assert_eq!(told.month, None);
        assert_eq!((told.seen_at, told.plan), (NOW, None), "it is told when it was asked, and Antigravity says no plan");
        // A reset beyond a week and a day is of the month.
        let monthly = read_report("Pro  30% used, resets in 20 days", NOW).expect("a quota");
        assert_eq!((monthly.five_hour, monthly.week, monthly.month), (None, None, Some(Window { used: 30.0, resets_at: NOW + 20 * 86_400 })));
        // Of two that are as used, the one that resets sooner.
        let tie = read_report("A 50% used resets in 4h\nB 50% used resets in 2h", NOW).expect("two quotas");
        assert_eq!(tie.five_hour.map(|window| window.resets_at), Some(NOW + 7200));
        // A quota that was just renewed says a little more than the span (`Period::by_reach`): up to ten minutes more than five hours is of the five hours, and a second more is of the week; the same
        // goes for a day more than a week.
        let windows = |text: &str| read_report(text, NOW).map(|told| (told.five_hour.is_some(), told.week.is_some(), told.month.is_some()));
        assert_eq!(windows("Pro  20% used, resets in 5h 10m"), Some((true, false, false)));
        assert_eq!(windows("Pro  20% used, resets in 5h 10m 1s"), Some((false, true, false)));
        assert_eq!(windows("Pro  20% used, resets in 8 days"), Some((false, true, false)));
        assert_eq!(windows("Pro  20% used, resets in 8 days 1s"), Some((false, false, true)));
    }

    #[test]
    fn a_report_with_no_quota_in_it_is_no_limits_and_not_a_guess() {
        assert_eq!(read_report("", NOW), None);
        assert_eq!(read_report("Model quota usage\nContext window: 12% used\nAll quotas are fine.\n", NOW), None);
    }

    /// The answer of one real run of `agy -p /usage` (the names and the times as the CLI printed them, and nothing else): a record to a line, four fields parted by tabs. The group of Claude and GPT models was
    /// not used, and says the first day of 1970 for the reset of both its quotas.
    const RECORDS: &str = "Gemini Models\tWeekly Limit Remaining\t99%\t2026-12-03T21:40:54Z\n\
        Gemini Models\tFive Hour Limit Remaining\t99%\t2026-11-28T00:49:10Z\n\
        Claude and GPT models\tWeekly Limit Remaining\t100%\t1970-01-01T00:00:00Z\n\
        Claude and GPT models\tFive Hour Limit Remaining\t100%\t1970-01-01T00:00:00Z\n";

    /// The moment of that run: the CLI said that the five-hour quota refreshes fully in 4 hours 27 minutes.
    const ASKED: &str = "2026-11-27T20:22:10Z";

    /// A time written as the CLI writes it, in seconds.
    fn at(time: &str) -> i64 {
        crate::limits::rfc3339(time).expect("a time that the test wrote whole")
    }

    #[test]
    fn one_full_model_group_does_not_exhaust_the_other() {
        let now = at(ASKED);
        let records = "Claude and GPT models\tFive Hour Limit Remaining\t0%\t2026-11-28T00:40:00Z\n\
            Gemini Models\tFive Hour Limit Remaining\t80%\t2026-11-28T00:49:10Z\n\
            Claude and GPT models\tWeekly Limit Remaining\t50%\t2026-12-03T20:00:00Z\n\
            Gemini Models\tWeekly Limit Remaining\t85%\t2026-12-03T21:40:54Z";
        let told = read_report(records, now).unwrap();
        let [gemini, other] = told.pools.as_slice() else { panic!("both model groups are counting") };
        assert_eq!((gemini.name.as_str(), other.name.as_str()), (Pool::Gemini.name(), Pool::Other.name()));
        assert_eq!((gemini.five_hour.unwrap().used, gemini.week.unwrap().used), (20.0, 15.0));
        assert_eq!((other.five_hour.unwrap().used, other.week.unwrap().used), (100.0, 50.0));
        assert_eq!((told.five_hour, told.week), (gemini.five_hour, gemini.week));
        assert_eq!(read_report(&records.replace('\t', " | "), now), Some(told.clone()));
        let full = read_report(&records.replace("80%", "0%"), now).unwrap();
        assert_eq!(full.five_hour.unwrap().used, 100.0);
        let other_only = read_report(&records.replace("80%", "0%").replacen("0%", "65%", 1), now).unwrap();
        assert_eq!(other_only.five_hour.unwrap().used, 35.0);
        assert_eq!(other_only.week, gemini.week);
        // The text reader shared with other agents still chooses the most used window.
        let plain = ungrouped_answer(records, Some(true), now).unwrap();
        assert!(plain.pools.is_empty());
        assert_eq!((plain.five_hour, plain.week), (other.five_hour, other.week));
    }

    #[test]
    fn model_labels_are_recognized_without_guessing_a_group_for_generic_quotas() {
        let pool = |label: &str| quota_of(&format!("{label} 30% used, resets in 2h")).unwrap().pool;
        for label in ["Gemini 3.8 Pro", "Neon", "Argon", "Helium", "Carbon", "Hydrogen", "Flash"] {
            assert_eq!(pool(label), Some(Pool::Gemini), "{label}");
        }
        for label in ["Claude Sonnet 5.5", "GPT-5", "Opus", "Sonnet", "Haiku", "Third-party Flash", "third party", "OpenAI", "Anthropic", "Other models"] {
            assert_eq!(pool(label), Some(Pool::Other), "{label}");
        }
        assert_eq!(pool("Pro"), None);
        let generic = read_report("A\tFive Hour Limit Remaining\t90%\t2026-11-28T00:49:10Z", at(ASKED)).unwrap();
        assert!(generic.pools.is_empty());
        let mixed = read_report(REPORT, NOW).unwrap();
        assert_eq!(mixed.pools.len(), 2);
        assert_eq!(mixed.pools[0].five_hour, mixed.five_hour);
        assert_eq!(mixed.pools[1].week, mixed.week);
    }

    #[test]
    fn a_warning_uses_the_reset_of_the_pool_that_is_still_counting() {
        let told = read_report("Gemini 20% used resets in 1m\nClaude 100% used resets in 3h", NOW).unwrap();
        assert!(crate::limits::near::near(&told, NOW, 0).is_empty());
        let warnings = crate::limits::near::near(&told, NOW + 60, 0);
        assert_eq!(warnings.len(), 1);
        assert_eq!((warnings[0].percent, warnings[0].resets_at), (100, NOW + 3 * 3600));
    }

    #[test]
    fn live_and_restored_windows_follow_each_groups_own_reset() {
        use crate::limits::{Logins, Shown, last};
        let told = read_report("Gemini 20% used resets in 1h\nGemini Weekly 15% used resets in 2h\n\
            Claude 70% used resets in 3h\nGPT Monthly 8% used resets in 20 days", NOW).unwrap();
        let only_pools = Limits { pools: told.pools.clone(), seen_at: NOW, ..Limits::default() };
        assert!(only_pools.has_a_window());
        assert_eq!(only_pools.live(NOW), Some(told.clone()));
        let shown = Shown { antigravity: Some(told.clone()), ..Default::default() };
        let text = last::text_of(&shown, &Logins::none()).unwrap();
        assert_eq!(last::read_text(&text, NOW, &Logins::none()).antigravity, Some(told.clone()));
        let partial = told.live(NOW + 3600).unwrap();
        assert_eq!(partial.pools.len(), 2);
        assert_eq!(partial.pools[0].five_hour, None);
        assert_eq!(partial.five_hour.unwrap().used, 70.0);
        assert_eq!(partial.week, told.week);
        let later = told.live(NOW + 7200).unwrap();
        assert_eq!(later.pools, [told.pools[1].clone()]);
        assert_eq!(later.week, None);
        assert_eq!(later.month.unwrap().used, 8.0);
        assert_eq!(last::read_text(&text, NOW + 7200, &Logins::none()).antigravity, Some(later));
        assert_eq!(told.live(NOW + 20 * DAY), None);
        let old = serde_json::to_value(Limits::default()).unwrap();
        assert!(old.get("pools").is_none());
        assert_eq!(serde_json::from_value::<Limits>(old).unwrap(), Limits::default());
    }

    #[test]
    fn what_print_mode_answers_is_read_record_by_record_and_the_group_that_was_not_used_is_no_window() {
        let now = at(ASKED);
        let told = read_report(RECORDS, now).expect("the records of a real answer are quotas");
        // The figure of a record is what is LEFT (99% left is 1% used) and each quota is the window that its own name says; the group of Claude and GPT models resets in 1970 and is not counting.
        assert_eq!(told.pools, [PoolLimits { name: Pool::Gemini.name().into(), five_hour: told.five_hour, week: told.week, month: None }]);
        assert_eq!(told.five_hour, Some(Window { used: 1.0, resets_at: at("2026-11-28T00:49:10Z") }));
        assert_eq!(told.week, Some(Window { used: 1.0, resets_at: at("2026-12-03T21:40:54Z") }));
        assert_eq!(told.month, None);
        assert_eq!((told.seen_at, told.plan.as_deref()), (now, None), "it is told when it was asked, and Antigravity says no plan");
        assert_eq!(answer_of(RECORDS, Some(true), now), Ok(told.clone()), "and that is what the card is given");
        // A notice before the records and a line among them that is no record change nothing.
        let noisy = format!("Checking your quota...\n{RECORDS}Context window: 12% used\n");
        assert_eq!(read_report(&noisy, now), Some(told));
        // The lines of a Windows pipe end with a carriage return, which the lines of a report do not hold.
        assert_eq!(read_report(&RECORDS.replace('\n', "\r\n"), now), read_report(RECORDS, now));
    }

    #[test]
    fn a_quota_is_the_window_its_name_says_and_the_window_its_reset_falls_in_only_where_the_name_says_none() {
        let now = at(ASKED);
        let windows = |lines: &[&str]| {
            let told = read_report(&(lines.join("\n") + "\n"), now).expect("quotas that are counting");
            [told.five_hour.map(|window| window.used), told.week.map(|window| window.used), told.month.map(|window| window.used)]
        };
        // A weekly quota that resets in three hours is still the week, and the five hours stay empty: its name says what it is, and its time does not.
        assert_eq!(windows(&["Gemini Models\tWeekly Limit Remaining\t40%\t2026-11-27T23:22:10Z"]), [None, Some(60.0), None]);
        // A name with a number of hours is the five hours, however it is spelt, and a name of a month is the month, however soon it resets.
        assert_eq!(windows(&["Pro\t5h limit\t90% left\t2026-11-27T23:22:10Z", "Pro\tMonthly quota\t50% left\t2026-11-27T23:22:10Z"]), [Some(10.0), None, Some(50.0)]);
        // A name that says no window leaves it to the reset: three hours, four days and twenty days.
        assert_eq!(windows(&["Pro\tQuota\t30% used\t2026-11-27T23:22:10Z"]), [Some(30.0), None, None]);
        assert_eq!(windows(&["Pro\tQuota\t30% used\t2026-12-01T20:22:10Z"]), [None, Some(30.0), None]);
        assert_eq!(windows(&["Pro\tQuota\t70% left\t2026-12-17T20:22:10Z"]), [None, None, Some(30.0)]);
        // What the figure counts is said by its own field or by the name: `Used` in the name makes a bare figure the use.
        assert_eq!(windows(&["Pro\tWeekly Limit Used\t25%\t2026-12-01T20:22:10Z"]), [None, Some(25.0), None]);
        // Of two quotas of one window the most used is the window's, as it is for the sentences.
        assert_eq!(windows(&["A\tFive Hour Limit Remaining\t80%\t2026-11-27T23:22:10Z", "B\tFive Hour Limit Remaining\t50%\t2026-11-28T00:49:10Z"]), [Some(50.0), None, None]);
    }

    #[test]
    fn quotas_that_are_not_counting_are_told_as_nothing_used_and_a_record_that_cannot_be_read_is_no_quota() {
        let now = at(ASKED);
        let idle = "Claude and GPT models\tWeekly Limit Remaining\t100%\t1970-01-01T00:00:00Z\nClaude and GPT models\tFive Hour Limit Remaining\t100%\t1970-01-01T00:00:00Z\n";
        assert_eq!(read_report(idle, now), None, "a reset of the first day of 1970 is no window");
        assert_eq!(answer_of(idle, Some(true), now), Err(Failure::NothingUsed), "and the answer is that nothing is used, which is not that it could not be read");
        // A time that has passed is a quota that was renewed since: no window either, and it takes none from the quota that is counting beside it.
        let passed = "Gemini Models\tFive Hour Limit Remaining\t10%\t2026-11-27T20:21:10Z\n";
        assert_eq!(answer_of(passed, Some(true), now), Err(Failure::NothingUsed));
        assert_eq!(read_report(&format!("{passed}{RECORDS}"), now), read_report(RECORDS, now));
        let said: Vec<String> = [Failure::NothingUsed, Failure::NoQuotas(String::new()), Failure::Silent].iter().map(Failure::words).collect();
        assert!(!said[0].is_empty() && said[0] != said[1] && said[0] != said[2], "it has words of its own: {said:?}");
        // No figure, a figure and no time, a time and no figure, three fields, five fields: no record, and no sentence either.
        for line in [
            "Gemini Models\tWeekly Limit Remaining\tn/a\tsoon",
            "Gemini Models\tWeekly Limit Remaining\t99%\tsoon",
            "Gemini Models\tWeekly Limit Remaining\tsoon\t2026-12-03T21:40:54Z",
            "Gemini Models\t99%\t2026-12-03T21:40:54Z",
            "Gemini Models\tWeekly Limit Remaining\t99%\t2026-12-03T21:40:54Z\textra",
        ] {
            assert_eq!(quotas_in(line, now), Vec::new(), "not a record: {line:?}");
        }
    }

    #[test]
    fn what_the_cli_printed_is_an_answer_or_the_reason_for_none() {
        assert!(answer_of(REPORT, Some(true), NOW).is_ok());
        // A word of signing in, wherever it stands, is the sign-in being missing or no good.
        assert_eq!(answer_of("Error: you are not signed in. Run `agy login`.\n", Some(false), NOW), Err(Failure::SignIn));
        assert_eq!(answer_of("Please sign in to continue", Some(true), NOW), Err(Failure::SignIn));
        assert_eq!(answer_of("", Some(true), NOW), Err(Failure::Silent));
        assert_eq!(answer_of("  \n\n", None, NOW), Err(Failure::Silent));
        // Words that hold no quota: an error that the program ended with is said in its words, and a program that ended well says that it told none.
        assert_eq!(answer_of("error: could not reach the service\nmore\n", Some(false), NOW), Err(Failure::Refused("error: could not reach the service".to_string())));
        let unlimited = Failure::NoQuotas("Quota is unlimited for this plan".to_string());
        assert_eq!(answer_of("Quota is unlimited for this plan\n", Some(true), NOW), Err(unlimited.clone()));
        assert_eq!(answer_of("Quota is unlimited for this plan\n", None, NOW), Err(unlimited), "an exit that is not known is not an error");
    }

    /// What a person met: Antigravity answered, the report could not be read, and the card said only that it told no quotas, which shows next to nothing of what the CLI said. The first line it said is
    /// the evidence, and it is kept as one line with nothing of an account or a secret in it.
    #[test]
    fn when_no_quota_can_be_read_the_first_line_it_said_is_kept_as_one_masked_line() {
        // Nothing said, or nothing that shows (blanks, tabs and a code that stands alone): no evidence, and the answer is silence.
        assert_eq!(answer_of("", Some(true), NOW), Err(Failure::Silent));
        assert_eq!(answer_of("\u{1b}[2K\n \t \n", Some(true), NOW), Err(Failure::Silent));
        // A line of words of signing in is the sign-in being missing, wherever it stands, and is not shown as a line that could not be read.
        assert_eq!(answer_of("Please sign in to Antigravity first\n", Some(true), NOW), Err(Failure::SignIn));
        // A record that has no figure and no time is what the card shows, its tabs as blanks, and the lines after it are not.
        let record = "Gemini Models\tWeekly Limit Remaining\tn/a\tsoon\nClaude and GPT models\tFive Hour Limit Remaining\tn/a\tsoon\n";
        assert_eq!(answer_of(record, Some(true), NOW), Err(Failure::NoQuotas("Gemini Models Weekly Limit Remaining n/a soon".to_string())));
        // The first line that holds something: past a blank one, a code that stands alone and the codes in the line itself.
        assert_eq!(
            answer_of("\n\u{1b}[2K\n  \u{1b}[1mNotice:\u{1b}[0m  nothing to show \n", Some(true), NOW),
            Err(Failure::NoQuotas("Notice: nothing to show".to_string()))
        );
        // An address of mail and a run too long to be a word are masked, in what a program that ended with an error said as in the rest, and the words around them are kept.
        let account = "Account jane.doe@example.com has no quota data, id 0123456789abcdef0123456789abcdef\n";
        assert_eq!(answer_of(account, Some(true), NOW), Err(Failure::NoQuotas("Account <email> has no quota data, id <token>".to_string())));
        assert_eq!(answer_of("error: no access for jane.doe@example.com\n", Some(false), NOW), Err(Failure::Refused("error: no access for <email>".to_string())));
        // A word of the length of a long ordinary one is a word.
        let word = "x".repeat(LONGEST_WORD);
        assert_eq!(answer_of(&format!("{word} {}\n", "x".repeat(LONGEST_WORD + 1)), Some(true), NOW), Err(Failure::NoQuotas(format!("{word} <token>"))));
        // A line of a megabyte with no end is read as far as the card could tell of it, and costs what a short one does.
        assert_eq!(answer_of(&"y".repeat(1 << 20), Some(true), NOW), Err(Failure::NoQuotas("<token>".to_string())));
    }

    #[test]
    fn what_goes_wrong_is_said_in_the_words_of_the_card() {
        for (failure, words) in [
            (Failure::NotInstalled, "Antigravity is not installed"),
            (Failure::SignIn, "Sign in to Antigravity to refresh"),
            (Failure::Silent, "Antigravity did not answer"),
            (Failure::NoQuotas(String::new()), "Antigravity told no quotas"),
            (Failure::Refused(String::new()), "Antigravity would not say"),
        ] {
            assert_eq!(failure.words(), words);
        }
        let long = Failure::Refused("x".repeat(200)).words();
        assert!(long.chars().count() <= "Antigravity said: ".len() + 40, "what it said is cut: {long}");
        // What could not be read is said with the line that could not, and that line is cut as a refusal's is.
        let unread = Failure::NoQuotas("Weekly: n/a".to_string()).words();
        assert!(unread.contains("Weekly: n/a") && unread != Failure::NoQuotas(String::new()).words(), "the head shows what was said: {unread}");
        let long = Failure::NoQuotas("word ".repeat(100)).words();
        assert!(long.chars().count() <= SAID_SHOWN + 20, "what it said is cut, and its lead-in is a few words: {long}");
    }

    #[test]
    fn only_antigravity_can_be_asked_and_it_is_asked_with_its_print_mode() {
        assert!(can_ask("Antigravity"));
        for other in ["Codex", "Claude Code", "OpenCode", "Cursor Agent", "omp", "Gemini CLI", "Pi", "dsh", "nobody"] {
            assert!(!can_ask(other), "{other} has no sign of this kind");
        }
        let launch = asking(PathBuf::from("/x/agy"));
        assert_eq!((launch.program, launch.args), (PathBuf::from("/x/agy"), vec!["-p".to_string(), "/usage".to_string()]), "the slash command is run as its own print");
    }

    /// A program of the test's own that says what Antigravity's print mode says, from a few lines of `sh`; it is run as `sh script -p /usage`, and it is as strict about its words as the CLI is.
    #[cfg(unix)]
    fn stand_in(dir: &std::path::Path, body: &str) -> Launch {
        let script = format!("[ \"$1\" = \"-p\" ] && [ \"$2\" = \"/usage\" ] || {{ echo 'unknown arguments' >&2; exit 2; }}\n{body}\n");
        let path = dir.join("stand-in.sh");
        std::fs::write(&path, format!("#!/bin/sh\n{script}")).unwrap();
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut launch = asking(PathBuf::from("/bin/sh"));
        launch.args.insert(0, path.to_string_lossy().to_string());
        launch
    }

    /// `stand_in` for a test of both systems: on a Unix the script that `stand_in` stages from `body`, and on Windows a batch file of the lines `windows`, as strict about its words (`-p /usage`) as the
    /// script is. The lines say what `body` says (a `%` is `%%` in a batch file), and the batch file ends well where the lines end without an exit of their own.
    fn stand_in_for(dir: &std::path::Path, body: &str, windows: &str) -> Launch {
        #[cfg(unix)]
        {
            let _ = windows;
            stand_in(dir, body)
        }
        #[cfg(windows)]
        {
            let _ = body;
            let lines = format!("if not \"%~1\"==\"-p\" goto unknown\nif not \"%~2\"==\"/usage\" goto unknown\n{windows}\nexit /b 0\n:unknown\n>&2 echo unknown arguments\nexit /b 2");
            asking(crate::testkit::stage_windows::batch(dir, "stand-in", &lines))
        }
    }

    /// What stands in for a program that says nothing for half a minute: on a Unix the shell that sleeps (`sleep 30`), on Windows a batch file that waits (`ping`) for as long.
    fn silent_for_half_a_minute(dir: &std::path::Path) -> Launch {
        #[cfg(unix)]
        {
            let _ = dir;
            Launch { program: PathBuf::from("/bin/sh"), args: vec!["-c".to_string(), "sleep 30".to_string()] }
        }
        #[cfg(windows)]
        {
            Launch { program: crate::testkit::stage_windows::batch(dir, "silent", "ping -n 31 127.0.0.1 >nul"), args: Vec::new() }
        }
    }

    #[test]
    fn a_program_that_prints_a_report_is_asked_read_and_ended() {
        let dir = crate::testkit::scratch::Scratch::new("antigravity_ask_stand_in");
        let report = "echo 'Model quota usage'\necho 'Gemini 3.8 Pro   45% used  resets in 3h 12m'\necho 'Claude Sonnet 5.5   90% remaining, resets in 3d'\n";
        let windows = "echo Model quota usage\necho Gemini 3.8 Pro   45%% used  resets in 3h 12m\necho Claude Sonnet 5.5   90%% remaining, resets in 3d";
        let told = run(&stand_in_for(dir.create(), report, windows), crate::testkit::slack_for(Duration::from_secs(20)), NOW).expect("the stand-in answers");
        assert_eq!(told.five_hour.map(|window| window.used), Some(45.0));
        assert_eq!(told.week.map(|window| window.used), Some(10.0));
    }

    /// The records of print mode through the pipes and the lines that `run` reads: the tabs come out as they went in, and the group that was not used is no window. The stand-in is `sh`, so only where there is one.
    #[cfg(unix)]
    #[test]
    fn a_program_that_prints_the_records_of_print_mode_is_asked_read_and_ended() {
        let dir = crate::testkit::scratch::Scratch::new("antigravity_ask_records");
        let body = "printf 'Gemini Models\\tWeekly Limit Remaining\\t99%%\\t2026-12-03T21:40:54Z\\n'\n\
            printf 'Gemini Models\\tFive Hour Limit Remaining\\t99%%\\t2026-11-28T00:49:10Z\\n'\n\
            printf 'Claude and GPT models\\tFive Hour Limit Remaining\\t100%%\\t1970-01-01T00:00:00Z\\n'";
        let told = run(&stand_in(dir.create(), body), crate::testkit::slack_for(Duration::from_secs(20)), at(ASKED)).expect("the stand-in answers");
        assert_eq!(told.five_hour.map(|window| window.used), Some(1.0));
        assert_eq!(told.week.map(|window| window.used), Some(1.0));
        assert_eq!(told.month, None);
    }

    #[test]
    fn a_program_that_says_it_is_not_signed_in_on_its_error_stream_is_a_sign_in_and_one_that_prints_no_quota_is_none() {
        let dir = crate::testkit::scratch::Scratch::new("antigravity_ask_errors");
        let within = crate::testkit::slack_for(Duration::from_secs(20));
        let signed_out = stand_in_for(dir.create(), "echo 'error: not signed in' >&2\nexit 1", ">&2 echo error: not signed in\nexit /b 1");
        assert_eq!(run(&signed_out, within, NOW), Err(Failure::SignIn));
        let failing = stand_in_for(dir.create(), "echo 'error: the service is down' >&2\nexit 1", ">&2 echo error: the service is down\nexit /b 1");
        assert_eq!(run(&failing, within, NOW), Err(Failure::Refused("error: the service is down".to_string())));
        let none = stand_in_for(dir.create(), "echo 'Quota is unlimited'\nexit 0", "echo Quota is unlimited\nexit /b 0");
        assert_eq!(run(&none, within, NOW), Err(Failure::NoQuotas("Quota is unlimited".to_string())));
        let quiet = stand_in_for(dir.create(), "exit 0", "exit /b 0");
        assert_eq!(run(&quiet, within, NOW), Err(Failure::Silent));
    }

    #[test]
    fn a_program_that_is_not_there_is_not_installed_and_one_that_says_nothing_is_given_up_on() {
        let dir = crate::testkit::scratch::Scratch::new("antigravity_ask_silent");
        let missing = asking(PathBuf::from("/nonexistent/agy"));
        assert_eq!(run(&missing, Duration::from_secs(5), NOW), Err(Failure::NotInstalled));
        let quiet = silent_for_half_a_minute(dir.create());
        let began = Instant::now();
        assert_eq!(run(&quiet, Duration::from_millis(400), NOW), Err(Failure::Silent));
        assert!(began.elapsed() < Duration::from_secs(10), "it gave up when its time was out, and did not wait for the program");
    }

    /// The Windows twin of `stand_in`: a batch file of the test's own, from a few lines of `cmd` (which every Windows has), run as `agy.cmd -p /usage` (what an install by npm leaves in the PATH is a
    /// batch file, and it is that file that the sign starts), as strict about its words as the CLI is. `body` is what it does (a `%` is `%%` in a batch file). Without these `run` would be read by no test
    /// that is built on Windows, and stand there as code that nothing calls (`dead_rules`).
    #[cfg(windows)]
    fn stand_in_on_windows(dir: &std::path::Path, body: &str) -> Launch {
        let script = format!("@echo off\r\nif not \"%~1\"==\"-p\" goto unknown\r\nif not \"%~2\"==\"/usage\" goto unknown\r\n{body}\r\nexit /b 0\r\n:unknown\r\necho unknown arguments 1>&2\r\nexit /b 2\r\n");
        let path = dir.join("agy.cmd");
        std::fs::write(&path, script).unwrap();
        asking(path)
    }

    #[cfg(windows)]
    #[test]
    fn on_windows_a_batch_file_that_prints_a_report_is_asked_read_and_ended() {
        let dir = crate::testkit::scratch::Scratch::new("antigravity_ask_batch");
        let report = "echo Model quota usage\r\necho Gemini 3.8 Pro   45%% used  resets in 3h 12m\r\necho Claude Sonnet 5.5   90%% remaining, resets in 3d";
        let told = run(&stand_in_on_windows(dir.create(), report), crate::testkit::slack_for(Duration::from_secs(30)), NOW).expect("the stand-in answers");
        assert_eq!(told.five_hour.map(|window| window.used), Some(45.0));
        assert_eq!(told.week.map(|window| window.used), Some(10.0));
    }

    #[cfg(windows)]
    #[test]
    fn on_windows_a_batch_file_that_says_it_is_not_signed_in_on_its_error_stream_is_a_sign_in_and_one_that_prints_no_quota_is_none() {
        let dir = crate::testkit::scratch::Scratch::new("antigravity_ask_batch_errors");
        let within = crate::testkit::slack_for(Duration::from_secs(30));
        let signed_out = stand_in_on_windows(dir.create(), "echo error: not signed in 1>&2\r\nexit /b 1");
        assert_eq!(run(&signed_out, within, NOW), Err(Failure::SignIn));
        let failing = stand_in_on_windows(dir.create(), "echo error: the service is down 1>&2\r\nexit /b 1");
        assert_eq!(run(&failing, within, NOW), Err(Failure::Refused("error: the service is down".to_string())));
        let none = stand_in_on_windows(dir.create(), "echo Quota is unlimited");
        assert_eq!(run(&none, within, NOW), Err(Failure::NoQuotas("Quota is unlimited".to_string())));
        let quiet = stand_in_on_windows(dir.create(), "rem it says nothing");
        assert_eq!(run(&quiet, within, NOW), Err(Failure::Silent));
    }

    #[cfg(windows)]
    #[test]
    fn on_windows_a_program_that_is_not_there_is_not_installed_and_one_that_says_nothing_is_given_up_on() {
        let missing = asking(PathBuf::from(r"C:\nonexistent\agy.exe"));
        assert_eq!(run(&missing, Duration::from_secs(5), NOW), Err(Failure::NotInstalled));
        // `cmd` starts `ping`, which holds the pipe for thirty seconds and says nothing into it: the program that was started is not the one that is left.
        let quiet = Launch { program: crate::os_shell::cmd_program(), args: ["/c", "ping -n 31 127.0.0.1 > nul"].map(String::from).to_vec() };
        let began = Instant::now();
        assert_eq!(run(&quiet, Duration::from_millis(400), NOW), Err(Failure::Silent));
        assert!(began.elapsed() < Duration::from_secs(10), "it gave up when its time was out, and did not wait for the program");
    }

    #[test]
    fn a_press_is_answered_once_and_what_antigravity_said_stands_beside_the_feed() {
        let told = Limits { pools: Vec::new(), five_hour: Some(Window { used: 61.0, resets_at: NOW + 3000 }), week: None, month: None, seen_at: NOW, plan: None };
        let _answering = answer_in_test(Ok(told));
        assert_eq!(ask_state(), Ask::Idle);
        assert!(!ask_now("Codex"), "only Antigravity has this sign");
        assert!(ask_now("Antigravity"));
        assert_eq!(ask_state(), Ask::Idle, "the answer came, and the sign is as it was");
        assert_eq!(asked(NOW).and_then(|limits| limits.five_hour).map(|window| window.used), Some(61.0));
        assert_eq!(asked(NOW + 4000), None, "a window that has reset is not said");
        assert_eq!(beside(crate::limits::Shown::default()).antigravity.and_then(|limits| limits.five_hour).map(|window| window.used), Some(61.0));
    }

    #[test]
    fn what_went_wrong_is_kept_for_the_card_and_a_press_again_asks_again() {
        let _answering = answer_in_test(Err(Failure::SignIn));
        assert!(ask_now("Antigravity"));
        assert_eq!(ask_state(), Ask::Failed("Sign in to Antigravity to refresh".to_string()));
        assert_eq!(asked(NOW), None, "nothing was said, so nothing is kept");
        assert!(ask_now("Antigravity"), "asked again, it is asked again");
        with_book(|book| book.standing = Standing::Failed("old".to_string(), Instant::now() - FAILURE_STAYS - Duration::from_secs(1)));
        assert_eq!(ask_state(), Ask::Idle, "a failure does not stay for ever");
    }

    #[test]
    fn a_question_that_is_out_is_not_asked_twice() {
        let _answering = answer_in_test(Err(Failure::Silent));
        with_book(|book| book.standing = Standing::Asking);
        assert!(!ask_now("Antigravity"));
        assert_eq!(ask_state(), Ask::Asking);
    }

    #[test]
    fn with_no_answer_given_a_build_for_a_test_starts_no_program() {
        ANSWER.with(|answer| assert!(answer.borrow().is_none()));
        assert_eq!(ask(&crate::limits::login::On::own(), Path::new("agy")), Err(Failure::NotInstalled));
    }
}

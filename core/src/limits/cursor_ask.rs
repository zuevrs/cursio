//! Asking Cursor Agent for the usage limit of its plan (a refresh sign for Cursor Agent, as `antigravity_ask` is one for Antigravity). Cursor Agent writes its plan into no file that Cursio reads, and its protocol
//! carries no figure of it, so nothing is known until a person presses the sign on its card; then `cursor-agent usage` is run once, with no terminal. That is a command of the program itself: the unified program's
//! own `--help` (2.0.9) lists `usage` as "Print your plan's usage limit, or a session's persisted token and cost usage", and Cursor's older program has no such command, so the sign belongs to a computer that has
//! the unified one (`vendors::cursor::kind`). What it prints is read by the reader that Antigravity's report is read by (`antigravity_ask::ungrouped_answer`: a percentage with the word `used` or `remaining` near it and
//! a reset after `resets in`, or a record of four fields), and what was read goes where `limits::read` takes what the agents said, so the card, the rail and the chip all show it.
//!
//! WHAT HAS NOT BEEN SEEN: the program's own words for that report. The command was found in its help and was never run (a real Cursor Agent is not run by a test, a script or a worker, and a run of it bills the
//! person's account), so this reads the shapes that the other reader knows and says plainly when the report is another (`Failure::NoQuotas`: the first line it said, masked, in the card's head). The first press
//! on a computer that has the unified program shows which it is; a report that says something else is read by a line added to the reader, not by a guess made here.
//!
//! What it is NOT: no network of Cursio's own (it is the program that asks its account), no credential read or kept here (the program reads its own), nothing written to disk, nothing started until a person
//! presses the sign. Never in a test: a build for a test starts no program (`ask` there answers what the test said, or that Cursor Agent is not installed).

use super::antigravity_ask::Failure;
use super::codex_ask::Launch;
use super::{Ask, Limits};
use crate::vendors::VendorId;
use crate::vendors::cursor::kind;
use std::path::{Path, PathBuf};
#[cfg(not(any(test, test_support)))]
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long the whole question may take: the start of the program and its answer, which it asks of its account.
#[cfg(not(any(test, test_support)))]
const WITHIN: Duration = Duration::from_secs(30);
/// How long what went wrong is said after it: the card says it where its age stands, and it is not for ever (a person who signed in meanwhile presses again).
const FAILURE_STAYS: Duration = Duration::from_secs(30);
/// How much of what the program said the card tells: one quiet line of the head.
const SAID_SHOWN: usize = 40;

/// The command of the unified program that prints the plan's usage limit.
const COMMAND: &str = "usage";

/// Why the answer did not come, in the words of the card for Cursor Agent. The reading and its failures are Antigravity's (`antigravity_ask::Failure`); only the words are this agent's own.
fn words(failure: &Failure) -> String {
    match failure {
        Failure::NotInstalled => tr!("Cursor Agent is not installed").to_string(),
        Failure::SignIn => tr!("Sign in to Cursor Agent to refresh").to_string(),
        Failure::Silent => tr!("Cursor Agent did not answer").to_string(),
        Failure::NoQuotas(said) if said.trim().is_empty() => tr!("Cursor Agent told no limits").to_string(),
        Failure::NoQuotas(said) => tr_f!("Unreadable answer: {said}", said = crate::graphemes::head(said.trim(), SAID_SHOWN)),
        Failure::Refused(said) if said.trim().is_empty() => tr!("Cursor Agent would not say").to_string(),
        Failure::Refused(said) => tr_f!("Cursor Agent said: {said}", said = crate::graphemes::head(said.trim(), SAID_SHOWN)),
        Failure::NothingUsed => tr!("No usage counted yet in Cursor Agent").to_string(),
    }
}

enum Standing {
    Idle,
    Asking,
    Failed(String, Instant),
}

/// Where asking stands and what Cursor Agent last said.
struct Book {
    standing: Standing,
    asked: Option<Limits>,
}

impl Book {
    const fn new() -> Book {
        Book { standing: Standing::Idle, asked: None }
    }
}

// Where asking stands and what was said are the process's own, and a test's own thread's in a build for a test: a test that asks must not put words on the card of another one that draws a Cursor Agent card at
// the same time (the shared feed and this book are never written by a test).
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

/// Whether the agent of this name is Cursor Agent, which has a sign on its card where the program that is here has the command (`can_ask_here`).
pub fn can_ask(name: &str) -> bool {
    matches!(crate::vendors::by_name(name), Some(VendorId::Cursor))
}

/// Whether the program that the sign starts is on this computer and is the unified one: only then has the card of Cursor Agent anything to press. The older program has no `usage` to ask, and a program
/// that is not known yet (`kind::here` says `Unknown` until it has been asked its version) is read as the older one, so a card that was not there is not drawn for a program that cannot answer it. A build
/// for a test is told by the test (`present_in_test`), so that a page that is drawn is the same on a computer that has the program and on one that has not.
pub fn installed() -> bool {
    here() && kind::here().is_unified()
}

/// The program is where the window last heard of it (`agents::kept_there`): the sign is drawn, and the folders of the PATH are not walked on the thread that draws it.
#[cfg(not(any(test, test_support)))]
fn here() -> bool {
    crate::agents::kept_there(VendorId::Cursor.spec().tui_binary)
}

#[cfg(any(test, test_support))]
fn here() -> bool {
    PRESENT.with(|present| present.get())
}

#[cfg(any(test, test_support))]
thread_local! {
    /// Whether a test has said that the unified Cursor Agent is here: the test's own thread only.
    static PRESENT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// What `present_in_test` hands back: while it is held, `installed` says yes (and the program is the unified one).
#[cfg(any(test, test_support))]
pub struct Present {
    _unified: kind::Forced,
}

#[cfg(any(test, test_support))]
impl Drop for Present {
    fn drop(&mut self) {
        PRESENT.with(|present| present.set(false));
    }
}

/// For a test of a page that has the unified Cursor Agent on this computer: `installed` is true while what this returns is held.
#[cfg(any(test, test_support))]
pub fn present_in_test() -> Present {
    PRESENT.with(|present| present.set(true));
    Present { _unified: kind::forced(kind::ProgramKind::Unified) }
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

/// What Cursor Agent said when it was asked, while it has not reset: what `limits::read` takes for it.
pub(super) fn asked(now: i64) -> Option<Limits> {
    with_book(|book| book.asked.clone()).and_then(|told| told.live(now))
}

/// Lets go of what Cursor Agent said when it was asked, and of a failure that was said of the asking, for the login that was left (`limits::forget_asked`). A question that is out is let alone: its
/// answer is of the login it was asked on, and `settle` says whether that is still the one in use.
pub(super) fn forget() {
    with_book(|book| {
        book.asked = None;
        if matches!(book.standing, Standing::Failed(..)) {
            book.standing = Standing::Idle;
        }
    });
}

/// What Cursor Agent said when it was asked, beside what is shown from the feed: in a build for a test the feed is never written, so what a test asked for is put on top of it here, for that test's own thread.
#[cfg(any(test, test_support))]
pub(super) fn beside(shown: super::Shown) -> super::Shown {
    let said = with_book(|book| book.asked.clone());
    super::Shown { cursor: said.or(shown.cursor.clone()), ..shown }
}

/// Starts asking Cursor Agent, in a thread of its own so that the window goes on; the card reads `ask_state` at each frame and says what it finds. False when the agent cannot be asked, the program that
/// answers is not here (or is the older one, which has no such command), or a question is already out.
pub fn ask_now(name: &str) -> bool {
    if !can_ask(name) || !installed() {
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
        let on = super::login::on(crate::sessions::Product::Cursor);
        let program = super::source::selected(VendorId::Cursor);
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

/// What follows the end of a question that was put to the copy `program` of Cursor Agent on the login `asked_on`: where another copy is the selected one by now, the answer is let go of, with nothing said of it,
/// and the selected copy is asked at the next tick of the window (`source::left_behind`, `codex_ask::finish`); else `settle` takes it.
pub(super) fn finish(outcome: Result<Limits, Failure>, now: i64, asked_on: &str, program: &Path) {
    if super::source::left_behind(VendorId::Cursor, "Cursor Agent", program) {
        with_book(|book| book.standing = Standing::Idle);
        return;
    }
    settle(outcome, now, asked_on);
}

/// What follows an answer: what Cursor Agent said goes where `read` and the feed take it from, and what went wrong is kept for the card to say. The question was put to the login that was in use when it began
/// (`asked_on`): where the account moved while it was out, the answer is the other login's and is let go of, with nothing said of it and nothing asked again for it (`codex_ask::settle`).
pub(super) fn settle(outcome: Result<Limits, Failure>, now: i64, asked_on: &str) {
    if super::login::on(crate::sessions::Product::Cursor).login != asked_on {
        with_book(|book| book.standing = Standing::Idle);
        return;
    }
    super::at_hand::note("Cursor Agent", match &outcome {
        Ok(_) => super::at_hand::Outcome::Told,
        Err(failure) => failure.outcome(words(failure)),
    });
    match outcome {
        Ok(told) => {
            let told = Limits { seen_at: if told.seen_at > 0 { told.seen_at } else { now }, ..told };
            with_book(|book| {
                book.asked = Some(told.clone());
                book.standing = Standing::Idle;
            });
            put_in_the_feed(told);
        }
        Err(failure) => with_book(|book| book.standing = Standing::Failed(words(&failure), Instant::now())),
    }
}

/// The shared feed (the rail, the card and the chips read it) takes it at once, so that nothing waits for the next read.
#[cfg(not(any(test, test_support)))]
fn put_in_the_feed(told: Limits) {
    super::feed().shown.cursor = Some(told);
}

/// A test never writes the shared feed (`beside` puts what it asked for on top of it, for its own thread).
#[cfg(any(test, test_support))]
fn put_in_the_feed(_: Limits) {}

/// The question, as the program is asked it: its own command that prints the usage limit of the plan.
fn asking(program: PathBuf) -> Launch {
    Launch { program, args: vec![COMMAND.to_string()] }
}

/// The question, to the copy of Cursor Agent that is selected (`program`, from `source::selected`). It is started and read as Antigravity's CLI is (`antigravity_ask::run_text_on`: no terminal, a group of its own, a
/// deadline, what it prints on both streams read and masked), with the folder of Cursio's own as its place and no word of any Thread, and on the account that is in use (`on`), as a Thread's Cursor Agent is.
#[cfg(not(any(test, test_support)))]
fn ask(on: &super::login::On, program: &Path) -> Result<Limits, Failure> {
    let now = super::now();
    let (text, success) = super::antigravity_ask::run_text_on(&asking(program.to_path_buf()), WITHIN, on.env.as_ref())?;
    super::antigravity_ask::ungrouped_answer(&text, success, now)
}

/// A build for a test starts nothing: the question is answered what the test said (`answer_in_test`), or that there is no Cursor Agent.
#[cfg(any(test, test_support))]
fn ask(_: &super::login::On, _: &Path) -> Result<Limits, Failure> {
    ANSWER.with(|answer| answer.borrow().clone()).unwrap_or(Err(Failure::NotInstalled))
}

#[cfg(any(test, test_support))]
thread_local! {
    /// What `ask` says in a test, in the place of a program that is run: the test's own thread only.
    static ANSWER: std::cell::RefCell<Option<Result<Limits, Failure>>> = const { std::cell::RefCell::new(None) };
}

/// What `answer_in_test` hands back: while it is held, a press of the sign is answered as the test said; when it is dropped, Cursor Agent is "not installed" again, and the state of asking and what was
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

/// For a test of the sign: `ask_now("Cursor Agent")` finds `outcome` while what this returns is held, and starts no program.
#[cfg(any(test, test_support))]
pub fn answer_in_test(outcome: Result<Limits, Failure>) -> Answering {
    let before = with_book(|book| {
        book.standing = Standing::Idle;
        book.asked.clone()
    });
    ANSWER.with(|answer| *answer.borrow_mut() = Some(outcome));
    Answering { before }
}

#[cfg(test)]
mod tests;

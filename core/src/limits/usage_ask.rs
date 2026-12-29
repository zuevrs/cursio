//! Asking Grok and omp for the limits of the plan, from their own programs: `grok usage --json` and `omp usage --json --redact` (`usage_json` reads what they print). Neither agent writes its plan into a file
//! that Cursio reads, and neither protocol carries a figure of it, so the numbers come only from the command of the program itself, run with the person's own login and no terminal, as `cursor_ask` runs Cursor
//! Agent's. What was read goes where `limits::read` takes what the agents said, so the card, the Thread's chip and the line before a limit show it.
//!
//! WHEN IT IS ASKED. On a press of the sign of a card, at once. By itself, from the window's own asking of the agents that are switched on (`at_hand::by_itself`, once a tick of the window, then `ask_if_due`):
//! when the window opens, when the person comes back to it and about every nine minutes while it is in front, and never more than once in ten minutes whatever the answer was (what was asked is kept for that
//! long, and a failure is kept as well, so a program that is not signed in is not started again each second). A failure of such an ask is not said in the head of the card (the line says `Could not read`);
//! a failure of a press is said in the head of the card for a moment.
//!
//! WHAT IS NOT DONE. Grok's command needs its background service, and the first call that finds none starts it (it took 24 seconds to answer) and leaves it running, so Grok is asked only where its service already
//! runs (its socket is in its folder): nothing is started for the sake of a limit. Only the command that reads is run: omp's other verbs of `usage` (they reset or invalidate what it keeps) and `accounts` are never asked,
//! and `--redact` leaves the names of accounts out of what it prints. No network of Cursio's own, no credential read or kept here (the program reads its own), nothing written to disk. Never in a test: a build
//! for a test starts no program (`ask` there answers what the test said, or that the program is not installed).

use super::antigravity_ask::Failure;
#[cfg(not(any(test, test_support)))]
use super::antigravity_ask::run_text_on;
#[cfg(not(any(test, test_support)))]
use super::codex_ask::Launch;
#[cfg(not(any(test, test_support)))]
use super::usage_json::{self, Style};
use super::{Ask, Limits};
use crate::sessions::Product;
use crate::vendors::VendorId;
use std::path::Path;
#[cfg(not(any(test, test_support)))]
use std::path::PathBuf;
#[cfg(not(any(test, test_support)))]
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long the whole question may take: the start of the program and its answer, which it asks of its account (omp took seven seconds the first time and a tenth of one after).
#[cfg(not(any(test, test_support)))]
const WITHIN: Duration = Duration::from_secs(45);
/// How long what went wrong is said after a press: the card says it where its age stands, and it is not for ever (a person who signed in meanwhile presses again).
const FAILURE_STAYS: Duration = Duration::from_secs(30);
/// How long an answer, or a failure, is kept before the window asks again by itself: a press asks at once.
pub(super) const KEPT: Duration = Duration::from_secs(600);
/// How much of what the program said the card tells: one quiet line of the head.
const SAID_SHOWN: usize = 40;
/// The socket that Grok's background service keeps in the program's folder while it runs.
const LEADER: &str = "leader.sock";

/// The two agents that are asked this way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Grok,
    Omp,
}

impl Which {
    /// The agent that a name is of, as every name of an agent is looked up (`vendors::by_name`): `Grok`, `Grok Build` and `omp`.
    pub fn of(name: &str) -> Option<Which> {
        match crate::vendors::by_name(name)? {
            VendorId::Grok => Some(Which::Grok),
            VendorId::Omp => Some(Which::Omp),
            _ => None,
        }
    }

    /// The agent as the accounts know it: the logins that its readings are told apart by.
    const fn product(self) -> Product {
        match self {
            Which::Grok => Product::Grok,
            Which::Omp => Product::Omp,
        }
    }

    /// The agent as the cards know it: the program that is asked is the one that its card names (`VendorSpec::tui_binary`).
    const fn vendor(self) -> VendorId {
        match self {
            Which::Grok => VendorId::Grok,
            Which::Omp => VendorId::Omp,
        }
    }

    /// The place of the agent in the lists that are kept for both.
    const fn at(self) -> usize {
        match self {
            Which::Grok => 0,
            Which::Omp => 1,
        }
    }

    #[cfg(not(any(test, test_support)))]
    fn binary(self) -> &'static str {
        self.vendor().spec().tui_binary
    }

    /// How the agent's document is read.
    #[cfg(not(any(test, test_support)))]
    fn style(self) -> Style {
        match self {
            Which::Grok => Style::Grok,
            Which::Omp => Style::Omp,
        }
    }

    /// What the program is asked: its own command that prints the limits of the plan as a document, and no verb of it that changes anything.
    fn args(self) -> Vec<String> {
        let words: &[&str] = match self {
            Which::Grok => &["usage", "--json"],
            Which::Omp => &["usage", "--json", "--redact"],
        };
        words.iter().map(|word| word.to_string()).collect()
    }

    /// The agent as the card says it.
    fn who(self) -> &'static str {
        match self {
            Which::Grok => "Grok",
            Which::Omp => "omp",
        }
    }
}

/// Why the answer did not come, in the words of the card for this agent. The reading and its failures are Antigravity's (`antigravity_ask::Failure`); only the words are the agent's own.
fn words(which: Which, failure: &Failure) -> String {
    let who = which.who();
    match failure {
        Failure::NotInstalled => tr_f!("{who} is not installed", who = who),
        Failure::SignIn => tr_f!("Sign in to {who} to refresh", who = who),
        Failure::Silent => tr_f!("{who} did not answer", who = who),
        Failure::NoQuotas(said) if said.trim().is_empty() => tr_f!("{who} told no limits", who = who),
        Failure::NoQuotas(said) => tr_f!("Unreadable answer: {said}", said = crate::graphemes::head(said.trim(), SAID_SHOWN)),
        Failure::Refused(said) if said.trim().is_empty() => tr_f!("{who} would not say", who = who),
        Failure::Refused(said) => tr_f!("{who} said: {said}", who = who, said = crate::graphemes::head(said.trim(), SAID_SHOWN)),
        Failure::NothingUsed => tr_f!("No usage counted yet in {who}", who = who),
    }
}

enum Standing {
    Idle,
    Asking,
    Failed(String, Instant),
}

/// Where asking one agent stands, what it last said, and when its last question ended.
struct Book {
    standing: Standing,
    asked: Option<Limits>,
    finished: Option<Instant>,
}

impl Book {
    const fn new() -> Book {
        Book { standing: Standing::Idle, asked: None, finished: None }
    }
}

// Where asking stands and what was said are the process's own, and a test's own thread's in a build for a test: a test that asks must not put words on the card of another one that draws the same agent at the
// same time (the shared feed and these books are never written by a test).
#[cfg(not(any(test, test_support)))]
static BOOKS: Mutex<[Book; 2]> = Mutex::new([Book::new(), Book::new()]);

#[cfg(any(test, test_support))]
thread_local! {
    static BOOKS: std::cell::RefCell<[Book; 2]> = const { std::cell::RefCell::new([Book::new(), Book::new()]) };
}

#[cfg(not(any(test, test_support)))]
fn with_book<R>(which: Which, what: impl FnOnce(&mut Book) -> R) -> R {
    what(&mut BOOKS.lock().unwrap_or_else(|poisoned| poisoned.into_inner())[which.at()])
}

#[cfg(any(test, test_support))]
fn with_book<R>(which: Which, what: impl FnOnce(&mut Book) -> R) -> R {
    BOOKS.with(|books| what(&mut books.borrow_mut()[which.at()]))
}

/// Whether the agent of this name is one of the two that are asked this way: Grok and omp.
pub(super) fn can_ask(name: &str) -> bool {
    Which::of(name).is_some()
}

/// Whether the program that the sign starts is on this computer and can answer: only then has the card of the agent anything to press, and only then does the window ask by itself. For Grok that is also
/// its background service running (`service_is_up`): a call that finds none would start it. A build for a test is told by the test (`present_in_test`), so that a page that is drawn is the same on a computer
/// that has the program and on one that has not.
pub(super) fn installed(name: &str) -> bool {
    Which::of(name).is_some_and(here)
}

/// The program is where the window last heard of it (`agents::kept_there`): the sign is drawn, and the folders of the PATH are not walked on the thread that draws it.
#[cfg(not(any(test, test_support)))]
fn here(which: Which) -> bool {
    crate::agents::kept_there(which.binary()) && (which != Which::Grok || service_is_up(&grok_home()))
}

#[cfg(not(any(test, test_support)))]
fn grok_home() -> PathBuf {
    VendorId::Grok.spec().home_given(crate::moved_homes::var_os, crate::procinfo::home())
}

#[cfg(any(test, test_support))]
fn here(which: Which) -> bool {
    PRESENT.with(|present| present.get()[which.at()])
}

/// Whether Grok's background service runs in `home`: its socket is there. That a file is there is all that is asked of it (never its words).
fn service_is_up(home: &Path) -> bool {
    home.join(LEADER).exists()
}

#[cfg(any(test, test_support))]
thread_local! {
    /// Which of the two a test has said are here: the test's own thread only.
    static PRESENT: std::cell::Cell<[bool; 2]> = const { std::cell::Cell::new([false, false]) };
}

/// What `present_in_test` hands back: while it is held, `installed` says yes for that agent.
#[cfg(any(test, test_support))]
pub struct Present(Which);

#[cfg(any(test, test_support))]
impl Drop for Present {
    fn drop(&mut self) {
        PRESENT.with(|present| {
            let mut now = present.get();
            now[self.0.at()] = false;
            present.set(now);
        });
    }
}

/// For a test of a page or a Thread that has the program on this computer: `installed` is true for `which` while what this returns is held.
#[cfg(any(test, test_support))]
pub fn present_in_test(which: Which) -> Present {
    PRESENT.with(|present| {
        let mut now = present.get();
        now[which.at()] = true;
        present.set(now);
    });
    Present(which)
}

/// Where asking the agent of this name stands. A failure of a press is said for `FAILURE_STAYS`, and then the sign is as it was.
pub(super) fn ask_state_for(name: &str) -> Ask {
    let Some(which) = Which::of(name) else { return Ask::Idle };
    with_book(which, |book| match &book.standing {
        Standing::Idle => Ask::Idle,
        Standing::Asking => Ask::Asking,
        Standing::Failed(words, at) if at.elapsed() < FAILURE_STAYS => Ask::Failed(words.clone()),
        Standing::Failed(..) => {
            book.standing = Standing::Idle;
            Ask::Idle
        }
    })
}

/// What the agent said when it was asked, while it has not reset: what `limits::read` takes for it.
pub(super) fn asked(which: Which, now: i64) -> Option<Limits> {
    with_book(which, |book| book.asked.clone()).and_then(|told| told.live(now))
}

/// Lets go of what the agent said when it was asked, of a failure that was said of the asking and of when the last question ended, for the login that was left (`limits::forget_asked`): the login now in use
/// has not been asked, and the Thread's own asking does not wait `KEPT` for it. A question that is out is let alone: its answer is of the login it was asked on, and `settle` says whether that is still the one in use.
pub(super) fn forget(which: Which) {
    with_book(which, |book| {
        book.asked = None;
        book.finished = None;
        if matches!(book.standing, Standing::Failed(..)) {
            book.standing = Standing::Idle;
        }
    });
}

/// What the two said when they were asked, beside what is shown from the feed: in a build for a test the feed is never written, so what a test asked for is put on top of it here, for that test's own thread.
#[cfg(any(test, test_support))]
pub(super) fn beside(shown: super::Shown) -> super::Shown {
    let said = |which| with_book(which, |book| book.asked.clone());
    super::Shown { grok: said(Which::Grok).or(shown.grok.clone()), omp: said(Which::Omp).or(shown.omp.clone()), ..shown }
}

/// Starts asking, in a thread of its own so that the window goes on, for a press of the sign: the card reads `ask_state_for` at each frame and says what it finds. False when the agent cannot be asked, its
/// program is not here (or Grok's service does not run), or a question is already out.
pub(super) fn ask_now(name: &str) -> bool {
    Which::of(name).is_some_and(|which| start(which, true))
}

/// What the window does by itself once a tick for an agent that is switched on (`at_hand::by_itself`): asks, unless the last question ended less than `KEPT` ago, one is out, or the program is not here. Its
/// failure is not said in the head of a card. Whether a question was started.
pub(super) fn ask_if_due(name: &str) -> bool {
    Which::of(name).is_some_and(|which| start(which, false))
}

/// Whether the agent may be asked now: no question is out and, for the Thread's own asking, the last one ended long enough ago.
fn free(which: Which, pressed: bool) -> bool {
    with_book(which, |book| !matches!(book.standing, Standing::Asking) && (pressed || book.finished.is_none_or(|at| at.elapsed() >= KEPT)))
}

fn start(which: Which, pressed: bool) -> bool {
    // The cheaper question first: whether one may be asked at all, then whether the program is here (what the window last heard of it and, for Grok, whether its service's socket is there).
    if !free(which, pressed) || !here(which) {
        return false;
    }
    let taken = with_book(which, |book| {
        let out = matches!(book.standing, Standing::Asking);
        if !out {
            book.standing = Standing::Asking;
        }
        !out
    });
    if !taken {
        return false;
    }
    in_the_background(move || {
        let on = super::login::on(which.product());
        let program = super::source::selected(which.vendor());
        finish(which, ask(which, &on, &program), super::now(), pressed, &on.login, &program)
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

/// What follows the end of a question that was put to the copy `program` of the agent on the login `asked_on`: where another copy is the selected one by now, the answer is let go of, with nothing said of it
/// and the end of the question not counted, so that the selected copy is asked at the next tick of the window (`source::left_behind`, `codex_ask::finish`); else `settle` takes it.
pub(super) fn finish(which: Which, outcome: Result<Limits, Failure>, now: i64, pressed: bool, asked_on: &str, program: &Path) {
    if super::source::left_behind(which.vendor(), which.who(), program) {
        with_book(which, |book| {
            book.standing = Standing::Idle;
            book.finished = None;
        });
        return;
    }
    settle(which, outcome, now, pressed, asked_on);
}

/// What follows an answer: what the agent said goes where `read` and the feed take it from, and what went wrong is kept for the card to say where a person pressed the sign. Either way the time of the end is
/// kept, so that the Thread does not ask again before `KEPT` has passed. The question was put to the login that was in use when it began (`asked_on`): where the account moved while it was out, the answer is
/// the other login's and is let go of, with nothing said of it, and the login now in use may be asked at once (`codex_ask::settle`).
pub(super) fn settle(which: Which, outcome: Result<Limits, Failure>, now: i64, pressed: bool, asked_on: &str) {
    if super::login::on(which.product()).login != asked_on {
        with_book(which, |book| {
            book.standing = Standing::Idle;
            book.finished = None;
        });
        return;
    }
    super::at_hand::note(which.who(), match &outcome {
        Ok(_) => super::at_hand::Outcome::Told,
        Err(failure) => failure.outcome(words(which, failure)),
    });
    match outcome {
        Ok(told) => {
            let told = Limits { seen_at: if told.seen_at > 0 { told.seen_at } else { now }, ..told };
            with_book(which, |book| {
                book.asked = Some(told.clone());
                book.standing = Standing::Idle;
                book.finished = Some(Instant::now());
            });
            put_in_the_feed(which, told);
        }
        Err(failure) => with_book(which, |book| {
            book.finished = Some(Instant::now());
            book.standing = if pressed { Standing::Failed(words(which, &failure), Instant::now()) } else { Standing::Idle };
        }),
    }
}

/// The shared feed (the rail, the card and the chips read it) takes it at once, so that nothing waits for the next read.
#[cfg(not(any(test, test_support)))]
fn put_in_the_feed(which: Which, told: Limits) {
    let mut feed = super::feed();
    match which {
        Which::Grok => feed.shown.grok = Some(told),
        Which::Omp => feed.shown.omp = Some(told),
    }
}

/// A test never writes the shared feed (`beside` puts what it asked for on top of it, for its own thread).
#[cfg(any(test, test_support))]
fn put_in_the_feed(_: Which, _: Limits) {}

/// The question, to the copy of the program that is selected (`program`, from `source::selected`). It is started and read as Antigravity's CLI is (`antigravity_ask::run_text_on`: no terminal, a group of its
/// own, a deadline, what it prints on both streams read), with the folder of Cursio's own as its place and no word of any Thread.
#[cfg(not(any(test, test_support)))]
fn ask(which: Which, on: &super::login::On, program: &Path) -> Result<Limits, Failure> {
    let (text, success) = run_text_on(&Launch { program: program.to_path_buf(), args: which.args() }, WITHIN, on.env.as_ref())?;
    usage_json::read(which.style(), &text, success, super::now())
}

/// A build for a test starts nothing: the question is answered what the test said (`answer_in_test`), or that the program is not installed.
#[cfg(any(test, test_support))]
fn ask(which: Which, _: &super::login::On, _: &Path) -> Result<Limits, Failure> {
    ANSWERS.with(|answers| answers.borrow()[which.at()].clone()).unwrap_or(Err(Failure::NotInstalled))
}

#[cfg(any(test, test_support))]
thread_local! {
    /// What `ask` says in a test, in the place of a program that is run: the test's own thread only.
    static ANSWERS: std::cell::RefCell<[Option<Result<Limits, Failure>>; 2]> = const { std::cell::RefCell::new([None, None]) };
}

/// What `answer_in_test` hands back: while it is held, a question of that agent is answered as the test said; when it is dropped, the program is "not installed" again, and the state of asking and what was
/// asked are as they were at the start.
#[cfg(any(test, test_support))]
pub struct Answering {
    which: Which,
    before: Option<Limits>,
}

#[cfg(any(test, test_support))]
impl Drop for Answering {
    fn drop(&mut self) {
        super::at_hand::forget_all();
        ANSWERS.with(|answers| answers.borrow_mut()[self.which.at()] = None);
        with_book(self.which, |book| {
            book.asked = self.before.take();
            book.standing = Standing::Idle;
            book.finished = None;
        });
    }
}

/// For a test: a question of `which` finds `outcome` while what this returns is held, and no program is started.
#[cfg(any(test, test_support))]
pub fn answer_in_test(which: Which, outcome: Result<Limits, Failure>) -> Answering {
    let before = with_book(which, |book| {
        book.standing = Standing::Idle;
        book.finished = None;
        book.asked.clone()
    });
    ANSWERS.with(|answers| answers.borrow_mut()[which.at()] = Some(outcome));
    Answering { which, before }
}

#[cfg(test)]
mod tests;

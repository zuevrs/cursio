//! Asking Codex for its plan limits again. Codex writes its limits into its session files (`limits::newest_codex`), and what a person last saw there may be an hour old; the window asks Codex itself, now and then
//! (`at_hand::by_itself`) and at once when the sign of a line or a card is pressed: a short-lived `codex app-server` is started with no terminal, told `initialize`, then `account/rateLimits/read`, and ended with what it
//! started. The answer goes into the same place the files' words go (`limits::read` takes the newer of the two), so the chip, the quiet line under the field, the rail and the
//! card all say it.
//!
//! What it is NOT: no network of Cursio's own (it is Codex that asks its account), no credential read or kept here (Codex reads its own), nothing written to disk, nothing started
//! in a test, a script or a picture, and no other agent (Claude Code tells its limits to its status line and has nothing to ask, OpenCode tells none, and omp's way is later).
//! Never in a test: a build for a test cannot start `codex` at all (`ask` there answers what the test said, or that Codex is not installed), and the conversation itself, `talk`,
//! is a plain function of lines and a writer, so it is tested without a program; `run` is tried with a stand-in that is a few lines of `sh` (of PowerShell on Windows).

use super::{Limits, parse_codex_rate_limits_read};
use crate::vendors::VendorId;
use serde_json::{Value, json};
use std::io::Write;
// What `run` and `Launch` use: they are built where the question is asked, and for the tests of `run`, which start a stand-in (a few lines of `sh`, or of PowerShell).
use std::{
    io::{BufRead as _, BufReader, Read as _},
    path::{Path, PathBuf},
    process::Stdio,
};
#[cfg(not(any(test, test_support)))]
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// How long the whole question may take: the start of Codex's server, `initialize` and the answer. A cold `codex` that the system looks at for the first time takes seconds.
/// (A build for a test starts no program, and its tests of `run` say their own time.)
#[cfg(not(any(test, test_support)))]
const WITHIN: Duration = Duration::from_secs(15);
/// How much of what the server prints is read: its answer is a kilobyte or two, and what comes before it (notices) is short.
const MOST_PRINTED: u64 = 256 * 1024;
/// How long what went wrong is said after it: the card says it where its age stands, and it is not for ever (a person who signed in meanwhile presses again).
const FAILURE_STAYS: Duration = Duration::from_secs(30);

/// Why the answer did not come, in the words the card says in the place of its age.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// There is no `codex` where Cursio looks for programs.
    NotInstalled,
    /// Codex said that there is no account signed in, or that its sign-in is no good.
    SignIn,
    /// It did not answer in time, or ended without an answer.
    Silent,
    /// It answered with no window: an account with an API key has no plan to limit.
    NoLimits,
    /// It refused, in these words (its own, cut).
    Refused(String),
}

impl Failure {
    /// The words of the card: short, for one quiet line of the head.
    pub fn words(&self) -> String {
        match self {
            Failure::NotInstalled => "Codex is not installed".to_string(),
            Failure::SignIn => "Sign in to Codex to refresh".to_string(),
            Failure::Silent => "Codex did not answer".to_string(),
            Failure::NoLimits => "No plan limits for this account".to_string(),
            Failure::Refused(said) if said.trim().is_empty() => "Codex would not say".to_string(),
            Failure::Refused(said) => format!("Codex said: {}", crate::graphemes::head(said.trim(), 40)),
        }
    }
}

impl Failure {
    /// What a place that says a plan needs of this failure (`at_hand::Outcome`): an account with no plan limits has no plan to tell, and nothing is drawn for it.
    pub fn outcome(&self) -> super::at_hand::Outcome {
        use super::at_hand::Outcome;
        match self {
            Failure::NotInstalled => Outcome::NotHere,
            Failure::SignIn => Outcome::SignIn,
            Failure::NoLimits => Outcome::NoPlan,
            Failure::Silent | Failure::Refused(_) => Outcome::Could(self.words()),
        }
    }
}

/// Where asking stands, for the card: a sign that can be pressed, one that is waiting for the answer, or the words of what went wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    Idle,
    Asking,
    Failed(String),
}

enum Standing {
    Idle,
    Asking,
    Failed(String, Instant),
}

// Where asking stands and what Codex last said are the process's own, and a test's own thread's in a build for a test: a test that asks must not put words on the card of another one
// that draws a Codex card at the same time (the shared feed and these two are never written by a test).
#[cfg(not(any(test, test_support)))]
static STANDING: Mutex<Standing> = Mutex::new(Standing::Idle);
/// What Codex itself last said, which `limits::read` puts beside what the files say.
#[cfg(not(any(test, test_support)))]
static ASKED: Mutex<Option<Limits>> = Mutex::new(None);

#[cfg(any(test, test_support))]
thread_local! {
    static STANDING: std::cell::RefCell<Standing> = const { std::cell::RefCell::new(Standing::Idle) };
    static ASKED: std::cell::RefCell<Option<Limits>> = const { std::cell::RefCell::new(None) };
}

#[cfg(not(any(test, test_support)))]
fn with_standing<R>(what: impl FnOnce(&mut Standing) -> R) -> R {
    what(&mut STANDING.lock().unwrap_or_else(|poisoned| poisoned.into_inner()))
}

#[cfg(any(test, test_support))]
fn with_standing<R>(what: impl FnOnce(&mut Standing) -> R) -> R {
    STANDING.with(|standing| what(&mut standing.borrow_mut()))
}

#[cfg(not(any(test, test_support)))]
fn kept() -> Option<Limits> {
    ASKED.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
}

#[cfg(any(test, test_support))]
fn kept() -> Option<Limits> {
    ASKED.with(|asked| asked.borrow().clone())
}

#[cfg(not(any(test, test_support)))]
fn keep(told: Option<Limits>) -> Option<Limits> {
    std::mem::replace(&mut *ASKED.lock().unwrap_or_else(|poisoned| poisoned.into_inner()), told)
}

#[cfg(any(test, test_support))]
fn keep(told: Option<Limits>) -> Option<Limits> {
    ASKED.with(|asked| std::mem::replace(&mut *asked.borrow_mut(), told))
}

/// Whether the agent of this name can be asked for its limits again: Codex alone. (Claude Code has nothing to ask: its status line tells it, and a sign there would only
/// make a person wait for what he already has. OpenCode tells none, and omp's way is later.)
pub fn can_ask(name: &str) -> bool {
    matches!(crate::vendors::by_name(name), Some(crate::vendors::VendorId::Codex))
}

/// Where asking stands now. A failure is said for `FAILURE_STAYS`, and then the sign is as it was.
pub fn ask_state() -> Ask {
    with_standing(|standing| match &*standing {
        Standing::Idle => Ask::Idle,
        Standing::Asking => Ask::Asking,
        Standing::Failed(words, at) if at.elapsed() < FAILURE_STAYS => Ask::Failed(words.clone()),
        Standing::Failed(..) => {
            *standing = Standing::Idle;
            Ask::Idle
        }
    })
}

/// What Codex said when it was asked, while it has not reset: the newer half of `limits::read`.
pub(super) fn asked(now: i64) -> Option<Limits> {
    kept().and_then(|told| told.live(now))
}

/// Lets go of what Codex said when it was asked, and of a failure that was said of the asking, for the login that was left (`limits::forget_asked`). A question that is out is let alone: its answer
/// is of the login it was asked on, and `settle` says whether that is still the one in use.
pub(super) fn forget() {
    keep(None);
    with_standing(|standing| {
        if matches!(standing, Standing::Failed(..)) {
            *standing = Standing::Idle;
        }
    });
}

/// What Codex said when it was asked, beside what is shown from the files: in a build for a test the feed is never written, so what a test asked for is put on top of it here, for
/// that test's own thread.
#[cfg(any(test, test_support))]
pub(super) fn beside(shown: super::Shown) -> super::Shown {
    super::Shown { codex: super::newer(shown.codex, kept(), super::now()), ..shown }
}

/// Starts asking Codex, in a thread of its own so that the window goes on; the card reads `ask_state` at each frame and says what it finds. False when the agent cannot be
/// asked or a question is already out.
pub fn ask_now(name: &str) -> bool {
    if !can_ask(name) {
        return false;
    }
    if with_standing(|standing| {
        let out = matches!(standing, Standing::Asking);
        if !out {
            *standing = Standing::Asking;
        }
        out
    }) {
        return false;
    }
    in_the_background(|| {
        let on = super::login::on(crate::sessions::Product::Codex);
        let program = super::source::selected(VendorId::Codex);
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

/// What follows the end of a question that was put to the copy `program` of Codex on the login `asked_on`: where another copy is the selected one by now, the answer is that copy's to give and not this one's,
/// so it is let go of, with nothing said of it (not what it told and not why it failed), and the selected copy is asked at the next tick of the window (`source::left_behind`); else `settle` takes it.
pub(super) fn finish(outcome: Result<Limits, Failure>, now: i64, asked_on: &str, program: &Path) {
    if super::source::left_behind(VendorId::Codex, "Codex", program) {
        with_standing(|standing| *standing = Standing::Idle);
        return;
    }
    settle(outcome, now, asked_on);
}

/// What follows an answer: what Codex said goes where `read` and the feed take it from, and what went wrong is kept for the card to say. The question was put to the login that was in use when it began
/// (`asked_on`): where the account moved while it was out, the answer is the other login's and is let go of, with nothing said of it and nothing asked again for it (the window asks the login now in use at its
/// next tick, `limits::forget_asked`).
pub(super) fn settle(outcome: Result<Limits, Failure>, now: i64, asked_on: &str) {
    if super::login::on(crate::sessions::Product::Codex).login != asked_on {
        with_standing(|standing| *standing = Standing::Idle);
        return;
    }
    super::at_hand::note("Codex", match &outcome {
        Ok(_) => super::at_hand::Outcome::Told,
        Err(failure) => failure.outcome(),
    });
    match outcome {
        Ok(told) => {
            let told = Limits { seen_at: if told.seen_at > 0 { told.seen_at } else { now }, ..told };
            keep(Some(told.clone()));
            put_in_the_feed(told, now);
            with_standing(|standing| *standing = Standing::Idle);
        }
        Err(failure) => with_standing(|standing| *standing = Standing::Failed(failure.words(), Instant::now())),
    }
}

/// The shared feed (the rail, the card and the chips read it) takes it at once, so that nothing waits for the next read of the files. It takes the place of what the feed holds unless that was told later by the
/// clock `now` (`Feed::answered`).
#[cfg(not(any(test, test_support)))]
fn put_in_the_feed(told: Limits, now: i64) {
    super::feed().answered(crate::sessions::Product::Codex.name(), told, now);
}

/// A test never writes the shared feed (`beside` puts what it asked for on top of it, for its own thread).
#[cfg(any(test, test_support))]
fn put_in_the_feed(_: Limits, _: i64) {}

/// The question, to the copy of Codex that is selected (`program`, from `source::selected`), on the account that is in use (`on`).
#[cfg(not(any(test, test_support)))]
fn ask(on: &super::login::On, program: &Path) -> Result<Limits, Failure> {
    run_on(&Launch { program: program.to_path_buf(), args: vec!["app-server".to_string()] }, WITHIN, super::now(), on.env.as_ref())
}

/// A build for a test starts nothing: the question is answered what the test said (`answer_in_test`), or that there is no Codex.
#[cfg(any(test, test_support))]
fn ask(_: &super::login::On, _: &Path) -> Result<Limits, Failure> {
    ANSWER.with(|answer| answer.borrow().clone()).unwrap_or(Err(Failure::NotInstalled))
}

#[cfg(any(test, test_support))]
thread_local! {
    /// What `ask` says in a test, in the place of a program that is run: the test's own thread only.
    static ANSWER: std::cell::RefCell<Option<Result<Limits, Failure>>> = const { std::cell::RefCell::new(None) };
}

/// What `answer_in_test` hands back: while it is held, a press of the sign is answered as the test said; when it is dropped, Codex is "not installed" again, and the state of asking
/// and what was asked are as they were at the start.
#[cfg(any(test, test_support))]
pub struct Answering {
    before: Option<Limits>,
}

#[cfg(any(test, test_support))]
impl Drop for Answering {
    fn drop(&mut self) {
        super::at_hand::forget_all();
        ANSWER.with(|answer| *answer.borrow_mut() = None);
        keep(self.before.take());
        with_standing(|standing| *standing = Standing::Idle);
    }
}

/// For a test of the sign: `ask_now("Codex")` finds `outcome` while what this returns is held, and starts no program.
#[cfg(any(test, test_support))]
pub fn answer_in_test(outcome: Result<Limits, Failure>) -> Answering {
    let before = kept();
    with_standing(|standing| *standing = Standing::Idle);
    ANSWER.with(|answer| *answer.borrow_mut() = Some(outcome));
    Answering { before }
}

// `Launch` and `run_on` are used by `ask`, which a build for a test does not use (it answers what the test said), and by the tests of `run_on`, which start a stand-in.
/// A program and its words.
#[derive(Clone, Debug)]
pub struct Launch {
    pub program: PathBuf,
    pub args: Vec<String>,
}

/// `run_on` on the person's own login, which is what the program has when nothing is said: the tests of `run_on` start a stand-in so.
#[cfg(any(test, test_support))]
pub fn run(launch: &Launch, within: Duration, now: i64) -> Result<Limits, Failure> {
    run_on(launch, within, now, None)
}

/// Starts the program with no terminal and in a group of its own, talks to it (`talk`) and ends it with what it started, whatever the answer was. Gives up after `within`. `account` is the variable and the
/// folder of the profile that it works on (`login::On::env`), given as a Thread's agent is given them: none for the person's own login.
pub fn run_on(launch: &Launch, within: Duration, now: i64, account: Option<&(&'static str, PathBuf)>) -> Result<Limits, Failure> {
    let deadline = Instant::now() + within;
    let mut command = crate::os_exec::command(&launch.program);
    command
        .args(&launch.args)
        .current_dir(std::env::temp_dir())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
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
    let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(Failure::Silent);
    };
    let (tx, heard) = mpsc::channel::<Option<String>>();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout.take(MOST_PRINTED)).lines() {
            let Ok(line) = line else { break };
            if tx.send(Some(line)).is_err() {
                break;
            }
        }
        let _ = tx.send(None);
    });
    let outcome = talk(&mut stdin, &heard, deadline, now);
    // Its input closed first: a server that is told nothing more ends by itself. Then the group is ended, and what is left holding a pipe is not waited for.
    drop(stdin);
    let _ = crate::os_process::kill_hard_group(pid);
    let _ = child.kill();
    let _ = child.wait();
    outcome
}

/// What Codex's server says to be asked: one JSON message to a line, with no `jsonrpc` header. `initialize` (id 1) is answered, then `initialized` and the question (id 2) are
/// said, and the answer to id 2 is what is wanted. The server may ask something of the client first (`currentTime/read` is answered with the time, any other request is refused
/// as not supported, as a client that does not do it would), and says notices that are not read. `now` is when it was asked.
pub fn talk(out: &mut impl Write, heard: &Receiver<Option<String>>, deadline: Instant, now: i64) -> Result<Limits, Failure> {
    let send = |out: &mut dyn Write, message: Value| writeln!(out, "{message}").and_then(|()| out.flush()).map_err(|_| Failure::Silent);
    send(
        out,
        json!({
            "id": 1,
            "method": "initialize",
            "params": {
                "clientInfo": { "name": "cursio", "title": "Cursio", "version": env!("CURSIO_VERSION") },
                "capabilities": { "experimentalApi": true },
            },
        }),
    )?;
    let mut asked = false;
    loop {
        let left = deadline.checked_duration_since(Instant::now()).ok_or(Failure::Silent)?;
        let line = match heard.recv_timeout(left) {
            Ok(Some(line)) => line,
            // It ended, or it has said all that it will: with no answer.
            Ok(None) | Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return Err(Failure::Silent),
        };
        let Ok(message) = serde_json::from_str::<Value>(&line) else { continue };
        if message.get("method").is_some() && message.get("id").is_some() {
            let reply = if message["method"] == "currentTime/read" {
                json!({ "id": message["id"], "result": { "currentTimeAt": now } })
            } else {
                json!({ "id": message["id"], "error": { "code": -32601, "message": "Unsupported method" } })
            };
            send(out, reply)?;
            continue;
        }
        let refused = message.get("error").filter(|error| !error.is_null());
        match message.get("id").and_then(Value::as_i64) {
            Some(1) if !asked => {
                if let Some(error) = refused {
                    return Err(refusal(error));
                }
                send(out, json!({ "method": "initialized" }))?;
                send(out, json!({ "id": 2, "method": "account/rateLimits/read", "params": {} }))?;
                asked = true;
            }
            Some(2) => {
                if let Some(error) = refused {
                    return Err(refusal(error));
                }
                return parse_codex_rate_limits_read(message.get("result").unwrap_or(&Value::Null), now).ok_or(Failure::NoLimits);
            }
            _ => {}
        }
    }
}

/// What Codex's error says, as a failure: a word of signing in is its sign-in being no good, anything else is said as it was said.
fn refusal(error: &Value) -> Failure {
    let said = error.get("message").and_then(Value::as_str).unwrap_or_default().trim().to_string();
    let lower = said.to_lowercase();
    let wants_signing_in = ["authentication", "sign in", "signed in", "log in", "login", "unauthorized", "not authenticated"].iter().any(|word| lower.contains(word));
    if wants_signing_in { Failure::SignIn } else { Failure::Refused(said) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limits::Window;

    const NOW: i64 = 1_790_000_000;

    /// The lines that a server says, as `talk` hears them.
    fn heard(lines: &[&str]) -> Receiver<Option<String>> {
        let (tx, rx) = mpsc::channel();
        for line in lines {
            tx.send(Some((*line).to_string())).unwrap();
        }
        rx
    }

    fn soon() -> Instant {
        Instant::now() + Duration::from_secs(5)
    }

    const INITIALIZED: &str = r#"{"id":1,"result":{"userAgent":"codex/0.200"}}"#;
    const LIMITS: &str = r#"{"id":2,"result":{"rateLimits":{"limitId":"codex","primary":{"usedPercent":42,"windowDurationMins":300,"resetsAt":1790003000},"secondary":{"usedPercent":15,"windowDurationMins":10080,"resetsAt":1790400000},"planType":"plus"}}}"#;

    #[test]
    fn it_says_initialize_then_initialized_and_the_question_and_reads_the_answer() {
        let mut said = Vec::new();
        let told = talk(&mut said, &heard(&[INITIALIZED, LIMITS]), soon(), NOW).expect("an answer");
        assert_eq!(told.five_hour, Some(Window { used: 42.0, resets_at: 1_790_003_000 }));
        assert_eq!(told.week, Some(Window { used: 15.0, resets_at: 1_790_400_000 }));
        assert_eq!((told.seen_at, told.plan.as_deref()), (NOW, Some("plus")), "it is told when it was asked, and the plan is kept");
        let said = String::from_utf8(said).unwrap();
        let lines: Vec<Value> = said.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
        assert_eq!(lines.len(), 3, "initialize, initialized, the question: {said}");
        assert_eq!((lines[0]["id"].as_i64(), lines[0]["method"].as_str()), (Some(1), Some("initialize")));
        assert_eq!(lines[0]["params"]["clientInfo"]["name"], "cursio");
        assert_eq!((lines[1]["method"].as_str(), lines[1].get("id")), (Some("initialized"), None), "a notice has no id");
        assert_eq!((lines[2]["id"].as_i64(), lines[2]["method"].as_str()), (Some(2), Some("account/rateLimits/read")));
    }

    #[test]
    fn a_month_that_codex_tells_is_the_months_and_not_the_weeks() {
        let month = r#"{"id":2,"result":{"rateLimits":{"primary":{"usedPercent":8,"windowDurationMins":43200,"resetsAt":1792500000},"secondary":null,"planType":"free"}}}"#;
        let told = talk(&mut Vec::new(), &heard(&[INITIALIZED, month]), soon(), NOW).expect("an answer");
        assert_eq!((told.five_hour, told.week), (None, None));
        assert_eq!(told.month, Some(Window { used: 8.0, resets_at: 1_792_500_000 }));
        assert_eq!(told.plan.as_deref(), Some("free"));
    }

    #[test]
    fn what_the_server_asks_of_the_client_is_answered_and_notices_are_not_read() {
        let mut said = Vec::new();
        let lines = [
            r#"{"method":"mcpServer/startupStatus/updated","params":{"name":"x"}}"#,
            "not json at all",
            r#"{"id":7,"method":"currentTime/read","params":{}}"#,
            INITIALIZED,
            r#"{"id":8,"method":"item/tool/call","params":{}}"#,
            LIMITS,
        ];
        assert!(talk(&mut said, &heard(&lines), soon(), NOW).is_ok());
        let said = String::from_utf8(said).unwrap();
        let replies: Vec<Value> = said.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
        assert_eq!(replies[0]["id"], 1);
        assert_eq!((replies[1]["id"].as_i64(), replies[1]["result"]["currentTimeAt"].as_i64()), (Some(7), Some(NOW)), "the time is the one of this asking");
        let refused = replies.iter().find(|reply| reply["id"] == 8).expect("the other request was answered");
        assert_eq!(refused["error"]["code"], -32601, "a request that is not done is refused, not left");
    }

    #[test]
    fn what_goes_wrong_is_said_in_the_words_of_the_card() {
        let sign_in = r#"{"id":2,"error":{"code":-32600,"message":"codex account authentication required to read rate limits"}}"#;
        assert_eq!(talk(&mut Vec::new(), &heard(&[INITIALIZED, sign_in]), soon(), NOW), Err(Failure::SignIn));
        let refused = r#"{"id":1,"error":{"code":-32600,"message":"Already initialized"}}"#;
        assert_eq!(talk(&mut Vec::new(), &heard(&[refused]), soon(), NOW), Err(Failure::Refused("Already initialized".to_string())));
        let none = r#"{"id":2,"result":{"rateLimits":{"primary":null,"secondary":null}}}"#;
        assert_eq!(talk(&mut Vec::new(), &heard(&[INITIALIZED, none]), soon(), NOW), Err(Failure::NoLimits));
        // It ended without a word, or said nothing in time.
        let (tx, ended) = mpsc::channel();
        tx.send(None).unwrap();
        assert_eq!(talk(&mut Vec::new(), &ended, soon(), NOW), Err(Failure::Silent));
        let (_held, quiet) = mpsc::channel::<Option<String>>();
        assert_eq!(talk(&mut Vec::new(), &quiet, Instant::now() + Duration::from_millis(30), NOW), Err(Failure::Silent));
        for (failure, words) in [
            (Failure::NotInstalled, "Codex is not installed"),
            (Failure::SignIn, "Sign in to Codex to refresh"),
            (Failure::Silent, "Codex did not answer"),
            (Failure::NoLimits, "No plan limits for this account"),
            (Failure::Refused(String::new()), "Codex would not say"),
        ] {
            assert_eq!(failure.words(), words);
        }
        let long = Failure::Refused("x".repeat(200)).words();
        assert!(long.chars().count() <= "Codex said: ".len() + 40, "what Codex said is cut: {long}");
    }

    #[test]
    fn only_codex_can_be_asked() {
        assert!(can_ask("Codex"));
        for other in ["Claude Code", "OpenCode", "Cursor Agent", "omp", "Gemini CLI", "Pi", "dsh", "nobody"] {
            assert!(!can_ask(other), "{other} has no sign");
        }
    }

    /// A program of the test's own that says what Codex's server says, from a few lines of `sh`: it reads each line it is told and answers the two it knows.
    #[cfg(unix)]
    fn stand_in(dir: &std::path::Path, answer: &str) -> Launch {
        let script = format!(
            "while IFS= read -r line; do case \"$line\" in *'\"method\":\"initialize\"'*) echo '{INITIALIZED}';; *'\"method\":\"account/rateLimits/read\"'*) echo '{answer}'; exit 0;; esac; done",
        );
        let path = dir.join("stand-in.sh");
        std::fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        Launch { program: PathBuf::from("/bin/sh"), args: vec![path.to_string_lossy().to_string()] }
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_answers_is_asked_and_ended() {
        let dir = crate::testkit::scratch::Scratch::new("codex_ask_stand_in");
        let told = run(&stand_in(dir.create(), LIMITS), Duration::from_secs(20), NOW).expect("the stand-in answers");
        assert_eq!(told.five_hour.map(|window| window.used), Some(42.0));
        assert_eq!(told.week.map(|window| window.used), Some(15.0));
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_is_not_there_is_not_installed_and_one_that_says_nothing_is_given_up_on() {
        let missing = Launch { program: PathBuf::from("/nonexistent/codex"), args: vec!["app-server".to_string()] };
        assert_eq!(run(&missing, Duration::from_secs(5), NOW), Err(Failure::NotInstalled));
        let quiet = Launch { program: PathBuf::from("/bin/sh"), args: vec!["-c".to_string(), "sleep 30".to_string()] };
        let began = Instant::now();
        assert_eq!(run(&quiet, Duration::from_millis(400), NOW), Err(Failure::Silent));
        assert!(began.elapsed() < Duration::from_secs(10), "it gave up when its time was out, and did not wait for the program");
    }

    /// The stand-in of the tests above as a few lines of PowerShell, which every Windows has: it reads each line it is told and answers the two it knows.
    #[cfg(windows)]
    fn stand_in_on_windows(answer: &str) -> Launch {
        let script = format!(
            "$in = [Console]::In; while (($line = $in.ReadLine()) -ne $null) {{ if ($line.Contains('\"method\":\"initialize\"')) {{ [Console]::Out.WriteLine('{INITIALIZED}'); [Console]::Out.Flush() }} elseif ($line.Contains('\"method\":\"account/rateLimits/read\"')) {{ [Console]::Out.WriteLine('{answer}'); [Console]::Out.Flush(); exit 0 }} }}",
        );
        let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let args = ["-NoLogo", "-NoProfile", "-NonInteractive", "-Command"].into_iter().map(String::from).chain([script]).collect();
        Launch { program: root.join(r"System32\WindowsPowerShell\v1.0\powershell.exe"), args }
    }

    #[cfg(windows)]
    #[test]
    fn on_windows_a_program_that_answers_is_asked_and_ended() {
        let told = run(&stand_in_on_windows(LIMITS), crate::testkit::slack_for(Duration::from_secs(30)), NOW).expect("the stand-in answers");
        assert_eq!(told.five_hour.map(|window| window.used), Some(42.0));
        assert_eq!(told.week.map(|window| window.used), Some(15.0));
    }

    /// What an install of Codex by npm leaves in the PATH on Windows is a batch file (`codex.cmd`) that starts the real program, and it is that file that `on_path` finds: it is asked
    /// as a program is, and what it started is ended with it.
    #[cfg(windows)]
    #[test]
    fn on_windows_a_batch_file_that_starts_the_server_is_asked_and_ended() {
        let dir = crate::testkit::scratch::Scratch::new("codex_ask_batch");
        let stand_in = stand_in_on_windows(LIMITS);
        let [.., script] = &stand_in.args[..] else { unreachable!("the stand-in has its script") };
        let line = format!("@\"{}\" -NoLogo -NoProfile -NonInteractive -Command \"{}\"\r\n", stand_in.program.display(), script.replace('"', "\\\""));
        let shim = dir.create().join("codex.cmd");
        std::fs::write(&shim, line).unwrap();
        let told = run(&Launch { program: shim, args: vec!["app-server".to_string()] }, crate::testkit::slack_for(Duration::from_secs(30)), NOW).expect("the batch file's server answers");
        assert_eq!(told.five_hour.map(|window| window.used), Some(42.0));
    }

    #[cfg(windows)]
    #[test]
    fn on_windows_a_program_that_is_not_there_is_not_installed_and_one_that_says_nothing_is_given_up_on() {
        let missing = Launch { program: PathBuf::from(r"C:\nonexistent\codex.exe"), args: vec!["app-server".to_string()] };
        assert_eq!(run(&missing, Duration::from_secs(5), NOW), Err(Failure::NotInstalled));
        // `cmd` starts `ping`, which says a line a second for thirty seconds and holds the pipe: the program that was started is not the one that is left.
        let quiet = Launch { program: crate::os_shell::cmd_program(), args: ["/c", "ping", "-n", "31", "127.0.0.1"].map(String::from).to_vec() };
        let began = Instant::now();
        assert_eq!(run(&quiet, Duration::from_millis(400), NOW), Err(Failure::Silent));
        assert!(began.elapsed() < Duration::from_secs(10), "it gave up when its time was out, and did not wait for the program");
        // And what the program started goes with it: a batch file starts a server that tells its number, answers and then stays for twenty seconds; once the answer is in, the server is gone as well.
        let dir = crate::testkit::scratch::Scratch::new("codex_ask_what_it_started");
        let number_file = dir.create().join("number.txt");
        let stand_in = stand_in_on_windows(LIMITS);
        let [.., script] = &stand_in.args[..] else { unreachable!("the stand-in has its script") };
        let script = format!("[IO.File]::WriteAllText('{}', [string]$PID); {}", number_file.display(), script.replace("exit 0", "Start-Sleep 20"));
        let line = format!("@\"{}\" -NoLogo -NoProfile -NonInteractive -Command \"{}\"\r\n", stand_in.program.display(), script.replace('"', "\\\""));
        let shim = dir.create().join("codex.cmd");
        std::fs::write(&shim, line).unwrap();
        run(&Launch { program: shim, args: vec!["app-server".to_string()] }, crate::testkit::slack_for(Duration::from_secs(30)), NOW).expect("the batch file's server answers");
        let number: crate::os_process::Pid = std::fs::read_to_string(&number_file).expect("the server told its number").trim().parse().expect("a number");
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
        while crate::os_process::is_alive(number) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!crate::os_process::is_alive(number), "the server that the batch file started is ended with what was run");
    }

    #[test]
    fn a_press_is_answered_once_and_what_codex_said_goes_into_the_feed() {
        let told = Limits { pools: Vec::new(), five_hour: Some(Window { used: 61.0, resets_at: NOW + 3000 }), week: None, month: None, seen_at: NOW, plan: Some("pro".to_string()) };
        let _answering = answer_in_test(Ok(told.clone()));
        assert_eq!(ask_state(), Ask::Idle);
        assert!(!ask_now("Claude Code"), "only Codex has a sign");
        assert!(ask_now("Codex"));
        assert_eq!(ask_state(), Ask::Idle, "the answer came, and the sign is as it was");
        assert_eq!(asked(NOW).and_then(|limits| limits.five_hour).map(|window| window.used), Some(61.0));
        assert_eq!(asked(NOW + 4000), None, "a window that has reset is not said");
    }

    #[test]
    fn what_went_wrong_is_kept_for_the_card_and_a_press_again_asks_again() {
        let _answering = answer_in_test(Err(Failure::SignIn));
        assert!(ask_now("Codex"));
        assert_eq!(ask_state(), Ask::Failed("Sign in to Codex to refresh".to_string()));
        assert_eq!(asked(NOW), None, "nothing was said, so nothing is kept");
        // Asked again, it is asked again (and a failure does not stay for ever: `FAILURE_STAYS`).
        assert!(ask_now("Codex"));
        with_standing(|standing| *standing = Standing::Failed("old".to_string(), Instant::now() - FAILURE_STAYS - Duration::from_secs(1)));
        assert_eq!(ask_state(), Ask::Idle);
    }

    #[test]
    fn a_question_that_is_out_is_not_asked_twice() {
        let _answering = answer_in_test(Err(Failure::Silent));
        with_standing(|standing| *standing = Standing::Asking);
        assert!(!ask_now("Codex"));
        assert_eq!(ask_state(), Ask::Asking);
    }

    #[test]
    fn with_no_answer_given_a_build_for_a_test_starts_no_program() {
        // `ask` in a test never reaches `Command`: with nothing said it is "not installed", and that is what the real asker would say with no `codex` in the PATH.
        ANSWER.with(|answer| assert!(answer.borrow().is_none()));
        assert_eq!(ask(&crate::limits::login::On::own(), Path::new("codex")), Err(Failure::NotInstalled));
    }
}

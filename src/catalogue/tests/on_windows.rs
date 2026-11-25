//! The handshake and the version check of the catalogue for a Windows, where a shell script is no agent: the program that stands in for one is built by the compiler that builds the tests
//! (`AGENT_SOURCE`) and says what an agent says, in the words that the tests of a Unix give a script of `sh`. Each test is the twin of the test of the same name, less `_on_windows`, in `tests.rs`,
//! and keeps what it asks of the answer; what differs is how the stand-in is made, how long it is given to start (a program that was just written is read by a scanner before it runs), and how
//! it is told that what an agent started is gone (the number of a process is asked of the system, where a Unix asks `kill`).

use super::*;
use crate::testkit::scratch::Scratch;
use crate::testkit::stage_windows::{built, first_run};

/// The text of the stand-in program. The first word it is given says what it does: `answer LOG LINE` (writes each line it is told in the file LOG and says LINE for it, until its input
/// ends), `status LOG FIRST SECOND` (says FIRST for the first line it is told and SECOND for the second, each written in LOG first, and waits), `reply LINE` (reads one line and says LINE),
/// `chatty` (says what is no message and waits), `dies` (says a line on its error output and ends with the code 3), `says` (prints a usage line and ends), `holds FILE` and `leaves FILE`
/// (start a copy of itself that waits, with the outputs it was given, write its number in FILE, and then wait or end), `--version` (the same as `holds`, with the file `hang.pid` beside the
/// program) and `wait`.
const AGENT_SOURCE: &str = r#"
use std::io::{BufRead, Write};
use std::process::{Command, Stdio};
use std::time::Duration;

fn say(line: &str) {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{line}").unwrap();
    out.flush().unwrap();
}

fn note(file: &str, line: &str) {
    let mut log = std::fs::OpenOptions::new().create(true).append(true).open(file).unwrap();
    writeln!(log, "{line}").unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let word = |at: usize| args.get(at).cloned().unwrap_or_default();
    let exe = std::env::current_exe().unwrap();
    let stdin = std::io::stdin();
    let mut lines = stdin.lock().lines();
    let start_waiting_copy = |file: &std::path::Path| {
        let child = Command::new(&exe).arg("wait").stdin(Stdio::null()).stdout(Stdio::inherit()).stderr(Stdio::inherit()).spawn().unwrap();
        std::fs::write(file, child.id().to_string()).unwrap();
    };
    match word(0).as_str() {
        "answer" => {
            while let Some(Ok(line)) = lines.next() {
                note(&word(1), &line);
                say(&word(2));
            }
        }
        "status" => {
            for reply in [word(2), word(3)] {
                let Some(Ok(line)) = lines.next() else { return };
                note(&word(1), &line);
                say(&reply);
            }
            std::thread::sleep(Duration::from_secs(20));
        }
        "reply" => {
            let _ = lines.next();
            say(&word(1));
        }
        "chatty" => {
            say("hello, I am a shell script");
            say("{\"id\":7}");
            std::thread::sleep(Duration::from_secs(20));
        }
        "dies" => {
            eprintln!("no such thing");
            std::process::exit(3);
        }
        "says" => say("usage: says [options]"),
        "holds" => {
            start_waiting_copy(std::path::Path::new(&word(1)));
            std::thread::sleep(Duration::from_secs(30));
        }
        "leaves" => start_waiting_copy(std::path::Path::new(&word(1))),
        "--version" => {
            start_waiting_copy(&exe.with_file_name("hang.pid"));
            std::thread::sleep(Duration::from_secs(30));
        }
        "wait" => std::thread::sleep(Duration::from_secs(30)),
        _ => std::process::exit(64),
    }
}
"#;

/// The stand-in program, built, in `dir` as `file`.
fn agent_in(dir: &Path, file: &str) -> PathBuf {
    built(dir, file, "catalogue-agent", AGENT_SOURCE).expect("a compiler to build the stand-in with")
}

/// The words that start the stand-in in the mode `first`, for `launch`.
fn words<'a>(first: &'a str, rest: &[&'a str]) -> Vec<&'a str> {
    std::iter::once(first).chain(rest.iter().copied()).collect()
}

/// The number that the stand-in wrote in `file`, waited for a moment: it writes it before it does anything that the test waits for, but a program that a scanner holds back is late.
fn pid_in(file: &Path) -> i32 {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    loop {
        if let Ok(text) = std::fs::read_to_string(file)
            && let Ok(pid) = text.trim().parse()
        {
            return pid;
        }
        assert!(Instant::now() < until, "the stand-in never said the number of what it started");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The number that the stand-in wrote in `file` in the better of three runs of `run`, which gives the stand-in a time to begin and ends it with its group when the time is over: a program that a
/// busy machine or a scanner held back for longer than that time was ended before it said a number, and is no fault of what ended it, so it is run again.
fn pid_after(file: &Path, mut run: impl FnMut()) -> i32 {
    for _round in 1..=3 {
        let _ = std::fs::remove_file(file);
        run();
        if let Ok(text) = std::fs::read_to_string(file)
            && let Ok(pid) = text.trim().parse()
        {
            return pid;
        }
    }
    panic!("the stand-in did not say the number of what it started in three runs");
}

/// Whether the process with this number is gone, asked for a moment.
fn gone(pid: i32) -> bool {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    while Instant::now() < until {
        if !crate::os_process::is_alive(pid) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
fn a_stand_in_that_answers_initialize_is_asked_once_and_ended_on_windows() {
    let scratch = Scratch::new("catalogue-talk");
    let dir = scratch.create();
    let log = dir.join("log");
    let agent = agent_in(dir, "agent.exe");
    first_run(&agent);
    let log_word = log.display().to_string();
    let reply = talk_within(&launch(&agent, &words("answer", &[log_word.as_str(), INIT])), crate::testkit::slack_for(Duration::from_secs(10)));
    let Reply::Initialized { who, ways, signed_in, not_required } = reply else { panic!("{reply:?}") };
    assert_eq!((who.as_deref(), signed_in, not_required), (Some("Stand-in 1.0"), None, false));
    assert_eq!(ways, vec![Way { id: "login".into(), name: "Log in".into(), terminal: true }]);
    let said = std::fs::read_to_string(&log).unwrap();
    let lines: Vec<Value> = said.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    assert_eq!(lines.len(), 1, "only `initialize` was said: {said}");
    assert_eq!(lines[0]["method"], "initialize");
    assert_eq!(lines[0]["params"]["clientCapabilities"]["auth"]["terminal"], true);
    for method in ["session/new", "session/prompt", "authenticate"] {
        assert!(!said.contains(method), "{method} was never to be said: {said}");
    }
}

#[test]
fn an_agent_that_can_say_whether_it_is_signed_in_is_asked_that_and_nothing_else_on_windows() {
    let scratch = Scratch::new("catalogue-status");
    let dir = scratch.create();
    let log = dir.join("log");
    let init = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentCapabilities":{"auth":{"status":{}}},"authMethods":[{"id":"login","name":"Log in"}]}}"#;
    let status = r#"{"jsonrpc":"2.0","id":2,"result":{"state":"authenticated","accounts":[]}}"#;
    let agent = agent_in(dir, "agent.exe");
    first_run(&agent);
    let log_word = log.display().to_string();
    let reply = talk_within(&launch(&agent, &words("status", &[log_word.as_str(), init, status])), crate::testkit::slack_for(Duration::from_secs(60)));
    let Reply::Initialized { signed_in, ways, .. } = &reply else { panic!("{reply:?}") };
    assert_eq!((*signed_in, ways.len()), (Some(true), 1));
    assert_eq!(state_after(&reply, false), State::Ready, "it says so, whatever it lists");
    let said = std::fs::read_to_string(&log).unwrap();
    let methods: Vec<String> = said.lines().map(|line| serde_json::from_str::<Value>(line).unwrap()["method"].as_str().unwrap().to_string()).collect();
    assert_eq!(methods, ["initialize", "auth/status"]);
}

#[test]
fn an_agent_that_refuses_to_say_hello_for_want_of_a_sign_in_needs_one_on_windows() {
    let scratch = Scratch::new("catalogue-refuse");
    let dir = scratch.create();
    let agent = agent_in(dir, "agent.exe");
    first_run(&agent);
    let error = r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32000,"message":"Authentication required"}}"#;
    let reply = talk_within(&launch(&agent, &words("reply", &[error])), crate::testkit::slack_for(Duration::from_secs(10)));
    assert_eq!(reply, Reply::AuthRequired("Authentication required".into()));
    assert_eq!(state_after(&reply, false), State::NeedsSignIn);
    let other = r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32603,"message":"it broke"}}"#;
    assert_eq!(talk_within(&launch(&agent, &words("reply", &[other])), crate::testkit::slack_for(Duration::from_secs(10))), Reply::Refused("it broke".into()));
}

#[test]
fn what_is_not_an_agent_ends_a_check_in_a_failure_that_says_why_on_windows() {
    let scratch = Scratch::new("catalogue-notacp");
    let dir = scratch.create();
    let agent = agent_in(dir, "agent.exe");
    first_run(&agent);
    // Prints a line that is no message, and waits.
    let started = Instant::now();
    let reply = talk_within(&launch(&agent, &["chatty"]), crate::testkit::slack_for(Duration::from_millis(600)));
    assert_eq!(reply, Reply::Silent, "it printed no answer, and was given up on");
    assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(20)), "it was ended and not waited for");
    // Ends at once without a word: its exit code, and what it said on its error output.
    let reply = talk_within(&launch(&agent, &["dies"]), crate::testkit::slack_for(Duration::from_secs(10)));
    assert_eq!(reply, Reply::Ended { code: Some(3), printed: "no such thing".into() });
    // Prints something that is no message, and ends.
    assert_eq!(talk_within(&launch(&agent, &["says"]), crate::testkit::slack_for(Duration::from_secs(10))), Reply::NotAcp("usage: says [options]".into()));
    // Cannot be run at all.
    let reply = talk_within(&launch(&dir.join("not-there.exe"), &[]), crate::testkit::slack_for(Duration::from_secs(2)));
    assert!(matches!(reply, Reply::Unstarted(_)), "{reply:?}");
}

#[test]
fn a_program_that_hangs_leaves_nothing_behind_on_windows() {
    let scratch = Scratch::new("catalogue-hang");
    let dir = scratch.create();
    let started = dir.join("child.pid");
    let agent = agent_in(dir, "agent.exe");
    first_run(&agent);
    // It starts a copy of itself that waits for half a minute, and says nothing: it is ended with its group, and the copy with it.
    let started_word = started.display().to_string();
    let child = pid_after(&started, || {
        let reply = talk_within(&launch(&agent, &words("holds", &[started_word.as_str()])), crate::testkit::slack_for(Duration::from_secs(4)));
        assert_eq!(reply, Reply::Silent);
    });
    let ended = gone(child);
    if !ended {
        let _ = crate::os_process::kill_hard(child);
    }
    assert!(ended, "what the agent started was ended with it");
}

#[test]
fn a_grandchild_that_outlives_an_agent_is_ended_before_reap_on_windows() {
    let scratch = Scratch::new("catalogue-grandchild");
    let dir = scratch.create();
    let started = dir.join("child.pid");
    let agent = agent_in(dir, "agent.exe");
    first_run(&agent);
    let started_word = started.display().to_string();
    let reply = talk_within(&launch(&agent, &words("leaves", &[started_word.as_str()])), crate::testkit::slack_for(Duration::from_secs(30)));
    assert!(matches!(reply, Reply::Ended { code: Some(0), .. }), "{reply:?}");
    let child = pid_in(&started);
    let ended = gone(child);
    if !ended {
        let _ = crate::os_process::kill_hard(child);
    }
    assert!(ended, "grandchild {child} outlived talk_within");
}

#[test]
fn punctuation_only_names_are_rejected_and_version_check_times_out_and_skips_failed_handshake_on_windows() {
    for bad in [".", "...", "()", "+++", "_._", " - . + "] {
        assert!(check_name(bad).is_err(), "punctuation-only name {bad:?} must be rejected");
    }
    let mut empty_id_entry = from_config(&own("Mine", "mine", &[], &[])).unwrap();
    empty_id_entry.id = String::new();
    assert!(!is_default(&empty_id_entry, Some("...")));

    let scratch = Scratch::new("catalogue-version-timeout");
    let dir = scratch.create();
    let pid_file = dir.join("hang.pid");
    // The program that is the `gemini` of the folder: asked for its version it starts a copy of itself that waits and waits itself.
    let hanging = agent_in(dir, "gemini.exe");
    first_run(&hanging);
    // Given up on in 80 ms and not waited for. A process that was not run for a while (held still, or starved) makes one call take long and never short, and a call that waits for what it
    // gave up on takes long every time: so when the first call took the bound, the better of two is what the bound is for.
    let bound = crate::testkit::slack_below(Duration::from_secs(2), Duration::from_secs(30));
    let mut took = Duration::MAX;
    for _round in 1..=2 {
        let started = Instant::now();
        assert_eq!(version_of_binary_within(&hanging, &["--version"], Duration::from_millis(80)), None);
        took = took.min(started.elapsed());
        if took < bound {
            break;
        }
    }
    assert!(took < bound, "it was given up on and not waited for, and the better of two calls took {took:?}");
    // What a call that was too soon to be told of had started is ended with it, if it started anything.
    if let Ok(text) = std::fs::read_to_string(&pid_file)
        && let Ok(child) = text.trim().parse::<i32>()
    {
        assert!(gone(child), "grandchild {child} should be killed on timeout");
    }
    // And a call that gives the program the time to start what it starts: that is ended with it.
    let child = pid_after(&pid_file, || {
        assert_eq!(version_of_binary_within(&hanging, &["--version"], crate::testkit::slack_for(Duration::from_secs(4))), None);
    });
    let ended = gone(child);
    if !ended {
        let _ = crate::os_process::kill_hard(child);
    }
    assert!(ended, "grandchild {child} should be killed on timeout");

    // When talk returns Reply::Silent or Reply::Ended, check() does not invoke preset.check_version().
    let gemini_entry = builtin().into_iter().find(|e| e.id == "gemini-cli").unwrap();
    let search_dirs = vec![dir.to_path_buf()];
    let checked_silent = check(&gemini_entry, &search_dirs, &HashSet::new(), false, &|_| Reply::Silent);
    assert_eq!(checked_silent.who, None);
}

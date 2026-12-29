//! `cursio hook` as a PROCESS: what a hook does with the bytes that a hostile or broken agent leaves at its pipe, and with a server that is not there or does not answer.
//! The tests beside this one read a report from a `Cursor` or from a reader of their own (`open_pipe_tests`, `stdin_tests`, `hostile_*_tests`); what only a process shows is the pipe and
//! the socket: how long the program stays when the pipe is cut, quiet or left open, what code it ends with, what it prints where an agent reads it (an agent shows what a hook writes on
//! standard error and wants an object on standard output), and what it sends to the server for each report when many are run together or in an order that no agent keeps.
//! The hook is this test program started again for one test (`a_child_runs_the_hook_when_the_test_that_started_it_asks`, as `cli_contract_tests::closed_pipe_tests` does it), with a pipe on its
//! standard input that the test writes to as an agent does and the environment of a pane (`CURSIO_PANE`, `CURSIO_SOCK`). The socket is a stand-in for the session server: it answers the
//! greeting and each request as the server does and keeps what it was told. No agent runs, and nothing of the person's is read: the child's home is a folder of the test's own.
//!
//! What is pinned is what the program does where that is the way it is written to: a report longer than a mebibyte is cut and a cut report is no JSON (`read_report`), a pipe that goes quiet is read
//! as far as it came (`REPORT_SILENCE`), and a hook never fails the agent (`hook_command`). Not pinned, because it is not known to be meant: a report over a mebibyte that is an ask (the pane is never told
//! that the agent waits for the person), and the reply that Cursor Agent is given for a
//! `beforeSubmitPrompt` that was cut (`{}`, where a whole one is given `{"continue":true}`).

use super::*;
use crate::testkit::{slack_below, slack_for};
use crate::wire::{self, Incoming, Reply};
use serde_json::json;
use std::io::{BufReader, Read as _, Write as _};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The pane that the hook says it runs in (`CURSIO_PANE`).
const PANE: u32 = 7;

/// How long a hook may take to end, all told. It is a program that starts again as the whole test program, which is large; a hook that does not end is a failure of its test, not a test that never does.
fn the_most() -> Duration {
    slack_for(Duration::from_secs(60))
}

/// What the time of a hook that ended at once is under: well short of the quiet that it waits out when a pipe stays open, which is what it is told from.
fn at_once() -> Duration {
    slack_below(Duration::from_millis(1500), REPORT_SILENCE)
}

// ---- the hook, started again --------------------------------------------------------------------------------------------------------

/// Set in the child that is the hook: the agent whose hook it runs.
const AGENT: &str = "CURSIO_TEST_HOOK_PROCESS_AGENT";
const CHILD: &str = "hooks::process_tests::a_child_runs_the_hook_when_the_test_that_started_it_asks";
/// What the child writes before and after the hook, on both of its outputs, so that what the hook itself printed is told from what the test program prints around it.
const BEGIN: &str = "HOOK-PROCESS-BEGINS";
const END: &str = "HOOK-PROCESS-ENDS";

/// What the child that is the hook does when the test that started it says so (`AGENT`): it runs `cursio hook AGENT` as `main` does and says how it ended and how long it took. It does nothing in a plain run of the tests.
#[test]
fn a_child_runs_the_hook_when_the_test_that_started_it_asks() {
    let Some(agent) = std::env::var_os(AGENT).and_then(|agent| agent.into_string().ok()) else { return };
    println!("{BEGIN}");
    eprintln!("{BEGIN}");
    let began = Instant::now();
    let code = hook_command(&[agent]);
    let took = began.elapsed();
    println!("{END} code={code} ms={}", took.as_millis());
    eprintln!("{END}");
    let _ = std::io::stdout().flush();
}

/// What a hook did: the code it ended with, how long it took itself (from its first line to its end, so that the start of this large program is not counted), what it printed on standard output and what it said on standard error.
struct Hooked {
    code: i64,
    took: Duration,
    printed: String,
    said: String,
}

/// What the child wrote between its marks, and the rest of the line that closes them.
fn inside<'a>(stream: &'a str, which: &str) -> (&'a str, &'a str) {
    let (_, after) = stream.split_once(BEGIN).unwrap_or_else(|| panic!("the child did not begin the hook ({which}); it wrote:\n{stream}"));
    let (inside, closing) = after.split_once(END).unwrap_or_else(|| panic!("the child did not end the hook ({which}); it wrote:\n{stream}"));
    (inside, closing.lines().next().unwrap_or(""))
}

fn hooked_from(stdout: &[u8], stderr: &[u8]) -> Hooked {
    let (stdout, stderr) = (String::from_utf8_lossy(stdout), String::from_utf8_lossy(stderr));
    let (printed, closing) = inside(&stdout, "standard output");
    let (said, _) = inside(&stderr, "standard error");
    let number = |key: &str| closing.split_whitespace().find_map(|word| word.strip_prefix(key)).and_then(|digits| digits.parse::<i64>().ok());
    Hooked {
        code: number("code=").unwrap_or_else(|| panic!("the child said no code: {closing:?}")),
        took: Duration::from_millis(number("ms=").unwrap_or(0).unsigned_abs()),
        printed: printed.trim().to_string(),
        said: said.trim().to_string(),
    }
}

fn drain(mut from: impl std::io::Read + Send + 'static) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = from.read_to_end(&mut bytes);
        bytes
    })
}

/// A hook that runs, and the end of its standard input that an agent writes to. A hook that is still there when its test is over is ended, so that no program is left behind.
struct Running {
    child: Child,
    stdin: Option<ChildStdin>,
    out: Option<std::thread::JoinHandle<Vec<u8>>>,
    err: Option<std::thread::JoinHandle<Vec<u8>>>,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Running {
    /// The hook of `agent` as an agent in a pane starts it: in a home of its own, with none of the variables that agents read, and the two that a pane sets.
    fn start(agent: &str, socket: &Path, debug: bool) -> Running {
        let home = crate::testkit::scratch::fresh("hook-process-home");
        let mut command = Command::new(std::env::current_exe().expect("this test program"));
        command.args(["--exact", CHILD, "--nocapture", "--test-threads=1"]).current_dir(&home);
        for variable in crate::testkit::child_runs::AGENT_VARIABLES {
            command.env_remove(variable);
        }
        command.env_remove("CURSIO_DEBUG").env("HOME", &home).env(AGENT, agent).env("CURSIO_PANE", PANE.to_string()).env("CURSIO_SOCK", socket);
        if debug {
            command.env("CURSIO_DEBUG", "1");
        }
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = command.spawn().expect("this test program starts again");
        let stdin = child.stdin.take();
        let out = drain(child.stdout.take().expect("a pipe for the output"));
        let err = drain(child.stderr.take().expect("a pipe for the errors"));
        Running { child, stdin, out: Some(out), err: Some(err) }
    }

    /// Waits for the hook to end and says what it did. One that has not ended in `the_most` is ended, and the test fails.
    fn finish(&mut self) -> Hooked {
        let began = Instant::now();
        let limit = the_most();
        loop {
            match self.child.try_wait().expect("the hook can be waited for") {
                Some(_) => break,
                None if began.elapsed() >= limit => {
                    let _ = self.child.kill();
                    let _ = self.child.wait();
                    panic!("the hook did not end within {limit:?}: it is still reading, or still waiting for the server");
                }
                None => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        let out = self.out.take().expect("one finish for a hook").join().expect("the reader of the output");
        let err = self.err.take().expect("one finish for a hook").join().expect("the reader of the errors");
        hooked_from(&out, &err)
    }
}

/// What an agent does at the pipe: it writes the parts, each after its own wait, and then closes the pipe or does not. A write that the hook has made unwelcome (it has ended) is the end of the writing.
/// The pipe that is not closed is given back, to be let go of when the hook is over.
fn agent_writes(stdin: ChildStdin, parts: Vec<(Duration, Vec<u8>)>, closes: bool) -> std::thread::JoinHandle<(std::io::Result<()>, Option<ChildStdin>)> {
    std::thread::spawn(move || {
        let mut stdin = stdin;
        for (wait, bytes) in parts {
            std::thread::sleep(wait);
            if let Err(error) = stdin.write_all(&bytes).and_then(|()| stdin.flush()) {
                return (Err(error), None);
            }
        }
        (Ok(()), (!closes).then_some(stdin))
    })
}

/// One run of a hook: the agent, the socket of its pane, what the agent writes and whether it then closes the pipe.
struct Case<'a> {
    agent: &'a str,
    socket: &'a Path,
    parts: Vec<(Duration, Vec<u8>)>,
    closes: bool,
    debug: bool,
}

impl<'a> Case<'a> {
    /// `bytes` written at once, and the pipe closed.
    fn new(agent: &'a str, socket: &'a Path, bytes: impl Into<Vec<u8>>) -> Case<'a> {
        Case { agent, socket, parts: vec![(Duration::ZERO, bytes.into())], closes: true, debug: false }
    }

    fn in_parts(mut self, parts: Vec<(Duration, Vec<u8>)>) -> Case<'a> {
        self.parts = parts;
        self
    }

    /// The agent keeps the pipe open until the hook is over.
    fn open(mut self) -> Case<'a> {
        self.closes = false;
        self
    }

    /// `CURSIO_DEBUG` is set, which is how a person asks the hook for the words that it keeps to itself.
    fn debug(mut self) -> Case<'a> {
        self.debug = true;
        self
    }

    fn run(self) -> Hooked {
        let mut hook = Running::start(self.agent, self.socket, self.debug);
        let stdin = hook.stdin.take().expect("a pipe for the input");
        let writer = agent_writes(stdin, self.parts, self.closes);
        let hooked = hook.finish();
        // A pipe that the agent keeps open is let go of here, after the hook has ended.
        let _open = writer.join();
        hooked
    }
}

// ---- the server that the hook tells, a stand-in on a real socket --------------------------------------------------------------------

/// What the stand-in does after it has heard a request.
#[derive(Clone, Copy)]
enum Answer {
    /// Says `Ok`, as the server does.
    Ok,
    /// Says nothing and holds the connection until the hook lets go of it.
    Never,
    /// Refuses, in words.
    Refuses,
    /// Sends a frame that is not its answer, again and again, until the hook lets go of the connection: no one wait of the hook ends, so only a limit of its own stops it.
    Chatters,
}

struct StandIn {
    socket: PathBuf,
    told: Arc<Mutex<Vec<Request>>>,
}

impl StandIn {
    /// What the hooks told it, in the order it heard them.
    fn told(&self) -> Vec<Request> {
        self.told.lock().unwrap_or_else(|held| held.into_inner()).clone()
    }
}

/// A stand-in for the server on a socket of this test's own folder. None where the place does not let a program listen on a socket (said as `SKIPPED`).
fn stand_in(name: &str, answer: Answer) -> Option<StandIn> {
    let folder = crate::testkit::scratch::socket_folder(&format!("hook-process-{name}"), "pane.sock");
    let socket = folder.join("pane.sock");
    let listener = match crate::os_socket::Listener::bind(&socket) {
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            let test = std::thread::current();
            println!("SKIPPED: {}: this place does not let a program listen on a socket ({error})", test.name().unwrap_or("a test"));
            return None;
        }
        other => other.unwrap(),
    };
    let told = Arc::new(Mutex::new(Vec::new()));
    let keeping = told.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let keeping = keeping.clone();
            std::thread::spawn(move || hear(stream, &keeping, answer));
        }
    });
    Some(StandIn { socket, told })
}

fn heard(reader: &mut BufReader<UnixStream>) -> Option<Request> {
    match wire::read_raw(reader).and_then(wire::Raw::into_incoming) {
        Ok(Incoming::Request(request)) => Some(request),
        _ => None,
    }
}

/// One connection of a hook: the greeting is answered with a welcome, the request that follows is kept, and then the answer is what `answer` says.
fn hear(stream: UnixStream, told: &Mutex<Vec<Request>>, answer: Answer) {
    let Ok(mut writer) = stream.try_clone() else { return };
    let mut reader = BufReader::new(stream);
    let Some(Request::Hello { .. }) = heard(&mut reader) else { return };
    let welcome = json!({ "Welcome": { "version": wire::VERSION, "server_id": 1, "pid": std::process::id(), "panes": [] } });
    if writer.write_all(&wire::control(&welcome)).is_err() {
        return;
    }
    let Some(request) = heard(&mut reader) else { return };
    told.lock().unwrap_or_else(|held| held.into_inner()).push(request);
    match answer {
        Answer::Ok => {
            let _ = writer.write_all(&wire::control(&Reply::Ok));
        }
        Answer::Never => {
            // Until the hook ends and its end of the connection is closed.
            let _ = reader.read(&mut [0u8; 1]);
        }
        Answer::Refuses => {
            let _ = writer.write_all(&wire::control(&json!({ "Error": { "message": "the server is full" } })));
        }
        Answer::Chatters => {
            while writer.write_all(&wire::control(&welcome)).is_ok() {
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }
}

/// What a status told, as the tests read it; the other request that a hook makes (the level that a turn ran at) is left out.
#[derive(Debug, PartialEq)]
struct Said<'a> {
    state: Option<AgentState>,
    message: Option<&'a str>,
    activity: Option<&'a str>,
    task: Option<&'a str>,
}

fn statuses(told: &[Request]) -> Vec<Said<'_>> {
    told.iter()
        .filter_map(|request| match request {
            Request::Status { state, message, activity, task, .. } => Some(Said { state: *state, message: message.as_deref(), activity: activity.as_deref(), task: task.as_deref() }),
            _ => None,
        })
        .collect()
}

fn done(message: &str) -> Said<'_> {
    Said { state: Some(AgentState::Done), message: Some(message), activity: None, task: None }
}

fn doing(activity: &str) -> Said<'_> {
    Said { state: Some(AgentState::Working), message: None, activity: Some(activity), task: None }
}

fn asked(task: &str) -> Said<'_> {
    Said { state: Some(AgentState::Working), message: None, activity: None, task: Some(task) }
}

fn cleared() -> Said<'static> {
    Said { state: None, message: None, activity: None, task: None }
}

// ---- what agents write ---------------------------------------------------------------------------------------------------------------

/// A report as Claude Code writes one for a hook: the fields that every event has, and the ones of the event.
fn report(event: &str, more: Value) -> Vec<u8> {
    let mut report = json!({ "session_id": "s-process", "transcript_path": "/nonexistent/transcript.jsonl", "cwd": "/nonexistent", "hook_event_name": event });
    for (key, value) in more.as_object().cloned().unwrap_or_default() {
        report[key] = value;
    }
    report.to_string().into_bytes()
}

/// A short report that a hook tells to the pane.
fn plain() -> Vec<u8> {
    report("UserPromptSubmit", json!({ "prompt": "Fix the parser" }))
}

/// A report of a prompt that is exactly `size` bytes long.
fn prompt_report_of(size: usize) -> Vec<u8> {
    let bare = report("UserPromptSubmit", json!({ "prompt": "" })).len();
    assert!(size >= bare, "a report holds {bare} bytes with no prompt in it, so it cannot be {size} long");
    let made = report("UserPromptSubmit", json!({ "prompt": "x".repeat(size - bare) }));
    assert_eq!(made.len(), size);
    made
}

/// What every hook that ends well does: succeeds, and says nothing where an agent reads it.
fn quiet(hooked: &Hooked, what: &str) {
    assert_eq!(hooked.code, 0, "{what}: a hook never fails the agent that runs it");
    assert_eq!(hooked.printed, "", "{what}: nothing is printed on standard output");
    assert_eq!(hooked.said, "", "{what}: nothing is said on standard error, where an agent shows it");
}

fn quiet_and_quick(hooked: &Hooked, what: &str) {
    quiet(hooked, what);
    assert!(hooked.took < at_once(), "{what}: the hook ended in {:?}, which is not at once", hooked.took);
}

// ---- the cells ----------------------------------------------------------------------------------------------------------------------

#[test]
fn a_plain_report_is_told_to_the_pane_and_the_hook_ends_at_once() {
    let Some(server) = stand_in("plain", Answer::Ok) else { return };
    let hooked = Case::new("claude", &server.socket, report("UserPromptSubmit", json!({ "prompt": "Fix the parser" }))).run();
    quiet_and_quick(&hooked, "a plain report");
    let told = server.told();
    match told.as_slice() {
        [Request::Status { pane, state, task, agent, session, .. }] => {
            assert_eq!(*pane, PANE);
            assert_eq!(*state, Some(AgentState::Working));
            assert_eq!(task.as_deref(), Some("Fix the parser"));
            assert_eq!(agent.as_deref(), Some("Claude Code"));
            assert_eq!(session.as_deref(), Some("s-process"));
        }
        other => panic!("one status of the pane was to be told: {other:?}"),
    }
}

#[test]
fn a_report_of_a_mebibyte_is_told_and_one_byte_more_is_cut_and_dropped_even_when_the_agent_goes_on_writing() {
    let Some(server) = stand_in("cap", Answer::Ok) else { return };
    let cap = 1usize << 20;
    let whole = Case::new("claude", &server.socket, prompt_report_of(cap)).run();
    quiet_and_quick(&whole, "a report of exactly a mebibyte");
    assert_eq!(statuses(&server.told()).len(), 1, "a report of a mebibyte is read whole and told");
    for (what, size) in [("a report of a mebibyte and a byte", cap + 1), ("a report of four mebibytes, which the agent goes on writing", 4 * cap)] {
        let cut = Case::new("claude", &server.socket, prompt_report_of(size)).run();
        quiet_and_quick(&cut, what);
    }
    assert_eq!(statuses(&server.told()).len(), 1, "what is longer is cut, a cut report is no JSON and the pane is told nothing of it");
}

#[test]
fn a_report_cut_in_the_middle_is_no_report_and_the_hook_waits_for_the_rest_only_while_the_pipe_is_open() {
    let Some(server) = stand_in("cut", Answer::Ok) else { return };
    let whole = prompt_report_of(400);
    let half = &whole[..whole.len() / 2];
    let closed = Case::new("claude", &server.socket, half).run();
    quiet_and_quick(&closed, "an agent that closed the pipe after half of its report");
    let open = Case::new("claude", &server.socket, half).open().run();
    quiet(&open, "an agent that kept the pipe open after half of its report");
    assert!(open.took >= REPORT_SILENCE, "the hook waited for the rest as long as a pipe may be quiet, and took {:?}", open.took);
    assert!(open.took < slack_for(REPORT_SILENCE + Duration::from_secs(8)), "and then it read what had come and ended: it took {:?}", open.took);
    assert!(server.told().is_empty(), "half of a report is told to nobody");
}

#[test]
fn an_agent_that_says_nothing_is_waited_for_as_long_as_a_quiet_pipe_is_and_no_longer() {
    let Some(server) = stand_in("silence", Answer::Ok) else { return };
    let closed = Case::new("claude", &server.socket, Vec::<u8>::new()).run();
    quiet_and_quick(&closed, "an agent that closed the pipe with nothing in it");
    let open = Case::new("claude", &server.socket, Vec::<u8>::new()).open().run();
    quiet(&open, "an agent that kept the pipe open and wrote nothing");
    assert!(open.took >= REPORT_SILENCE, "the hook waited for as long as a pipe may be quiet, and took {:?}", open.took);
    assert!(open.took < slack_for(REPORT_SILENCE + Duration::from_secs(8)), "and no longer: it took {:?}", open.took);
    assert!(server.told().is_empty(), "nothing was written and nothing is told");
}

#[test]
fn a_report_that_comes_in_pieces_is_read_whole_while_the_gaps_are_shorter_than_the_quiet_that_ends_it() {
    let Some(server) = stand_in("pieces", Answer::Ok) else { return };
    let whole = prompt_report_of(300);
    let third = whole.len() / 3;
    let parts = vec![
        (Duration::ZERO, whole[..third].to_vec()),
        (Duration::from_millis(200), whole[third..2 * third].to_vec()),
        (Duration::from_millis(200), whole[2 * third..].to_vec()),
    ];
    let hooked = Case::new("claude", &server.socket, Vec::<u8>::new()).in_parts(parts).run();
    quiet(&hooked, "an agent that writes its report in three pieces");
    let told = server.told();
    assert_eq!(statuses(&told).len(), 1, "the three pieces are one report, told once: {told:?}");
}

#[test]
fn a_report_of_the_wrong_shape_is_told_to_nobody_and_the_hook_still_succeeds_without_a_word() {
    let Some(server) = stand_in("shapes", Answer::Ok) else { return };
    let mut nested = String::from(r#"{"hook_event_name":"UserPromptSubmit","prompt":"hi","x":"#);
    nested.push_str(&"[".repeat(200));
    nested.push_str(&"]".repeat(200));
    nested.push('}');
    let shapes: Vec<(&str, Vec<u8>)> = vec![
        ("words and no JSON", b"I am not a report".to_vec()),
        ("a list of reports", br#"[{"hook_event_name":"Stop"}]"#.to_vec()),
        ("a number", b"42".to_vec()),
        ("a string", br#""Stop""#.to_vec()),
        ("null", b"null".to_vec()),
        ("an object that is never closed", b"{".to_vec()),
        ("an event that is no word", br#"{"hook_event_name":7,"session_id":"s"}"#.to_vec()),
        ("an event that nobody knows", report("NoSuchEvent", json!({}))),
        ("a hundred thousand brackets", "[".repeat(100_000).into_bytes()),
        ("a report nested two hundred deep", nested.into_bytes()),
        ("bytes that are no text at all", vec![0xff, 0xfe, 0x00, 0x80]),
    ];
    for (what, bytes) in shapes {
        let hooked = Case::new("claude", &server.socket, bytes).run();
        quiet_and_quick(&hooked, what);
    }
    assert!(server.told().is_empty(), "none of them says what an agent did, and the pane is told nothing: {:?}", server.told());
}

#[test]
fn a_byte_that_is_no_text_inside_a_report_is_the_replacement_letter_and_the_report_is_still_told() {
    let Some(server) = stand_in("bytes", Answer::Ok) else { return };
    let mut bytes = br#"{"session_id":"s-process","cwd":"/nonexistent","hook_event_name":"UserPromptSubmit","prompt":"caf"#.to_vec();
    bytes.push(0xe9);
    bytes.extend_from_slice(br#" ok"}"#);
    let hooked = Case::new("claude", &server.socket, bytes).run();
    quiet_and_quick(&hooked, "a report with a byte that is not UTF-8");
    let told = server.told();
    assert_eq!(statuses(&told), vec![asked("caf\u{fffd} ok")]);
}

#[test]
fn reports_that_come_in_an_order_that_no_agent_keeps_are_told_as_they_come_and_none_is_held_back_or_joined() {
    let Some(server) = stand_in("order", Answer::Ok) else { return };
    // The end of a turn before any prompt, a step after it, a second prompt, two ends in a row, and the end and the start of a session: one program for each, as an agent runs its hooks.
    let reports = [
        report("Stop", json!({ "last_assistant_message": "All done." })),
        report("PostToolUse", json!({ "tool_name": "Read", "tool_input": { "file_path": "/nonexistent/a.rs" }, "tool_response": {} })),
        report("UserPromptSubmit", json!({ "prompt": "do the thing" })),
        report("Stop", json!({ "last_assistant_message": "Done again." })),
        report("SessionEnd", json!({ "reason": "other" })),
        report("SessionStart", json!({ "source": "startup" })),
    ];
    for (number, bytes) in reports.into_iter().enumerate() {
        let hooked = Case::new("claude", &server.socket, bytes).run();
        quiet_and_quick(&hooked, &format!("the report of place {number}"));
    }
    let told = server.told();
    assert_eq!(
        statuses(&told),
        vec![done("All done."), doing("Read a.rs"), asked("do the thing"), done("Done again."), cleared(), cleared()],
        "the hook keeps nothing between two runs: each report is said as its own words, in the order that it came, and what the pane makes of that order is the server's (`server_hook_order_tests`)"
    );
}

#[test]
fn a_flood_of_hooks_started_together_is_all_told_and_each_of_them_ends() {
    let Some(server) = stand_in("flood", Answer::Ok) else { return };
    const HOOKS: usize = 8;
    let hooked: Vec<Hooked> = std::thread::scope(|scope| {
        let started: Vec<_> = (0..HOOKS)
            .map(|number| {
                let socket = &server.socket;
                scope.spawn(move || {
                    let step = report("PostToolUse", json!({ "tool_name": "Edit", "tool_input": { "file_path": format!("/nonexistent/f{number}.rs") }, "tool_response": {} }));
                    Case::new("claude", socket, step).run()
                })
            })
            .collect();
        started.into_iter().map(|one| one.join().expect("a hook ran")).collect()
    });
    for (number, hooked) in hooked.iter().enumerate() {
        quiet(hooked, &format!("hook {number} of the flood"));
        assert!(hooked.took < slack_for(Duration::from_secs(10)), "hook {number} of the flood took {:?}", hooked.took);
    }
    let told = server.told();
    let mut got: Vec<&str> = statuses(&told).iter().filter_map(|said| said.activity).collect();
    let mut wanted: Vec<String> = (0..HOOKS).map(|number| format!("Edited f{number}.rs")).collect();
    got.sort_unstable();
    wanted.sort_unstable();
    assert_eq!(got, wanted, "every report of the flood reached the server, once");
}

#[test]
fn an_ask_is_told_as_waiting_in_one_plain_short_line_however_hostile_its_words_are() {
    let Some(server) = stand_in("asks", Answer::Ok) else { return };
    let notice = format!("\u{1b}[31mClaude needs your permission\u{1b}[0m\r\n{}", "z".repeat(5000));
    let asks = [
        ("a notice of a permission whose words are escapes and five thousand letters", report("Notification", json!({ "message": notice, "notification_type": "permission_prompt" }))),
        ("a request to run a command of nine hundred thousand letters", report("PermissionRequest", json!({ "tool_name": "Bash", "tool_input": { "command": format!("echo {}", "A".repeat(900_000)) } }))),
        ("a request to run a command that is made of controls", report("PermissionRequest", json!({ "tool_name": "Bash", "tool_input": { "command": "rm -rf \u{1b}[2J\r\n\u{7} build\u{0}" } }))),
    ];
    let names: Vec<&str> = asks.iter().map(|(what, _)| *what).collect();
    for (what, bytes) in &asks {
        let hooked = Case::new("claude", &server.socket, bytes.clone()).run();
        quiet_and_quick(&hooked, what);
    }
    let told = server.told();
    assert_eq!(told.len(), names.len(), "each ask is told once: {told:?}");
    for (request, what) in told.iter().zip(names) {
        let Request::Status { state, message, .. } = request else { panic!("{what}: a status was to be told, not {request:?}") };
        assert_eq!(*state, Some(AgentState::Waiting), "{what}");
        let message = message.as_deref().unwrap_or_else(|| panic!("{what}: the pane is told what it is asked"));
        assert!(message.chars().count() <= wire::MAX_MESSAGE, "{what}: the words are cut to one short line, not {} letters", message.chars().count());
        assert!(!message.chars().any(char::is_control), "{what}: the words hold no control character: {message:?}");
        let sent = serde_json::to_string(request).expect("a request is JSON");
        assert!(sent.len() < 8192, "{what}: what the ask makes of the command is small on the wire, and it was {} bytes", sent.len());
    }
}

#[test]
fn a_server_that_is_not_there_is_nobody_to_tell_and_the_hook_ends_at_once_and_says_nothing() {
    let folder = crate::testkit::scratch::socket_folder("hook-process-nobody", "gone.sock");
    let bytes = plain();
    let none = folder.join("none.sock");
    let hooked = Case::new("claude", &none, bytes.clone()).run();
    quiet_and_quick(&hooked, "a socket with no file");
    // A socket whose file stays when the server that made it is gone, as after a crash.
    let stale = folder.join("gone.sock");
    match std::os::unix::net::UnixListener::bind(&stale) {
        Ok(listener) => drop(listener),
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            println!("SKIPPED: this place does not let a program listen on a socket ({error})");
            return;
        }
        Err(error) => panic!("{error}"),
    }
    let hooked = Case::new("claude", &stale, bytes).run();
    quiet_and_quick(&hooked, "a socket that nobody listens at");
}

#[test]
fn a_server_that_never_answers_holds_the_hook_for_a_second_and_no_longer_and_the_agent_hears_nothing_of_it() {
    let Some(server) = stand_in("never", Answer::Never) else { return };
    let hooked = Case::new("claude", &server.socket, plain()).run();
    quiet(&hooked, "a server that does not answer");
    // Three seconds, the wait of `server::tell`, were the cost of every hook of an agent while its server was stopped; the limit of the hook is one, and this bound is under three.
    assert!(hooked.took < slack_below(Duration::from_millis(2500), Duration::from_secs(3)), "the hook gave up on the server after {:?}", hooked.took);
    assert_eq!(statuses(&server.told()).len(), 1, "the server did hear the report: it was the answer that did not come");
}

#[test]
fn a_server_that_keeps_talking_and_never_answers_does_not_hold_the_hook_past_its_own_limit() {
    let Some(server) = stand_in("chatters", Answer::Chatters) else { return };
    let hooked = Case::new("claude", &server.socket, plain()).run();
    quiet(&hooked, "a server that sends frames that are not its answer");
    assert!(hooked.took < slack_below(Duration::from_millis(2500), Duration::from_secs(3)), "the hook gave up on the server after {:?}", hooked.took);
}

#[test]
fn a_refusal_of_the_server_is_a_word_only_where_the_debug_variable_asks_for_it() {
    let Some(server) = stand_in("refuses", Answer::Refuses) else { return };
    let silent = Case::new("claude", &server.socket, plain()).run();
    quiet_and_quick(&silent, "a refusal, with no variable");
    let said = Case::new("claude", &server.socket, plain()).debug().run();
    assert_eq!(said.code, 0, "a refusal is no failure of the agent either");
    assert_eq!(said.printed, "", "the word goes to standard error and not to the answer that an agent reads");
    assert_eq!(said.said, "cursio: hook: the server is full");
}

#[test]
fn an_agent_that_wants_an_object_on_standard_output_is_given_it_whatever_its_report_was() {
    let Some(server) = stand_in("replies", Answer::Ok) else { return };
    let cases = [
        ("gemini", "a report", report("BeforeAgent", json!({ "prompt": "hi" })), "{}"),
        ("gemini", "nothing written", Vec::new(), "{}"),
        ("gemini", "words and no JSON", b"I am not a report".to_vec(), "{}"),
        ("gemini", "a report over a mebibyte", prompt_report_of(2 << 20), "{}"),
        ("cursor", "a prompt that is whole", report("beforeSubmitPrompt", json!({ "prompt": "hi" })), r#"{"continue":true}"#),
        ("cursor", "words and no JSON", b"I am not a report".to_vec(), "{}"),
    ];
    for (agent, what, bytes, wanted) in cases {
        let hooked = Case::new(agent, &server.socket, bytes).run();
        assert_eq!(hooked.code, 0, "{agent}, {what}");
        assert_eq!(hooked.printed, wanted, "{agent}, {what}: what the agent reads on standard output");
        assert_eq!(hooked.said, "", "{agent}, {what}: nothing on standard error");
    }
}

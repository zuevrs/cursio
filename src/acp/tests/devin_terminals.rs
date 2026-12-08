//! Devin CLI asks the CLIENT to run its commands (`terminal/create`, `terminal/output`, `terminal/wait_for_exit`, `terminal/kill`, `terminal/release`), which is why its card is
//! the one that would want `client_terminal` on, and why the field is still false: the switch waits for one real turn that is looked at. The lines of the stand-in of
//! `devin acp` (the handshake is what the real one answered to `initialize`; the turn is assumed) that ask for a command are carried here, so that what a Thread begun as
//! `cursio acp --client-terminal -- devin acp` does with them is read from the engine and not guessed. What these tests found:
//!
//! - The handshake of the real Devin is read as its card says: its name, no fork, images taken, and its ONE way to sign in is offered when the session wants one.
//! - A command that Devin sends as one line of shell source in `command`, with an empty `args` or none, is read by a shell and runs in the Thread's folder. That the real
//!   Devin sends its commands so is T3 Code's reading of it and was not seen here (`real_checks_owed`): the field stays false until a real turn says.
//! - A command that is a program runs in the Thread's folder, ends with the Thread, and a Stop is the cancel of the protocol: it leaves the command to the agent, which ends it
//!   with `terminal/kill`, and nothing is asked of what runs under the agent, as the card says nothing of that.
//!
//! They run the shell that the system has (`sh` on a Unix, PowerShell on Windows) in a folder of their own and no agent: the agent's side is lines that the test hears.

use super::*;
use crate::os_process;
use crate::testkit::scratch::Scratch;
use std::sync::mpsc::{self, Receiver};

/// What `devin acp` answered to `initialize`, field for field: protocol 1, the agent `affogato` titled `Devin Agent`, `loadSession`, the session capabilities
/// `additionalDirectories`, `close`, `delete` and `list` (no `resume`, no `fork`), prompts with images and embedded context, MCP over http and sse, and ONE way to sign in.
fn devin_initialize() -> Value {
    json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "affogato", "title": "Devin Agent"},
        "agentCapabilities": {
            "loadSession": true,
            "promptCapabilities": {"image": true, "embeddedContext": true},
            "mcpCapabilities": {"http": true, "sse": true},
            "sessionCapabilities": {"additionalDirectories": {}, "close": {}, "delete": {}, "list": {}},
        },
        "authMethods": [{"id": "devin-browser", "name": "Log in with browser"}],
    }})
}

/// The program that a Thread of Devin starts, as its card says it.
fn devin_command() -> Vec<String> {
    crate::vendors::VendorId::Devin.spec().default_acp_command.expect("a card with a command to start it").split_whitespace().map(str::to_string).collect()
}

fn slack() -> Duration {
    crate::testkit::slack_for(Duration::from_secs(10))
}

/// A line of shell source for the shell that the system gives a command that no shell is named for: a POSIX shell on a Unix, and on Windows the shell of a pane, which is PowerShell
/// (`os_shell::default_shell`), so the same thing is said in its words.
fn source_for(unix: &str, windows: &str) -> String {
    String::from(if cfg!(windows) { windows } else { unix })
}

/// A program and the words that make it run `line`, the form that the protocol words (`command` and `args`): `sh -c` on a Unix, PowerShell on Windows.
fn program_for(line: &str) -> (String, Vec<String>) {
    if cfg!(windows) {
        ("powershell".to_string(), ["-NoProfile", "-Command", line].map(String::from).to_vec())
    } else {
        ("sh".to_string(), ["-c", line].map(String::from).to_vec())
    }
}

/// A Thread of Devin as `cursio acp --client-terminal -- devin acp` begins it, in a folder that is there, up to the point where it can be asked something, and the way for the
/// engine to be woken when a command ends (as the program's loop does). Only the tests that run a shell use it.
struct Thread {
    talk: Talk,
    wake: Receiver<Ev>,
    folder: Scratch,
    next: u64,
}

impl Thread {
    fn new() -> Thread {
        let folder = Scratch::new("devin-terminals");
        folder.create();
        let (tx, wake) = mpsc::channel();
        let mut talk = Talk::new(Options { command: devin_command(), cwd: folder.path().to_path_buf(), client_terminal: true, ..chatty() });
        talk.engine.listen_for_tools(tx);
        talk.ev(Ev::Start);
        assert_eq!(talk.sent[0]["method"], "initialize");
        assert_eq!(talk.sent[0]["params"]["clientCapabilities"]["terminal"], json!(true), "the agent is told that this program runs its commands");
        talk.hears(devin_initialize());
        assert_eq!(talk.sent[1]["method"], "session/new");
        talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
        Thread { talk, wake, folder, next: 0 }
    }

    /// One request of the agent, as its client sends it.
    fn ask(&mut self, method: &str, mut params: Value) -> u64 {
        self.next += 1;
        let id = 900 + self.next;
        params["sessionId"] = json!("s1");
        self.talk.hears(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        id
    }

    /// What the engine has said to the request with this id, if it has.
    fn answer(&self, id: u64) -> Option<Value> {
        self.talk.sent.iter().find(|line| line["id"] == json!(id) && line.get("method").is_none()).cloned()
    }

    /// Gives the engine what the watchers send, and the clock's tick when none comes, until the request is answered.
    fn waits_for(&mut self, id: u64) -> Value {
        let deadline = Instant::now() + slack();
        loop {
            if let Some(answer) = self.answer(id) {
                return answer;
            }
            assert!(Instant::now() < deadline, "the request {id} was never answered");
            match self.wake.recv_timeout(crate::testkit::slack_for(Duration::from_millis(100))) {
                Ok(ev) => self.talk.ev(ev),
                Err(_) => self.talk.ev(Ev::Tick),
            }
        }
    }

    fn call(&mut self, method: &str, params: Value) -> Value {
        let id = self.ask(method, params);
        self.waits_for(id)
    }
}

/// Waits until `ready` says so, looking every 20 ms; a test that waits for what never comes fails with `what`.
fn within(what: &str, mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + slack();
    while !ready() {
        assert!(Instant::now() < deadline, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn the_handshake_of_devin_is_read_as_its_card_says_and_the_session_is_asked_for_without_signing_in_first() {
    let mut talk = Talk::new(Options { command: devin_command(), ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(devin_initialize());
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "its way to sign in is used when the session wants one, and not before");
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Takes { image: true })), "its prompts take images: {told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Forkable { can: false })), "it lists no `fork`: {told:?}");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { who, ready: true, .. } if who == "Devin")), "the Thread says the card's name, not `Devin Agent`: {told:?}");
}

// MENDED to the new fact (the route of Devin's card, `SignInRoute::AtTerminal`): this pinned `authenticate` with `devin-browser`, which is still what the agent is sent when the card's
// route is the agent's own (`sign_in_route.rs`). Devin's page gives a one-time code to paste (the owner, 2026-11-21) and a Thread has no place for it, so the one way that Devin lists is
// run as the card's own line, `devin auth login`, at the terminal of the pane, and Devin is never asked to `authenticate`.
#[test]
fn a_devin_that_wants_signing_in_offers_its_one_way_and_signs_in_by_its_own_line_at_the_terminal_of_the_pane() {
    // A Devin that is signed out was asked on 2026-12-08 (3000.14.30821 and 3000.16.16) and did NOT refuse `session/new` at all: it answered it and refused the first message with -32000
    // (`real_signed_out.rs`), and the Devin of 2026-11-21 refused `session/new` with `Authentication failed:` (`devin_signed_out.rs`). So `Authentication required` at `session/new` is the
    // protocol's own words and not Devin's; what is pinned here is what the engine does with the one way that the real `initialize` lists when the session is refused in them.
    let mut talk = Talk::new(Options { command: devin_command(), ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(devin_initialize());
    talk.hears(wants_signing_in(2));
    assert_eq!(talk.exit, None);
    let told = talk.heard();
    let (ask, what, title, offers) = ask_of(&told);
    assert_eq!(what, chat::AskKind::Question);
    assert_eq!(title, "Devin is not signed in");
    assert_eq!(offers, ["Log in with browser"]);
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert!(!talk.sent_methods().iter().any(|method| method == "authenticate"), "no page is driven by the agent: {:?}", talk.sent_methods());
    // `devin auth login` ends by itself, so a program that ended well is a person who is signed in. That it ends at exit 0 once the code is pasted is NOT SEEN: it was not run.
    assert_eq!((talk.logins.clone(), talk.login_programs.clone()), (vec![(vec!["auth".to_string(), "login".to_string()], Vec::new())], vec![Some("devin".to_string())]));
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Login { on: true })), "the pane shows its screen for it");
    talk.ev(Ev::LoginDone(Ok(())));
    assert_eq!(talk.sent.last().unwrap()["method"], "initialize", "the agent is begun again once it is signed in");
    let mut again = devin_initialize();
    again["id"] = json!(last_id(&talk));
    talk.hears(again);
    assert_eq!(talk.sent.last().unwrap()["method"], "session/new", "and the session is asked for after it");
    let id = talk.sent.last().unwrap()["id"].as_u64().unwrap();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"sessionId": "s1"}}));
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })));
}

/// What a command that has ended printed, by the terminal's own `terminal/wait_for_exit` and `terminal/output`: the answer of the wait and the text.
fn ends_with(thread: &mut Thread, made: &Value) -> (Value, String) {
    let terminal = made["result"]["terminalId"].as_str().unwrap_or_else(|| panic!("no terminal was made: {made}")).to_string();
    let ended = thread.call("terminal/wait_for_exit", json!({"terminalId": terminal}));
    let said = thread.call("terminal/output", json!({"terminalId": terminal}));
    (ended["result"].clone(), said["result"]["output"].as_str().expect("text").to_string())
}

#[test]
fn a_command_that_devin_sends_as_a_line_of_shell_source_is_read_by_a_shell_and_runs_in_the_threads_folder() {
    let mut thread = Thread::new();
    let here = thread.folder.path().file_name().expect("a name").to_string_lossy().into_owned();
    let line = source_for("echo hi-from-devin && pwd", "echo hi-from-devin; (Get-Location).Path");
    let (program, words) = program_for(&line);
    // `terminal/create` as the stand-in's turn `run` sends it: the whole line is the `command` and `args` is empty, or null, or not there.
    for params in [
        json!({"command": line, "args": []}),
        json!({"command": line, "args": null}),
        json!({"command": line}),
        // The same line as a program that is asked to read it: the form that the protocol words, which ran before the engine read source.
        json!({"command": program, "args": words}),
    ] {
        let made = thread.call("terminal/create", params.clone());
        let (ended, output) = ends_with(&mut thread, &made);
        assert_eq!(ended, json!({"exitCode": 0, "signal": null}), "{params}: {ended}");
        assert!(output.contains("hi-from-devin") && output.contains(&here), "{params}: {output:?}");
    }
}

#[test]
fn a_line_of_source_ends_with_the_code_it_said_and_both_of_its_outputs_are_kept() {
    let mut thread = Thread::new();
    let line = source_for("echo to-out; echo to-error >&2; exit 3", "echo to-out; [Console]::Error.WriteLine('to-error'); exit 3");
    let made = thread.call("terminal/create", json!({"command": line}));
    let (ended, output) = ends_with(&mut thread, &made);
    assert_eq!(ended, json!({"exitCode": 3, "signal": null}));
    assert!(output.contains("to-out") && output.contains("to-error"), "{output:?}");
}

#[test]
fn a_command_of_blanks_is_no_command_and_a_way_that_is_a_file_with_a_blank_in_its_folder_runs_as_that_program() {
    let mut thread = Thread::new();
    let refused = thread.call("terminal/create", json!({"command": "  \t "}));
    assert_eq!(refused["error"]["code"], json!(-32602), "{refused}");
    assert!(thread.talk.engine.terminal_groups().is_empty(), "nothing runs");
    // A shell that read this way would stop at the blank (`my`: not found); the file is what is asked for, so the program is run. It is staged whole by a rename, as a program is on
    // each system (a script that a Unix runs, a batch file on Windows): no start meets it open for writing.
    let place = thread.folder.path().join("my tools");
    std::fs::create_dir_all(&place).expect("the folder");
    let tool = crate::testkit::stage_windows::program(&place, "run", "#!/bin/sh\necho ran-as-a-program\n", "echo ran-as-a-program");
    let made = thread.call("terminal/create", json!({"command": tool.to_string_lossy()}));
    let (ended, output) = ends_with(&mut thread, &made);
    assert_eq!(ended, json!({"exitCode": 0, "signal": null}), "{ended}");
    assert!(output.contains("ran-as-a-program"), "{output:?}");
}

#[test]
fn a_line_of_source_that_is_still_running_ends_with_the_thread_and_what_its_shell_started_goes_with_it() {
    let mut thread = Thread::new();
    // `sleep` is a child of the shell that reads the line: the group of the command is what the Thread holds and ends.
    let line = source_for("echo hi-from-devin; sleep 30 && echo late", "echo hi-from-devin; Start-Sleep 30; echo late");
    let made = thread.call("terminal/create", json!({"command": line}));
    assert_eq!(made["result"]["terminalId"], json!("term-1"), "{made}");
    let groups = thread.talk.engine.terminal_groups();
    assert_eq!(groups.len(), 1, "{groups:?}");
    assert!(os_process::is_group_alive(groups[0]));
    let Thread { talk, folder, .. } = thread;
    drop(talk);
    within("the command ends with the Thread", || !os_process::is_group_alive(groups[0]));
    drop(folder);
}

#[test]
fn a_command_run_for_devin_ends_with_the_thread_and_nothing_is_left_behind() {
    let mut thread = Thread::new();
    let (program, words) = program_for(&source_for("echo hi-from-devin; sleep 30", "echo hi-from-devin; Start-Sleep 30"));
    let made = thread.call("terminal/create", json!({"command": program, "args": words}));
    assert_eq!(made["result"]["terminalId"], json!("term-1"), "{made}");
    let groups = thread.talk.engine.terminal_groups();
    assert_eq!(groups.len(), 1, "{groups:?}");
    assert!(os_process::is_group_alive(groups[0]));
    let Thread { talk, folder, .. } = thread;
    drop(talk);
    within("the command ends with the Thread", || !os_process::is_group_alive(groups[0]));
    drop(folder);
}

#[test]
fn a_stop_in_the_turn_of_a_command_is_the_cancel_of_the_protocol_and_the_agent_ends_its_own_command() {
    let mut thread = Thread::new();
    thread.talk.says(chat::Input::Say { text: "long".into(), files: Vec::new() });
    thread.talk.heard();
    assert_eq!(prompts_sent(&thread.talk), ["long"]);
    thread.talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "call-long", "title": "Run sleep 30", "kind": "execute", "status": "pending", "rawInput": {"command": "sleep 30"},
    }));
    // The ask of the permission is the usual one, and Allow once goes back by the id of the option.
    thread.talk.hears(permission_request(9001, "call-long", &ALLOW_OR_NOT));
    let told = thread.talk.heard();
    let (ask, _, _, offers) = ask_of(&told);
    assert_eq!(offers.len(), 3, "{offers:?}");
    thread.talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!(thread.answer(9001).expect("the ask is answered")["result"]["outcome"], json!({"outcome": "selected", "optionId": "once"}));
    let (program, words) = program_for(&source_for("echo started; sleep 30", "echo started; Start-Sleep 30"));
    let made = thread.call("terminal/create", json!({"command": program, "args": words}));
    let terminal = made["result"]["terminalId"].as_str().unwrap_or_else(|| panic!("no terminal was made: {made}")).to_string();
    let groups = thread.talk.engine.terminal_groups();
    assert_eq!(groups.len(), 1, "{groups:?}");
    // What a Stop is for an agent that runs its commands through the client: the cancel of the turn, and nothing done to the command.
    thread.talk.says(chat::Input::Cancel);
    assert!(thread.talk.sent.iter().any(|line| line["method"] == "session/cancel" && line["params"]["sessionId"] == "s1"), "{:?}", thread.talk.sent_methods());
    assert!(os_process::is_group_alive(groups[0]), "the engine does not end the command of an agent for it: that is `terminal/kill`, which the agent sends");
    assert!(thread.talk.tree_acts.is_empty(), "nothing is asked of what runs under the agent: the card says nothing of what its Stop leaves");
    // What the stand-in does on the cancel: kills the terminal, lets go of it, and ends the turn `cancelled`.
    assert_eq!(thread.call("terminal/kill", json!({"terminalId": terminal}))["result"], json!({}));
    assert_eq!(thread.call("terminal/release", json!({"terminalId": terminal}))["result"], json!({}));
    within("the command ends by the agent's kill", || !os_process::is_group_alive(groups[0]));
    let prompt = thread.talk.sent.iter().find(|line| line["method"] == "session/prompt").expect("the prompt")["id"].clone();
    thread.talk.hears(json!({"jsonrpc": "2.0", "id": prompt, "result": {"stopReason": "cancelled"}}));
    let told = thread.talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Stopped, .. })), "{told:?}");
}

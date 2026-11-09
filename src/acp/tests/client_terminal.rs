//! The client's terminal (fix188 t3, b764): an agent that is told `terminal: true` asks this program to run a command (`terminal/create`), to say what it has
//! printed (`terminal/output`), to wait for it (`terminal/wait_for_exit`), to kill it (`terminal/kill`) and to let go of it (`terminal/release`). It is a spike
//! behind `cursio acp --client-terminal`: no card says true, so these tests are the proof that the five calls do what the schema on disk says, that a call for a
//! terminal that is not there is an error and never a wait, and that nothing is left running when the Thread is over. They run real `sh` and `sleep` in a folder of
//! their own and no agent: the agent's side is lines that the test hears. The pure parts (the tail that is kept, the cut at a letter) are tested in the module.

use super::*;
#[cfg(unix)]
use crate::os_process;
use crate::testkit::scratch::Scratch;
use std::sync::mpsc::{self, Receiver};

/// A Thread whose agent was told that this program runs its commands, in a folder that is there, and the way for the engine to be woken when a
/// command ends (as the program's loop does).
pub(super) struct Run {
    pub(super) talk: Talk,
    wake: Receiver<Ev>,
    // The folder goes when this does; the tests that are for a Unix say where it is.
    #[cfg(unix)]
    folder: Scratch,
    #[cfg(not(unix))]
    _folder: Scratch,
    next: u64,
}

fn slack() -> Duration {
    crate::testkit::slack_for(Duration::from_secs(10))
}

/// Waits until `ready` says so, looking every 20 ms; a test that waits for what never comes fails with `what`.
#[cfg(unix)]
fn within(what: &str, mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + slack();
    while !ready() {
        assert!(Instant::now() < deadline, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

impl Run {
    pub(super) fn new() -> Run {
        let folder = Scratch::new("client-terminal");
        folder.create();
        let (tx, wake) = mpsc::channel();
        let mut talk = Talk::new(Options { cwd: folder.path().to_path_buf(), client_terminal: true, ..chatty() });
        talk.engine.listen_for_tools(tx);
        talk.up();
        Run { talk, wake, #[cfg(unix)] folder, #[cfg(not(unix))] _folder: folder, next: 0 }
    }

    /// One request of the agent, as its client sends it; the answer is read by `answer` or waited for by `waits_for`.
    fn ask(&mut self, method: &str, mut params: Value) -> u64 {
        self.next += 1;
        let id = 700 + self.next;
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

    pub(super) fn call(&mut self, method: &str, params: Value) -> Value {
        let id = self.ask(method, params);
        self.waits_for(id)
    }

    /// A terminal that runs `command`, by the id the engine gave it.
    #[cfg(unix)]
    pub(super) fn make(&mut self, command: &str, args: &[&str]) -> String {
        let answer = self.call("terminal/create", json!({"command": command, "args": args}));
        answer["result"]["terminalId"].as_str().unwrap_or_else(|| panic!("no terminal was made: {answer}")).to_string()
    }

    #[cfg(unix)]
    fn make_with(&mut self, command: &str, args: &[&str], more: Value) -> String {
        let mut params = json!({"command": command, "args": args});
        for (key, value) in more.as_object().expect("an object") {
            params[key] = value.clone();
        }
        let answer = self.call("terminal/create", params);
        answer["result"]["terminalId"].as_str().unwrap_or_else(|| panic!("no terminal was made: {answer}")).to_string()
    }

    #[cfg(unix)]
    fn output(&mut self, terminal: &str) -> Value {
        self.call("terminal/output", json!({"terminalId": terminal}))
    }

    /// What `terminal/output` has so far, until `ready` says that it has enough.
    #[cfg(unix)]
    fn output_until(&mut self, terminal: &str, mut ready: impl FnMut(&Value) -> bool) -> Value {
        let deadline = Instant::now() + slack();
        loop {
            let answer = self.output(terminal);
            if ready(&answer["result"]) {
                return answer["result"].clone();
            }
            assert!(Instant::now() < deadline, "the output never came to what was waited for: {answer}");
            std::thread::sleep(Duration::from_millis(30));
        }
    }
}

const SHELL: &str = "sh";

#[test]
fn the_agent_is_told_that_the_client_runs_commands_only_when_the_thread_was_begun_so() {
    for on in [true, false] {
        let mut talk = Talk::new(Options { client_terminal: on, ..chatty() });
        talk.ev(Ev::Start);
        assert_eq!(talk.sent[0]["method"], "initialize");
        assert_eq!(talk.sent[0]["params"]["clientCapabilities"]["terminal"], json!(on), "--client-terminal {on}");
    }
}

#[cfg(unix)]
#[test]
fn a_command_is_run_in_the_threads_folder_and_what_it_printed_and_how_it_ended_are_what_the_agent_asks_for() {
    let mut run = Run::new();
    let terminal = run.make(SHELL, &["-c", "pwd; printf 'one\\n'; printf 'two\\n' 1>&2; exit 3"]);
    assert_eq!(terminal, "term-1");
    let ended = run.call("terminal/wait_for_exit", json!({"terminalId": terminal}));
    assert_eq!(ended["result"], json!({"exitCode": 3, "signal": null}), "{ended}");
    let said = run.output(&terminal);
    let output = said["result"]["output"].as_str().expect("text");
    // Both of its outputs are in one, and the folder it ran in is the Thread's (the temporary folder may be a link: the name of the folder is enough).
    let here = run.folder.path().file_name().expect("a name").to_string_lossy().into_owned();
    assert!(output.contains("one") && output.contains("two") && output.contains(&here), "{output:?}");
    assert_eq!(said["result"]["truncated"], json!(false));
    assert_eq!(said["result"]["exitStatus"], json!({"exitCode": 3, "signal": null}));
    // Released, the id is no more.
    assert_eq!(run.call("terminal/release", json!({"terminalId": terminal}))["result"], json!({}));
    let after = run.output(&terminal);
    assert_eq!(after["error"]["code"], json!(-32602), "{after}");
}

#[cfg(unix)]
#[test]
fn what_it_has_printed_can_be_read_while_it_runs_and_the_wait_is_answered_when_it_ends() {
    let mut run = Run::new();
    let terminal = run.make(SHELL, &["-c", "echo first; sleep 1; echo second"]);
    let first = run.output_until(&terminal, |said| said["output"].as_str().is_some_and(|text| text.contains("first")));
    assert!(first.get("exitStatus").is_none(), "it still runs: {first}");
    assert!(!first["output"].as_str().unwrap().contains("second"));
    // The wait is held while the command runs, and answered by itself when it ends.
    let waiting = run.ask("terminal/wait_for_exit", json!({"terminalId": terminal}));
    assert!(run.answer(waiting).is_none(), "the call is held");
    let ended = run.waits_for(waiting);
    assert_eq!(ended["result"], json!({"exitCode": 0, "signal": null}), "{ended}");
    let last = run.output(&terminal);
    assert!(last["result"]["output"].as_str().unwrap().contains("second"), "{last}");
    assert_eq!(last["result"]["exitStatus"]["exitCode"], json!(0));
}

#[cfg(unix)]
#[test]
fn a_killed_command_says_the_signal_stays_readable_and_is_gone_with_its_group() {
    let mut run = Run::new();
    let terminal = run.make(SHELL, &["-c", "echo started; sleep 30"]);
    run.output_until(&terminal, |said| said["output"].as_str().is_some_and(|text| text.contains("started")));
    let groups = run.talk.engine.terminal_groups();
    assert_eq!(groups.len(), 1, "{groups:?}");
    assert_eq!(run.call("terminal/kill", json!({"terminalId": terminal}))["result"], json!({}));
    let ended = run.call("terminal/wait_for_exit", json!({"terminalId": terminal}));
    assert_eq!(ended["result"], json!({"exitCode": null, "signal": "SIGTERM"}), "{ended}");
    // Killed, not released: its output is still there, with how it ended.
    let said = run.output(&terminal);
    assert!(said["result"]["output"].as_str().unwrap().contains("started"), "{said}");
    assert_eq!(said["result"]["exitStatus"]["signal"], json!("SIGTERM"));
    within("the group of the command is gone", || !os_process::is_group_alive(groups[0]));
    assert_eq!(run.call("terminal/release", json!({"terminalId": terminal}))["result"], json!({}));
}

#[cfg(unix)]
#[test]
fn the_output_that_is_kept_is_the_end_of_it_within_the_limit_and_says_that_it_was_cut() {
    let mut run = Run::new();
    let script = "i=0; while [ $i -lt 500 ]; do echo 0123456789012345678901234567890123456789; i=$((i+1)); done; echo THE-END";
    let terminal = run.make_with(SHELL, &["-c", script], json!({"outputByteLimit": 1000}));
    run.call("terminal/wait_for_exit", json!({"terminalId": terminal}));
    let said = run.output(&terminal);
    let output = said["result"]["output"].as_str().expect("text");
    assert!(output.len() <= 1000 && output.len() > 900, "{} bytes", output.len());
    assert!(output.ends_with("THE-END\n"), "the end of it is kept: {output:?}");
    assert_eq!(said["result"]["truncated"], json!(true));
    // No limit, nothing cut.
    let whole = run.make(SHELL, &["-c", "echo short"]);
    run.call("terminal/wait_for_exit", json!({"terminalId": whole}));
    let said = run.output(&whole);
    assert_eq!((said["result"]["output"].as_str(), said["result"]["truncated"].as_bool()), (Some("short\n"), Some(false)), "{said}");
}

#[cfg(unix)]
#[test]
fn a_cut_never_lands_inside_a_letter_even_when_that_leaves_less_than_the_limit() {
    let mut run = Run::new();
    // 600 letters of two bytes and a line end: 1,201 bytes, of which the last 1,000 would begin in the middle of a letter.
    let terminal = run.make_with(SHELL, &["-c", "i=0; while [ $i -lt 600 ]; do printf '\\303\\251'; i=$((i+1)); done; echo"], json!({"outputByteLimit": 1000}));
    run.call("terminal/wait_for_exit", json!({"terminalId": terminal}));
    let said = run.output(&terminal);
    let output = said["result"]["output"].as_str().expect("text");
    assert!(!output.contains('\u{fffd}'), "a letter was broken");
    assert!(output.len() <= 1000 && output.len() >= 998, "{} bytes", output.len());
    assert!(output.trim_end().chars().all(|letter| letter == '\u{e9}'), "{output:?}");
    assert_eq!(said["result"]["truncated"], json!(true));
}

#[test]
fn a_call_for_a_terminal_that_is_not_there_is_an_error_at_once_and_never_a_wait() {
    let mut run = Run::new();
    for method in ["terminal/output", "terminal/wait_for_exit", "terminal/kill", "terminal/release"] {
        let id = run.ask(method, json!({"terminalId": "term-999"}));
        let answer = run.answer(id).unwrap_or_else(|| panic!("{method} was held for a terminal that is not there"));
        assert_eq!(answer["error"]["code"], json!(-32602), "{method}: {answer}");
        assert!(answer["error"]["message"].as_str().unwrap().contains("term-999"), "{answer}");
    }
    // A request that has no id of a terminal is bad in the same way, and one with no command makes none.
    let none = run.call("terminal/output", json!({}));
    assert_eq!(none["error"]["code"], json!(-32602), "{none}");
    let empty = run.call("terminal/create", json!({}));
    assert_eq!(empty["error"]["code"], json!(-32602), "{empty}");
    assert!(run.talk.engine.terminal_groups().is_empty());
}

#[test]
fn a_program_that_is_not_there_and_a_folder_that_is_not_absolute_are_told_and_run_nothing() {
    let mut run = Run::new();
    let missing = run.call("terminal/create", json!({"command": "no-such-program-for-the-test"}));
    assert_eq!(missing["error"]["code"], json!(-32603), "{missing}");
    assert!(missing["error"]["message"].as_str().unwrap().contains("no-such-program-for-the-test"), "{missing}");
    let relative = run.call("terminal/create", json!({"command": "echo", "cwd": "sub"}));
    assert_eq!(relative["error"]["code"], json!(-32602), "{relative}");
    let bad_env = run.call("terminal/create", json!({"command": "echo", "env": [{"name": "A=B", "value": "x"}]}));
    assert_eq!(bad_env["error"]["code"], json!(-32602), "{bad_env}");
    assert!(run.talk.engine.terminal_groups().is_empty());
}

#[cfg(unix)]
#[test]
fn the_variables_and_the_folder_of_the_request_are_used() {
    // That the key of the pane is not handed on is looked at in the script (`client_terminal_gui.sh`), where a pane has one.
    let mut run = Run::new();
    std::fs::create_dir(run.folder.path().join("sub")).unwrap();
    let sub = run.folder.path().join("sub");
    let terminal = run.make_with(SHELL, &["-c", "pwd; echo FOO=$FOO"], json!({"env": [{"name": "FOO", "value": "bar"}], "cwd": sub.to_str().unwrap()}));
    run.call("terminal/wait_for_exit", json!({"terminalId": terminal}));
    let said = run.output(&terminal);
    let output = said["result"]["output"].as_str().expect("text");
    assert!(output.contains("/sub\n") && output.contains("FOO=bar\n"), "{output:?}");
}

#[cfg(unix)]
#[test]
fn a_wait_that_is_held_when_its_terminal_is_released_is_answered_with_an_error_and_the_command_is_ended() {
    let mut run = Run::new();
    let terminal = run.make(SHELL, &["-c", "sleep 30"]);
    let groups = run.talk.engine.terminal_groups();
    let waiting = run.ask("terminal/wait_for_exit", json!({"terminalId": terminal}));
    assert!(run.answer(waiting).is_none());
    let released = run.call("terminal/release", json!({"terminalId": terminal}));
    assert_eq!(released["result"], json!({}));
    let told = run.answer(waiting).expect("the held call was answered by the release");
    assert_eq!(told["error"]["code"], json!(-32602), "{told}");
    within("the command of a released terminal ends", || !os_process::is_group_alive(groups[0]));
}

#[cfg(unix)]
#[test]
fn a_thread_that_ends_with_a_command_running_leaves_nothing_behind() {
    let mut run = Run::new();
    run.make(SHELL, &["-c", "sleep 30"]);
    run.make(SHELL, &["-c", "echo kept; sleep 30"]);
    let groups = run.talk.engine.terminal_groups();
    assert_eq!(groups.len(), 2, "{groups:?}");
    assert!(groups.iter().all(|group| os_process::is_group_alive(*group)));
    let Run { talk, folder, .. } = run;
    drop(talk);
    within("every command ends with the Thread", || groups.iter().all(|group| !os_process::is_group_alive(*group)));
    drop(folder);
}

#[cfg(unix)]
#[test]
fn an_agent_that_is_gone_takes_the_commands_it_asked_for_with_it_and_nothing_waits_for_them() {
    let mut run = Run::new();
    let terminal = run.make(SHELL, &["-c", "sleep 30"]);
    let groups = run.talk.engine.terminal_groups();
    let waiting = run.ask("terminal/wait_for_exit", json!({"terminalId": terminal}));
    run.talk.ev(Ev::Gone(Some(1)));
    within("the command ends when the agent is gone", || !os_process::is_group_alive(groups[0]));
    assert!(run.answer(waiting).is_none(), "the agent is gone: nothing is said to it");
}

#[test]
fn a_thread_that_did_not_say_it_runs_commands_refuses_the_calls_as_it_ever_did_and_runs_nothing() {
    let folder = Scratch::new("client-terminal-off");
    folder.create();
    let made = folder.path().join("made-by-the-agent");
    let mut talk = Talk::new(Options { cwd: folder.path().to_path_buf(), ..chatty() });
    talk.up();
    for (at, method) in ["terminal/create", "terminal/output", "terminal/wait_for_exit", "terminal/kill", "terminal/release"].into_iter().enumerate() {
        let params = json!({"sessionId": "s1", "command": SHELL, "args": ["-c", format!("touch {}", made.display())], "terminalId": "term-1"});
        talk.hears(json!({"jsonrpc": "2.0", "id": 800 + at, "method": method, "params": params}));
        let answer = talk.sent.last().unwrap();
        assert_eq!((answer["id"].as_u64(), answer["error"]["code"].as_i64()), (Some(800 + at as u64), Some(-32601)), "{method}: {answer}");
    }
    std::thread::sleep(Duration::from_millis(200));
    assert!(!made.exists(), "the agent made a file");
    assert!(talk.engine.terminal_groups().is_empty());
}

#[cfg(unix)]
#[test]
fn a_tool_call_that_shows_a_terminal_is_a_row_and_nothing_breaks() {
    // What the Thread shows for `{"type":"terminal","terminalId":...}` in the content of a call is its title and its state and NO lines: `details_of`
    // reads `diff` and `content` only. The row is not broken by it (the report of fix188 t3 says what showing the lines would take).
    let mut run = Run::new();
    let terminal = run.make(SHELL, &["-c", "echo row-line"]);
    run.talk.says(chat::Input::Say { text: "run it".into(), files: Vec::new() });
    run.talk.heard();
    run.talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "run-1", "title": "Run echo row-line", "kind": "execute", "status": "in_progress",
        "content": [{"type": "terminal", "terminalId": terminal}], "rawInput": {"command": "echo row-line"},
    }));
    run.call("terminal/wait_for_exit", json!({"terminalId": terminal}));
    run.talk.update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "run-1", "status": "completed", "content": [{"type": "terminal", "terminalId": terminal}],
    }));
    let told = run.talk.heard();
    let began = told.iter().find_map(|event| match event {
        chat::Event::ToolBegan { id, title, kind, .. } if id == "run-1" => Some((title.clone(), kind.clone())),
        _ => None,
    });
    assert_eq!(began, Some(("Run echo row-line".to_string(), "execute".to_string())), "{told:?}");
    let ended = told.iter().find_map(|event| match event {
        chat::Event::ToolEnded { id, ok, details, .. } if id == "run-1" => Some((*ok, details.len())),
        _ => None,
    });
    assert_eq!(ended, Some((true, 0)), "the row ends well and has no lines of the terminal: {told:?}");
}

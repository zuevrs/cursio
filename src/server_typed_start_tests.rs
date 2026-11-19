//! A line that an agent or a plugin types into a person's plain shell is a start (b2680). The cap on a helper's power (`server_power.rs`) looked at the
//! starts that name themselves (`Request::Launch`, `Request::OpenTab`, a plugin's `agents.start` and `panes.spawn`), and an agent that typed
//! `claude --dangerously-skip-permissions` into a shell with `cursio send` (or the MCP tool `pane_send`, or a plugin's `panes.send`) started the same agent with
//! the same power through the door that was not looked at. Now the text is read as a start line is, and held to the cap of the Manager that typed it:
//!
//! - `Request::Say` from an agent's pane into a pane that is no agent's is read by `vendors::power::asked_by` and refused in the words of every other
//!   refusal of the cap, and the windows are told as they are for a start; a line that asks for nothing known, or for no more than the Manager has, is typed
//!   as before, and so is whatever a person types (no sender, or a plain shell as the sender);
//! - text that is typed at an AGENT's pane is a prompt and not a start, and is not read;
//! - a plugin's `panes.send`, `agents.prompt` and `agents.answer` at a plain shell are read as a plugin's start is, which names no agent as its Manager
//!   and so may ask for no more than an agent that asks first.
//!
//! The panes are the server's test panes (no program, no terminal), and what the Manager was started with is said by `set_test_words`. What an agent types
//! into the shell comes out of the pane's channel, so a refusal is a line that did not come out of it.

use super::power_cap::set_test_words;
use super::*;
use crate::plugin_proto::{ERR_REFUSED, HostCall};

/// The Manager (an agent's pane), the plain shell where a person is, and an agent's pane that a prompt is typed at. The numbers are unusual: a pane's
/// number is the key of stores that every test of the binary shares.
const MANAGER: u32 = 3610;
const SHELL: u32 = 3611;
const HELPER: u32 = 3612;

// What the Manager is: Claude in plan mode asks for every permission (`Safe`), codex in `--full-auto` changes files without asking (`Edits`), and Claude with
// `--dangerously-skip-permissions` asks for nothing (`Full`).
const SAFE: &[&str] = &["claude", "--permission-mode", "plan"];
const EDITS: &[&str] = &["codex", "--full-auto"];
const FULL: &[&str] = &["claude", "--dangerously-skip-permissions"];
const SAFE_LINE: &str = "claude --permission-mode plan";
const EDITS_LINE: &str = "codex --full-auto";
const FULL_LINE: &str = "claude --dangerously-skip-permissions";

/// How long a test waits for the line that the server types.
const WITHIN: Duration = Duration::from_secs(5);

/// How long a test waits to say that not a byte came: a refusal is told at once.
const NONE: Duration = Duration::from_millis(300);

struct Seat {
    server: Arc<Server>,
    window: Arc<Client>,
    queue: mpsc::Receiver<Frame>,
    /// What is typed into the person's shell, and into the agent's pane, comes out here.
    shell: mpsc::Receiver<Vec<u8>>,
    helper: mpsc::Receiver<Vec<u8>>,
}

/// A server with the Manager (started with `words`), a person's plain shell, an agent's pane under the Manager, and a window that hears the server.
fn seat(words: &[&str]) -> Seat {
    let server = Server::new_test_server();
    let _manager = server.add_test_pane(MANAGER, None, "claude", None);
    let shell = server.add_test_shell(SHELL);
    let helper = server.add_test_pane(HELPER, Some(MANAGER), "claude", None);
    set_test_words(MANAGER, words);
    let (window, queue) = light_tests::window(1);
    lock(&server.clients).push(window.clone());
    Seat { server, window, queue, shell, helper }
}

fn refusal(asked: &str) -> String {
    format!("refused: a helper does not get more power than its Manager: it asked {asked} and pane-{MANAGER} has less; ask the user to start it")
}

/// What a plugin that names no agent as its Manager is told when it asks for `asked`.
fn plugin_refusal(asked: &str) -> String {
    format!("refused: a plugin that names no agent as its Manager starts only agents that ask before they act: plugin demo asked {asked}; ask the user to start it")
}

/// Everything the window has been told since it was last asked.
fn heard(queue: &mpsc::Receiver<Frame>) -> Vec<Reply> {
    queue
        .try_iter()
        .filter_map(|frame| {
            let mut bytes = &frame[..];
            match wire::read_raw(&mut bytes).ok()?.into_outgoing().ok()? {
                wire::Outgoing::Reply(reply) => Some(reply),
                _ => None,
            }
        })
        .collect()
}

/// What `handle` is asked when an agent in `from` (none: a command line that no pane runs) sends `text` to `pane` (`cursio send`, the MCP tool `pane_send`),
/// and what was told to the window and to the one who asked.
fn say(seat: &Seat, pane: u32, text: &str, enter: bool, from: Option<u32>) -> Vec<Reply> {
    let _ = heard(&seat.queue);
    let request = Request::Say { pane, text: text.into(), enter, from, when_idle: false, force: false };
    assert!(seat.server.handle(&seat.window, request), "the connection goes on after a refusal");
    heard(&seat.queue)
}

fn error_of(replies: &[Reply]) -> Option<String> {
    replies.iter().find_map(|reply| match reply {
        Reply::Error { pane: None, message } => Some(message.clone()),
        _ => None,
    })
}

/// What reached `receiver`: the first piece that the server typed, as text.
fn typed(receiver: &mpsc::Receiver<Vec<u8>>) -> Option<String> {
    receiver.recv_timeout(WITHIN).ok().map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

#[test]
fn a_line_that_an_agent_types_into_a_plain_shell_is_a_start_and_meets_the_cap_of_its_manager() {
    let lines = [
        (EDITS_LINE, "to change files without asking"),
        (FULL_LINE, "for full access"),
        ("codex -s danger-full-access", "for full access"),
        ("gemini --yolo", "for full access"),
        // Behind a `cd` and a wrapper, as a start line reads.
        ("cd src && sh -c 'claude --dangerously-skip-permissions'", "for full access"),
    ];
    for (line, asked) in lines {
        // With the Return, and without: the line is finished by the next write, and what is waiting for it asks for the same.
        for enter in [true, false] {
            let seat = seat(SAFE);
            let replies = say(&seat, SHELL, line, enter, Some(MANAGER));
            assert_eq!(error_of(&replies), Some(refusal(asked)), "{line} (enter {enter})");
            let told = replies.iter().any(|reply| matches!(reply, Reply::Refused { parent: MANAGER, message } if *message == refusal(asked)));
            assert!(told, "the windows are told as they are for a start: {line} (enter {enter}): {replies:?}");
            assert!(seat.shell.recv_timeout(NONE).is_err(), "not a byte reached the shell: {line} (enter {enter})");
        }
    }
    // An agent that cannot be found is an agent that asks first, as `check_power` takes it for a start.
    let seat = seat(SAFE);
    let replies = say(&seat, SHELL, EDITS_LINE, true, Some(999));
    assert!(error_of(&replies).is_some_and(|said| said.starts_with("refused: a helper does not get more power than its Manager: it asked to change files")), "{replies:?}");
    assert!(seat.shell.recv_timeout(NONE).is_err());
}

#[test]
fn what_a_manager_may_start_it_may_type_and_no_more() {
    // The same lines, the same Managers and the same answers as a start of `agents.start` is given (`server_power_tests.rs`).
    let cases: [(&[&str], &str, Option<&str>); 8] = [
        (SAFE, SAFE_LINE, None),
        (EDITS, EDITS_LINE, None),
        (EDITS, FULL_LINE, Some("for full access")),
        (FULL, FULL_LINE, None),
        (FULL, EDITS_LINE, None),
        (FULL, "gemini --yolo", None),
        (SAFE, EDITS_LINE, Some("to change files without asking")),
        (SAFE, FULL_LINE, Some("for full access")),
    ];
    for (words, line, asked) in cases {
        let seat = seat(words);
        let replies = say(&seat, SHELL, line, true, Some(MANAGER));
        match asked {
            Some(asked) => {
                assert_eq!(error_of(&replies), Some(refusal(asked)), "{words:?} types {line}");
                assert!(seat.shell.recv_timeout(NONE).is_err(), "{words:?} types {line}: not a byte");
            }
            None => {
                assert_eq!(error_of(&replies), None, "{words:?} types {line}: {replies:?}");
                assert!(typed(&seat.shell).is_some_and(|bytes| bytes.contains(line)), "{words:?} types {line}: the line reached the shell");
            }
        }
    }
}

#[test]
fn a_line_that_asks_for_nothing_known_is_typed_as_before() {
    for line in ["cargo test", "ls -la", "codex", "echo hello", "git status --short", ""] {
        let seat = seat(SAFE);
        let replies = say(&seat, SHELL, line, true, Some(MANAGER));
        assert_eq!(error_of(&replies), None, "{line:?}: {replies:?}");
        if !line.is_empty() {
            assert!(typed(&seat.shell).is_some_and(|bytes| bytes.contains(line)), "{line:?} reached the shell");
        }
    }
}

#[test]
fn a_person_types_what_they_like() {
    // A command line that no pane runs (`from: None`), and one that a plain shell runs (a person's own), are not an agent's request: the same
    // line that a Manager in plan mode is refused is typed.
    for from in [None, Some(SHELL)] {
        let seat = seat(SAFE);
        let replies = say(&seat, SHELL, FULL_LINE, true, from);
        assert_eq!(error_of(&replies), None, "from {from:?}: {replies:?}");
        assert!(typed(&seat.shell).is_some_and(|bytes| bytes.contains(FULL_LINE)), "from {from:?}");
    }
}

#[test]
fn text_for_an_agent_is_a_prompt_and_not_a_start() {
    let seat = seat(SAFE);
    // `check_power` itself, so that nothing else the typing guard thinks of an agent's pane is in the answer.
    for pane in [HELPER, 999] {
        let request = Request::Say { pane, text: FULL_LINE.into(), enter: true, from: Some(MANAGER), when_idle: false, force: false };
        assert_eq!(seat.server.check_power(&request), Ok(()), "pane {pane}");
    }
    // And through the door: the prompt reaches the helper.
    let replies = say(&seat, HELPER, FULL_LINE, true, Some(MANAGER));
    assert_eq!(error_of(&replies), None, "{replies:?}");
    assert!(typed(&seat.helper).is_some_and(|bytes| bytes.contains(FULL_LINE)), "the prompt reached the agent");
}

/// A plugin's call, as `handle_plugin_call` takes it.
fn call(server: &Arc<Server>, host: HostCall) -> Result<serde_json::Value, (String, String)> {
    server.handle_plugin_call("demo", host)
}

#[test]
fn a_plugins_text_in_a_plain_shell_is_a_start_and_may_ask_no_more_than_an_agent_that_asks_first() {
    let doors = |line: &str, door: usize| match door {
        0 => HostCall::PanesSend { pane: SHELL, text: line.into(), enter: true },
        1 => HostCall::PanesSend { pane: SHELL, text: line.into(), enter: false },
        2 => HostCall::AgentsPrompt { pane: SHELL, text: line.into() },
        _ => HostCall::AgentsAnswer { pane: SHELL, option: Some(line.into()), label: None },
    };
    for (line, asked) in [(FULL_LINE, "for full access"), (EDITS_LINE, "to change files without asking"), ("gemini --yolo", "for full access")] {
        for door in 0..4 {
            let seat = seat(FULL);
            let said = call(&seat.server, doors(line, door));
            assert_eq!(said, Err((ERR_REFUSED.to_string(), plugin_refusal(asked))), "{line}, door {door}");
            assert!(seat.shell.recv_timeout(NONE).is_err(), "not a byte reached the shell: {line}, door {door}");
        }
    }
    // What asks first, or names no agent, is typed as before.
    for line in [SAFE_LINE, "cargo test", "ls"] {
        for door in 0..3 {
            let seat = seat(FULL);
            let said = call(&seat.server, doors(line, door));
            assert!(said.is_ok(), "{line}, door {door}: {said:?}");
            assert!(typed(&seat.shell).is_some_and(|bytes| bytes.contains(line)), "{line}, door {door}: the line reached the shell");
        }
    }
}

#[test]
fn a_plugins_prompt_to_an_agent_is_not_a_start() {
    let seat = seat(SAFE);
    let said = call(&seat.server, HostCall::AgentsPrompt { pane: HELPER, text: FULL_LINE.into() });
    assert!(said.is_ok(), "{said:?}");
    assert!(typed(&seat.helper).is_some_and(|bytes| bytes.contains(FULL_LINE)), "the prompt reached the agent");
}

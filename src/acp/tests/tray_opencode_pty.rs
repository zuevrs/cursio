//! OpenCode's manager of terminals (`VendorAcpQuirks::own_programs`, `running::Look::own`), which it starts in the call of the first command that goes to the background and keeps to the end of the session
//! (`opencode-pty`, SEEN on a real run of 2026-12-09), is the agent's own machinery: the tray lists the program of the command and not the manager, and once that program has ended the Thread may be let go
//! to sleep. A server that a command started under the manager is still what the command left. The looks are made up, as a program of the pane would read them.

use super::helper_words_cursor::ends_the_turn;
use super::*;
use crate::chat::{Event, Input};
use crate::running::Seen;

/// The system's clock at engine time zero: a process that began at engine second `n` has `EPOCH + n` for its start.
const EPOCH: u64 = 5_000_000;

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

fn completed(id: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed"})
}

/// One process of the tree; `began` is the engine second it began at (before zero: before the engine began).
fn process(pid: i32, ppid: i32, began: i64, name: &str) -> Seen {
    Seen { pid, ppid, started: EPOCH.saturating_add_signed(began), name: name.to_string(), folder: Some("/work".to_string()), tail: Vec::new() }
}

/// A look at `seen` made now: the system's clock keeps the engine's time.
fn looks(talk: &mut Talk, seen: Vec<Seen>) {
    let unix = EPOCH + talk.now.as_secs();
    talk.ev(Ev::Procs { unix, seen });
}

/// The names of the programs of the list that the window was last told, if it was told one.
fn running_names(told: &[Event]) -> Option<Vec<String>> {
    told.iter().rev().find_map(|event| match event {
        Event::Running { items } => Some(items.iter().map(|row| row.name.clone()).collect()),
        _ => None,
    })
}

/// The tree of the run that was seen: the agent's program and the one under it from before the engine began, and, begun in the call of the command, the manager of terminals with the program of the command
/// under it (none once that has ended).
fn the_tree(command: Option<&str>) -> Vec<Seen> {
    let mut procs = vec![process(100, 1, -30, "opencode"), process(101, 100, -30, "opencode.exe"), process(102, 101, 1, "opencode-pty")];
    procs.extend(command.map(|name| process(103, 102, 1, name)));
    procs
}

/// A Thread of OpenCode, which comes back to its session when it is let go, whose agent ran one command that went to the background (a call from the start of the turn, two seconds long), and whose turn is over.
fn after_a_background_command() -> Talk {
    let mut talk = Talk::new(Options { command: vec!["opencode".into(), "acp".into()], ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.says(Input::Say { text: "start the server".into(), files: Vec::new() });
    talk.update(call("c1", "sleep 12", "execute", "in_progress"));
    talk.later(secs(2));
    talk.update(completed("c1"));
    ends_the_turn(&mut talk);
    talk.heard();
    talk
}

#[test]
fn the_manager_that_opencode_starts_for_its_commands_is_no_program_that_a_command_left_and_the_thread_may_sleep_once_the_command_has_ended() {
    let mut talk = after_a_background_command();
    for later in [1, 2, 20] {
        talk.later(secs(later));
        looks(&mut talk, the_tree(Some("sleep")));
    }
    let told = talk.heard();
    assert_eq!(running_names(&told), Some(vec!["sleep".to_string()]), "the program of the command is the row, by its own name, and the manager is none: {told:?}");
    talk.says(Input::Sleep);
    assert_eq!(talk.sleeps, 0, "the program that the command left is in the agent's group, and the agent is not let go of while it runs");

    talk.later(secs(2));
    looks(&mut talk, the_tree(None));
    let told = talk.heard();
    assert_eq!(running_names(&told), Some(Vec::new()), "the command ended: the window is told that nothing is left: {told:?}");
    talk.later(secs(60));
    looks(&mut talk, the_tree(None));
    talk.says(Input::Sleep);
    assert_eq!(talk.sleeps, 1, "the manager stays for the whole session and is the agent's own: it does not keep the Thread awake");
}

#[test]
fn a_server_that_a_command_started_under_the_manager_is_still_listed_by_its_own_name_and_keeps_the_thread_awake() {
    let mut talk = after_a_background_command();
    for later in [1, 2, 20, 60] {
        talk.later(secs(later));
        looks(&mut talk, the_tree(Some("npm run dev")));
    }
    let told = talk.heard();
    assert_eq!(running_names(&told), Some(vec!["npm run dev".to_string()]), "{told:?}");
    talk.says(Input::Sleep);
    assert_eq!(talk.sleeps, 0, "a server that a command left is not the agent's own: the Thread is not let go of while it runs");
}

//! What the engine tells of the agent's OWN machinery, apart from what its commands left (b2648; the first list is `tray.rs`): a process that began when no
//! command ran and that stays (its runner of scripts, the servers of its plugins) is told as `Event::OwnRunning`, again to a window that comes late, and it
//! is never a program that a press could stop and never a reason to keep the agent awake. The looks are made up, as a program of the pane would read them.

use super::*;
use crate::chat::{ChatLog, Event, Input};
use crate::running::{Left, Seen, StopState};

/// The system's clock at engine time zero: a process that began at engine second `n` has `EPOCH + n` for its start.
const EPOCH: u64 = 4_000_000;

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

fn completed(id: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed"})
}

fn process(pid: i32, began: u64, name: &str) -> Seen {
    Seen { pid, ppid: 1, started: EPOCH + began, name: name.to_string(), folder: Some("/work/web".to_string()), tail: vec!["ready".to_string()] }
}

/// A look at `seen` made now: the system's clock keeps the engine's time.
fn looks(talk: &mut Talk, seen: Vec<Seen>) {
    let unix = EPOCH + talk.now.as_secs();
    talk.ev(Ev::Procs { unix, seen });
}

fn running_of(told: &[Event]) -> Option<Vec<Left>> {
    told.iter().rev().find_map(|event| match event {
        Event::Running { items } => Some(items.clone()),
        _ => None,
    })
}

fn own_of(told: &[Event]) -> Option<Vec<Left>> {
    told.iter().rev().find_map(|event| match event {
        Event::OwnRunning { items } => Some(items.clone()),
        _ => None,
    })
}

fn how_many_times_own_was_told(told: &[Event]) -> usize {
    told.iter().filter(|event| matches!(event, Event::OwnRunning { .. })).count()
}

/// A Thread whose agent ran one command, that began at the start of the turn and ended two seconds later, and that has said nothing since.
fn after_a_command() -> Talk {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("start the server".into()), ..options(true) });
    talk.up();
    talk.update(call("c1", "npm run dev", "execute", "in_progress"));
    talk.later(secs(2));
    talk.update(completed("c1"));
    talk.heard();
    talk
}

/// What is there: the agent's runner of scripts, which began half a minute before the first command, and the server that the command started.
fn the_two() -> Vec<Seen> {
    let mut helper = process(100, 0, "node_repl");
    helper.started = EPOCH - 30;
    vec![helper, process(200, 1, "npm run dev")]
}

/// The same Thread after the two have been seen for twenty seconds: the server is what the command left, and the runner has stayed long enough to be the
/// agent's own. What the window was told is not read yet.
fn with_both_told() -> Talk {
    let mut talk = after_a_command();
    for later in [1, 2, 20] {
        talk.later(secs(later));
        looks(&mut talk, the_two());
    }
    talk
}

#[test]
fn what_began_outside_every_command_is_told_apart_from_what_a_command_left_once_it_has_stayed() {
    let mut talk = after_a_command();
    talk.later(secs(1));
    looks(&mut talk, the_two());
    talk.later(secs(2));
    looks(&mut talk, the_two());
    let told = talk.heard();
    assert_eq!(running_of(&told).map(|rows| rows.iter().map(|row| row.pid).collect::<Vec<_>>()), Some(vec![200]), "the server that the command left is told at once: {told:?}");
    assert_eq!(how_many_times_own_was_told(&told), 0, "the runner has been seen for two seconds: a tool's child that is there for a moment is no helper");

    talk.later(secs(20));
    looks(&mut talk, the_two());
    let told = talk.heard();
    let own = own_of(&told).expect("the agent's own is told once it has stayed");
    assert_eq!(own.len(), 1, "{told:?}");
    assert_eq!((own[0].pid, own[0].name.as_str(), own[0].since), (100, "node_repl", EPOCH - 30));
    assert_eq!((own[0].folder.as_deref(), own[0].tail.as_slice(), &own[0].stop), (None, [].as_slice(), &StopState::Running), "a name and a time, and no more of it");
    assert!(running_of(&told).is_none_or(|rows| rows.iter().map(|row| row.pid).collect::<Vec<_>>() == [200]), "the first list is what it was, whenever it is told again: the runner is not in it");

    talk.later(secs(1));
    looks(&mut talk, the_two());
    assert_eq!(how_many_times_own_was_told(&talk.heard()), 0, "the same list, a moment later, is no news");

    talk.later(secs(2));
    looks(&mut talk, vec![process(200, 1, "npm run dev")]);
    assert_eq!(own_of(&talk.heard()), Some(Vec::new()), "the runner ended: the window is told that the agent has none of its own, and the line goes");
}

#[test]
fn a_window_that_comes_late_is_told_the_agents_own_again_after_what_a_command_left_and_a_reset_forgets_it() {
    let mut talk = with_both_told();
    talk.heard();
    talk.says(Input::Resend);
    let late = talk.heard();
    let at = |wanted: fn(&Event) -> bool| late.iter().position(wanted).unwrap_or_else(|| panic!("told again: {late:?}"));
    assert!(at(|event| matches!(event, Event::Running { .. })) < at(|event| matches!(event, Event::OwnRunning { .. })), "the programs a command left first, the agent's own after them");
    let (left, own) = (running_of(&late).unwrap(), own_of(&late).unwrap());
    let mut log = ChatLog::default();
    for event in late {
        log.apply(event);
    }
    assert_eq!((log.running.clone(), log.own_running.clone()), (left, own), "the window's log holds both lists as it was told them");
    log.apply(Event::Reset);
    assert!(log.running.is_empty() && log.own_running.is_empty(), "the log of a Thread that is begun again has nothing in either");
}

#[test]
fn a_press_for_a_helpers_number_touches_nothing_because_the_agents_own_is_nobodys_to_stop() {
    let mut talk = with_both_told();
    talk.heard();
    talk.says(Input::StopRun { pid: 100 });
    assert!(talk.stops.is_empty(), "the runner of scripts is in no list that a Stop reaches: {:?}", talk.stops);
    talk.says(Input::StopRun { pid: 200 });
    assert_eq!(talk.stops.len(), 1, "and the server that a command left is stopped as before");
}

/// A Thread whose agent goes back to its session, one turn behind it, waiting for the next.
fn waiting_thread() -> Talk {
    let mut talk = Talk::new(Options { command: vec!["/opt/fake/claude".into(), "--acp".into()], ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.says(Input::Say { text: "start the server".into(), files: Vec::new() });
    talk.update(call("c1", "npm run dev", "execute", "in_progress"));
    talk.later(secs(2));
    talk.update(completed("c1"));
    let prompt = talk.sent.iter().rev().find(|value| value["method"] == "session/prompt").and_then(|value| value["id"].as_u64()).expect("a prompt was sent");
    talk.hears(json!({"jsonrpc": "2.0", "id": prompt, "result": {"stopReason": "end_turn"}}));
    talk.heard();
    talk
}

#[test]
fn the_agents_own_helpers_do_not_keep_a_thread_from_sleeping_and_what_a_command_left_still_does() {
    let mut talk = waiting_thread();
    for later in [1, 2, 20] {
        talk.later(secs(later));
        looks(&mut talk, the_two());
    }
    assert!(own_of(&talk.heard()).is_some(), "the runner is the agent's own by now");
    talk.says(Input::Sleep);
    assert_eq!(talk.sleeps, 0, "the server that the command left is in the agent's group, and the agent is not let go of while it runs");

    talk.later(secs(2));
    looks(&mut talk, vec![the_two().remove(0)]);
    talk.heard();
    talk.says(Input::Sleep);
    assert_eq!(talk.sleeps, 1, "with only its own machinery there, the Thread may sleep as it did: the agent's own goes with the agent");
}

#[test]
fn the_agents_own_cross_the_wire_as_a_list_of_their_own_that_an_older_window_does_not_take_for_the_first() {
    let own = Left { pid: 7, name: "node_repl".into(), folder: None, since: EPOCH, tail: Vec::new(), stop: StopState::Running };
    let said = serde_json::to_string(&Event::OwnRunning { items: vec![own.clone()] }).unwrap();
    assert!(said.contains("\"t\":\"own_running\"") && !said.contains("stop"), "a tag of its own, and the plain program: {said}");
    assert_eq!(serde_json::from_str::<Event>(&said).unwrap(), Event::OwnRunning { items: vec![own] });
    let first = serde_json::to_string(&Event::Running { items: Vec::new() }).unwrap();
    assert!(first.contains("\"t\":\"running\""), "the first list keeps its tag, which every window knows: {first}");
}

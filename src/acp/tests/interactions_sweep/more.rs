//! The cells that the commits since 2026-11-19 added to the matrix of `interactions_sweep` (the third pass of `night_thread_interactions`): the states that a Thread can be in now and was not
//! (a message that waits for room under the limit on how many Threads work at once, a first message that waits for it, the agent signing itself in, the sign-in that is run at the terminal of
//! the pane), and the events that reach the engine now that the matrix did not make (`SendNowStopping`, `SignInAtTerminal`, an input that names its place, the end or the failure of the
//! sign-in at the terminal, what the agent writes that is no message, a look at the programs that it left, a call that was taken back, a line that was not read, and the words of the window
//! that the matrix had not said yet). Each new state is against every event, each new event against every state; the rules of a cell are those of the whole matrix (`goes_on`).
//!
//! The places of a computer are real files that are locked (`acp/places.rs`: `place-N.lock`, `os_socket::try_lock`), in a folder of the test's own; the other Thread that holds one is a lock
//! that this process holds, and lets go of it where the person goes on (`Rig::others_finish`).

use super::super::dialect_helpers::thread_of;
use super::*;
use crate::acp::places::{self, Asked, Places};
use crate::vendors::VendorId;

/// A computer on which one Thread works at a time: a folder for the places that the Threads of it take, its own, and the only place, which another Thread holds.
fn another_thread_is_at_work() -> (Scratch, PathBuf, Vec<places::Place>) {
    static MADE: AtomicUsize = AtomicUsize::new(0);
    let scratch = Scratch::new(&format!("interactions-room-{}", MADE.fetch_add(1, Ordering::Relaxed)));
    let dir = scratch.create().to_path_buf();
    let place = match places::take(&dir, 1, false) {
        Asked::Free(place) => place,
        _ => panic!("a place was free for the other Thread"),
    };
    (scratch, dir, vec![place])
}

/// A Thread that is up and waits for a message, on a computer whose only place another Thread holds, with the message sent: it waits for room.
fn a_message_waits_for_room() -> Rig {
    let (scratch, dir, others) = another_thread_is_at_work();
    let mut talk = up(claude());
    talk.engine.limit_work_by(Places::new(dir, || Some(1)));
    say(&mut talk, "work");
    assert!(talk.engine.waits_for_room(), "the message waits for room");
    let mut rig = Rig::new(talk);
    rig.answered.extend([1, 2]);
    rig.room = Some((scratch, others));
    rig
}

/// A Thread that was begun with its first message (`opts.prompt`), on a computer whose only place another Thread holds: the agent comes up, and the first message waits for room.
fn the_first_message_waits_for_room() -> Rig {
    let (scratch, dir, others) = another_thread_is_at_work();
    let mut talk = begun(Options { prompt: Some("start here".into()), ..claude() });
    talk.engine.limit_work_by(Places::new(dir, || Some(1)));
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": session_result()}));
    assert!(talk.engine.waits_for_room(), "the first message waits for room");
    let mut rig = Rig::new(talk);
    rig.answered.extend([1, 2]);
    rig.room = Some((scratch, others));
    rig
}

/// A Thread whose agent is signed out: the agent of `card` listed `ways` (each an id and a name), refused the session for want of a sign-in, and the person picked the way at `way`.
fn signed_out_and_picked(card: VendorId, ways: &[(&str, &str)], way: usize) -> Rig {
    let mut talk = begun(thread_of(card));
    talk.ev(Ev::Start);
    let listed: Vec<Value> = ways.iter().map(|(id, name)| json!({"id": id, "name": name})).collect();
    let hello = json!({"jsonrpc": "2.0", "id": last_id(&talk), "result": {"protocolVersion": 1, "agentCapabilities": {}, "authMethods": listed}});
    talk.hears(hello);
    let session = last_id(&talk);
    talk.hears(wants_signing_in(session));
    // What the window heard of the card is in its log before what it hears of the pick.
    let told = talk.heard();
    let (ask, ..) = ask_of(&told);
    let mut rig = Rig::new(talk);
    for event in told {
        rig.log.apply(event);
    }
    rig.talk.says(chat::Input::Answer { ask, choice: Some(way) });
    rig.listen();
    rig.answered.extend([1, 2]);
    rig
}

/// Codex, whose page does not end in a code: it is sent `authenticate` and the Thread waits for the person at the browser, with the terminal offered in its place (`Phase::Auth`).
fn the_agent_signs_itself_in() -> Rig {
    let rig = signed_out_and_picked(VendorId::Codex, &[("chat-gpt", "Log in with ChatGPT")], 0);
    assert_eq!(rig.talk.sent.last().expect("a request")["method"], "authenticate", "the agent is asked to sign itself in");
    rig
}

/// Grok, whose page ends in a code to paste: its own line is run at the terminal of the pane, and the Thread waits for it to end (`Phase::Login`).
fn the_sign_in_is_gone_through_at_the_terminal() -> Rig {
    let rig = signed_out_and_picked(VendorId::Grok, &[("grok.com", "Grok")], 0);
    assert_eq!(rig.talk.logins.len(), 1, "the line of the card is run at the terminal");
    rig
}

const NEW_STATES: &[(&str, Built)] = &[
    ("a message waits for room", a_message_waits_for_room),
    ("the first message waits for room", the_first_message_waits_for_room),
    ("the agent signs itself in", the_agent_signs_itself_in),
    ("the sign-in is gone through at the terminal", the_sign_in_is_gone_through_at_the_terminal),
];

// ---- the events that the matrix did not make

fn send_now_stopping(talk: &mut Talk) {
    talk.says(chat::Input::SendNowStopping { at: 0, text: "second".into() });
}

fn sign_in_at_the_terminal(talk: &mut Talk) {
    talk.says(chat::Input::SignInAtTerminal);
}

/// What a window says for the place `at` of a set of questions (or a form), as the program reads it (`chat::input_of`).
fn placed(talk: &mut Talk, at: usize, input: chat::Input) {
    talk.ev(Ev::Key(Key::Chat(chat::input_json(&chat::Input::Placed { at, input: Box::new(input) }))));
}

fn answer_for_the_first_place(talk: &mut Talk) {
    placed(talk, 0, chat::Input::Answer { ask: 1, choice: Some(0) });
}

fn pick_for_another_place(talk: &mut Talk) {
    placed(talk, 9, chat::Input::Pick { ask: 1, chosen: vec![0], text: None });
}

fn step_for_the_second_place(talk: &mut Talk) {
    placed(talk, 1, chat::Input::Step { ask: 1, to: 1, chosen: vec![0], text: None });
}

fn the_sign_in_at_the_terminal_ends(talk: &mut Talk) {
    talk.ev(Ev::LoginDone(Ok(())));
}

fn the_sign_in_at_the_terminal_fails(talk: &mut Talk) {
    talk.ev(Ev::LoginDone(Err("the program ended with code 1".into())));
}

fn the_agent_writes_what_is_no_message(talk: &mut Talk) {
    talk.ev(Ev::Noise("not a message".into()));
}

fn the_agent_writes_a_line_of_its_log(talk: &mut Talk) {
    talk.ev(Ev::Log("a line of the agent's error output".into()));
}

fn the_pane_is_resized(talk: &mut Talk) {
    talk.ev(Ev::Resize(40));
}

fn the_programs_that_the_agent_left_are_looked_at(talk: &mut Talk) {
    talk.ev(Ev::Procs { unix: NOW as u64, seen: Vec::new() });
}

fn the_commands_that_a_stop_left_end(talk: &mut Talk) {
    talk.ev(Ev::CommandsEnded { found: 1 });
}

fn the_signal_of_a_stop_fails(talk: &mut Talk) {
    talk.ev(Ev::StopFailed { pid: 4242, why: "access is denied".into() });
}

fn a_command_of_the_agent_exits(talk: &mut Talk) {
    talk.ev(Ev::TerminalExited);
}

fn a_snapshot_is_made(talk: &mut Talk) {
    talk.ev(Ev::Kept);
}

/// The last request that the engine wrote to the agent was not written: the agent does not read.
fn the_agent_does_not_read(talk: &mut Talk) {
    let last = talk.sent.iter().rev().find(|value| value.get("id").is_some() && value.get("method").is_some()).map(Value::to_string);
    if let Some(line) = last {
        talk.ev(Ev::NotRead(line));
    }
}

fn a_call_of_the_agent_is_taken_back(talk: &mut Talk) {
    talk.ev(Ev::ToolAskGone(77));
}

fn a_call_of_the_agent_holds_on(talk: &mut Talk) {
    talk.ev(Ev::ToolAskHold(77));
}

fn stop_a_helper(talk: &mut Talk) {
    talk.says(chat::Input::CancelSubagent { id: "helper-5".into() });
}

fn steer_a_helper(talk: &mut Talk) {
    talk.says(chat::Input::SteerSubagent { id: "helper-5".into(), message: "go on".into() });
}

fn read_the_tree_again(talk: &mut Talk) {
    talk.says(chat::Input::ReadTree);
}

fn read_what_a_helper_said(talk: &mut Talk) {
    talk.says(chat::Input::ReadHelper { id: "toolu_1".into(), card: "card-1".into() });
}

fn read_the_providers_to_sign_in_to(talk: &mut Talk) {
    talk.says(chat::Input::ReadLoginProviders);
}

fn sign_in_to_a_provider(talk: &mut Talk) {
    talk.says(chat::Input::SignIn { provider: "anthropic".into(), name: "Anthropic".into() });
}

fn go_to_a_turn(talk: &mut Talk) {
    talk.says(chat::Input::GoToTurn { id: "t1".into() });
}

const NEW_EVENTS: &[(&str, Happens)] = &[
    ("Send now, stopping the turn", send_now_stopping),
    ("Sign in at the terminal", sign_in_at_the_terminal),
    ("Answer, for the first place", answer_for_the_first_place),
    ("Pick, for another place", pick_for_another_place),
    ("Step, for the second place", step_for_the_second_place),
    ("The sign-in at the terminal ends", the_sign_in_at_the_terminal_ends),
    ("The sign-in at the terminal fails", the_sign_in_at_the_terminal_fails),
    ("The agent writes what is no message", the_agent_writes_what_is_no_message),
    ("The agent writes a line of its log", the_agent_writes_a_line_of_its_log),
    ("The pane is resized", the_pane_is_resized),
    ("The programs that the agent left are looked at", the_programs_that_the_agent_left_are_looked_at),
    ("The commands that a Stop left end", the_commands_that_a_stop_left_end),
    ("The signal of a Stop fails", the_signal_of_a_stop_fails),
    ("A command of the agent exits", a_command_of_the_agent_exits),
    ("A snapshot is made", a_snapshot_is_made),
    ("The agent does not read", the_agent_does_not_read),
    ("A call of the agent is taken back", a_call_of_the_agent_is_taken_back),
    ("A call of the agent holds on", a_call_of_the_agent_holds_on),
    ("Stop a helper", stop_a_helper),
    ("Steer a helper", steer_a_helper),
    ("Read the tree again", read_the_tree_again),
    ("Read what a helper said", read_what_a_helper_said),
    ("Read the providers to sign in to", read_the_providers_to_sign_in_to),
    ("Sign in to a provider", sign_in_to_a_provider),
    ("Go to a turn", go_to_a_turn),
];

/// The states of the matrix that have a git project at the gate (a cell of them is slow where a real repository is made for it: `about_other_things` says which are not).
fn in_a_project(name: &str) -> bool {
    name.starts_with("a snapshot")
}

fn old_states_without_a_project() -> Vec<(&'static str, Built)> {
    STATES.iter().filter(|(name, _)| !in_a_project(name)).copied().collect()
}

fn old_states_with_a_project() -> Vec<(&'static str, Built)> {
    STATES.iter().filter(|(name, _)| in_a_project(name)).copied().collect()
}

fn every_event() -> Vec<(&'static str, Happens)> {
    EVENTS.iter().chain(NEW_EVENTS).copied().collect()
}

#[test]
fn every_new_state_against_every_event_leaves_a_thread_that_can_go_on_and_says_nothing_twice() {
    let problems = sweep(NEW_STATES, &every_event());
    assert!(problems.is_empty(), "{} findings:\n{}", problems.len(), problems.join("\n"));
}

#[test]
fn every_new_event_against_every_old_state_but_the_two_that_make_a_repository_leaves_a_thread_that_can_go_on() {
    let problems = sweep(&old_states_without_a_project(), NEW_EVENTS);
    assert!(problems.is_empty(), "{} findings:\n{}", problems.len(), problems.join("\n"));
}

#[test]
fn every_new_event_against_the_two_states_that_make_a_repository_leaves_a_thread_that_can_go_on() {
    let problems = sweep(&old_states_with_a_project(), NEW_EVENTS);
    assert!(problems.is_empty(), "{} findings:\n{}", problems.len(), problems.join("\n"));
}

#[test]
fn the_report_of_a_helper_reaches_the_agent_from_every_new_state_when_the_thread_goes_on() {
    let lost = reports_lost(NEW_STATES);
    assert!(lost.is_empty(), "a report of a helper that nothing delivers, from: {lost:?}");
}

/// The two states in which the agent is not there: let go of, and being woken. A Thread goes on from them when the agent is back and has loaded the session, which the stand-in does with the options
/// that it made the session with (`answer_to`): the message that is sent after a Stop and the report of a helper go then, and nothing is left drawn as waiting. They are the cells of the whole
/// matrix that these states have, run alone.
fn the_agent_is_not_there() -> Vec<(&'static str, Built)> {
    let states: Vec<(&'static str, Built)> = STATES.iter().filter(|(name, _)| matches!(*name, "asleep" | "waking")).copied().collect();
    assert_eq!(states.len(), 2, "the states of the matrix in which the agent is not there: {:?}", states.iter().map(|(name, _)| *name).collect::<Vec<_>>());
    states
}

#[test]
fn a_thread_whose_agent_is_not_there_goes_on_from_every_event_that_can_reach_it() {
    let problems = sweep(&the_agent_is_not_there(), &every_event());
    assert!(problems.is_empty(), "{} findings:\n{}", problems.len(), problems.join("\n"));
}

#[test]
fn the_report_of_a_helper_reaches_the_agent_that_is_not_there_when_the_thread_goes_on() {
    let lost = reports_lost(&the_agent_is_not_there());
    assert!(lost.is_empty(), "a report of a helper that nothing delivers, from: {lost:?}");
}

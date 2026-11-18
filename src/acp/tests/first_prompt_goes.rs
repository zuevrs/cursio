//! The first message of a turn goes to the agent at once, and only what the agent asks of the window for its first tool waits for the snapshot of
//! the turn's start (b2160; it closes b1601, whose unsafe form was never built, and the half of b1603 that was left over: the commit that makes the
//! snapshot a checkpoint no longer stands between the person and the agent either). A turn that only talks waits for nothing: the 0.09 to 0.14 s that
//! the first message was held in a repository, and the 2 to 3.6 s in a folder with no git before the store was warm, are gone from what the person
//! waits for. A tool of the turn still begins only after the files are read, because the agent asks the window's leave to run it (or the window to run
//! its command) and that answer is what waits, so the way back starts from the files exactly.
//!
//! As in `echo_before_snapshot.rs` the snapshot is real (git, in a folder of its own) and held at the gate, and the engine runs on the clock that the
//! test gives it: no test here sleeps.

use super::echo_before_snapshot::{SCOPE, is_done, say, slow_chat};
use super::*;
use crate::acp::engine::gate;
use crate::checkpoint;

/// The wait for the first snapshot of a folder: ten seconds (`first_snapshot_wait.rs`).
const FIRST: Duration = Duration::from_secs(10);

/// What the engine said to the agent in answer to its request `id`: the answer itself, whether it is a result or an error.
fn answer_of(talk: &Talk, id: u64) -> Option<Value> {
    talk.sent.iter().find(|sent| sent["id"] == id && sent.get("method").is_none()).cloned()
}

/// Where in what was said to the agent the thing is, by its position.
fn at(talk: &Talk, wanted: impl Fn(&Value) -> bool) -> usize {
    talk.sent.iter().position(wanted).unwrap_or_else(|| panic!("not said to the agent: {:?}", talk.sent_methods()))
}

/// How many times a window was told that undo is off.
fn undo_off(told: &[chat::Event]) -> usize {
    told.iter().filter(|event| matches!(event, chat::Event::Quiet { key: chat::QuietKey::Undo, quiet: Some(_) })).count()
}

#[test]
fn the_prompt_goes_to_the_agent_before_the_snapshot_is_made_and_its_first_ask_for_a_tool_waits_for_it() {
    let Some((project, held, mut talk)) = slow_chat("goes") else { return println!("SKIPPED: git is not here") };
    say(&mut talk, "change things");
    // The thread of the snapshot is up and held at the gate: nothing of the folder has been read, and the agent has its message.
    held.reached(1);
    assert_eq!(prompts_sent(&talk), ["change things"], "the agent is told at once: {:?}", talk.sent_methods());
    assert!(checkpoint::scopes(&project.dir).unwrap().is_empty(), "and nothing is kept yet");
    // It begins a tool and asks the person's leave to carry it out: the card waits for the files, for no tool of the turn may begin before they are read.
    talk.update(call("t1", "Edit a.txt", "edit", "pending"));
    talk.hears(permission_request(40, "t1", &ALLOW_OR_NOT));
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "the leave is not asked yet: {told:?}");
    assert!(answer_of(&talk, 40).is_none(), "and the agent is given no answer");
    // The snapshot is made: the leave is asked now, as it came, the start is in the project's git, and the prompt went once.
    held.release();
    talk.settle();
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "{told:?}");
    let turns = checkpoint::turns(&project.dir, SCOPE).unwrap();
    assert_eq!((turns.len(), turns[0].start.is_some(), turns[0].end.is_none()), (1, true, true));
    assert_eq!(prompts_sent(&talk), ["change things"]);
}

#[test]
fn a_turn_that_only_talks_is_over_before_the_snapshot_and_nothing_waited_for_it() {
    let Some((project, held, mut talk)) = slow_chat("talks") else { return println!("SKIPPED: git is not here") };
    say(&mut talk, "hello?");
    held.reached(1);
    let finished = talk.engine.keep_probe().expect("a snapshot is being made");
    talk.heard();
    talk.update(said("hi there"));
    prompt_ends(&mut talk);
    let told = talk.heard();
    assert!(told.iter().any(is_done), "the turn is over while the folder is still held: {told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Checkpoint { .. })), "with no row under it: {told:?}");
    assert_eq!(undo_off(&told), 0, "and no word that undo is off: it asked for no tool, so there was nothing to take back: {told:?}");
    assert!(talk.engine.is_at_rest(), "nothing is at work");
    assert!(!talk.engine.keep_waits(), "and nothing is waited for");
    // The snapshot comes after all: nobody waits for it, and its thread clears it away.
    held.release();
    finished.wait();
    assert!(checkpoint::turns(&project.dir, SCOPE).unwrap_or_default().is_empty(), "no ref is left that nothing knows of");
}

#[test]
fn a_stop_while_the_snapshot_is_made_cancels_at_the_agent_first_and_answers_what_it_asked_as_cancelled() {
    let Some((project, held, mut talk)) = slow_chat("stop") else { return println!("SKIPPED: git is not here") };
    say(&mut talk, "go");
    say(&mut talk, "and then this");
    held.reached(1);
    let finished = talk.engine.keep_probe().expect("a snapshot is being made");
    talk.hears(permission_request(41, "t1", &ALLOW_OR_NOT));
    talk.heard();
    talk.says(chat::Input::Cancel);
    // The protocol's order: the cancel, then the answer to what waited as cancelled.
    let cancel = at(&talk, |sent| sent["method"] == "session/cancel");
    let answer = at(&talk, |sent| sent["id"] == 41 && sent.get("method").is_none());
    assert!(cancel < answer, "the agent is told to stop before it is answered: {:?}", talk.sent_methods());
    assert_eq!(talk.sent[answer]["result"]["outcome"]["outcome"], "cancelled", "{}", talk.sent[answer]);
    // The agent ends the prompt as cancelled: the turn is over as one that was stopped, and what waited is given back.
    let prompt = talk.sent[at(&talk, |sent| sent["method"] == "session/prompt")]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": prompt, "result": {"stopReason": "cancelled"}}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Stopped, .. })), "{told:?}");
    assert!(talk.engine.is_at_rest(), "nothing is at work");
    assert!(!talk.engine.keep_waits());
    // The snapshot comes after all, and is cleared away.
    held.release();
    finished.wait();
    assert!(checkpoint::turns(&project.dir, SCOPE).unwrap_or_default().is_empty(), "no ref is left that nothing knows of");
}

#[test]
fn what_the_agent_asked_goes_on_without_a_snapshot_when_the_time_for_it_is_over_and_the_footer_says_so_once() {
    let Some((project, held, mut talk)) = slow_chat("lapse") else { return println!("SKIPPED: git is not here") };
    say(&mut talk, "go");
    held.reached(1);
    let finished = talk.engine.keep_probe().expect("a snapshot is being made");
    talk.hears(permission_request(42, "t1", &ALLOW_OR_NOT));
    talk.heard();
    // Just short of the wait that the first snapshot of a folder is given the leave is held; when it is over, at the next tick, it is asked without one.
    talk.later(FIRST - Duration::from_millis(200));
    talk.ev(Ev::Tick);
    assert!(!talk.heard().iter().any(|event| matches!(event, chat::Event::Ask { .. })), "there is time left at 9.8 s");
    talk.later(Duration::from_millis(200));
    talk.ev(Ev::Tick);
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "{told:?}");
    assert_eq!(undo_off(&told), 1, "undo is off for this turn, said once: {told:?}");
    assert_eq!(prompts_sent(&talk), ["go"], "the prompt went once, at the start");
    // It is made after all: its thread finds nobody waiting for it and clears it away.
    held.release();
    finished.wait();
    assert!(checkpoint::turns(&project.dir, SCOPE).unwrap_or_default().is_empty(), "no ref is left that nothing knows of");
}

#[test]
fn a_request_that_the_agent_takes_back_while_it_is_held_is_answered_as_taken_back_and_never_asked() {
    let Some((_project, held, mut talk)) = slow_chat("taken-back") else { return println!("SKIPPED: git is not here") };
    say(&mut talk, "go");
    held.reached(1);
    talk.hears(permission_request(43, "t1", &ALLOW_OR_NOT));
    talk.hears(json!({"jsonrpc": "2.0", "method": "$/cancel_request", "params": {"requestId": 43}}));
    let answer = answer_of(&talk, 43).expect("a request that is taken back is answered");
    assert_eq!(answer["error"]["code"], -32800, "{answer}");
    talk.heard();
    held.release();
    talk.settle();
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "a request that was taken back is not asked: {told:?}");
    assert_eq!(talk.sent.iter().filter(|sent| sent["id"] == 43 && sent.get("method").is_none()).count(), 1, "and it is answered once");
}

#[test]
fn a_command_that_the_agent_asks_the_window_to_run_waits_for_the_files_as_a_leave_to_run_a_tool_does() {
    let Some(project) = Repo::new("held-command") else { return println!("SKIPPED: git is not here") };
    let held = gate::hold(&project.dir);
    // An agent that is told that this program runs its commands (`--client-terminal`) may ask for one without asking any leave first.
    let mut talk = Talk::new(Options { cwd: project.dir.clone(), checkpoints: checkpoints_on(), client_terminal: true, ..chatty() });
    talk.settles = false;
    talk.up();
    talk.heard();
    say(&mut talk, "run it");
    held.reached(1);
    assert_eq!(prompts_sent(&talk), ["run it"], "the agent has its message at once");
    // A program that is not there, so that nothing is run by a test: it is refused when it is read, and all that is looked at is when.
    talk.hears(json!({"jsonrpc": "2.0", "id": 61, "method": "terminal/create", "params": {"sessionId": "s1", "command": "no-such-program-for-the-test"}}));
    assert!(answer_of(&talk, 61).is_none(), "no command of the turn is run before the files are read: {:?}", talk.sent_methods());
    held.release();
    talk.settle();
    let answer = answer_of(&talk, 61).expect("it is read when the files are, and answered");
    assert!(answer.get("error").is_some(), "{answer}");
    assert_eq!(talk.sent.iter().filter(|sent| sent["id"] == 61 && sent.get("method").is_none()).count(), 1, "and answered once");
}

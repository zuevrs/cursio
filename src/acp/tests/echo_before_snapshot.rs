//! What a person typed is on the screen, and the Stop button is there, before the snapshot of the folder is made (fix156). The prompt is held
//! until the snapshot of the turn's start is made or has had `HOOK_WAIT`; it goes behind nothing else, and nothing else changes: the order of
//! the messages, the queue, and what a snapshot that is late or cannot be made comes to are as they were.
//!
//! The snapshot is real (git, in a folder of its own), and slow by the gate (`engine::gate`): the folder is held, the engine runs on the
//! clock the test gives it, and the test lets the snapshot go when its case is ready. No test here sleeps to be slow.

use super::*;
use crate::acp::engine::gate;
use crate::checkpoint;

/// The scope of the chat of `Talk::up`: its session is `s1`.
const SCOPE: &str = "chat-s1";

/// A chat in a project whose snapshots are held at the gate until the test lets them go, up and ready. The harness does not wait for the snapshot
/// (`settles` is off): the test lets it go, and hears it (`settle`), as the loop of the program does.
fn slow_chat(name: &str) -> Option<(Repo, gate::Hold, Talk)> {
    let project = Repo::new(name)?;
    let held = gate::hold(&project.dir);
    let mut talk = Talk::new(Options { cwd: project.dir.clone(), checkpoints: checkpoints_on(), ..chatty() });
    talk.settles = false;
    talk.up();
    talk.heard();
    Some((project, held, talk))
}

fn say(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: vec![] });
}

/// The words of each message that a window was told of, and whether it was told it waits.
fn users(told: &[chat::Event]) -> Vec<(String, bool)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::User { text, queued, .. } => Some((text.clone(), *queued)),
            _ => None,
        })
        .collect()
}

fn is_done(event: &chat::Event) -> bool {
    matches!(event, chat::Event::Done { .. })
}

#[test]
fn the_words_and_the_stop_button_are_told_before_the_snapshot_of_the_start_is_made_and_the_prompt_goes_when_it_is() {
    let Some((project, held, mut talk)) = slow_chat("echo") else { return println!("SKIPPED: git is not here") };
    say(&mut talk, "change things");
    // The thread of the snapshot is up and held at the gate: nothing of the folder has been read.
    held.reached(1);
    let told = talk.heard();
    assert_eq!(users(&told), [("change things".to_string(), false)], "the words are told at once, as sent: {told:?}");
    assert!(told.contains(&chat::Event::Started), "and the turn is at work, which is the Stop button: {told:?}");
    assert!(
        talk.told.iter().any(|told| told.state == Some(AgentState::Working) && told.task.as_deref() == Some("change things")),
        "the pane says it works: {:?}",
        talk.told
    );
    assert!(prompts_sent(&talk).is_empty(), "the agent has not heard of it: {:?}", talk.sent_methods());
    assert!(checkpoint::scopes(&project.dir).unwrap().is_empty(), "and nothing is kept yet");
    // The snapshot is made: the prompt goes, once, and the start is in the project's git.
    held.release();
    talk.settle();
    assert_eq!(prompts_sent(&talk), ["change things"]);
    let turns = checkpoint::turns(&project.dir, SCOPE).unwrap();
    assert_eq!((turns.len(), turns[0].start.is_some(), turns[0].end.is_none()), (1, true, true));
    assert!(!talk.heard().iter().any(is_done), "and the turn is not over for it");
    // A turn that went on is as one has always gone: it ends with the row of the files that it changed.
    project.write("a.txt", "two\n");
    prompt_ends(&mut talk);
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Checkpoint { turn: 1, files: 1, .. })), "{told:?}");
}

#[test]
fn a_snapshot_slower_than_the_hook_wait_lets_the_prompt_go_without_it_and_what_comes_late_is_cleared_away() {
    let Some((project, held, mut talk)) = slow_chat("late") else { return println!("SKIPPED: git is not here") };
    say(&mut talk, "go");
    held.reached(1);
    let finished = talk.engine.keep_probe().expect("a snapshot is being made");
    // Just short of the wait the prompt is held; when it is over, at the next tick of the engine's clock, the prompt goes without a snapshot.
    talk.later(checkpoint::HOOK_WAIT - Duration::from_millis(200));
    talk.ev(Ev::Tick);
    assert!(prompts_sent(&talk).is_empty(), "{:?}", talk.sent_methods());
    talk.later(Duration::from_millis(200));
    talk.ev(Ev::Tick);
    assert_eq!(prompts_sent(&talk), ["go"]);
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Quiet { .. } | chat::Event::Note { .. })), "a slow snapshot is lost in silence, as ever: {told:?}");
    // The turn ends: nothing was kept at its start, so it has no end and no row.
    prompt_ends(&mut talk);
    let told = talk.heard();
    assert!(told.last().is_some_and(is_done), "{told:?}");
    // The snapshot is made after all: its thread finds nobody waiting for it and clears it away.
    held.release();
    finished.wait();
    assert!(checkpoint::turns(&project.dir, SCOPE).unwrap().is_empty(), "no ref is left that nothing knows of");
}

#[test]
fn a_stop_while_the_snapshot_is_made_ends_the_turn_without_the_agent_hearing_of_it_and_what_comes_late_is_cleared_away() {
    let Some((project, held, mut talk)) = slow_chat("stop") else { return println!("SKIPPED: git is not here") };
    say(&mut talk, "go");
    say(&mut talk, "and then this");
    held.reached(1);
    let finished = talk.engine.keep_probe().expect("a snapshot is being made");
    talk.heard();
    talk.says(chat::Input::Cancel);
    let told = talk.heard();
    let methods = talk.sent_methods();
    assert!(!methods.iter().any(|method| method == "session/prompt" || method == "session/cancel"), "the agent heard of nothing, and a cancel would stop nothing: {methods:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Stopped, .. })), "the turn is over, as one that was stopped: {told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::QueueDropped { texts, .. } if texts == &["and then this"])), "what waited is given back, as a Stop gives it: {told:?}");
    assert!(talk.engine.is_at_rest(), "nothing is at work");
    // The snapshot is made after all, and is cleared away.
    held.release();
    finished.wait();
    assert!(checkpoint::turns(&project.dir, SCOPE).unwrap().is_empty());
    // A message after it goes as ever, with a snapshot of its own.
    say(&mut talk, "again");
    talk.settle();
    assert_eq!(prompts_sent(&talk), ["again"]);
    assert_eq!(checkpoint::turns(&project.dir, SCOPE).unwrap().len(), 1);
}

#[test]
fn two_messages_said_while_the_snapshot_is_made_are_shown_at_once_and_go_one_after_the_other() {
    let Some((_project, held, mut talk)) = slow_chat("two") else { return println!("SKIPPED: git is not here") };
    say(&mut talk, "first");
    say(&mut talk, "second");
    held.reached(1);
    let told = talk.heard();
    assert_eq!(users(&told), [("first".to_string(), false), ("second".to_string(), true)], "the second is shown waiting: {told:?}");
    assert!(prompts_sent(&talk).is_empty());
    held.release();
    talk.settle();
    assert_eq!(prompts_sent(&talk), ["first"], "the second waits for the end of the first, as it does with no snapshot");
    prompt_ends(&mut talk);
    talk.settle();
    assert_eq!(prompts_sent(&talk), ["first", "second"]);
    let told = talk.heard();
    assert!(told.contains(&chat::Event::Started), "{told:?}");
}

#[test]
fn a_snapshot_that_cannot_be_made_does_not_hold_the_prompt_and_undo_is_said_to_be_off_once() {
    let Some(project) = Repo::new("toobig") else { return println!("SKIPPED: git is not here") };
    project.write("a.txt", "one\n");
    let held = gate::hold(&project.dir);
    let too_small = |_: &Path| Some(checkpoint::Limits { max_files: 0, ..checkpoint::Limits::default() });
    let mut talk = Talk::new(Options { cwd: project.dir.clone(), checkpoints: Some(too_small), ..chatty() });
    talk.settles = false;
    talk.up();
    talk.heard();
    say(&mut talk, "first");
    held.reached(1);
    let told = talk.heard();
    assert_eq!(users(&told), [("first".to_string(), false)], "{told:?}");
    assert!(prompts_sent(&talk).is_empty());
    held.release();
    talk.settle();
    assert_eq!(prompts_sent(&talk), ["first"], "a snapshot that failed is no reason to keep the prompt");
    let said_off = |told: &[chat::Event]| told.iter().filter(|event| matches!(event, chat::Event::Quiet { key: chat::QuietKey::Undo, quiet: Some(quiet) } if quiet.word == "Undo off")).count();
    let told = talk.heard();
    assert_eq!(said_off(&told), 1, "{told:?}");
    prompt_ends(&mut talk);
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Checkpoint { .. } | chat::Event::Note { .. })), "no row, no note: {told:?}");
    say(&mut talk, "second");
    talk.settle();
    prompt_ends(&mut talk);
    assert_eq!(said_off(&talk.heard()), 0, "once, and not at each turn");
}

#[test]
fn a_folder_that_is_not_there_does_not_hold_the_prompt_and_undo_is_said_to_be_off() {
    static NEXT_ID: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("cursio-acp-echo-gone-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let held = gate::hold(&dir);
    let mut talk = Talk::new(Options { cwd: dir.clone(), checkpoints: checkpoints_on(), ..chatty() });
    talk.settles = false;
    talk.up();
    talk.heard();
    say(&mut talk, "go");
    held.reached(1);
    assert!(prompts_sent(&talk).is_empty());
    held.release();
    talk.settle();
    assert_eq!(prompts_sent(&talk), ["go"]);
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Quiet { key: chat::QuietKey::Undo, quiet: Some(quiet) } if quiet.reason.contains("not there"))),
        "undo is off, and why: {told:?}"
    );
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { .. })), "{told:?}");
}

#[test]
fn a_window_that_lets_go_while_the_snapshot_is_made_leaves_the_turn_to_go_on_to_its_end() {
    let Some(project) = Repo::new("closed") else { return println!("SKIPPED: git is not here") };
    let held = gate::hold(&project.dir);
    let mut talk = Talk::new(Options { cwd: project.dir.clone(), checkpoints: checkpoints_on(), interactive: false, ..chatty() });
    talk.settles = false;
    talk.up();
    talk.heard();
    say(&mut talk, "go");
    held.reached(1);
    talk.ev(Ev::InputEnd);
    assert_eq!(talk.exit, None, "a turn is at work: it is not left");
    held.release();
    talk.settle();
    assert_eq!(prompts_sent(&talk), ["go"], "the prompt that was held still goes");
    prompt_ends(&mut talk);
    assert_eq!(talk.exit, Some(0), "and when the turn is over, the program ends, as it does with no snapshot");
}

#[test]
fn send_now_pressed_while_the_snapshot_is_made_is_looked_at_when_the_prompt_has_gone() {
    let Some((_project, held, mut talk)) = slow_chat("press") else { return println!("SKIPPED: git is not here") };
    say(&mut talk, "first");
    say(&mut talk, "second");
    held.reached(1);
    talk.heard();
    talk.says(chat::Input::SendNow { at: 0, text: "second".into() });
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "the first has not gone, so there is nothing to stop yet");
    held.release();
    talk.settle();
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/prompt", "session/cancel"], "the prompt first, and then the press as ever");
    let id = talk.sent.iter().find(|sent| sent["method"] == "session/prompt").expect("a prompt")["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "cancelled"}}));
    talk.settle();
    assert_eq!(prompts_sent(&talk), ["first", "second"], "the message pressed goes when the turn is stopped");
}

#[test]
fn a_session_that_was_gone_back_to_keeps_its_snapshot_under_its_own_name() {
    let Some(project) = Repo::new("resumed") else { return println!("SKIPPED: git is not here") };
    let held = gate::hold(&project.dir);
    let mut talk = Talk::new(Options { cwd: project.dir.clone(), checkpoints: checkpoints_on(), resume: Some("sess-9".into()), ..chatty() });
    talk.settles = false;
    up_with(&mut talk, json!({"loadSession": true}));
    assert_eq!(talk.sent[1]["method"], "session/load");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    talk.heard();
    say(&mut talk, "go");
    held.reached(1);
    assert!(prompts_sent(&talk).is_empty());
    held.release();
    talk.settle();
    assert_eq!(prompts_sent(&talk), ["go"]);
    assert_eq!(checkpoint::scopes(&project.dir).unwrap(), ["chat-sess-9"], "under the session that it went back to, so that it counts on from there");
}

#[test]
fn a_turn_that_compacts_is_told_and_held_like_any_other() {
    let Some((_project, held, mut talk)) = slow_chat("compact") else { return println!("SKIPPED: git is not here") };
    say(&mut talk, "/compact");
    held.reached(1);
    let told = talk.heard();
    assert_eq!(users(&told), [("/compact".to_string(), false)], "{told:?}");
    assert!(told.contains(&chat::Event::Started), "{told:?}");
    assert!(prompts_sent(&talk).is_empty());
    held.release();
    talk.settle();
    assert_eq!(prompts_sent(&talk), ["/compact"]);
}

#[test]
fn a_turn_that_is_sent_again_after_a_failure_keeps_no_second_snapshot_and_the_message_goes_as_it_was() {
    fn on() -> bool {
        true
    }
    let Some(project) = Repo::new("retry") else { return println!("SKIPPED: git is not here") };
    let held = gate::hold(&project.dir);
    let mut talk = Talk::new(Options { cwd: project.dir.clone(), checkpoints: checkpoints_on(), ..chatty() });
    talk.engine.tries_again_by(on, None);
    talk.settles = false;
    talk.up();
    talk.heard();
    say(&mut talk, "fix the build");
    held.reached(1);
    held.release();
    talk.settle();
    let first = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": first, "error": {"code": -32603, "message": "529 overloaded_error: Overloaded"}}));
    talk.later(Duration::from_secs(8));
    talk.ev(Ev::Tick);
    assert_eq!(prompts_sent(&talk), ["fix the build", "fix the build"], "the same message goes again");
    assert!(talk.engine.keep_probe().is_none(), "and no snapshot is made for it: the files were kept when the turn began");
    assert_eq!(checkpoint::turns(&project.dir, SCOPE).unwrap().len(), 1);
}

#[test]
fn the_handlers_of_the_engine_never_sleep_or_wait_for_the_disk() {
    // What a handler does of the snapshot is in these functions: they start a thread, look at what it left, and let go of it. None waits.
    let keep = include_str!("../engine/keep.rs");
    let from = keep.find("pub(super) fn keep_start(").expect("keep_start");
    let handlers = &keep[from..];
    let handlers = &handlers[..handlers.find("#[cfg(test)]").expect("the helpers of the tests come after")];
    for waiting in ["thread::sleep", "recv_timeout", ".recv()", ".join()", "wait_timeout", ".wait(", "settle(", "std::fs::", "Command::new", "block_on"] {
        assert!(!handlers.contains(waiting), "a handler of the engine waits with `{waiting}`");
    }
    // Nor does the code of the turns, where a turn begins and ends, sleep.
    let turns = include_str!("../engine/turns.rs");
    let turns = &turns[..turns.find("#[cfg(test)]").expect("its tests")];
    for waiting in ["thread::sleep", "recv_timeout", ".recv()"] {
        assert!(!turns.contains(waiting), "the turns of the engine wait with `{waiting}`");
    }
}

//! What a person typed is on the screen, and the Stop button is there, before the snapshot of the folder is made (fix156), and the agent is told of the message at
//! once (b2160): what waits for the snapshot of the turn's start, or for `HOOK_WAIT`, is the agent's first ask of the window for a tool (`first_prompt_goes.rs` is
//! the topic of that; these are the cases of the snapshot that is late, that cannot be made, that a Stop or a window that lets go meets). The order of the messages,
//! the queue, and what a snapshot that is late or cannot be made comes to are as they were.
//!
//! The snapshot is real (git, in a folder of its own), and slow by the gate (`engine::gate`): the folder is held, the engine runs on the
//! clock the test gives it, and the test lets the snapshot go when its case is ready. No test here sleeps to be slow.

use super::*;
use crate::acp::engine::{END_WITHIN, gate};
use crate::checkpoint;

/// The scope of the chat of `Talk::up`: its session is `s1`.
pub(super) const SCOPE: &str = "chat-s1";

/// A chat in a project whose snapshots are held at the gate until the test lets them go, up and ready. The harness does not wait for the snapshot
/// (`settles` is off): the test lets it go, and hears it (`settle`), as the loop of the program does.
pub(super) fn slow_chat(name: &str) -> Option<(Repo, gate::Hold, Talk)> {
    let project = Repo::new(name)?;
    let held = gate::hold(&project.dir);
    let mut talk = Talk::new(Options { cwd: project.dir.clone(), checkpoints: checkpoints_on(), ..chatty() });
    talk.settles = false;
    talk.up();
    talk.heard();
    Some((project, held, talk))
}

pub(super) fn say(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: vec![] });
}

/// The words of each message that a window was told of, and whether it was told it waits.
pub(super) fn users(told: &[chat::Event]) -> Vec<(String, bool)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::User { text, queued, .. } => Some((text.clone(), *queued)),
            _ => None,
        })
        .collect()
}

pub(super) fn is_done(event: &chat::Event) -> bool {
    matches!(event, chat::Event::Done { .. })
}

/// Whether a window was told that the person's leave is asked for a tool: what the agent asked for its first tool was read.
pub(super) fn asked(told: &[chat::Event]) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::Ask { .. }))
}

/// The agent asks the window's leave to run a tool: the one thing of a turn that waits for the snapshot of its start (b2160). Each request has a call of its own.
pub(super) fn asks_for_a_tool(talk: &mut Talk, id: u64) {
    talk.hears(permission_request(id, &format!("t{id}"), &ALLOW_OR_NOT));
}

/// The person allows what was asked (the last question that a window was told of in `told`).
pub(super) fn allows(talk: &mut Talk, told: &[chat::Event]) {
    let (ask, ..) = ask_of(told);
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
}

/// A turn that goes through the gate (its start and its end are made at once) and is over, and the gate is closed again for what comes next.
/// `came` is how many snapshots had come to the gate before it. The first turn of a Thread is the one whose snapshot is waited for longer.
pub(super) fn turn_through(talk: &mut Talk, held: &gate::Hold, text: &str, came: usize) {
    say(talk, text);
    held.reached(came + 1);
    held.release();
    talk.settle();
    prompt_ends(talk);
    let end = talk.engine.keep_probe().expect("the end is being made");
    held.reached(came + 2);
    end.wait();
    talk.settle();
    talk.heard();
    held.close();
}

#[test]
fn the_words_and_the_stop_button_are_told_and_the_prompt_goes_before_the_snapshot_of_the_start_is_made() {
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
    // b2160 (the NEW fact; it was that the agent had not heard of the message until the snapshot was made): the agent has it at once, and what waits for the files
    // is its first ask for a tool (`first_prompt_goes.rs`).
    assert_eq!(prompts_sent(&talk), ["change things"], "the agent is told at once: {:?}", talk.sent_methods());
    assert!(checkpoint::scopes(&project.dir).unwrap().is_empty(), "and nothing is kept yet");
    // The snapshot is made: the start is in the project's git, and the prompt went once.
    held.release();
    talk.settle();
    assert_eq!(prompts_sent(&talk), ["change things"]);
    let turns = checkpoint::turns(&project.dir, SCOPE).unwrap();
    assert_eq!((turns.len(), turns[0].start.is_some(), turns[0].end.is_none()), (1, true, true));
    assert!(!talk.heard().iter().any(is_done), "and the turn is not over for it");
    // A turn that went on is as one has always gone: it ends with the row of the files that it changed (the end of a turn is told first, and the
    // row comes when the snapshot of its end is made: `the_end_of_a_turn_is_told_before_...`).
    project.write("a.txt", "two\n");
    prompt_ends(&mut talk);
    talk.settle();
    let told = talk.heard();
    assert!(told.iter().any(is_done), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Checkpoint { turn: 1, files: 1, .. })), "{told:?}");
}

#[test]
fn a_snapshot_of_a_later_turn_slower_than_the_hook_wait_lets_the_first_ask_go_on_without_it_and_what_comes_late_is_cleared_away() {
    let Some((project, held, mut talk)) = slow_chat("late") else { return println!("SKIPPED: git is not here") };
    // The first turn of a Thread is waited for longer (`first_snapshot_wait.rs`): this one goes through, and the second is the slow one.
    turn_through(&mut talk, &held, "first", 0);
    say(&mut talk, "go");
    held.reached(3);
    let finished = talk.engine.keep_probe().expect("a snapshot is being made");
    // b2160 (the NEW fact; it was the prompt that waited, and went without a snapshot when the time was over): the prompt goes at once, and the agent's first ask
    // for a tool is what is held, for the time of a hook, and let go on without a snapshot when it is over, at the next tick of the engine's clock.
    assert_eq!(prompts_sent(&talk), ["first", "go"], "{:?}", talk.sent_methods());
    asks_for_a_tool(&mut talk, 44);
    talk.heard();
    talk.later(checkpoint::HOOK_WAIT - Duration::from_millis(200));
    talk.ev(Ev::Tick);
    assert!(!asked(&talk.heard()), "there is time left at 2.3 s");
    talk.later(Duration::from_millis(200));
    talk.ev(Ev::Tick);
    // What is said of it is the quiet word of the footer, once (`first_snapshot_wait.rs`), and never a row.
    let told = talk.heard();
    assert!(asked(&told), "the leave is asked without a snapshot: {told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { .. })), "a slow snapshot is no row: {told:?}");
    allows(&mut talk, &told);
    talk.heard();
    // The turn ends: nothing was kept at its start, so it has no end and no row.
    prompt_ends(&mut talk);
    let told = talk.heard();
    assert!(told.last().is_some_and(is_done), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Checkpoint { .. })), "{told:?}");
    // The snapshot is made after all: its thread finds nobody waiting for it and clears it away.
    held.release();
    finished.wait();
    assert_eq!(checkpoint::turns(&project.dir, SCOPE).unwrap().len(), 1, "the first turn's only: no ref is left that nothing knows of");
}

#[test]
fn a_stop_while_the_snapshot_is_made_stops_the_agent_that_has_the_prompt_and_what_comes_late_is_cleared_away() {
    let Some((project, held, mut talk)) = slow_chat("stop") else { return println!("SKIPPED: git is not here") };
    say(&mut talk, "go");
    say(&mut talk, "and then this");
    held.reached(1);
    let finished = talk.engine.keep_probe().expect("a snapshot is being made");
    talk.heard();
    talk.says(chat::Input::Cancel);
    let told = talk.heard();
    // b2160 (the NEW fact; it was that the agent had heard of nothing and a cancel would have stopped nothing): the agent has the prompt, so a Stop is the cancel of
    // the protocol, and the turn is over when the agent says that it is.
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/prompt", "session/cancel"]);
    assert!(told.iter().any(|event| matches!(event, chat::Event::QueueDropped { texts, .. } if texts == &["and then this"])), "what waited is given back, as a Stop gives it: {told:?}");
    let prompt = talk.sent.iter().find(|sent| sent["method"] == "session/prompt").expect("a prompt")["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": prompt, "result": {"stopReason": "cancelled"}}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Stopped, .. })), "the turn is over, as one that was stopped: {told:?}");
    assert!(talk.engine.is_at_rest(), "nothing is at work");
    // The snapshot is made after all, and is cleared away.
    held.release();
    finished.wait();
    assert!(checkpoint::turns(&project.dir, SCOPE).unwrap().is_empty());
    // A message after it goes as ever, with a snapshot of its own.
    say(&mut talk, "again");
    talk.settle();
    assert_eq!(prompts_sent(&talk), ["go", "again"]);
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
    // b2160 (the NEW fact; the first was held with the snapshot): the first is with the agent, and the second waits for its end, as it does with no snapshot.
    assert_eq!(prompts_sent(&talk), ["first"]);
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
    // b2160 (the NEW fact; the prompt was held until the snapshot had failed): the prompt has gone at once, and a snapshot that fails changes nothing of it.
    assert_eq!(prompts_sent(&talk), ["first"]);
    held.release();
    talk.settle();
    assert_eq!(prompts_sent(&talk), ["first"], "a snapshot that failed is no reason to send the prompt again");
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
    // b2160 (the NEW fact; the prompt was held until the snapshot had failed): the prompt has gone at once.
    assert_eq!(prompts_sent(&talk), ["go"]);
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
    assert_eq!(prompts_sent(&talk), ["go"], "the prompt went at the start, and the snapshot that is made after it sends nothing again");
    prompt_ends(&mut talk);
    // The end of the turn is told at once; the program ends when the row of its end is told, which is the next thing the loop hears.
    assert_eq!(talk.exit, None, "the row of the end is waited for");
    talk.settle();
    assert_eq!(talk.exit, Some(0), "and when the turn is over and its row told, the program ends, as it does with no snapshot");
}

#[test]
fn send_now_pressed_while_the_snapshot_is_made_stops_the_turn_that_has_its_prompt_as_ever() {
    let Some((_project, held, mut talk)) = slow_chat("press") else { return println!("SKIPPED: git is not here") };
    say(&mut talk, "first");
    say(&mut talk, "second");
    held.reached(1);
    talk.heard();
    talk.says(chat::Input::SendNow { at: 0, text: "second".into() });
    // b2160 (the NEW fact; the first had not gone, so the press waited for its prompt): the first is with the agent, so the press is looked at at once, as ever.
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/prompt", "session/cancel"], "the prompt first, and then the press as ever");
    held.release();
    talk.settle();
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/prompt", "session/cancel"], "the snapshot that is made after it sends nothing");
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
    // b2160 (the NEW fact; the prompt was held): it has gone at once.
    assert_eq!(prompts_sent(&talk), ["go"]);
    held.release();
    talk.settle();
    assert_eq!(prompts_sent(&talk), ["go"]);
    assert_eq!(checkpoint::scopes(&project.dir).unwrap(), ["chat-sess-9"], "under the session that it went back to, so that it counts on from there");
}

#[test]
fn a_turn_that_compacts_is_told_and_goes_like_any_other() {
    let Some((_project, held, mut talk)) = slow_chat("compact") else { return println!("SKIPPED: git is not here") };
    say(&mut talk, "/compact");
    held.reached(1);
    let told = talk.heard();
    assert_eq!(users(&told), [("/compact".to_string(), false)], "{told:?}");
    assert!(told.contains(&chat::Event::Started), "{told:?}");
    // b2160 (the NEW fact; the prompt was held): it has gone at once, as any other.
    assert_eq!(prompts_sent(&talk), ["/compact"]);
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
    // The first wait is over whatever the Thread's session moved it to: 8 s and a fifth of it, to whole seconds.
    talk.later(Duration::from_secs(10));
    talk.ev(Ev::Tick);
    assert_eq!(prompts_sent(&talk), ["fix the build", "fix the build"], "the same message goes again");
    assert!(talk.engine.keep_probe().is_none(), "and no snapshot is made for it: the files were kept when the turn began");
    assert_eq!(checkpoint::turns(&project.dir, SCOPE).unwrap().len(), 1);
}

// ---- the end of a turn

/// A chat whose first turn went through the gate and is over, and the gate is closed again: the snapshot of its end is held. What a window was told
/// of the end of the turn is the second of what is returned.
pub(super) fn over_with_the_end_held(name: &str) -> Option<(Repo, gate::Hold, Talk, Vec<chat::Event>)> {
    let (project, held, mut talk) = slow_chat(name)?;
    say(&mut talk, "change things");
    held.reached(1);
    held.release();
    talk.settle();
    let began = talk.heard();
    // The end of a turn is made only for a start that was kept. A start that was lost (git that did not start, a folder that was refused) is said here, with what
    // the window was told, and not as a wait of thirty seconds at the gate for an end that nothing asks for (b2669).
    assert_eq!(checkpoint::turns(&project.dir, SCOPE).map(|turns| turns.len()).ok(), Some(1), "the start of the turn was not kept, so no end is made: {began:?}");
    project.write("a.txt", "two\n");
    held.close();
    prompt_ends(&mut talk);
    held.reached(2);
    let told = talk.heard();
    Some((project, held, talk, told))
}

#[test]
fn the_end_of_a_turn_is_told_before_the_snapshot_of_its_end_is_made_and_the_row_comes_when_it_is() {
    let Some((project, held, mut talk, told)) = over_with_the_end_held("end") else { return println!("SKIPPED: git is not here") };
    assert!(told.iter().any(is_done), "the turn is over for a window at once: {told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Checkpoint { .. })), "and its row is not there yet: {told:?}");
    assert!(talk.told.last().is_some_and(|told| told.state == Some(AgentState::Done)), "the pane is told that it is done: {:?}", talk.told);
    // The snapshot is made: the row comes, and it is the one of this turn.
    held.release();
    talk.settle();
    let told = talk.heard();
    let root = project.dir.to_string_lossy().into_owned();
    assert!(told.contains(&chat::Event::Checkpoint { turn: 1, scope: SCOPE.into(), root, files: 1 }), "{told:?}");
}

#[test]
fn a_message_said_while_the_end_is_kept_waits_behind_the_row_of_the_turn_which_stays_right_under_its_footer() {
    let Some((project, held, mut talk, ..)) = over_with_the_end_held("behind") else { return println!("SKIPPED: git is not here") };
    say(&mut talk, "and then this");
    let told = talk.heard();
    assert!(users(&told).is_empty(), "what puts a row in the Thread waits behind the row of the turn that was just over: {told:?}");
    assert_eq!(prompts_sent(&talk), ["change things"], "and it goes to the agent after that");
    held.release();
    talk.settle();
    let told = talk.heard();
    let at = |wanted: fn(&chat::Event) -> bool| told.iter().position(wanted).unwrap_or_else(|| panic!("not told: {told:?}"));
    let (row, message, started) = (
        at(|event| matches!(event, chat::Event::Checkpoint { .. })),
        at(|event| matches!(event, chat::Event::User { queued: true, .. })),
        at(|event| matches!(event, chat::Event::Started)),
    );
    assert!(row < message && message < started, "the row, then the message that waits, then its turn: {told:?}");
    assert_eq!(prompts_sent(&talk), ["change things", "and then this"]);
    drop(project);
}

#[test]
fn what_a_window_shows_has_the_row_right_under_the_footer_when_a_message_came_meanwhile() {
    let Some((project, held, mut talk)) = slow_chat("shown") else { return println!("SKIPPED: git is not here") };
    let mut seen = Vec::new();
    say(&mut talk, "change things");
    held.reached(1);
    held.release();
    talk.settle();
    seen.extend(talk.heard());
    project.write("a.txt", "two\n");
    held.close();
    prompt_ends(&mut talk);
    held.reached(2);
    seen.extend(talk.heard());
    say(&mut talk, "and then this");
    seen.extend(talk.heard());
    held.release();
    talk.settle();
    seen.extend(talk.heard());
    let mut log = chat::ChatLog::default();
    for event in seen {
        log.apply(event);
    }
    let lines = log.describe();
    let row = lines.iter().position(|line| line.starts_with("checkpoint 1")).unwrap_or_else(|| panic!("no row: {lines:?}"));
    assert!(lines[row - 1].starts_with("footer"), "right under the footer: {lines:?}");
    assert_eq!(lines.get(row + 1).map(String::as_str), Some("user: and then this"), "and the message is after it, no longer waiting: {lines:?}");
}

#[test]
fn an_end_that_is_slower_than_its_time_is_given_up_and_the_turn_stays_told_as_over() {
    let Some((_project, held, mut talk, _)) = over_with_the_end_held("lapse") else { return println!("SKIPPED: git is not here") };
    let finished = talk.engine.keep_probe().expect("the end is being made");
    talk.later(END_WITHIN - Duration::from_millis(200));
    talk.ev(Ev::Tick);
    assert!(talk.engine.keep_waits(), "there is time left at 9.8 s");
    talk.later(Duration::from_millis(200));
    talk.ev(Ev::Tick);
    assert!(!talk.engine.keep_waits(), "and none at 10 s: it is let go of");
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Checkpoint { .. } | chat::Event::Note { .. })), "no row, and no word of it: {told:?}");
    // A message after that goes at once, as it does when nothing is kept.
    say(&mut talk, "next");
    let told = talk.heard();
    assert_eq!(users(&told), [("next".to_string(), false)], "{told:?}");
    held.release();
    finished.wait();
    talk.settle();
    assert_eq!(prompts_sent(&talk), ["change things", "next"]);
}

#[test]
fn an_end_that_cannot_be_kept_says_after_the_turn_that_it_cannot_be_undone() {
    let Some((project, held, mut talk, told)) = over_with_the_end_held("lost") else { return println!("SKIPPED: git is not here") };
    assert!(told.iter().any(is_done) && !told.iter().any(|event| matches!(event, chat::Event::Note { .. })), "{told:?}");
    // The folder goes away while the files of the turn are being kept.
    std::fs::remove_dir_all(&project.dir).unwrap();
    held.release();
    talk.settle();
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text.starts_with("This turn cannot be undone"))), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Quiet { key: chat::QuietKey::Undo, quiet: Some(_) })), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Checkpoint { .. })), "{told:?}");
}

#[test]
fn a_word_of_the_agent_that_comes_after_the_end_waits_for_the_row_and_is_told_behind_it() {
    let Some((_project, held, mut talk, ..)) = over_with_the_end_held("late-word") else { return println!("SKIPPED: git is not here") };
    talk.update(said("one more thing"));
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Said { .. })), "{told:?}");
    held.release();
    talk.settle();
    let told = talk.heard();
    let row = told.iter().position(|event| matches!(event, chat::Event::Checkpoint { .. })).expect("the row");
    let word = told.iter().position(|event| matches!(event, chat::Event::Said { .. })).expect("the word");
    assert!(row < word, "{told:?}");
}

#[test]
fn a_stop_after_the_turn_was_told_as_over_stops_nothing_and_asks_the_agent_for_nothing() {
    let Some((_project, held, mut talk, ..)) = over_with_the_end_held("late-stop") else { return println!("SKIPPED: git is not here") };
    let before = talk.sent_methods();
    talk.says(chat::Input::Cancel);
    assert_eq!(talk.sent_methods(), before, "there is no turn to stop");
    held.release();
    talk.settle();
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Checkpoint { .. })));
}

#[test]
fn a_program_that_ends_after_the_turn_waits_for_the_row_and_tells_it_before_it_ends() {
    let Some(project) = Repo::new("leave") else { return println!("SKIPPED: git is not here") };
    let held = gate::hold(&project.dir);
    let mut talk = Talk::new(Options { cwd: project.dir.clone(), checkpoints: checkpoints_on(), interactive: false, ..chatty() });
    talk.settles = false;
    talk.up();
    talk.heard();
    say(&mut talk, "go");
    held.reached(1);
    held.release();
    talk.settle();
    talk.heard();
    held.close();
    // The gate opens when the engine begins to wait for the end of the turn, which is when the program ends: the end cannot have been made before.
    held.release_when_the_program_waits();
    prompt_ends(&mut talk);
    held.reached(2);
    talk.heard();
    talk.ev(Ev::InputEnd);
    let told = talk.heard();
    let row = told.iter().position(|event| matches!(event, chat::Event::Checkpoint { .. })).unwrap_or_else(|| panic!("the row was waited for: {told:?}"));
    let over = told.iter().position(|event| matches!(event, chat::Event::Over)).expect("the program ends");
    assert!(row < over, "{told:?}");
    assert_eq!(talk.exit, Some(0));
}

// ---- the pin: no handler of the engine waits for the disk

/// The text of the method `name` of an `impl Engine` (its body, up to the closing brace at four spaces).
fn method<'a>(source: &'a str, name: &str) -> &'a str {
    let at = source.find(&format!("fn {name}(")).unwrap_or_else(|| panic!("no fn {name}"));
    let rest = &source[at..];
    &rest[..rest.find("\n    }\n").unwrap_or_else(|| panic!("fn {name} has no end"))]
}

#[test]
fn the_handlers_of_the_engine_never_sleep_or_wait_for_the_disk_but_the_one_of_a_program_that_ends() {
    let keep = crate::testkit::tree::read("core/src/acp/engine/keep.rs");
    let keep = &keep[..keep.find("#[cfg(test)]\nmod tests").or_else(|| keep.find("#[cfg(test)]\n#[allow")).unwrap_or(keep.len())];
    // What a handler does of the snapshots is in these methods: they start a thread, look at what it left, hold things back and let go. None waits.
    // b2160 (the NEW names; the prompt is no more held, so `keep_hold`, `keep_press` and `keep_unsent` are gone): what is held is the agent's asks for a tool
    // (`keep_holds_ask`), and it is answered, dropped or let go with the start (`keep_answers_held`, `keep_drops_held`, `keep_start_over`).
    let handlers = [
        "keep_start", "prompt_goes", "keep_poll", "start_polled", "end_polled", "keep_holds_ask", "keep_answers_held", "keep_drops_held", "keep_start_over",
        "keep_holds_back", "keep_forgets", "keep_forgets_start", "keep_waits", "keep_end", "keep_ended", "keep_works", "keep_failed", "keep_slow",
    ];
    for name in handlers {
        let body = method(keep, name);
        for waiting in ["thread::sleep", "recv_timeout", ".recv()", ".join()", "wait_timeout", ".wait(", ".settle(", "std::fs::", "Command::new", "block_on"] {
            assert!(!body.contains(waiting), "`{name}` waits with `{waiting}`");
        }
    }
    // The one wait is `keep_settle`, and it is the exit's: only `leave` calls it, and `leave` is where the program ends.
    assert_eq!(keep.matches(".settle(").count(), 1, "the one place that waits for the disk");
    assert!(method(keep, "keep_settle").contains(".settle("), "...is keep_settle");
    let engine = crate::testkit::tree::read("core/src/acp/engine.rs");
    assert_eq!(engine.matches("keep_settle(").count(), 1, "only one caller");
    assert!(method(engine, "leave").contains("keep_settle("), "...and it is `leave`");
    // Nor does the code of the turns, where a turn begins and ends, sleep or wait on a thread.
    let turns = crate::testkit::tree::read("core/src/acp/engine/turns.rs");
    let turns = &turns[..turns.find("#[cfg(test)]").expect("its tests")];
    for waiting in ["thread::sleep", "recv_timeout", ".recv()", ".join()"] {
        assert!(!turns.contains(waiting), "the turns of the engine wait with `{waiting}`");
    }
}

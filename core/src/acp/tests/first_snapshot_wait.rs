//! The first snapshot of a folder is waited for longer, and a snapshot that is lost is said (fix156 t7, his answer of 2026-10-31 21:2x).
//!
//! The first snapshot that a Thread asks of its folder is the one that makes the folder's store, so it is the slow one: what the agent asks of the
//! window for its first tool is held for it up to ten seconds (since b2160 the prompt itself goes at once, and each case here says so), and the
//! person sees nothing wait, because the words and the Stop button are out before the first file is read (t1). A later turn keeps `HOOK_WAIT`. A snapshot that is still lost by the clock says so in the footer, quietly, in the words of the other reasons
//! for undo being off; one that fails or is too big says its own. As in `echo_before_snapshot.rs` the snapshot is real and held at the gate, and
//! the clock is the one the test gives the engine: no test here sleeps.

use super::echo_before_snapshot::{SCOPE, allows, asked, asks_for_a_tool, is_done, over_with_the_end_held, say, slow_chat, turn_through, users};
use super::*;
use crate::acp::engine::{END_WITHIN, gate};
use crate::checkpoint;

/// The wait for the first snapshot of a folder: the number he chose, ten seconds.
const FIRST: Duration = Duration::from_secs(10);

/// The words that say a snapshot was lost by the clock: the draft that was listed for him, in the words of the other reasons (`undo_state`).
const SLOW_REASON: &str = "Undo is off for this turn: the folder was slow to read.";

/// The words of each time a window was told that undo is off.
fn undo_off(told: &[chat::Event]) -> Vec<chat::Quiet> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Quiet { key: chat::QuietKey::Undo, quiet: Some(quiet) } => Some(quiet.clone()),
            _ => None,
        })
        .collect()
}

/// How many times a window was told that undo is off no more.
fn undo_back(told: &[chat::Event]) -> usize {
    told.iter().filter(|event| matches!(event, chat::Event::Quiet { key: chat::QuietKey::Undo, quiet: None })).count()
}

/// A Thread that is resumed at the session `id` in the folder, up and ready; its snapshots are not made until the test lets them go.
fn resumed_in(project: &Repo, id: &str) -> Talk {
    let mut talk = Talk::new(Options { cwd: project.dir.clone(), checkpoints: checkpoints_on(), resume: Some(id.into()), ..chatty() });
    talk.settles = false;
    up_with(&mut talk, json!({"loadSession": true}));
    assert_eq!(talk.sent[1]["method"], "session/load");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    talk.heard();
    talk
}

#[test]
fn a_first_snapshot_that_is_four_seconds_late_is_waited_for_and_kept_and_the_turn_has_its_undo_all() {
    let Some((project, held, mut talk)) = slow_chat("first-late") else { return println!("SKIPPED: git is not here") };
    say(&mut talk, "change things");
    held.reached(1);
    // b2160 (the NEW fact; it was the prompt that waited for the first snapshot): the prompt has gone at once, and what waits is the agent's first ask for a tool.
    assert_eq!(prompts_sent(&talk), ["change things"], "{:?}", talk.sent_methods());
    asks_for_a_tool(&mut talk, 45);
    // The engine's clock goes four seconds on while the folder is held: more than `HOOK_WAIT`, and the ask is still held, for it is the first
    // snapshot of the folder.
    talk.later(Duration::from_secs(4));
    talk.ev(Ev::Tick);
    let told = talk.heard();
    assert!(!asked(&told), "the first snapshot of a folder is waited for: {told:?}");
    assert_eq!(users(&told), [("change things".to_string(), false)], "the words were told at once: {told:?}");
    assert!(undo_off(&told).is_empty(), "and nothing is lost yet: {told:?}");
    // It is made, four seconds late: what was asked is put to the person with it, and the start is kept.
    held.release();
    talk.settle();
    let told = talk.heard();
    assert!(asked(&told), "{told:?}");
    assert_eq!(prompts_sent(&talk), ["change things"]);
    assert_eq!(checkpoint::turns(&project.dir, SCOPE).unwrap().len(), 1, "the start of the turn is kept");
    allows(&mut talk, &told);
    // The turn goes on to its end, and has its row: it has its Undo All.
    project.write("a.txt", "two\n");
    prompt_ends(&mut talk);
    talk.settle();
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Checkpoint { turn: 1, files: 1, .. })), "{told:?}");
    assert!(undo_off(&told).is_empty(), "{told:?}");
}

#[test]
fn a_first_snapshot_that_is_slower_than_ten_seconds_is_lost_at_ten_seconds_and_undo_off_is_said_once() {
    let Some((project, held, mut talk)) = slow_chat("first-lost") else { return println!("SKIPPED: git is not here") };
    say(&mut talk, "go");
    held.reached(1);
    let finished = talk.engine.keep_probe().expect("a snapshot is being made");
    // b2160 (the NEW fact; it was the prompt that waited, and it went without a snapshot when the ten seconds were over): the prompt has gone at once, and the
    // agent's first ask for a tool is what is held: just short of ten seconds it is held; when they are over, at the next tick, it is read without a snapshot.
    assert_eq!(prompts_sent(&talk), ["go"], "{:?}", talk.sent_methods());
    asks_for_a_tool(&mut talk, 46);
    talk.heard();
    talk.later(FIRST - Duration::from_millis(200));
    talk.ev(Ev::Tick);
    let told = talk.heard();
    assert!(!asked(&told), "{told:?}");
    assert!(undo_off(&told).is_empty());
    talk.later(Duration::from_millis(200));
    talk.ev(Ev::Tick);
    assert_eq!(prompts_sent(&talk), ["go"]);
    let told = talk.heard();
    assert!(asked(&told), "{told:?}");
    let off = undo_off(&told);
    assert_eq!(off.len(), 1, "it is said once: {told:?}");
    assert_eq!((off[0].word.as_str(), off[0].reason.as_str()), ("Undo off", SLOW_REASON));
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { .. })), "quietly, in the footer, and no row: {told:?}");
    // The turn goes on as it did: it ends with no row, for nothing was kept at its start.
    allows(&mut talk, &told);
    talk.heard();
    prompt_ends(&mut talk);
    let told = talk.heard();
    assert!(told.last().is_some_and(is_done) && !told.iter().any(|event| matches!(event, chat::Event::Checkpoint { .. })), "{told:?}");
    held.release();
    finished.wait();
    assert!(checkpoint::turns(&project.dir, SCOPE).unwrap().is_empty(), "what came late is cleared away");
}

#[test]
fn the_word_that_undo_is_off_is_said_once_for_a_slow_folder_and_is_taken_away_by_the_next_snapshot_that_is_made() {
    let Some((_project, held, mut talk)) = slow_chat("chip") else { return println!("SKIPPED: git is not here") };
    turn_through(&mut talk, &held, "first", 0);
    // The second turn: the folder is slow now, and it is not the first snapshot: what the agent asks for a tool waits `HOOK_WAIT`, and goes on without one.
    say(&mut talk, "second");
    held.reached(3);
    let late = talk.engine.keep_probe().expect("a snapshot is being made");
    // b2160 (the NEW fact; it was the prompt that waited): each prompt has gone at once, and the first ask of each turn is the one that is held.
    assert_eq!(prompts_sent(&talk), ["first", "second"], "{:?}", talk.sent_methods());
    asks_for_a_tool(&mut talk, 47);
    talk.heard();
    talk.later(checkpoint::HOOK_WAIT - Duration::from_millis(200));
    talk.ev(Ev::Tick);
    let told = talk.heard();
    assert!(!asked(&told), "there is time left at 2.3 s: {told:?}");
    talk.later(Duration::from_millis(200));
    talk.ev(Ev::Tick);
    let told = talk.heard();
    assert!(asked(&told), "{told:?}");
    let off = undo_off(&told);
    assert_eq!(off.len(), 1, "{told:?}");
    assert_eq!((off[0].word.as_str(), off[0].reason.as_str()), ("Undo off", SLOW_REASON));
    allows(&mut talk, &told);
    prompt_ends(&mut talk);
    talk.heard();
    // The third turn is slow too: the word is there already, and it is not said again.
    say(&mut talk, "third");
    held.reached(4);
    let later = talk.engine.keep_probe().expect("a snapshot is being made");
    assert_eq!(prompts_sent(&talk), ["first", "second", "third"]);
    asks_for_a_tool(&mut talk, 48);
    talk.later(checkpoint::HOOK_WAIT);
    talk.ev(Ev::Tick);
    let told = talk.heard();
    assert!(asked(&told), "{told:?}");
    assert!(undo_off(&told).is_empty(), "once, and not at each turn");
    allows(&mut talk, &told);
    prompt_ends(&mut talk);
    talk.heard();
    // The folder is quick again: the next snapshot that is made takes the word away, and what came late is cleared away.
    held.release();
    late.wait();
    later.wait();
    say(&mut talk, "fourth");
    talk.settle();
    assert_eq!(prompts_sent(&talk), ["first", "second", "third", "fourth"]);
    assert_eq!(undo_back(&talk.heard()), 1);
}

#[test]
fn a_stop_while_the_first_snapshot_is_made_is_no_loss_and_the_next_turn_waits_the_short_time() {
    let Some((project, held, mut talk)) = slow_chat("first-stop") else { return println!("SKIPPED: git is not here") };
    say(&mut talk, "go");
    held.reached(1);
    let finished = talk.engine.keep_probe().expect("a snapshot is being made");
    // b2160 (the NEW fact; the prompt was held, and the agent had heard of nothing): the prompt has gone at once, and what waits for the first snapshot is the ask.
    assert_eq!(prompts_sent(&talk), ["go"], "{:?}", talk.sent_methods());
    asks_for_a_tool(&mut talk, 49);
    talk.later(Duration::from_secs(4));
    talk.ev(Ev::Tick);
    assert!(!asked(&talk.heard()), "the first snapshot is waited for: {:?}", talk.sent_methods());
    talk.says(chat::Input::Cancel);
    // The agent is told to stop, and what it asked is answered after that; the turn is over when the agent says so.
    let methods = talk.sent_methods();
    assert!(methods.iter().any(|method| method == "session/cancel"), "the agent is told to stop: {methods:?}");
    assert!(talk.sent.iter().any(|sent| sent["id"] == 49 && sent.get("method").is_none()), "and what it asked is answered: {methods:?}");
    let prompt = talk.sent.iter().find(|sent| sent["method"] == "session/prompt").expect("a prompt")["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": prompt, "result": {"stopReason": "cancelled"}}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Stopped, .. })), "{told:?}");
    assert!(undo_off(&told).is_empty(), "a Stop is no loss, and nothing is said: {told:?}");
    held.release();
    finished.wait();
    assert!(checkpoint::turns(&project.dir, SCOPE).unwrap().is_empty(), "what came late is cleared away");
    // The first snapshot was asked: a message after it is a later turn, and waits the short time.
    held.close();
    say(&mut talk, "again");
    held.reached(2);
    assert_eq!(prompts_sent(&talk), ["go", "again"]);
    asks_for_a_tool(&mut talk, 50);
    talk.heard();
    talk.later(checkpoint::HOOK_WAIT);
    talk.ev(Ev::Tick);
    let told = talk.heard();
    assert!(asked(&told), "2.5 s and not ten: {told:?}");
    assert_eq!(undo_off(&told).len(), 1);
    held.release();
}

#[test]
fn two_messages_said_at_once_in_a_new_folder_wait_ten_seconds_for_the_first_turns_snapshot_and_the_short_time_for_the_second() {
    let Some((_project, held, mut talk)) = slow_chat("two-first") else { return println!("SKIPPED: git is not here") };
    say(&mut talk, "first");
    say(&mut talk, "second");
    held.reached(1);
    // b2160 (the NEW fact; the first prompt was what waited): it has gone at once, and the first ask of the turn is what waits for its snapshot.
    asks_for_a_tool(&mut talk, 51);
    talk.later(Duration::from_secs(4));
    talk.ev(Ev::Tick);
    let told = talk.heard();
    assert_eq!(users(&told), [("first".to_string(), false), ("second".to_string(), true)], "the second is shown waiting: {told:?}");
    assert!(!asked(&told), "the first turn waits for its snapshot: {told:?}");
    assert_eq!(prompts_sent(&talk), ["first"], "{:?}", talk.sent_methods());
    held.release();
    talk.settle();
    let told = talk.heard();
    assert!(asked(&told), "{told:?}");
    assert_eq!(prompts_sent(&talk), ["first"]);
    allows(&mut talk, &told);
    // The first turn ends, and the second begins in the same folder: its snapshot is held, and is waited for the short time.
    prompt_ends(&mut talk);
    let end = talk.engine.keep_probe().expect("the end is being made");
    held.reached(2);
    end.wait();
    held.close();
    assert!(talk.heard_kept(), "the row of the first turn is told, and the second begins");
    held.reached(3);
    assert_eq!(prompts_sent(&talk), ["first", "second"], "the second goes with its beginning");
    asks_for_a_tool(&mut talk, 52);
    talk.heard();
    talk.later(checkpoint::HOOK_WAIT);
    talk.ev(Ev::Tick);
    let told = talk.heard();
    assert!(asked(&told), "2.5 s and not ten: {told:?}");
    assert_eq!(undo_off(&told).len(), 1);
    held.release();
}

#[test]
fn a_thread_that_went_back_to_a_session_waits_ten_seconds_for_its_first_snapshot() {
    let Some(project) = Repo::new("first-resumed") else { return println!("SKIPPED: git is not here") };
    let held = gate::hold(&project.dir);
    let mut talk = resumed_in(&project, "sess-9");
    say(&mut talk, "go");
    held.reached(1);
    // b2160 (the NEW fact; the prompt was what waited): it has gone at once, and the first ask for a tool waits for the first snapshot.
    assert_eq!(prompts_sent(&talk), ["go"], "{:?}", talk.sent_methods());
    asks_for_a_tool(&mut talk, 53);
    talk.later(Duration::from_secs(4));
    talk.ev(Ev::Tick);
    assert!(!asked(&talk.heard()), "{:?}", talk.sent_methods());
    held.release();
    talk.settle();
    let told = talk.heard();
    assert!(asked(&told), "{told:?}");
    assert_eq!(prompts_sent(&talk), ["go"]);
    assert_eq!(checkpoint::scopes(&project.dir).unwrap(), ["chat-sess-9"]);
    assert!(undo_off(&told).is_empty());
}

#[test]
fn a_snapshot_that_fails_or_cannot_be_made_says_its_own_reason_and_not_the_one_of_a_slow_folder() {
    // Too big: the limit is nothing.
    let Some(project) = Repo::new("own-big") else { return println!("SKIPPED: git is not here") };
    project.write("a.txt", "one\n");
    let too_small = |_: &Path| Some(checkpoint::Limits { max_files: 0, ..checkpoint::Limits::default() });
    let mut talk = Talk::new(Options { cwd: project.dir.clone(), checkpoints: Some(too_small), ..chatty() });
    talk.up();
    talk.heard();
    say(&mut talk, "first");
    let told = talk.heard();
    let off = undo_off(&told);
    assert_eq!(off.len(), 1, "{told:?}");
    assert!(off[0].reason.contains("too many") && off[0].reason != SLOW_REASON, "its own reason: {:?}", off[0]);
    // A folder that is not there.
    let dir = std::env::temp_dir().join(format!("cursio-acp-first-gone-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut talk = Talk::new(Options { cwd: dir, checkpoints: checkpoints_on(), ..chatty() });
    talk.up();
    talk.heard();
    say(&mut talk, "go");
    let told = talk.heard();
    let off = undo_off(&told);
    assert_eq!(off.len(), 1, "{told:?}");
    assert!(off[0].reason.contains("not there") && off[0].reason != SLOW_REASON, "its own reason: {:?}", off[0]);
}

#[test]
fn an_end_that_is_slower_than_its_time_says_that_undo_is_off_for_this_turn_once() {
    let Some((_project, held, mut talk, _)) = over_with_the_end_held("end-slow") else { return println!("SKIPPED: git is not here") };
    let finished = talk.engine.keep_probe().expect("the end is being made");
    talk.later(END_WITHIN - Duration::from_millis(200));
    talk.ev(Ev::Tick);
    assert!(undo_off(&talk.heard()).is_empty(), "there is time left at 9.8 s");
    talk.later(Duration::from_millis(200));
    talk.ev(Ev::Tick);
    let told = talk.heard();
    let off = undo_off(&told);
    assert_eq!(off.len(), 1, "{told:?}");
    assert_eq!((off[0].word.as_str(), off[0].reason.as_str()), ("Undo off", SLOW_REASON));
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { .. } | chat::Event::Checkpoint { .. })), "quietly, and no row: {told:?}");
    held.release();
    finished.wait();
}

#[test]
fn two_threads_that_start_at_once_in_one_folder_each_wait_ten_seconds_for_their_first_snapshot_and_both_are_kept() {
    let Some(project) = Repo::new("two-threads") else { return println!("SKIPPED: git is not here") };
    let held = gate::hold(&project.dir);
    let mut one = resumed_in(&project, "sess-a");
    let mut two = resumed_in(&project, "sess-b");
    say(&mut one, "from one");
    say(&mut two, "from two");
    held.reached(2);
    // b2160 (the NEW fact; the prompts were what waited): both have gone at once, and the first ask of each waits for its first snapshot.
    assert_eq!(prompts_sent(&one), ["from one"]);
    assert_eq!(prompts_sent(&two), ["from two"]);
    asks_for_a_tool(&mut one, 54);
    asks_for_a_tool(&mut two, 55);
    for talk in [&mut one, &mut two] {
        talk.later(Duration::from_secs(4));
        talk.ev(Ev::Tick);
        let told = talk.heard();
        assert!(!asked(&told), "each waits for its first snapshot: {:?}", talk.sent_methods());
        assert!(undo_off(&told).is_empty());
    }
    held.release();
    one.settle();
    two.settle();
    assert!(asked(&one.heard()) && asked(&two.heard()), "and each is asked when its snapshot is made");
    assert_eq!(prompts_sent(&one), ["from one"]);
    assert_eq!(prompts_sent(&two), ["from two"]);
    assert_eq!(checkpoint::turns(&project.dir, "chat-sess-a").unwrap().len(), 1);
    assert_eq!(checkpoint::turns(&project.dir, "chat-sess-b").unwrap().len(), 1);
}

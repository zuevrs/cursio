//! A snapshot of a turn's start that is not made in the time the turn waits for it goes on, where the limits say that a late one is kept
//! (`checkpoint::Late::Kept`, which a Windows PC asks of itself: git takes half a second to start there, and a busy PC makes the first snapshot
//! of a folder longer than ten seconds). The wait is only how long the agent is held. When the snapshot comes it is the start of the turn, and the
//! turn has its end, its row and its Undo All, a turn that was over before it came too. Where the limits say `Cleared` (the default, and a Mac's) a
//! late one is cleared away, which `first_snapshot_wait.rs` pins.
//!
//! As in `echo_before_snapshot.rs` the snapshot is real (git, in a folder of its own), held at the gate until the test lets it go, and the clock
//! is the one the test gives the engine: no test here sleeps to be slow.

use super::echo_before_snapshot::{SCOPE, is_done, say, turn_through};
use super::*;
use crate::acp::engine::gate;
use crate::checkpoint::{self, Late, Limits};

/// Limits that keep a snapshot that comes late.
fn keeps_late() -> Option<fn(&Path) -> Option<Limits>> {
    Some(|_| Some(Limits { late: Late::Kept, ..Limits::default() }))
}

/// A chat in a project whose snapshots are held at the gate until the test lets them go, up and ready, and which keeps a snapshot that comes late
/// (`slow_chat` of `echo_before_snapshot.rs` has the default limits, which give it up).
fn slow_chat_that_keeps(name: &str) -> Option<(Repo, gate::Hold, Talk)> {
    let project = Repo::new(name)?;
    let held = gate::hold(&project.dir);
    let mut talk = Talk::new(Options { cwd: project.dir.clone(), checkpoints: keeps_late(), ..chatty() });
    talk.settles = false;
    talk.up();
    talk.heard();
    Some((project, held, talk))
}

/// How many times a window was told that undo is off.
fn undo_off(told: &[chat::Event]) -> usize {
    told.iter().filter(|event| matches!(event, chat::Event::Quiet { key: chat::QuietKey::Undo, quiet: Some(_) })).count()
}

/// What a file of the project says, with the line ends of a Unix: a project on Windows may write it back with CR LF.
fn text_of(project: &Repo, rel: &str) -> String {
    std::fs::read_to_string(project.dir.join(rel)).unwrap().replace("\r\n", "\n")
}

#[test]
fn a_start_that_is_made_after_its_turn_was_over_is_the_start_of_that_turn_and_the_turn_has_its_row_and_its_undo_all() {
    let Some((project, held, mut talk)) = slow_chat_that_keeps("over-before") else { return println!("SKIPPED: git is not here") };
    project.write("a.txt", "one\n");
    say(&mut talk, "change things");
    held.reached(1);
    let start = talk.engine.keep_probe().expect("the start is being made");
    // The first snapshot of a folder is waited for ten seconds. They are over and it is not made: the agent is told, as it was when a late one was let go of.
    talk.later(checkpoint::FIRST_WAIT);
    talk.ev(Ev::Tick);
    assert_eq!(prompts_sent(&talk), ["change things"]);
    // The agent is quick: its turn is over before the snapshot is made, and there is no row under it yet.
    prompt_ends(&mut talk);
    let told = talk.heard();
    assert!(told.iter().any(is_done), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Checkpoint { .. })), "the row waits for the snapshot: {told:?}");
    // The snapshot is made after all, with the folder as it stood. The end of the turn is held at the gate, so that the agent's edit comes between the two.
    held.release();
    start.wait();
    held.close();
    assert!(talk.heard_kept(), "the snapshot that came late is heard, and kept: it is the start of the turn");
    held.reached(2);
    project.write("a.txt", "two\n");
    held.release();
    talk.settle();
    let told = talk.heard();
    let root = project.dir.to_string_lossy().into_owned();
    assert!(told.contains(&chat::Event::Checkpoint { turn: 1, scope: SCOPE.into(), root, files: 1 }), "the turn has its row, which is its Undo All: {told:?}");
    assert_eq!(undo_off(&told), 0, "undo was never said to be off, for the snapshot was only late: {told:?}");
    // And the Undo All is the real one: the file goes back to what it was when the turn began.
    let turns = checkpoint::turns(&project.dir, SCOPE).unwrap();
    assert_eq!(turns.len(), 1);
    let (start, end) = (turns[0].start.as_ref().expect("a start"), turns[0].end.as_ref().expect("an end"));
    let undone = checkpoint::undo(&project.dir, start, end, &[]).unwrap();
    assert_eq!(undone.restored, ["a.txt"], "{undone:?}");
    assert_eq!(text_of(&project, "a.txt"), "one\n");
}

#[test]
fn a_turn_that_is_over_before_the_time_for_its_start_is_up_keeps_the_start_that_comes_and_has_its_row_as_one_that_came_after_it_would() {
    let Some((project, held, mut talk)) = slow_chat_that_keeps("over-in-time") else { return println!("SKIPPED: git is not here") };
    project.write("a.txt", "one\n");
    say(&mut talk, "change things");
    held.reached(1);
    let start = talk.engine.keep_probe().expect("the start is being made");
    // The agent has the message at once, and a turn that only talks is over while the snapshot is still being made and the time for it is far from up:
    // the clock has not moved. Nothing of the turn waits for the snapshot, and where the limits keep a late one it is not let go of either.
    assert_eq!(prompts_sent(&talk), ["change things"]);
    prompt_ends(&mut talk);
    let told = talk.heard();
    assert!(told.iter().any(is_done), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Checkpoint { .. })), "the row waits for the snapshot: {told:?}");
    // It is made, with the folder as it stood, and it is the start of the turn; the end is held at the gate so that the agent's edit comes between the two.
    held.release();
    start.wait();
    held.close();
    assert!(talk.heard_kept(), "the snapshot is heard, and kept: it is the start of the turn");
    held.reached(2);
    project.write("a.txt", "two\n");
    held.release();
    talk.settle();
    let told = talk.heard();
    let root = project.dir.to_string_lossy().into_owned();
    assert!(told.contains(&chat::Event::Checkpoint { turn: 1, scope: SCOPE.into(), root, files: 1 }), "the turn has its row, which is its Undo All: {told:?}");
    assert_eq!(undo_off(&told), 0, "undo was never said to be off: {told:?}");
    let turns = checkpoint::turns(&project.dir, SCOPE).unwrap();
    assert_eq!(turns.len(), 1);
    let (start, end) = (turns[0].start.as_ref().expect("a start"), turns[0].end.as_ref().expect("an end"));
    let undone = checkpoint::undo(&project.dir, start, end, &[]).unwrap();
    assert_eq!(undone.restored, ["a.txt"], "{undone:?}");
    assert_eq!(text_of(&project, "a.txt"), "one\n");
}

#[test]
fn a_start_of_a_later_turn_that_is_made_while_the_turn_goes_on_is_kept_and_the_turn_ends_with_its_row() {
    let Some((project, held, mut talk)) = slow_chat_that_keeps("later-during") else { return println!("SKIPPED: git is not here") };
    // The first turn of a Thread is waited for longer: this one goes through on time, and the second is the slow one.
    turn_through(&mut talk, &held, "first", 0);
    project.write("a.txt", "one\n");
    say(&mut talk, "second");
    held.reached(3);
    let start = talk.engine.keep_probe().expect("the start is being made");
    // A later turn is waited for 2.5 seconds. They are over: the agent goes on without waiting, and nothing is lost, for the snapshot goes on.
    talk.later(checkpoint::HOOK_WAIT);
    talk.ev(Ev::Tick);
    assert_eq!(prompts_sent(&talk), ["first", "second"]);
    assert_eq!(undo_off(&talk.heard()), 0, "a snapshot that is late is no snapshot that is lost");
    // It is made while the agent works.
    held.release();
    start.wait();
    held.close();
    assert!(talk.heard_kept(), "the snapshot that came late is heard");
    // The agent edits the file after that, and its turn is over: the end is made, and the row is the one of the second turn.
    project.write("a.txt", "two\n");
    prompt_ends(&mut talk);
    held.reached(4);
    held.release();
    talk.settle();
    let told = talk.heard();
    let root = project.dir.to_string_lossy().into_owned();
    assert!(told.contains(&chat::Event::Checkpoint { turn: 2, scope: SCOPE.into(), root, files: 1 }), "{told:?}");
    assert_eq!(undo_off(&told), 0, "{told:?}");
}

#[test]
fn the_late_start_of_a_turn_that_is_over_is_let_go_of_when_the_next_turn_begins_and_what_comes_of_it_is_cleared_away() {
    let Some((project, held, mut talk)) = slow_chat_that_keeps("next-turn") else { return println!("SKIPPED: git is not here") };
    say(&mut talk, "first");
    held.reached(1);
    let first = talk.engine.keep_probe().expect("the start of the first turn is being made");
    talk.later(checkpoint::FIRST_WAIT);
    talk.ev(Ev::Tick);
    prompt_ends(&mut talk);
    talk.heard();
    // The next turn begins before the snapshot of the first came: nobody waits for it any more, and the footer says that the first turn has no way back.
    say(&mut talk, "second");
    let told = talk.heard();
    assert_eq!(undo_off(&told), 1, "{told:?}");
    held.reached(2);
    let second = talk.engine.keep_probe().expect("the start of the second turn is being made");
    held.release();
    first.wait();
    second.wait();
    // Both came: the first is cleared away, and the second is the start of its turn, which is waited for as a later turn is.
    talk.settle();
    assert_eq!(prompts_sent(&talk), ["first", "second"]);
    assert_eq!(checkpoint::turns(&project.dir, SCOPE).unwrap().len(), 1, "one start is kept, the one of the turn that is at work");
}

#[test]
fn a_windows_pc_keeps_a_snapshot_that_comes_late_and_any_other_system_and_the_default_give_it_up_with_the_waits_as_they_were() {
    assert_eq!(Late::on(true), Late::Kept);
    assert_eq!(Late::on(false), Late::Cleared);
    assert_eq!(Limits::default().late, Late::Cleared, "the default is the cautious one, which a test and a Mac have");
    assert_eq!(Limits::from_config(&crate::config::Config::default()).late, Late::on(cfg!(windows)), "a program that runs asks what its own system does");
    assert_eq!((checkpoint::FIRST_WAIT, checkpoint::HOOK_WAIT), (Duration::from_secs(10), Duration::from_millis(2500)), "the waits are the same on every system");
}

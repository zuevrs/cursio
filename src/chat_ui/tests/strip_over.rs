//! Which answers have their copy line over their own bottom edge and keep no room under it (`Slot::over`, `strip_over`): the ones that a row
//! follows, and no others; and that the row knows when it changes. The window that shows it is `window_tests/copy_overlay.rs`.

use super::*;

fn user() -> Item {
    Item::User { text: "go".into(), queued: false, files: Vec::new() }
}

fn said(text: &str) -> Item {
    Item::Said(text.into())
}

fn footer(how: How) -> Item {
    Item::Footer { how, words: "done".into(), secs: 7 }
}

fn note() -> Item {
    Item::Note { text: "opencode finished".into(), bad: false }
}

fn tool(state: ToolState, details: Vec<Detail>) -> Item {
    Item::Tool(Tool { id: "t".into(), title: "Edit a.rs".into(), kind: "edit".into(), state, details, whole: Vec::new(), parent: None, agent: None, args: None })
}

/// A turn of one answer that went well and changed nothing: the message, the answer, the end.
fn a_turn(answer: &str) -> Vec<Item> {
    vec![user(), said(answer), footer(How::Fine)]
}

fn overs(items: &[Item]) -> Vec<bool> {
    slots(items, &[]).iter().map(|slot| slot.over).collect()
}

#[test]
fn an_answer_that_a_row_follows_has_its_line_over_its_edge_and_the_last_answer_of_a_turn_that_is_over_keeps_its_room() {
    let items = [a_turn("one"), a_turn("two")].concat();
    // 0 user, 1 the older answer, 2 its end (no height), 3 user, 4 the last answer, 5 its end.
    assert_eq!(overs(&items), [false, true, false, false, false, false], "only the older answer hangs its line over its edge");
    let three = [a_turn("one"), a_turn("two"), a_turn("three")].concat();
    assert_eq!(overs(&three), [false, true, false, false, true, false, false, false, false], "each older answer does, the last one keeps the room");
}

#[test]
fn an_answer_that_nothing_follows_keeps_its_room_so_that_nothing_moves_when_its_turn_ends() {
    // Being written: the line of it is in the open when the turn ends, and its room is there already.
    assert_eq!(overs(&[user(), said("so far")]), [false, false]);
    // Over: it is the one whose line is shown for good.
    assert_eq!(overs(&a_turn("one")), [false, false, false]);
    // A row of the agent that comes after it takes the room away: the answer is no longer where the eye rests.
    assert_eq!(overs(&[user(), said("let me look"), tool(ToolState::Running, Vec::new())]), [false, true, false]);
}

#[test]
fn a_note_after_an_older_answer_is_a_row_that_follows() {
    let items = [vec![user(), said("one"), footer(How::Fine), note()], a_turn("two")].concat();
    assert_eq!(overs(&items), [false, true, false, false, false, false, false]);
}

fn kept(files: usize) -> Item {
    Item::Checkpoint { turn: 1, scope: "s".into(), root: "/r".into(), files }
}

#[test]
fn the_checkpoint_of_a_turn_that_changed_no_file_is_an_end_of_no_height_and_the_room_goes_past_it() {
    // The end that a Thread in a git folder gives every turn: the footer, and the checkpoint of the turn, which has no line when no file
    // changed. The pictures of the first run showed the next row 38 points from the answer: the checkpoint was taken for a visible end.
    let turn = |answer: &str, files| vec![user(), said(answer), footer(How::Fine), kept(files)];
    let none = [turn("one", 0), turn("two", 0)].concat();
    // 0 user, 1 the older answer, 2 its footer, 3 its checkpoint, 4 user, 5 the last answer, 6 its footer, 7 its checkpoint.
    assert_eq!(overs(&none), [false, true, false, false, false, false, false, false], "past a checkpoint of no file the older answer is over its edge");
    // A checkpoint of files that no card of the footer speaks for is a line of its own (`Undo`), and the answer keeps the room above it.
    let some = [turn("one", 2), turn("two", 0)].concat();
    assert!(!overs(&some)[1], "a checkpoint with a line is a visible end");
}

#[test]
fn a_visible_end_of_a_turn_keeps_the_room_of_its_answer_for_what_hangs_over_would_cover_it() {
    // A turn that failed has its own line, with the way to try again, right under the answer.
    let failed = [vec![user(), said("could not"), footer(How::Failed)], a_turn("two")].concat();
    assert_eq!(overs(&failed), [false, false, false, false, false, false]);
    // A turn that changed files has the card of them there.
    let changed = [vec![user(), tool(ToolState::Done, vec![Detail::File("a.rs".into()), Detail::Added("x".into())]), said("done"), footer(How::Fine)], a_turn("two")].concat();
    assert_eq!(overs(&changed), [false; 7], "the card of the changed files is under the answer");
    // The same turn with nothing changed has no line there, and the row after it is the user's.
    let nothing = [vec![user(), tool(ToolState::Done, Vec::new()), said("done"), footer(How::Fine)], a_turn("two")].concat();
    assert!(overs(&nothing)[2], "an end of no height is passed over to the row after it");
}

#[test]
fn an_answer_gives_up_its_room_when_a_message_comes_after_it_and_the_row_is_measured_again() {
    // The room goes when the next row comes, which is a row that comes new, and not when the turn that row begins ends, which would move
    // the rows that stand under the answer.
    let one = a_turn("one");
    let begun = [a_turn("one"), vec![user()]].concat();
    let (alone, after) = (slots(&one, &[]), slots(&begun, &[]));
    assert!(!alone[1].over && after[1].over, "the answer that nothing followed has the room, and has not when a message follows it");
    let sigs = |items: &[Item], slots: &[Slot]| signatures(&chat::ChatLog { items: items.to_vec(), ..Default::default() }, slots);
    assert_ne!(sigs(&one, &alone)[1], sigs(&begun, &after)[1], "the row had the room under it and has not now: it is measured again");
    // The end of the next turn does not touch it: it has gone already.
    let ended = [a_turn("one"), a_turn("two")].concat();
    assert_eq!(slots(&ended, &[])[1], after[1], "the answer is what it was when the message came");
}

#[test]
fn the_slots_of_a_turn_that_is_added_hold_what_a_whole_set_of_them_holds() {
    // The window sets the rows of the turn that is going on over what it has of the turns before it (`from`): the answer before the
    // turn that is added has to learn that something follows it.
    let before = a_turn("one");
    let all = [a_turn("one"), a_turn("two")].concat();
    let prev = slots(&before, &[]);
    let from = before.len();
    let tail = slots_when(Thoughts::On, &all, &[], &chat_tools::Tree::of(&all), from, &prev, None);
    assert_eq!(tail, slots(&all, &[]), "the slots of the added turn on the earlier ones are the slots of the whole");
    assert!(tail[1].over);
}

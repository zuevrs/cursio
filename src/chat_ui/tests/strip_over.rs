//! Which answers have their copy line in the room above the next row and keep no room of their own under it (`Slot::over`,
//! `list_slots::row_after_answer`): the ones that a row follows, and no others; that the row after them has the room of the line above
//! it; and that the row knows when it changes. The window that shows it is `window_tests/copy_overlay.rs`.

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
    Item::Tool(Tool { id: "t".into(), title: "Edit a.rs".into(), kind: "edit".into(), state, details, whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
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
    // Mended to the new fact (fix465): the end of a turn that a row follows has `over` too (it gives up the room that the last end keeps under its line), so the older footer is true.
    assert_eq!(overs(&items), [false, true, true, false, false, false], "only the older answer hangs its line over its edge, and the older end has a row after it");
    let three = [a_turn("one"), a_turn("two"), a_turn("three")].concat();
    // Mended to the new fact (fix465): each end of a turn that a row follows is true as well.
    assert_eq!(overs(&three), [false, true, true, false, true, true, false, false, false], "each older answer does, the last one keeps the room");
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
    // Mended to the new fact (fix465): the end of the first turn has the note after it.
    assert_eq!(overs(&items), [false, true, true, false, false, false, false]);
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
    // Mended to the new fact (fix465): the older footer has the next user after its checkpoint of no height; the last footer has none, and keeps its room.
    assert_eq!(overs(&none), [false, true, true, false, false, false, false, false], "past a checkpoint of no file the older answer is over its edge");
    // A checkpoint of files that no card of the footer speaks for is a line of its own (`Undo`), and the answer keeps the room above it.
    let some = [turn("one", 2), turn("two", 0)].concat();
    assert!(!overs(&some)[1], "a checkpoint with a line is a visible end");
}

#[test]
fn a_visible_end_of_a_turn_keeps_the_room_of_its_answer_for_what_hangs_over_would_cover_it() {
    // A turn that failed has its own line, with the way to try again, right under the answer.
    let failed = [vec![user(), said("could not"), footer(How::Failed)], a_turn("two")].concat();
    // Mended to the new fact (fix465): the failed end has a row after it, and says so (its line keeps no room of its own to give up).
    assert_eq!(overs(&failed), [false, false, true, false, false, false]);
    // A turn that changed files has the card of them there.
    let changed = [vec![user(), tool(ToolState::Done, vec![Detail::File("a.rs".into()), Detail::Added("x".into())]), said("done"), footer(How::Fine)], a_turn("two")].concat();
    // Mended to the new fact (fix465): the end with the card has a row after it (index 3).
    assert_eq!(overs(&changed), [false, false, false, true, false, false, false], "the card of the changed files is under the answer");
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
    let tail = slots_when(Thoughts::On, Calls::Every, 0, &all, &[], &chat_tools::Tree::of(&all), from, &prev, None);
    assert_eq!(tail, slots(&all, &[]), "the slots of the added turn on the earlier ones are the slots of the whole");
    assert!(tail[1].over);
}

#[test]
fn the_row_after_an_older_answer_has_the_room_of_the_line_above_it_and_no_other_row_changes() {
    // 0 user, 1 the older answer, 2 its end (no height), 3 user, 4 the last answer, 5 its end.
    let two = slots(&[a_turn("one"), a_turn("two")].concat(), &[]);
    assert_eq!(two[3].gap, STRIP_GAP, "the message after an older answer has the line's room above it, past the end of no height (a step, 14, before)");
    assert_eq!((two[1].gap, two[5].gap), (STEP, 0.0), "the answer has what it had, and so has the end of a turn");
    assert_eq!(STRIP_GAP, STRIP_HANG + STRIP_AIR);
    assert_eq!(STRIP_HANG, STRIP, "the line lies wholly under the answer's edge, where the line of the last answer stands in flow");
    // A note was 6 from the answer; the line stands there now, so it is the line's room away.
    let noted = slots(&[vec![user(), said("one"), footer(How::Fine), note()], a_turn("two")].concat(), &[]);
    assert_eq!(noted[3].gap, STRIP_GAP, "a note after an older answer is not 6 from it but the line's room");
    // DELETED (rule 8, a pin of look, b4863): `working[2].gap == STRIP_GAP`, the room of the row of work after a sentence; it is a step from it now, and which answers keep the room of
    // the line is what `an_answer_that_work_follows_has_no_copy_line_under_it` holds.
    let two_answers = slots(&[user(), said("one"), said("two"), footer(How::Fine)], &[]);
    assert_eq!(two_answers[2].gap, STRIP_GAP, "an answer that another answer follows in the same turn is an older one");
    assert_eq!(two_answers[3].gap, 0.0);
}

#[test]
fn an_answer_that_work_follows_has_no_copy_line_under_it() {
    // A sentence and the line of work after it stand as far apart as the line and the sentence after that (Cursor's Thread), which they could not while the answer hung its copy line over the
    // room between them. What is held is which answers have the room for that line: those that no row of work follows.
    let one = [user(), said("let me look"), tool(ToolState::Running, Vec::new())];
    let set = slots(&one, &[]);
    assert!(work_follows(&one, 0, &set, 1), "a row of work follows the sentence");
    let ended = a_turn("one");
    let set = slots(&ended, &[]);
    assert!(!work_follows(&ended, 0, &set, 1), "the end of the turn follows the last sentence of a turn that is over");
    // A row that is not work (the user's next message, another answer, the card of a failed turn) keeps the room of the line over it.
    let two = [a_turn("one"), a_turn("two")].concat();
    let set = slots(&two, &[]);
    assert!(!work_follows(&two, 0, &set, 1), "a message after an older answer follows no work");
    let answers = [user(), said("one"), said("two"), footer(How::Fine)];
    let set = slots(&answers, &[]);
    assert!(!work_follows(&answers, 0, &set, 1), "nor does an answer after an answer");
}

#[test]
fn an_answer_that_keeps_its_room_gives_no_room_to_the_row_after_it() {
    // A failed turn has its own line right under the answer; the user's next message is a step from that line, as it was (it says other
    // words than the first: the same words after a failed turn are a retry, which folds the first try away).
    let next = Item::User { text: "something else".into(), queued: false, files: Vec::new() };
    let failed = slots(&[vec![user(), said("could not"), footer(How::Failed), next], vec![said("two"), footer(How::Fine)]].concat(), &[]);
    assert_eq!((failed[2].gap, failed[3].gap), (0.0, STEP), "the line of the end is the room, and the row after the end is a step away");
    // Nothing follows the last answer: nothing is raised.
    let alone = slots(&a_turn("one"), &[]);
    assert!(alone.iter().all(|slot| slot.gap < STRIP_GAP), "{alone:?}");
}

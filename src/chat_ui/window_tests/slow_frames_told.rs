//! The record of the frames that were slow while a Thread scrolled (`slow_frames`) in a window: a frame that a hand moved is looked at when it is over, and told, with the rows that it asked
//! the Thread for counted by kind, where it took longer than the least; a frame that no hand moved is never told. The window's own frames are as fast as the machine lets them be, so the
//! least is nought for these walks (`slow_frames::tell_every_frame`); which frame is slow is the unit tests' (`tests/slow_frames.rs`), with the clocks in their hands.

use super::scroll_scan::{BIG, Wheel};
use super::scroll_walks::{Front, open_the_thread};
use super::*;
use crate::chat_ui::slow_frames;
use std::collections::BTreeSet;

/// Every frame is told in this thread while this lives, and the least that a frame takes goes back to what it is when it ends, well or not.
struct Told;

impl Told {
    fn every_frame() -> Told {
        slow_frames::tell_every_frame(true);
        Told
    }
}

impl Drop for Told {
    fn drop(&mut self) {
        slow_frames::tell_every_frame(false);
    }
}

/// One frame of the window; the Thread says where it begins.
fn frame(opened: &super::scroll_scan::Opened, cx: &mut TestAppContext) {
    opened.frame(cx);
}

#[gpui_kit::test]
fn a_frame_that_a_hand_moved_is_told_with_the_kinds_of_the_rows_it_asked_for_and_one_that_nothing_moved_is_not(cx: &mut TestAppContext) {
    let _front = Front::told();
    let opened = open_the_thread(cx, BIG, Vec::new());
    let _every = Told::every_frame();
    // At rest, frame after frame: nothing scrolls, so nothing is told, however long a frame takes.
    let before = slow_frames::told_here().len();
    for _ in 0..4 {
        frame(&opened, cx);
    }
    assert_eq!(slow_frames::told_here().len(), before, "a Thread that no hand moves tells nothing");
    // A hand that takes the reader up by some screens in each move: a line for each of the frames after a move, and none for the frames between.
    let mut kinds: BTreeSet<String> = BTreeSet::new();
    let mut told = 0;
    for step in 0..30 {
        // The frame that the move asks for may be drawn as the move is dispatched or in the frame after it: either way it is one line, and the line is of the first frame that draws the list.
        let had = slow_frames::told_here().len();
        opened.wheel(cx, Wheel::Pixels(600.0));
        frame(&opened, cx);
        let lines = slow_frames::told_here();
        assert_eq!(lines.len(), had + 1, "step {step}: the frame that a hand moved is told once");
        let line = lines.last().expect("a line");
        let json: serde_json::Value = serde_json::from_str(line).unwrap_or_else(|why| panic!("step {step}: one JSON object ({why}): {line}"));
        assert_eq!(json["list"], "chat-list", "{line}");
        let (built, sight) = (json["built"].as_u64().expect("a number"), json["sight"].as_u64().expect("a number"));
        assert!(built >= 1 && sight >= 1 && sight <= built, "step {step}: the frame asked for rows, and some of them were in view: {line}");
        let rows = json["rows"].as_object().expect("an object");
        assert_eq!(rows.values().map(|count| count.as_u64().expect("a number")).sum::<u64>(), built, "step {step}: every row asked for has a kind: {line}");
        assert!(rows.keys().all(|kind| slow_frames::KINDS.contains(&kind.as_str())), "step {step}: the kinds are words of the table: {line}");
        kinds.extend(rows.keys().cloned());
        told += 1;
        // The frame that follows with the hand still is not told.
        let had = slow_frames::told_here().len();
        frame(&opened, cx);
        assert_eq!(slow_frames::told_here().len(), had, "step {step}: the hand is still, and so is the Thread");
    }
    assert_eq!(told, 30);
    eprintln!("kinds told in 30 frames of a hand: {kinds:?}");
    for kind in ["answer", "table", "code", "user"] {
        assert!(kinds.contains(kind), "the Thread has {kind} rows and the walk crosses them: {kinds:?}");
    }
    assert!(!kinds.contains("other") || kinds.len() > 3, "`other` is the rows that are none of the kinds, not what every row is called: {kinds:?}");
}

#[gpui_kit::test]
fn what_a_row_of_the_list_is_called_follows_the_row_and_has_a_word_for_the_table_the_code_and_the_diff(cx: &mut TestAppContext) {
    let _front = Front::told();
    let opened = open_the_thread(cx, BIG, Vec::new());
    let (rows, kinds): (usize, BTreeSet<&'static str>) = cx.update(|cx| {
        let view = opened.view.read(cx);
        let rows = view.list.read(cx).item_count();
        (rows, (0..rows).map(|row| view.row_kind_fine(row, cx)).collect())
    });
    eprintln!("{rows} rows, kinds: {kinds:?}");
    assert!(kinds.iter().all(|kind| slow_frames::KINDS.contains(kind)), "{kinds:?}");
    for kind in ["answer", "table", "code", "thought", "user"] {
        assert!(kinds.contains(kind), "the Thread of the walks has a {kind} row: {kinds:?}");
    }
    // The coarse word of the record of a page that jumped is the fine one's family: a table and a block of code are answers, a diff is a call.
    cx.update(|cx| {
        let view = opened.view.read(cx);
        for row in 0..view.list.read(cx).item_count() {
            let (fine, coarse) = (view.row_kind_fine(row, cx), view.row_kind(row, cx));
            let family = match fine {
                "table" | "code" => "answer",
                "diff" => "tool",
                other => other,
            };
            assert_eq!(family, coarse, "row {row}: {fine} is {coarse} in the record of a page that jumped");
        }
    });
}

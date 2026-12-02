//! The pitch under the batch line (b2492, his A987a «они не упираются прямо в чат», Cursor's numbers; moved to 38 by his A1188, the picture of Cursor's work lines): the live line stands one `ROOM` under the top
//! of a row of work (the room between rows, `AIR`, under the end of the row, and the line's own box, which is the height of a row of work), in the size of the rows over it and in the dim ink, where it stood
//! 28 or 29 points under it in 12.5. The room is the same from the first frame of the line to the last, whatever the words do: held, rolling in or taken. The pitch as the gap lint reads it is
//! `tests/thread_set.rs`; the data of the room is `tests/live_line.rs`.

use super::follow_and_line::began;
use super::thought_line::{Drawn, at_rest, ended, message, tell};
use super::*;
use crate::chat::Event;
use crate::chat_ui::live_line::{AIR, ROOM};
use crate::widgets;
use std::time::Duration;

/// Two calls that have gone by and a third that began: one shut line with the three in it, and the line saying the call that goes on.
fn a_run_at_work() -> Vec<Event> {
    vec![
        message("fix the build"),
        Event::Started,
        began("a", "Read src/a.rs", "read"),
        ended("a", "Read src/a.rs"),
        began("b", "Read src/b.rs", "read"),
        ended("b", "Read src/b.rs"),
    ]
}

/// The boxes of a frame drawn `ms` of the clock after the last.
fn at(window: &mut Window, cx: &mut App, ms: u64) -> Drawn {
    widgets::advance_clock(Duration::from_millis(ms));
    frames_of(window, cx)
}

fn placed(boxes: &Drawn, name: &str) -> (f32, f32, f32, f32) {
    *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", boxes.keys().filter(|key| key.starts_with("chat-")).collect::<Vec<_>>()))
}

#[test]
fn the_pitch_is_the_air_and_the_box_of_the_line_and_the_line_is_in_the_size_of_the_rows_over_it() {
    // The numbers (`AIR` 12 and `ROOM` 36 before his A1188) were a pin of the look and are not pinned any more: the pitch is read from the drawing in the tests below.
    assert_eq!(ROOM - AIR, crate::chat_ui::rich::TOOL_LINE, "a box of the height of a row of work");
    assert_eq!(AIR, crate::chat_ui::list_slots::STEP, "the line stands where the next row would");
    // MENDED to the new fact (the zone of the rows, S13-02): the rows over the line are 15, the size of the prose, and the line follows them.
    assert_eq!(crate::chat_ui::THREAD_ROW, 15.0, "the line is in the size of the rows over it: Cursor's own, the size of its conversation");
}

#[gpui_kit::test]
fn the_middle_of_the_live_line_is_one_room_under_the_middle_of_the_batch_line(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view) = grouped_window(cx, true, a_run_at_work());
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        let boxes = at(window, cx, 0);
        let (fold, line) = (placed(&boxes, "chat-fold-1"), placed(&boxes, "chat-live-line"));
        let (from, to) = (fold.1 + fold.3 / 2.0, line.1 + line.3 / 2.0);
        assert!((to - from - ROOM).abs() < 0.5, "the pitch is {} points: the batch line {fold:?}, the live line {line:?}", to - from);
        assert!((line.3 - (ROOM - AIR)).abs() < 0.01, "the box of the line is {} high: {line:?}", ROOM - AIR);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_room_of_the_line_is_the_same_in_every_frame_from_its_first_to_its_last_while_its_words_are_held_and_while_they_roll(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = grouped_window(cx, true, a_run_at_work());
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        let first = at(window, cx, 0);
        let (fold, line) = (placed(&first, "chat-fold-1"), placed(&first, "chat-live-line"));
        let pitch = line.1 - fold.1;
        // A call begins: its words wait for the 1200 ms of the words that stand, and then roll in over 300 ms. Every frame of that is drawn, 17 ms apart.
        tell(window, cx, &terminal, &view, vec![began("c", "cargo test", "execute")]);
        let (mut rolled, mut held) = (false, false);
        for frame in 0..160 {
            let boxes = at(window, cx, 17);
            let (fold, line) = (placed(&boxes, "chat-fold-1"), placed(&boxes, "chat-live-line"));
            assert!((line.1 - fold.1 - pitch).abs() < 0.01, "frame {frame}: the line is {} under the batch line, it was {pitch}", line.1 - fold.1);
            assert!((line.3 - (ROOM - AIR)).abs() < 0.01, "frame {frame}: the box of the line keeps its height: {line:?}");
            assert!((line.0 - first["chat-live-line"].0).abs() < 0.01, "frame {frame}: and its left edge");
            rolled |= boxes.contains_key("chat-live-ghost");
            held |= boxes.contains_key("chat-live-says-planning-next-moves");
        }
        assert!(held, "the old words stood while the hold went on");
        assert!(rolled, "and the new ones rolled in over them, which is the move that this test would have seen in the room");
        let last = at(window, cx, 0);
        assert!(last.keys().any(|name| name == "chat-live-says-running-cargo-test"), "the words of the call are taken in the end: {:?}", last.keys().filter(|key| key.starts_with("chat-live")).collect::<Vec<_>>());
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_line_has_the_same_pitch_under_a_row_that_is_not_a_batch_line(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    // The last row is the result of a call (a lone call that ended is a row of its own, and a run of one is no batch line): the line stands under it at the same pitch.
    let told = vec![message("fix the build"), Event::Started, began("a", "Read src/a.rs", "read"), ended("a", "Read src/a.rs")];
    let (_guard, handle, _terminal, _view) = grouped_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        let boxes = at(window, cx, 0);
        let (row, line) = (placed(&boxes, "chat-tool-1"), placed(&boxes, "chat-live-line"));
        let (from, to) = (row.1 + row.3 / 2.0, line.1 + line.3 / 2.0);
        assert!((to - from - ROOM).abs() < 1.5, "the pitch is {} points under a row of a call: {row:?} {line:?}", to - from);
    })
    .unwrap();
}

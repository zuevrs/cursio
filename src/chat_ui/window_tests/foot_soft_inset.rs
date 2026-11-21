//! The four points that the foot line keeps for its ring under the one row are soft (his A1037g; the script `new_thread_a_gui` was red at a pane of 320 after it).
//!
//! His A1037g stood the round button that ends the one row `field::SEND_INSET` in from where the card's row ends, as the `+` stands in from the left, and the ring that ends the foot line on the
//! axis of that button (A933e). The first way of doing it gave the foot line a box that ends 4 points further in, and the bar of the line plans its chips for the width of the box it is given:
//! where the chain and `This folder` held in the line by less than those 4 points, the chip fell behind the overflow (`chat-isolation` out, `chat-more` in). The box ends `field::SIDE_CONTROLS` in
//! again, in both shapes, and the 4 points are the ring's own (`slots::Bar::soft_end`): kept where the line has the room, given back to the chips where it has not, and never seen by the plan.
//!
//! Read by the boxes as the window laid them out (`probe::drawn_of`: the boxes of `probe::all` are whole points, and what these tests read is a few points). The pane is not named in points but
//! found from the Thread itself: the words of a chip are as wide in the test's text system as it makes them and not as the app's are, so the case is made from what is measured. The line is drawn
//! where it has room for all it holds, the room that it asks is read from its boxes, and the pane is made as narrow as holds that room and `SPARE` points over it, which is less than the 4 that
//! the ring keeps. The sums are in the messages.

use super::composer_and_bar::{boxes_drawn, drawn_with};
use super::composer_axis::{drawn_in, his_thread};
use super::isolation_chip::{a_project, thread_with};
use super::*;
// The Thread's own `narrow` (its classes of width), not the test module of that name beside this one.
use crate::chat_ui::narrow;
use std::rc::Rc;

type Box4 = (f32, f32, f32, f32);

/// How many points the line holds what it holds by, in the narrow pane: more than nothing, and less than the `field::SEND_INSET` that the ring keeps.
const SPARE: f32 = 2.0;

/// The box that the window drew for `name`, as it was laid out in its last frame.
fn raw(name: &str) -> Option<Box4> {
    crate::probe::drawn_of(name).map(|(x, y, w, h, ..)| (x, y, w, h))
}

/// What the window named in its last frame, for a message.
fn drawn_names() -> Vec<String> {
    boxes_drawn().into_keys().filter(|name| name.starts_with("chat-")).collect()
}

/// The box of `name`, which must be drawn.
fn must(name: &str, when: &str) -> Box4 {
    raw(name).unwrap_or_else(|| panic!("{name} is drawn {when}: {:?}", drawn_names()))
}

fn right(at: Box4) -> f32 {
    at.0 + at.2
}

/// The window told that the folder is on a branch with this name, as every window does for its Threads (`workspace/forms.rs`): the chain of the foot line says it, and a long name makes the
/// chain wide, so that the pane that holds the line by `SPARE` points is a wide one of its class.
fn on_branch(cx: &mut TestAppContext, view: &Entity<ChatView>, branch: &'static str) {
    view.update(cx, |view, _| {
        view.set_where_source(Rc::new(move |_: &gpui_kit::App| Some(crate::chat_ui::branch_chip::WhereNow { branch: Some(branch.into()), worktree: false })))
    });
}

#[gpui_kit::test]
fn where_the_work_runs_stays_a_chip_of_the_foot_line_where_the_line_holds_it_by_less_than_the_ring_keeps(cx: &mut TestAppContext) {
    // A new Thread of an agent that is up in a folder that can make a worktree: the line under the card holds the chain of where it works and the chip of where it will run, and nothing else.
    let (_guard, handle, _terminal, view, _said) = thread_with(cx, Some(a_project(false)));
    on_branch(cx, &view, "feature/room");
    cx.update_window(handle, |_, window, cx| {
        // The pane of the script's case, 320 points, as this window draws it (the card is wider here than in the script, where the words are the app's own).
        let boxes = drawn_in(window, cx, 320.0);
        let at_320 = (boxes.contains_key("chat-isolation"), boxes.contains_key("chat-more"));
        // Where the line has room the chips say how wide they are: from the bar's left edge to the end of the chip of where the work runs, which is the last of them.
        let reference = 380.0;
        drawn_in(window, cx, reference);
        let (field, chip) = (must("chat-field", "at the reference pane"), must("chat-isolation", "at the reference pane"));
        let need = right(chip) - (field.0 + field::FOOT_LEFT);
        // The bar of the line is the card's width less the line's left and the `SIDE_CONTROLS` at its right: the box of the line ends there in both shapes.
        let bar = field.2 - field::FOOT_LEFT - field::SIDE_CONTROLS;
        assert!(bar >= need, "the reference pane has the room for the chips: the bar is {bar} and they ask {need}");
        let width = reference - (bar - (need + SPARE));
        assert!(
            (narrow::MEDIUM_FROM..narrow::WIDE_FROM).contains(&(width + narrow::AROUND)),
            "the narrow pane is of the class of the reference one, or the chips would not be the same: {width} for a bar of {bar} and chips of {need}"
        );
        let boxes = drawn_in(window, cx, width);
        let when = format!("at {width:.2} points, where the bar of the line is {:.2} and the chips ask {need:.2}", width - (reference - bar));
        let (line, field) = (raw("chat-foot-line"), must("chat-field", &when));
        assert!(boxes.contains_key("chat-isolation"), "where the work runs is a chip of the foot line {when}: {:?}", drawn_names());
        assert!(!boxes.contains_key("chat-more"), "nothing of the line is behind the overflow {when}: {:?}", drawn_names());
        let chip = must("chat-isolation", &when);
        let line = line.unwrap_or_else(|| panic!("the foot line is drawn {when}"));
        assert!(chip.0 >= line.0 - 0.5 && right(chip) <= right(line) + 0.5, "the chip is in the foot line {when}: {chip:?} {line:?}");
        // The line holds the chip by less than the 4 points that the ring keeps: those are the chips' where the ring is not there to keep them.
        let spare = field.0 + field.2 - field::SIDE_CONTROLS - right(chip);
        assert!((-0.05..field::SEND_INSET).contains(&spare), "the line holds the chip by less than the {} that the ring keeps, by {spare:.2} {when}", field::SEND_INSET);
        // And at 320 itself, mended to the new fact: the words of the line are 13 now (they were 11), and the chain and the chip of where the work runs no longer both fit in a pane of 320, so the chip
        // is behind the overflow, which is drawn (it was `(true, false)`, as the script reads it, and the chips stand in a pane of the `width` above and wider: it is printed for the report).
        assert_eq!(at_320, (false, true), "at 320 points the chip of where the work runs is behind the overflow, which is drawn");
        println!("the foot line's chips ask {need:.1}; they stand in a pane of {width:.1} and wider, and at 320 the chip of where the work runs is behind the overflow");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_ring_ends_where_the_send_ends_where_the_line_has_room_and_gives_its_four_points_back_where_it_is_full(cx: &mut TestAppContext) {
    let mut told = his_thread();
    told.push(Event::Usage { used: 12_000, size: 100_000, cost: None });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told);
    on_branch(cx, &view, "feature/foot-line-soft-inset");
    cx.update_window(handle, |_, window, cx| {
        // With room, 860 points: in the one row the ring ends `SEND_INSET` further in than the line's box, where the send ends (A933e, A1037g); under the stacked card the ring ends where the box does.
        drawn_in(window, cx, 860.0);
        for (words, shape, in_from_the_edge) in [("", "row", field::SIDE_CONTROLS + field::SEND_INSET), ("one\ntwo", "stacked", field::SIDE_CONTROLS)] {
            drawn_with(&view, words, window, cx);
            let when = format!("in the {shape} at 860 points");
            let (field, ring) = (must("chat-field", &when), must("chat-usage", &when));
            let send = ["chat-send", "chat-voice"].iter().find_map(|name| raw(name)).unwrap_or_else(|| panic!("the round button ends the row {when}: {:?}", drawn_names()));
            assert!((field.0 + field.2 - right(ring) - in_from_the_edge).abs() <= 0.05, "the ring ends {in_from_the_edge} in from the card's edge {when}: {ring:?} {field:?}");
            assert!((right(ring) - right(send)).abs() <= 0.05, "the ring ends where the send ends {when}: {ring:?} {send:?}");
        }
        // Where the line is full, in the one row: the access, the chain, the place and the ring hold it by `SPARE` points, which are the chips' and not the ring's. The room that they ask is read from
        // a pane that has it, and the pane is made as narrow as holds it with those points over.
        let left_end = || ["chat-setting-mode", "chat-where", "chat-place"].iter().filter_map(|name| raw(name)).map(right).fold(f32::MIN, f32::max);
        let reference = 800.0;
        drawn_in(window, cx, reference);
        drawn_with(&view, "", window, cx);
        let (field, ring) = (must("chat-field", "at the reference pane"), must("chat-usage", "at the reference pane"));
        assert!(raw("chat-place").is_some(), "the place stands in the line at the reference pane: {:?}", drawn_names());
        let need = left_end() - (field.0 + field::FOOT_LEFT) + slots::GAP + ring.2;
        let bar = field.2 - field::FOOT_LEFT - field::SIDE_CONTROLS;
        let width = reference - (bar - (need + SPARE));
        assert!(width + narrow::AROUND >= narrow::WIDE_FROM, "the narrow pane is as wide as the reference one in its class: {width} for a bar of {bar} and a line of {need}");
        drawn_in(window, cx, width);
        drawn_with(&view, "", window, cx);
        let when = format!("at {width:.2} points, where the bar of the line is {:.2} and the line asks {need:.2}", width - (reference - bar));
        let (field, ring) = (must("chat-field", &when), must("chat-usage", &when));
        let (left, back) = (left_end(), field.0 + field.2 - right(ring));
        assert!(raw("chat-place").is_some(), "the place stands in the line {when}: {:?}", drawn_names());
        assert!(raw("chat-more").is_none(), "nothing of the line is behind the overflow {when}: {:?}", drawn_names());
        // The ring is `SPARE` nearer the box's end than the send is, the room that the chips needed, and the gap between the ring and what is before it is the gap of the line.
        assert!((ring.0 - left - slots::GAP).abs() <= 0.05, "the ring stands a gap from the chips {when}: the chips end {left:.2}, the ring begins {:.2}", ring.0);
        assert!((back - (field::SIDE_CONTROLS + SPARE)).abs() <= 0.05, "the ring ends {SPARE} points nearer the box's end than the send does {when}: it is {back:.2} in from the card's edge, the send is {} in", field::SIDE_CONTROLS + field::SEND_INSET);
    })
    .unwrap();
}

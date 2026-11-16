//! The output of a command in its well (b2030, the study `research105a`, R03): ONE rule down the left edge of the lines that it printed, drawn as one box
//! for the whole run of them and not as a sign in front of each line (a row of signs has a seam wherever two rows meet, and the seams do not agree at
//! every zoom). The height of the well at rest, the count under it and the fade are in `well_cap.rs`.

use super::follow_and_line::{Boxes, began};
use super::follow_idle::moment;
use super::*;
use crate::chat::{Detail, Event, How};

/// The command is the second item of the Thread: his message is the first.
pub(super) const CALL: usize = 1;

pub(super) fn a_command_that_printed(details: Vec<Detail>) -> Vec<Event> {
    vec![
        Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
        began("t1", "cargo test", "execute"),
        Event::ToolEnded { id: "t1".into(), title: "cargo test".into(), ok: true, details, stopped: false },
        Event::Said { text: "The tests pass.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

pub(super) fn lines(count: usize) -> Vec<Detail> {
    (1..=count).map(|n| Detail::Output(format!("test line {n} ... ok"))).collect()
}

/// The window with the Thread of `a_command_that_printed`, the command opened.
pub(super) fn opened(cx: &mut TestAppContext, details: Vec<Detail>) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, _terminal, view) = chat_window(cx, true, a_command_that_printed(details));
    super::effort_card_frames::bring_to_front(cx, handle);
    // Drawn once as it is, shut, and then opened by a press on its row's key, as a person's press does.
    drawn_at(cx, handle, &view, 860.0);
    view.update(cx, |view, cx| view.toggle(&format!("tool-{CALL}"), CALL, cx));
    assert!(cx.update(|cx| view.read(cx).is_open(&format!("tool-{CALL}"), false)), "the command is open");
    (guard, handle, view)
}

/// The boxes of the window `width` points wide, after the card that opened has moved in.
pub(super) fn drawn_at(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, width: f32) -> Boxes {
    for _ in 0..10 {
        moment(cx, 100);
        cx.update_window(handle, |_, window, cx| {
            if window.viewport_size() != gpui_kit::size(px(width), px(900.0)) {
                window.resize(gpui_kit::size(px(width), px(900.0)));
                window.bounds_changed(cx);
            }
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        })
        .expect("the window is open");
    }
    cx.update_window(handle, |_, window, cx| {
        crate::probe::forget();
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

pub(super) fn rules_of(boxes: &Boxes) -> Vec<&String> {
    boxes.keys().filter(|name| name.starts_with(&format!("chat-well-rule-{CALL}-"))).collect()
}

#[gpui_kit::test]
fn the_output_of_a_command_has_one_rule_down_its_left_edge_and_not_a_sign_in_front_of_each_line(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = opened(cx, lines(5));
    let boxes = drawn_at(cx, handle, &view, 860.0);
    assert_eq!(rules_of(&boxes).len(), 1, "five lines of output are one rule and not five: {:?}", rules_of(&boxes));
    let (rule, well_box) = (boxes[&format!("chat-well-rule-{CALL}-0")], boxes[&format!("chat-tool-out-{CALL}")]);
    let line = well::line();
    assert!((0.5..=1.5).contains(&rule.2), "it is a hairline: {rule:?}");
    // One box that runs from the top of the first line to the bottom of the last: it is over the place where line two meets line three, and every other seam.
    assert!((rule.3 - 5.0 * line).abs() <= 1.5, "five lines of {line} points are as tall as the rule is: {rule:?}");
    for seam in 1..5 {
        let at = rule.1 + seam as f32 * line;
        assert!(rule.1 < at && at < rule.1 + rule.3, "the rule is whole over the seam under line {seam}: {rule:?}");
    }
    assert!((rule.1 - (well_box.1 + S2)).abs() <= 1.5, "it begins where the first line does, under the well's room: {rule:?} in {well_box:?}");
    assert!((rule.1 + rule.3 - (well_box.1 + well_box.3 - S2)).abs() <= 1.5, "and ends where the last line does: {rule:?} in {well_box:?}");
    assert!(rule.0 > well_box.0 && rule.0 < well_box.0 + 2.0 * S3, "at the left edge of the well, where the signs stood: {rule:?} in {well_box:?}");
}

#[gpui_kit::test]
fn a_row_that_says_lines_were_left_out_splits_the_rule_in_two_and_the_rule_never_runs_behind_its_words(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let mut details = lines(3);
    details.push(Detail::Left(40));
    details.extend((4..=5).map(|n| Detail::Output(format!("test line {n} ... ok"))));
    let (_guard, handle, view) = opened(cx, details);
    let boxes = drawn_at(cx, handle, &view, 860.0);
    assert_eq!(rules_of(&boxes).len(), 2, "two runs of printed lines, two rules: {:?}", rules_of(&boxes));
    let (first, second) = (boxes[&format!("chat-well-rule-{CALL}-0")], boxes[&format!("chat-well-rule-{CALL}-1")]);
    let line = well::line();
    assert!((first.3 - 3.0 * line).abs() <= 1.5 && (second.3 - 2.0 * line).abs() <= 1.5, "three lines and two: {first:?} {second:?}");
    let gap = second.1 - (first.1 + first.3);
    assert!((gap - line).abs() <= 1.5, "the row between them, one line high, has no rule: {gap}");
}

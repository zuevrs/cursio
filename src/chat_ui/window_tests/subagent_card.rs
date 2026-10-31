//! The card over the row of a child agent (`t2` of `build97_p3_threads_browser_computers`): what the child was sent to do, whole, after the pointer has rested on the row for 400 ms;
//! gone when the pointer leaves; none for a call that was sent no words. The words come from the agent (`acp::child::assignment_of`) and reach the window as `Event::Assigned`.

use super::*;
use std::time::Duration;

/// A turn in which the agent started a child, and told what it was sent to do (or did not).
fn said(assigned: Option<&str>) -> Vec<Event> {
    let mut said = vec![
        Event::User { text: "map the repo".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "t1".into(), title: "Map the chat".into(), kind: "subagent".into(), parent: None, agent: Some("explore".into()), args: None },
    ];
    said.extend(assigned.map(|text| Event::Assigned { id: "t1".into(), text: text.into() }));
    said
}

/// The pointer goes to the middle of the header of the row `ix` and stays there.
fn point_at_row(cx: &mut TestAppContext, handle: AnyWindowHandle, ix: usize) {
    let at = cx.update_window(handle, |_, window, cx| frames_of(window, cx)[&format!("chat-tool-{ix}")]).unwrap();
    let (x, y) = (at.0 + at.2 / 2.0, at.1 + at.3 / 2.0);
    move_to(cx, handle, x, y);
}

fn move_to(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(px(x), px(y));
        window.dispatch_event(gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }), cx);
        window.render_frame(cx);
    })
    .unwrap();
}

/// The clock goes on by `by` with the pointer where it is, and the boxes of the card are read: its card, and its last line when it has one.
fn after(cx: &mut TestAppContext, handle: AnyWindowHandle, by: Duration) -> (Option<(f32, f32, f32, f32)>, bool) {
    cx.executor().advance_clock(by);
    crate::widgets::advance_clock(by);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let boxes = frames_of(window, cx);
        (boxes.get("assign-card").copied(), boxes.contains_key("assign-card-more"))
    })
    .unwrap()
}

fn open(cx: &mut TestAppContext, assigned: Option<&str>) -> (WindowGuard, AnyWindowHandle) {
    let (guard, handle, _terminal, _view) = chat_window(cx, true, said(assigned));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
    })
    .unwrap();
    (guard, handle)
}

const BRIEF: &str = "Read the two files that hold the rows of a Thread.\n\nSay which owns the list and which owns the cards,\nand name the types that each holds.";

#[gpui_kit::test]
fn resting_on_the_row_of_a_child_for_400_ms_opens_what_it_was_sent_to_do_and_the_card_goes_with_the_pointer(cx: &mut TestAppContext) {
    let (_guard, handle) = open(cx, Some(BRIEF));
    point_at_row(cx, handle, 1);
    let (early, _) = after(cx, handle, Duration::from_millis(300));
    assert!(early.is_none(), "300 ms is not a rest: {early:?}");
    let (card, more) = after(cx, handle, Duration::from_millis(150));
    let card = card.expect("after 450 ms the card is open");
    assert!(!more, "the words are three lines in two paragraphs and none is left out");
    assert!(card.3 > 3.0 * PROSE * PROSE_LINE, "three lines of the Thread's prose and the gap between the paragraphs: {card:?}");
    // It stands while the pointer is on the row, and is gone when it leaves.
    let (still, _) = after(cx, handle, Duration::from_secs(2));
    assert!(still.is_some(), "it stands as long as the pointer rests");
    move_to(cx, handle, 1.0, 1.0);
    let (gone, _) = after(cx, handle, Duration::from_millis(50));
    assert!(gone.is_none(), "the pointer left the row: {gone:?}");
}

#[gpui_kit::test]
fn a_row_of_a_call_that_was_sent_no_words_has_no_card(cx: &mut TestAppContext) {
    for assigned in [None, Some(""), Some("  \n\t ")] {
        let (_guard, handle) = open(cx, assigned);
        point_at_row(cx, handle, 1);
        let (card, _) = after(cx, handle, Duration::from_millis(900));
        assert!(card.is_none(), "{assigned:?}: nothing to show, so no card: {card:?}");
    }
}

#[gpui_kit::test]
fn a_long_brief_shows_twenty_four_lines_and_a_last_line_that_counts_the_rest(cx: &mut TestAppContext) {
    let lines = |count: usize| (1..=count).map(|n| format!("step {n}")).collect::<Vec<_>>().join("\n");
    let (_guard, handle) = open(cx, Some(&lines(24)));
    point_at_row(cx, handle, 1);
    let (card, more) = after(cx, handle, Duration::from_millis(500));
    let exact = card.expect("a card");
    assert!(!more, "twenty-four lines are shown whole and none is left");
    drop(_guard);
    let (_guard, handle) = open(cx, Some(&lines(60)));
    point_at_row(cx, handle, 1);
    let (card, more) = after(cx, handle, Duration::from_millis(500));
    let long = card.expect("a card");
    assert!(more, "the rest is counted in a last line");
    assert!(long.3 > exact.3 && long.3 < exact.3 + 2.0 * PROSE * PROSE_LINE, "the card holds 24 lines and one line more, and not 60: {exact:?} then {long:?}");
}

#[gpui_kit::test]
fn what_the_child_was_sent_that_is_told_after_the_row_was_drawn_is_in_a_row_that_is_made_again(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, _view) = chat_window(cx, true, said(None));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        frames_of(window, cx);
    })
    .unwrap();
    point_at_row(cx, handle, 1);
    let (before, _) = after(cx, handle, Duration::from_millis(600));
    assert!(before.is_none(), "no words yet, no card");
    // The agent says the input a little after the call; the pointer has not moved.
    cx.update_window(handle, |_, _, cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Assigned { id: "t1".into(), text: BRIEF.into() }], cx))).unwrap();
    move_to(cx, handle, 1.0, 1.0);
    point_at_row(cx, handle, 1);
    let (card, _) = after(cx, handle, Duration::from_millis(600));
    assert!(card.is_some(), "the row that was drawn without it is drawn again with it");
}

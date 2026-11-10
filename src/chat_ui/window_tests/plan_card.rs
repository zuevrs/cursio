//! b723: the plan in the card that asks to approve it (`ask_card::plan_body`). It is set as words in a well of the card (no block of lines, so no
//! `chat-ask-N-code`), cut to its first screenful where it is long with a button that shows all of it (`chat-ask-N-plan-all`), whole where it is not,
//! and the card is never taller than the room the pane gives it: the buttons stay where they were, under the plan.

use super::edit_and_revert::Boxes;
use super::*;
use crate::chat_ui::ask_card::{Act, cap_of, plan_fold};

/// A plan of `count` numbered lines of `size` letters each, with a blank line after every third, as a person writes one.
fn numbered(count: usize, size: usize) -> String {
    (1..=count).map(|n| format!("{n}. {}{}", "x".repeat(size), if n % 3 == 0 { "\n" } else { "" })).collect::<Vec<_>>().join("\n")
}

/// The permission of Claude Code's `ExitPlanMode`, with the plan as the engine tells it: whole, and as the shape's own field.
fn approve(plan: &str) -> Event {
    Event::Ask {
        id: 9,
        what: AskKind::Permission,
        title: "Approve Plan".into(),
        details: plan.lines().filter(|line| !line.trim().is_empty()).map(|line| chat::Detail::Output(line.to_string())).collect(),
        offers: vec!["Yes, and auto-accept edits".into(), "Yes, and manually approve edits".into(), "No, keep planning".into()],
        shape: chat::Shape { ways: vec!["allow_always".into(), "allow_once".into(), "reject_once".into()], plan: Some(plan.into()), ..Default::default() },
    }
}

/// A window whose card asks to approve `plan`.
fn asked(cx: &mut TestAppContext, plan: &str) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let said = vec![Event::User { text: "plan it".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }, approve(plan)];
    let (guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.ask_sync(window, cx))).unwrap();
    (guard, handle, view)
}

/// The window drawn until it settles at this size, and the boxes of what is named in it.
fn drawn(window: &mut Window, cx: &mut App, width: f32, height: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(height)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// How tall the well of the plan is: the block less the button under it and the gap between them (a block that has no button is the well).
fn well_of(boxes: &Boxes) -> f32 {
    let block = boxes["chat-ask-9-plan"];
    boxes.get("chat-ask-9-plan-all").map_or(block.3, |button| block.3 - button.3 - crate::design::XS)
}

#[gpui_kit::test]
fn a_long_plan_is_cut_to_its_first_screenful_and_opens_whole_and_the_buttons_stay_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = asked(cx, &numbered(60, 40));
    let cut = cx.update_window(handle, |_, window, cx| drawn(window, cx, 700.0, 700.0)).unwrap();
    assert!(!cut.contains_key("chat-ask-9-code"), "the plan is words and not a block of lines: {:?}", names_with(&cut, "chat-ask-9"));
    assert!(cut.contains_key("chat-ask-9-plan-all"), "a plan of sixty lines has the button that shows all of it: {:?}", names_with(&cut, "chat-ask-9"));
    let fold = plan_fold(cap_of(700.0, cut["chat-field"].3));
    assert!((well_of(&cut) - fold).abs() < 1.0, "the plan is cut at the first screenful, {fold}: it is {}", well_of(&cut));
    let (card, block) = (cut["chat-ask-9"], cut["chat-ask-9-plan"]);
    assert!(card.3 <= cap_of(700.0, cut["chat-field"].3) + 0.5, "the card is {} high and the pane leaves it {}", card.3, cap_of(700.0, cut["chat-field"].3));
    // The three buttons of the agent are under the plan, in the card.
    for button in ["chat-ask-9-0", "chat-ask-9-1", "chat-ask-9-2"] {
        let at = *cut.get(button).unwrap_or_else(|| panic!("{button} is drawn: {:?}", names_with(&cut, "chat-ask-9")));
        assert!(at.1 >= block.1 + block.3 - 0.5, "{button} is under the plan: {at:?} and the plan is {block:?}");
        assert!(at.1 + at.3 <= card.1 + card.3 + 0.5, "{button} is in the card: {at:?} and the card is {card:?}");
    }
    // `show all` opens the rest of it; the card is no taller for it (its middle scrolls, the buttons stay), and `show less` cuts it again.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.ask_act(Act::WholePlan(true), window, cx))).unwrap();
    let whole = cx.update_window(handle, |_, window, cx| drawn(window, cx, 700.0, 700.0)).unwrap();
    assert!(well_of(&whole) > fold + 200.0, "all of the plan is drawn: {} against {fold}", well_of(&whole));
    assert!(whole["chat-ask-9"].3 <= cap_of(700.0, whole["chat-field"].3) + 0.5, "the card is still within its room: {}", whole["chat-ask-9"].3);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.ask_act(Act::WholePlan(false), window, cx))).unwrap();
    let again = cx.update_window(handle, |_, window, cx| drawn(window, cx, 700.0, 700.0)).unwrap();
    assert!((well_of(&again) - fold).abs() < 1.0, "cut again: {}", well_of(&again));
}

/// The wheel turned over the card's middle, as a hand does: negative goes down the plan.
fn wheel_over(window: &mut Window, cx: &mut App, at: (f32, f32), by: f32) {
    let wheel = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
        position: gpui_kit::point(px(at.0), px(at.1)),
        delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(by))),
        modifiers: gpui_kit::Modifiers::none(),
        touch_phase: gpui_kit::TouchPhase::Moved,
        source: gpui_kit::ScrollSource::Pointer,
    });
    window.dispatch_event(wheel, cx);
}

#[gpui_kit::test]
fn a_press_on_show_all_opens_the_plan_and_a_second_one_at_its_end_cuts_it_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = asked(cx, &numbered(60, 40));
    let cut = cx.update_window(handle, |_, window, cx| drawn(window, cx, 700.0, 700.0)).unwrap();
    assert!(cut["chat-ask-9-plan-all"].1 + cut["chat-ask-9-plan-all"].3 <= cut["chat-ask-9"].1 + cut["chat-ask-9"].3, "the button is in the card, under the cut plan");
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-ask-9-plan-all")).unwrap();
    assert!(cx.update_window(handle, |_, _, cx| view.read(cx).ask.draft.whole_plan).unwrap(), "the first press opens it");
    // The whole plan is longer than the card, and the button that cuts it again is at its end: the hand turns the wheel to it, as it does to read.
    let whole = cx.update_window(handle, |_, window, cx| drawn(window, cx, 700.0, 700.0)).unwrap();
    let card = whole["chat-ask-9"];
    let middle = (card.0 + card.2 / 2.0, card.1 + card.3 / 2.0);
    cx.update_window(handle, |_, window, cx| wheel_over(window, cx, middle, -5000.0)).unwrap();
    let end = cx.update_window(handle, |_, window, cx| drawn(window, cx, 700.0, 700.0)).unwrap();
    let button = end["chat-ask-9-plan-all"];
    assert!(button.1 >= card.1 && button.1 + button.3 <= card.1 + card.3 + 0.5, "`show less` is in view at the end of the plan: {button:?} in {card:?}");
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-ask-9-plan-all")).unwrap();
    assert!(!cx.update_window(handle, |_, _, cx| view.read(cx).ask.draft.whole_plan).unwrap(), "the second cuts it");
}

#[gpui_kit::test]
fn a_plan_of_nine_short_lines_is_set_whole_with_no_button(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = asked(cx, &numbered(9, 40));
    for width in [700.0, 410.0] {
        let boxes = cx.update_window(handle, |_, window, cx| drawn(window, cx, width, 700.0)).unwrap();
        assert!(boxes.contains_key("chat-ask-9-plan"), "the plan is drawn at {width}");
        assert!(!boxes.contains_key("chat-ask-9-plan-all"), "nine short lines are not cut at {width}: {:?}", names_with(&boxes, "chat-ask-9"));
        assert!(well_of(&boxes) >= 9.0 * 20.0, "all nine lines are in the well at {width}: {}", well_of(&boxes));
        assert!(boxes["chat-ask-9"].3 <= cap_of(700.0, boxes["chat-field"].3) + 0.5);
    }
}

#[gpui_kit::test]
fn a_narrow_window_cuts_a_plan_whose_lines_wrap_to_more_than_the_first_screenful(cx: &mut TestAppContext) {
    // Nine lines of ninety letters are nine lines in a wide window and two or three each in a narrow one.
    let (_guard, handle, _view) = asked(cx, &numbered(9, 90));
    let wide = cx.update_window(handle, |_, window, cx| drawn(window, cx, 1100.0, 700.0)).unwrap();
    assert!(!wide.contains_key("chat-ask-9-plan-all"), "whole at 1100: {:?}", names_with(&wide, "chat-ask-9"));
    let narrow = cx.update_window(handle, |_, window, cx| drawn(window, cx, 410.0, 700.0)).unwrap();
    assert!(narrow.contains_key("chat-ask-9-plan-all"), "cut at 410: {:?}", names_with(&narrow, "chat-ask-9"));
    assert!((well_of(&narrow) - plan_fold(cap_of(700.0, narrow["chat-field"].3))).abs() < 1.0, "{}", well_of(&narrow));
    assert!(narrow["chat-ask-9"].3 <= cap_of(700.0, narrow["chat-field"].3) + 0.5);
}

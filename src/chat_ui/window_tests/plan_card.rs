//! b723: the plan in the card that asks to approve it (`ask_card::plan_body`). It is set as words in a well of the card (no block of lines, so no
//! `chat-ask-N-code`), cut to its first screenful where it is long with a button that shows all of it (`chat-ask-N-plan-all`), whole where it is not,
//! and the card is never taller than the room the pane gives it: the buttons stay where they were, under the plan.

use super::edit_and_revert::Boxes;
use super::*;
use crate::chat_ui::ask_card::{Act, plan_fold};

/// The most that the card has in a pane `height` high, with the field whose card is `field` points high under it: what the card gives the window to keep is the field AND the foot
/// row under it (`ChatView::field_at_rest`), the foot row being no part of the box that is named `chat-field` (mended with the foot row, the owner's A868 to A874).
fn cap_of(height: f32, field: f32) -> f32 {
    crate::chat_ui::ask_card::cap_of(height, field + field::FOOT_ROOM)
}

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

/// A window whose card asks to approve `plan`, with no motion in the fold of the plan: a press on `show all` is the whole of the words in the next frame (the fold that moves is `the_fold_of_a_long_plan_moves...`).
fn asked(cx: &mut TestAppContext, plan: &str) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let said = vec![Event::User { text: "plan it".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }, approve(plan)];
    let (guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.ask.motion = Some(false);
            view.ask_sync(window, cx)
        })
    })
    .unwrap();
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

/// `show all` and `show less` where motion is wanted (b3411): the fold goes from the cut to the whole of the words and back over `Tempo::OPEN`, each press beginning where the fold was (a press is no jump). The clock is the
/// test's own, so a frame is the instant that the test says; with no motion the press is the whole of the words at once (`a_long_plan_is_cut_to_its_first_screenful...`, which asks for none).
#[gpui_kit::test]
fn the_fold_of_a_long_plan_moves_between_the_cut_and_the_whole_where_motion_is_wanted(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = asked(cx, &numbered(60, 40));
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.ask.motion = Some(true))).unwrap();
    let cut = cx.update_window(handle, |_, window, cx| drawn(window, cx, 700.0, 700.0)).unwrap();
    let rest = well_of(&cut);
    let time = crate::widgets::Tempo::OPEN.time;
    let press = |cx: &mut TestAppContext, whole: bool| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.ask_act(Act::WholePlan(whole), window, cx))).unwrap();
    };
    let well = |cx: &mut TestAppContext| well_of(&cx.update_window(handle, |_, window, cx| drawn(window, cx, 700.0, 700.0)).unwrap());
    press(cx, true);
    let start = well(cx);
    assert!((start - rest).abs() < 1.0, "it begins where it was, at the cut: {start} after {rest}");
    crate::widgets::advance_clock(time / 2);
    let half = well(cx);
    assert!(half > rest + 1.0, "it is on its way: {half} over the cut, {rest}");
    crate::widgets::advance_clock(time * 2);
    let whole = well(cx);
    assert!(whole > half + 1.0 && whole > rest + 200.0, "it comes to the whole of the words: {whole}, after {half} of the way");
    // Shut again, it goes back the same road: from the whole, through the middle, to the cut.
    press(cx, false);
    let back = well(cx);
    assert!((back - whole).abs() < 1.0, "it begins where it was, at the whole: {back} after {whole}");
    crate::widgets::advance_clock(time / 2);
    let back_half = well(cx);
    assert!(back_half < whole - 1.0 && back_half > rest + 1.0, "it is on its way back: {back_half} between {rest} and {whole}");
    crate::widgets::advance_clock(time * 2);
    let end = well(cx);
    assert!((end - rest).abs() < 1.0, "it is cut again: {end} against {rest}");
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

/// Three steps, the first with a note under it.
const STEPS: &str = "1. Read the parser\n   - it lives in `src/parse.rs`\n2. Split it in two\n3. Run the tests";

/// The boxes of the rows of the steps, one for each of `count`.
fn rows_of(boxes: &Boxes, count: usize) -> Vec<(f32, f32, f32, f32)> {
    (1..=count)
        .map(|n| *boxes.get(&format!("chat-ask-plan-step-9-{n}")).unwrap_or_else(|| panic!("step {n} is drawn: {:?}", names_with(boxes, "chat-ask"))))
        .collect()
}

#[gpui_kit::test]
fn a_plan_of_steps_is_numbered_rows_with_their_count_in_the_head_and_the_agents_buttons_under_them(cx: &mut TestAppContext) {
    let (_guard, handle, view) = asked(cx, STEPS);
    for width in [700.0, 410.0, 300.0] {
        let boxes = cx.update_window(handle, |_, window, cx| drawn(window, cx, width, 700.0)).unwrap();
        let (card, block) = (boxes["chat-ask-9"], boxes["chat-ask-9-plan"]);
        let rows = rows_of(&boxes, 3);
        assert!(!boxes.contains_key("chat-ask-9-code"), "the plan is rows and not a block of lines at {width}");
        assert!(!boxes.contains_key("chat-ask-plan-step-9-4"), "three steps are three rows at {width}");
        // MENDED to the new fact (b2058, N02): the count is no chip of its own any more, the head of the card says it in its words (`Plan ready · 3 steps`, `plan_ready::head`)
        // over the rows; the rows stand one under the other at one left edge.
        assert!(!boxes.contains_key("chat-ask-plan-count-9"), "the count is in the words of the head, not in a chip at {width}: {:?}", names_with(&boxes, "chat-ask"));
        let said = cx.update_window(handle, |_, _, cx| {
            let (ask, ix) = view.read(cx).ask_now(cx).expect("a question waits");
            view.read(cx).ask_spec(&ask, ix, cx).question
        });
        assert_eq!(said.unwrap(), "Plan ready \u{b7} 3 steps", "the head says the count at {width}");
        assert!(card.1 <= rows[0].1, "the head is over the first row at {width}: {card:?} and {:?}", rows[0]);
        for pair in rows.windows(2) {
            assert!(pair[1].1 >= pair[0].1 + pair[0].3 - 0.5, "a row is under the one before it at {width}: {pair:?}");
            assert!((pair[1].0 - pair[0].0).abs() < 0.5, "the rows stand at one left edge at {width}: {pair:?}");
        }
        for row in &rows {
            assert!(row.0 >= card.0 && row.0 + row.2 <= card.0 + card.2 + 0.5, "a row is inside the card at {width}: {row:?} in {card:?}");
            assert!(row.1 >= block.1 - 0.5 && row.1 + row.3 <= block.1 + block.3 + 0.5, "a row is inside the plan's block at {width}: {row:?} in {block:?}");
        }
        // The note under the first step makes it taller than the second, which has none.
        assert!(rows[0].3 > rows[1].3 + 10.0, "the first step has a note under it at {width}: {:?} and {:?}", rows[0], rows[1]);
        // The three buttons are the agent's own, under the plan, in the card.
        for button in ["chat-ask-9-0", "chat-ask-9-1", "chat-ask-9-2"] {
            let at = *boxes.get(button).unwrap_or_else(|| panic!("{button} is drawn at {width}: {:?}", names_with(&boxes, "chat-ask-9")));
            assert!(at.1 >= block.1 + block.3 - 0.5, "{button} is under the plan at {width}: {at:?} and the plan is {block:?}");
            assert!(at.1 + at.3 <= card.1 + card.3 + 0.5, "{button} is in the card at {width}: {at:?} and the card is {card:?}");
        }
        assert!(!boxes.contains_key("chat-ask-9-plan-all"), "three steps are not cut at {width}");
    }
}

#[gpui_kit::test]
fn a_step_that_is_long_wraps_in_a_narrow_pane_and_is_never_cut_off_at_the_side(cx: &mut TestAppContext) {
    let long = "word ".repeat(30);
    let (_guard, handle, _view) = asked(cx, &format!("1. Short\n2. {long}\n3. Short"));
    let wide = cx.update_window(handle, |_, window, cx| drawn(window, cx, 700.0, 700.0)).unwrap();
    let narrow = cx.update_window(handle, |_, window, cx| drawn(window, cx, 300.0, 700.0)).unwrap();
    let (wide_rows, narrow_rows) = (rows_of(&wide, 3), rows_of(&narrow, 3));
    assert!(narrow_rows[1].3 > wide_rows[1].3 + 20.0, "the long step takes more lines in the narrow pane: {:?} against {:?}", narrow_rows[1], wide_rows[1]);
    assert!(narrow_rows[1].3 > narrow_rows[0].3 + 40.0, "and more than a short step does: {:?} against {:?}", narrow_rows[1], narrow_rows[0]);
    let card = narrow["chat-ask-9"];
    for row in &narrow_rows {
        assert!(row.0 + row.2 <= card.0 + card.2 + 0.5, "no row is wider than the card at 300: {row:?} in {card:?}");
    }
    assert!(card.3 <= cap_of(700.0, narrow["chat-field"].3) + 0.5, "the card is within its room: {}", card.3);
}

#[gpui_kit::test]
fn a_plan_that_is_not_steps_is_set_in_its_well_as_it_was_with_no_count(cx: &mut TestAppContext) {
    for prose in ["I will look at the parser and then change it.", "# Plan\n\n## Step 1\n\n- read it\n\n## Step 2\n\n- change it"] {
        let (_guard, handle, _view) = asked(cx, prose);
        let boxes = cx.update_window(handle, |_, window, cx| drawn(window, cx, 700.0, 700.0)).unwrap();
        assert!(boxes.contains_key("chat-ask-9-plan"), "the plan is drawn: {:?}", names_with(&boxes, "chat-ask"));
        assert!(!boxes.contains_key("chat-ask-plan-count-9"), "words are no steps and have no count: {:?}", names_with(&boxes, "chat-ask"));
        assert!(!boxes.contains_key("chat-ask-plan-step-9-1"), "and no rows: {:?}", names_with(&boxes, "chat-ask"));
        assert!(boxes.contains_key("chat-ask-9-0"), "the buttons are where they were");
    }
}

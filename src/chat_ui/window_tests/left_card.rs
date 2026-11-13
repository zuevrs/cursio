//! The card of the plan's limits that the chip after the model opens (`design39_rich_cards_modes_limits_hover`, the owner's picture of MonoCode's limits popover): the agent's
//! name, a block for each window it told (`N% used`, a bar, `N% remaining`, when it resets), the height the window was told before it opened, and the way back with Escape. No
//! agent runs: the Thread is told by hand, and what the agent told of its plan is what the test says it told.

use super::*;
use crate::chat_options::fixtures;

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

/// What an agent told: this much of the 5 hours and of the week used, the week at a pace that runs it out before it is over where `week_over` is.
fn told_of_the_plan(five: u32, week: u32, week_over: bool) -> crate::limits::Said {
    let part = |percent: u32, pace: crate::limits::Pace| crate::limits::Part { percent, fill: percent as f32 / 100.0, pace, resets_in: "3h 30m".into(), at: "17:00".into() };
    let week_pace = if week_over { crate::limits::Pace::Over } else { crate::limits::Pace::On };
    crate::limits::Said { five: Some(part(five, crate::limits::Pace::On)), week: Some(part(week, week_pace)), resets: Some("17:00".into()), old: None }
}

fn step<R>(cx: &mut TestAppContext, handle: AnyWindowHandle, what: impl FnOnce(&mut Window, &mut App) -> R) -> R {
    cx.update_window(handle, |_, window, cx| what(window, cx)).unwrap()
}

/// The card is open when its head is drawn: the chip that opens it and the row of the model's menu that opens the same card beside it have no head of their own.
fn is_open(boxes: &Boxes) -> bool {
    boxes.contains_key("chat-plan-left-head-title")
}

#[gpui_kit::test]
fn a_press_on_the_plan_chip_opens_the_card_of_what_the_agent_told_a_block_for_each_window_within_the_height_the_window_was_told(cx: &mut TestAppContext) {
    let _told = crate::limits::told_in_test("Claude Code", told_of_the_plan(95, 45, true));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Claude Code"), Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }]);
    step(cx, handle, |window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        assert!(boxes.contains_key("chat-plan-left"), "a plan that is nearly gone is a chip of the bar: {:?}", names_with(&boxes, "chat-"));
        assert!(!is_open(&boxes), "and the card is not open before it is pressed");
        click_on(window, cx, "chat-plan-left");
    });
    step(cx, handle, |window, cx| {
        let open = drawn_again(window, cx);
        assert!(is_open(&open), "the card of the plan is open: {:?}", names_with(&open, "chat-plan-left"));
        // The first window the agent told is the first block, and the second the second, whatever the windows are.
        for at in 0..2 {
            for part in ["", "-title", "-used", "-bar", "-left", "-resets"] {
                let name = format!("chat-plan-left-{at}{part}");
                assert!(open.contains_key(&name), "{name} is drawn: {:?}", names_with(&open, "chat-plan-left"));
            }
        }
        assert!(!open.contains_key("chat-plan-left-2"), "the agent told two windows and the card has two blocks");
        let (first, second) = (open["chat-plan-left-0"], open["chat-plan-left-1"]);
        assert!(first.1 + first.3 <= second.1 + 0.5, "the blocks are one under the other: {first:?} {second:?}");
        assert!((first.2 - second.2).abs() <= 0.5, "and as wide as each other: {first:?} {second:?}");
        // The bar is the thin one: six points, inside its block with the card's padding at its sides.
        let (bar, block) = (open["chat-plan-left-0-bar"], first);
        assert!((bar.3 - 6.0).abs() <= 0.5, "the bar is six points thick: {bar:?}");
        assert!(bar.0 >= block.0 + 11.5 && bar.0 + bar.2 <= block.0 + block.2 - 11.5, "inside the block's padding: {bar:?} {block:?}");
        // `N% used` stands at the right and the name at the left of one line, and `N% remaining` at the left and when it resets at the right of the line under the bar.
        let (title, used, left, resets) = (open["chat-plan-left-0-title"], open["chat-plan-left-0-used"], open["chat-plan-left-0-left"], open["chat-plan-left-0-resets"]);
        assert!(title.0 < used.0 && (title.1 - used.1).abs() <= 6.0, "the name, then the figure, on one line: {title:?} {used:?}");
        assert!(left.0 < resets.0 && (left.1 - resets.1).abs() <= 6.0, "what is left, then when it resets, on one line: {left:?} {resets:?}");
        assert!(bar.1 > title.1 && left.1 > bar.1, "the name over the bar over what is left: {title:?} {bar:?} {left:?}");
        // The head: the agent's name over how long ago it told, above the first block.
        let (head, note) = (open["chat-plan-left-head-title"], open.get("chat-plan-left-head-note"));
        assert!(head.1 + head.3 <= first.1, "the head is over the blocks: {head:?} {first:?}");
        assert!(note.is_none(), "an agent whose time of telling is not known has no line of it: {note:?}");
        // The height the window was told before the menu opened is never short of the card that is drawn (a menu that is told too little is put over the head of the pane).
        let (_, tall) = view.read(cx).open_menu().expect("the chip told the window how tall its menu is");
        let (top, foot) = (head.1, second.1 + second.3);
        assert!(foot - top <= tall - 10.0 + 0.5, "the plan says {tall} points with the air of the menu, the card is {} tall", foot - top);
    });
    step(cx, handle, |window, cx| {
        window.press("escape", cx);
    });
    step(cx, handle, |window, cx| {
        let shut = drawn_again(window, cx);
        assert!(!is_open(&shut) && !shut.contains_key("chat-plan-left-0"), "Escape shuts it: {:?}", names_with(&shut, "chat-plan-left"));
        assert!(shut.contains_key("chat-plan-left"), "and the chip stays");
    });
}

#[gpui_kit::test]
fn the_card_of_an_agent_that_told_one_window_has_one_block_and_the_row_of_the_plan_in_the_models_menu_opens_the_same_card_beside_it(cx: &mut TestAppContext) {
    let only_five = crate::limits::Said { week: None, ..told_of_the_plan(30, 0, false) };
    let _told = crate::limits::told_in_test("Claude Code", only_five);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Claude Code"), Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }]);
    step(cx, handle, |window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        assert!(!boxes.contains_key("chat-plan-left"), "plenty left is no chip of the bar: {:?}", names_with(&boxes, "chat-"));
        click_on(window, cx, "chat-setting-model");
        let first = drawn_again(window, cx);
        assert!(first.contains_key("chat-model-row-left"), "the first menu has the row of the plan");
        click_on(window, cx, "chat-plan-left");
        let open = drawn_again(window, cx);
        assert!(is_open(&open), "the row opens the card beside the menu: {:?}", names_with(&open, "chat-plan-left"));
        assert!(open.contains_key("chat-plan-left-0") && !open.contains_key("chat-plan-left-1"), "a block for the one window told: {:?}", names_with(&open, "chat-plan-left"));
    });
}

#[gpui_kit::test]
fn a_thread_with_plenty_left_has_the_plan_as_a_quiet_line_under_the_field_and_a_press_opens_the_same_card_over_it(cx: &mut TestAppContext) {
    let _told = crate::limits::told_in_test("Claude Code", told_of_the_plan(46, 71, false));
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Claude Code"), Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }]);
    step(cx, handle, |window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        assert!(boxes.contains_key("chat-footer-limits"), "a plan with plenty left is a line under the field: {:?}", names_with(&boxes, "chat-"));
        assert!(!boxes.contains_key("chat-plan-left"), "and no chip of the bar: {:?}", names_with(&boxes, "chat-plan"));
        let (line, field) = (boxes["chat-footer-limits"], boxes["chat-field"]);
        assert!(line.1 >= field.1 + field.3 - 0.5, "the line stands under the field: {line:?} {field:?}");
        assert!(line.2 >= 100.0 && line.2 <= 260.0, "a meter and two windows' words, not a bar across the pane: {line:?}");
        click_on(window, cx, "chat-footer-limits");
    });
    step(cx, handle, |window, cx| {
        let open = drawn_again(window, cx);
        assert!(is_open(&open), "a press opens the card of the plan: {:?}", names_with(&open, "chat-plan-left"));
        assert!(open.contains_key("chat-plan-left-0") && open.contains_key("chat-plan-left-1"), "a block for each window told: {:?}", names_with(&open, "chat-plan-left"));
        let (line, card) = (open["chat-footer-limits"], open["chat-plan-left-head"]);
        assert!(card.1 + card.3 <= line.1 + 0.5, "the card opens over the line, upwards: {card:?} {line:?}");
    });
}

#[gpui_kit::test]
fn the_line_is_not_there_where_the_chip_stands_in_the_bar_or_the_agent_told_nothing(cx: &mut TestAppContext) {
    {
        let _told = crate::limits::told_in_test("Claude Code", told_of_the_plan(95, 45, true));
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Claude Code"), Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }]);
        step(cx, handle, |window, cx| {
            let boxes = drawn_at(window, cx, 860.0);
            assert!(boxes.contains_key("chat-plan-left"), "a plan that is nearly gone is a chip of the bar: {:?}", names_with(&boxes, "chat-"));
            assert!(!boxes.contains_key("chat-footer-limits"), "and then the line does not say it twice: {:?}", names_with(&boxes, "chat-footer"));
        });
    }
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Claude Code"), Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }]);
    step(cx, handle, |window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        assert!(!boxes.contains_key("chat-footer-limits") && !boxes.contains_key("chat-footer-bar"), "an agent that told nothing has no line: {:?}", names_with(&boxes, "chat-footer"));
    });
}

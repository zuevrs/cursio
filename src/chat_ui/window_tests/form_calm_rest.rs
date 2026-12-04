//! The bar under the field at rest, in a window (`build16_form_calm`): the plus, the model, the access chip where the agent has a mode, the voice (the microphone in Send's place while nothing is written) for every
//! agent and at every width, and the ring where the agent says its context; the other settings of the agent only when they are not the usual; the first menu of the model
//! as the one place that has all the rest, in the order the old bar had it; and each of them reachable by the name that a script knew it by. No agent runs: the Thread is told by hand.
//!
//! A menu is gone after the update that pressed Escape, so a test that opens one menu after another does each in a step of its own.

use super::*;
use crate::testkit::chat_options::fixtures;

// (Mended for the foot row, A868 to A874: `assert_the_bar` lists the card's row, from the left, and then the foot row's.)
// (Mended with build305, the owner's A910, way C: the model's chip is in the card's row between the `+` and the voice, so it is the second control of the list.)
// (Mended to the new fact, the owner's A959, P2: with nothing written the voice is the round button in Send's place and there is no `chat-send` in these lists.)
const AT_REST: [&str; 3] = ["chat-attach", "chat-setting-model", "chat-voice"];
/// The same for an agent that has a mode: the access chip is the first of the foot line under the card, whatever the mode is.
const WITH_MODE: [&str; 4] = ["chat-attach", "chat-setting-model", "chat-voice", "chat-setting-mode"];
/// The same with the context told: the ring ends the foot line, whatever the figure is.
const WITH_CONTEXT: [&str; 5] = ["chat-attach", "chat-setting-model", "chat-voice", "chat-setting-mode", "chat-usage"];

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

fn usage(used: u64) -> Event {
    Event::Usage { used, size: 100_000, cost: None }
}

fn said_of_the_plan(five: u32, week: u32) -> crate::limits::Said {
    let part = |percent: u32| crate::limits::Part { percent, fill: percent as f32 / 100.0, pace: crate::limits::Pace::On, resets_in: "31m".into(), at: "13:29".into() };
    crate::limits::Said { five: Some(part(five)), week: Some(part(week)), month: None, resets: Some("13:29".into()), old: None }
}

/// The rows of the first menu that is open, from the top, as the names a script knows them by (the lit copies left out).
fn rows_of_the_menu(boxes: &Boxes) -> Vec<String> {
    names_with(boxes, "chat-model-row-").into_iter().filter(|name| !name.ends_with("-lit")).collect()
}

/// One step of a hand, in an update of the window of its own.
fn step<R>(cx: &mut TestAppContext, handle: AnyWindowHandle, what: impl FnOnce(&mut Window, &mut App) -> R) -> R {
    cx.update_window(handle, |_, window, cx| what(window, cx)).unwrap()
}

#[gpui_kit::test]
fn at_rest_every_agent_has_a_bar_of_the_plus_the_model_the_access_chip_where_it_has_a_mode_the_voice_and_the_send_in_one_row_at_every_width(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let mut every = the_seven();
    every.push(("Gemini CLI", "Gemini CLI", fixtures::learned(&fixtures::gemini())));
    step(cx, handle, |window, cx| {
        for (case, who, items) in &every {
            terminal.update(cx, |terminal, cx| terminal.hears(&[hello(who), Event::Settings { items: items.clone() }], cx));
            view.update(cx, |_, cx| cx.notify());
            for width in [860.0f32, 520.0, 360.0] {
                let boxes = drawn_at(window, cx, width);
                let bar = assert_the_bar(&boxes, &format!("for {case} at {width} points"));
                let rest: &[&str] = if crate::chat_options::footer(who, items).mode.is_some() { &WITH_MODE } else { &AT_REST };
                if width >= 520.0 {
                    assert_eq!(bar, rest, "{case} at {width} points: the plus, the model, the access chip where the agent has a mode, the voice (the microphone in Send's place while nothing is written), and nothing else of what the agent is set to");
                    assert!(!boxes.contains_key("chat-more"), "{case} at {width} points: nothing is behind an overflow: {bar:?}");
                } else {
                    // A pane of 360 points is the room of the old rule, which is not this round's: a model with a long name may leave the plus
                    // and the voice behind the overflow, as it always did, but nothing of what the agent is set to has come into the bar.
                    assert!(bar.iter().all(|name| rest.contains(&name.as_str()) || name == "chat-more"), "{case} at {width} points: {bar:?}");
                    assert!(bar.iter().any(|name| name == "chat-setting-model") && bar.iter().any(|name| name == "chat-voice"), "{case}: the model and the voice in Send's place stay: {bar:?}");
                }
                for gone in ["chat-usage", "chat-plan-left", "chat-omp-settings", "chat-context-ring"] {
                    assert!(!boxes.contains_key(gone), "{case} at {width} points: `{gone}` is not in a bar at rest: {:?}", names_with(&boxes, "chat-"));
                }
                assert!(names_with(&boxes, "composer-plugin-").is_empty(), "{case}: no button of a plugin");
            }
        }
    });
}

#[gpui_kit::test]
fn the_first_menu_of_the_model_has_the_plan_and_a_plugin_under_a_second_hairline_in_the_order_of_the_old_bar_and_not_the_mode_that_the_foot_line_has(cx: &mut TestAppContext) {
    let _told = crate::testkit::limits::told_in_test("Claude Code", said_of_the_plan(8, 45));
    let said = vec![hello("Claude Code"), Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }, usage(12_000)];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update(|cx| view.update(cx, |view, cx| view.set_plugin_actions(vec![plugin_button("demo", "review", "Review this")], cx)));
    step(cx, handle, |window, cx| {
        let rest = drawn_at(window, cx, 860.0);
        assert_eq!(assert_the_bar(&rest, "with everything told"), WITH_CONTEXT, "a Thread with its context told, its plan told and a plugin has the access chip and the ring, and the plan and the plugin are rows of the menu (the access is not: the chip says it)");
        click_on(window, cx, "chat-setting-model");
        let open = drawn_again(window, cx);
        // MENDED for `build43_effort_in_menu`: how much it thinks is no row any more, it is the block of the levels under the last row (checked below);
        // the rows are the model, and under the second hairline the plan and the plugin, in the order of the old bar. MENDED for the owner's A933d: the access is the chip of the foot
        // line, which has room for it at 860 points, and the menu does not say it again (where the line has no room it is a row again: `tests/mode_in_foot.rs`).
        assert_eq!(
            rows_of_the_menu(&open),
            ["chat-model-row-model", "chat-model-row-left", "chat-model-row-plugin-demo-review"],
            "the model, and under the second hairline the plan and the plugin, in the order of the old bar (the context is the ring's and has no row: the owner's A870; the mode is the chip's: A933d); how much it thinks is the block below them"
        );
        let (last, block) = (open["chat-model-row-plugin-demo-review"], open.get("chat-effort-card").copied().unwrap_or_else(|| panic!("the levels are the block of the menu: {:?}", names_with(&open, "chat-"))));
        assert!(block.1 >= last.1 + last.3, "the block of the levels is under the last row: {last:?} {block:?}");
        // The hairline: there is room between the model's row and the first below it that the rows below do not have between themselves.
        let gap = |upper: &str, lower: &str| open[lower].1 - (open[upper].1 + open[upper].3);
        let (rule, between) = (gap("chat-model-row-model", "chat-model-row-left"), gap("chat-model-row-left", "chat-model-row-plugin-demo-review"));
        assert!(rule > between + 1.0, "a hairline stands between the model and the plan, and none between the rows under it: {rule} {between}");
        // Each row is known by the name of the control that it took the place of, at the same place. (The mode's chip is in the foot line and no row of this menu took its place.)
        for (row, old) in [("left", "chat-plan-left"), ("plugin-demo-review", "composer-plugin-demo-review")] {
            assert_eq!(open[old], open[&format!("chat-model-row-{row}")], "{old} is the row {row}: {:?}", names_with(&open, "chat-"));
        }
        assert!(rest.contains_key("chat-opt-mode") && !open.contains_key("chat-model-row-mode"), "the mode has the chip and no row: {:?}", names_with(&open, "chat-"));
    });
}

#[gpui_kit::test]
fn the_menu_has_no_row_of_the_context_at_any_figure_and_the_ring_is_in_the_bar_at_every_one(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, _view) = chat_window(cx, true, vec![hello("Claude"), claude_settings("default")]);
    for used in [12_000, 74_000, 75_000, 96_000] {
        step(cx, handle, |window, cx| {
            terminal.update(cx, |terminal, cx| terminal.hears(&[usage(used)], cx));
            let boxes = drawn_at(window, cx, 860.0);
            let bar = assert_the_bar(&boxes, &format!("{used} tokens of 100,000"));
            assert_eq!(bar, WITH_CONTEXT, "{used} tokens of 100,000: the ring is in the bar at every figure, grey until three in four");
            click_on(window, cx, "chat-setting-model");
            let open = drawn_again(window, cx);
            assert!(!open.contains_key("chat-model-row-usage"), "{used}: the ring is the one door to the context, the first menu has no row of it: {:?}", rows_of_the_menu(&open));
        });
        step(cx, handle, close_menu);
    }
}

#[gpui_kit::test]
fn the_access_chip_is_in_the_bar_for_the_plan_and_for_the_usual_alike_and_the_menu_has_no_row_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, _view) = chat_window(cx, true, vec![hello("Claude"), claude_settings("plan")]);
    step(cx, handle, |window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        assert_eq!(assert_the_bar(&boxes, "in Plan"), WITH_MODE, "a mode that was chosen is told");
        assert_eq!(boxes["chat-opt-mode"], boxes["chat-setting-mode"], "and it keeps both its names");
        click_on(window, cx, "chat-setting-model");
        let open = drawn_again(window, cx);
        // Mended for the owner's A933d: the chip is the one door to the mode while the foot line has room for it.
        assert!(!open.contains_key("chat-model-row-mode"), "the first menu has no row of the mode as well: {:?}", rows_of_the_menu(&open));
    });
    step(cx, handle, close_menu);
    // Chosen back to the usual: the chip stays (it says the level now), and the menu still has no row.
    step(cx, handle, |window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[claude_settings("default")], cx));
        let boxes = drawn_at(window, cx, 860.0);
        assert_eq!(assert_the_bar(&boxes, "in Default"), WITH_MODE, "the usual mode is told like the others");
        assert!(boxes.contains_key("chat-opt-mode") && boxes.contains_key("chat-setting-mode"), "{:?}", names_with(&boxes, "chat-"));
        click_on(window, cx, "chat-setting-model");
        assert!(!drawn_again(window, cx).contains_key("chat-model-row-mode"), "no row of the mode for the usual either");
    });
}

#[gpui_kit::test]
fn the_plan_that_is_nearly_gone_is_a_chip_of_the_foot_line_under_the_card_and_one_that_has_plenty_left_is_not(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Claude Code"), Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }]);
    let plenty = crate::testkit::limits::told_in_test("Claude Code", said_of_the_plan(8, 45));
    step(cx, handle, |window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        assert_eq!(assert_the_bar(&boxes, "with plenty left"), WITH_MODE, "{:?}", names_with(&boxes, "chat-"));
    });
    drop(plenty);
    let _nearly_gone = crate::testkit::limits::told_in_test("Claude Code", said_of_the_plan(95, 45));
    step(cx, handle, |window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        assert!(boxes.contains_key("chat-plan-left"), "a plan that is nearly gone is told: {:?}", names_with(&boxes, "chat-"));
        // Mended with build305 (the owner's A910, way C; it was "after the model", in the same bar): the model's chip is IN the card's row now, and the chips that the bar kept beside it stand in the
        // foot line under the card, which is one line of `field::FOOT_ROW` with its chips `field::FOOT_CHIP` high. The plan that is nearly gone is one of them, after the access chip, and the model is over it.
        let (model, left, foot) = (boxes["chat-setting-model"], boxes["chat-plan-left"], boxes["chat-foot-line"]);
        assert!(left.1 >= foot.1 - 0.5 && left.1 + left.3 <= foot.1 + foot.3 + 0.5 && (left.3 - field::FOOT_CHIP).abs() <= 0.5, "the plan is a chip of the foot line: {left:?} {foot:?}");
        assert!(model.1 + model.3 <= foot.1 + 0.5, "the model is in the card, over the foot line that has the plan: {model:?} {foot:?}");
        if let Some(access) = boxes.get("chat-setting-mode") {
            assert!(access.0 + access.2 <= left.0 + 1.0, "after the access chip: {access:?} {left:?}");
        }
    });
}

#[gpui_kit::test]
fn every_row_that_the_bar_gave_up_opens_what_the_control_opened_and_by_the_name_that_the_control_had(cx: &mut TestAppContext) {
    let _told = crate::testkit::limits::told_in_test("Claude Code", said_of_the_plan(8, 45));
    let said = vec![hello("Claude Code"), Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }, usage(12_000)];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    // (the name of the old control, a name that its list has when it is open)
    // (no row of the context is among them: the menu has none since `design57`, and the ring is the one door to the card that says it, held by `composer_one_row`)
    for (old, list) in [("chat-opt-mode", "chat-setting-mode-plan"), ("chat-plan-left", "chat-plan-left-0")] {
        step(cx, handle, |window, cx| {
            drawn_at(window, cx, 860.0);
            click_on(window, cx, "chat-setting-model");
            drawn_again(window, cx);
            click_on(window, cx, old);
            let open = drawn_again(window, cx);
            assert!(open.contains_key(list), "the row known as {old} opens its list, which has {list}: {:?}", names_with(&open, "chat-"));
        });
        step(cx, handle, close_menu);
        step(cx, handle, |window, cx| {
            let shut = drawn_again(window, cx);
            assert!(!shut.contains_key(list) && !shut.contains_key("chat-model-menu"), "and Escape shuts it: {:?}", names_with(&shut, "chat-"));
        });
    }
}

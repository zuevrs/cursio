//! The first menu of the model's chip: its rows, the list beside each, and the keys. What the menus are built from (which rows an agent has,
//! what each says it is at) is `model_menu::rows` and is tested without a window in `tests/model_menu_plan.rs`; these read what the window
//! draws of it and what a hand does: a press, the pointer at rest on a row, the arrows, Right, Left, Return and Escape.

use super::*;
use crate::chat_options::fixtures;
use crate::chat_ui::calm;
use crate::chat_ui::model_menu::{self, REST};
use serde_json::json;
use std::time::Duration;

/// Tells the chat which agent it has and what that agent says of its settings, and draws it.
fn tell(window: &mut Window, cx: &mut App, terminal: &Entity<Terminal>, view: &Entity<ChatView>, who: &str, items: &[chat::Setting]) {
    terminal.update(cx, |terminal, cx| {
        let hello = Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
        terminal.hears(&[hello, Event::Settings { items: items.to_vec() }], cx);
    });
    view.update(cx, |_, cx| cx.notify());
    window.render_frame(cx);
}

/// One step of a hand, in an update of the window of its own: what a menu does for a key, a press or a word is done after the update that
/// it was begun in (a menu is gone after the update that pressed Escape, and a choice shuts it after the one that clicked), so a test that
/// looks at the result looks in the next step.
fn step<R>(cx: &mut TestAppContext, handle: AnyWindowHandle, what: impl FnOnce(&mut Window, &mut App) -> R) -> R {
    cx.update_window(handle, |_, window, cx| what(window, cx)).unwrap()
}

/// What the window draws now, in a step of its own.
fn seen(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    step(cx, handle, drawn_again)
}

/// Presses a key in a step of its own.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, key: &str) {
    step(cx, handle, |window, cx| window.press(key, cx));
}

/// Clicks what a script knows by `name`, in a step of its own.
fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    step(cx, handle, |window, cx| click_on(window, cx, name));
}

/// Shuts what is open with Escape, so that the next step begins with nothing open.
fn shut(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    step(cx, handle, close_menu);
}

/// A pane that is `width` wide, tall enough for a menu.
fn pane(window: &mut Window, cx: &mut App, width: f32) {
    window.resize(gpui_kit::size(px(width), px(760.0)));
    window.bounds_changed(cx);
    window.render_frame(cx);
}

/// Presses the chip of the model and reads what is drawn (the first menu, with no list open).
fn press_chip(window: &mut Window, cx: &mut App, items: &[chat::Setting]) -> Boxes {
    window.click(("setting", chip_of(items, "model")), cx);
    drawn_again(window, cx)
}

/// An agent that says it has a choice of the window, of how much it thinks, and of its model (no agent of the fixtures does).
fn with_all_three() -> Vec<chat::Setting> {
    fixtures::learned(&json!({
        "sessionId": "all-s1",
        "configOptions": [
            {"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": "default", "options": [
                {"value": "default", "name": "Default"}, {"value": "plan", "name": "Plan"}
            ]},
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "opus", "options": [
                {"value": "opus", "name": "Opus 4.5"}, {"value": "sonnet", "name": "Sonnet 4.5"}, {"value": "haiku", "name": "Haiku 4.5"}
            ]},
            {"id": "context", "name": "Context", "category": "other", "type": "select", "currentValue": "200k", "options": [
                {"value": "200k", "name": "200K"}, {"value": "1m", "name": "1M"}
            ]},
            {"id": "effort", "name": "Effort", "category": "thought_level", "type": "select", "currentValue": "medium", "options": [
                {"value": "low", "name": "Low"}, {"value": "medium", "name": "Medium"}, {"value": "high", "name": "High"}, {"value": "max", "name": "Max"}
            ]},
        ]
    }))
}

/// A press and a release of the left button at a place, through the window's real input path.
fn press_at(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    let position = gpui_kit::point(px(x), px(y));
    let (down, up) = (
        gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false },
        gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 },
    );
    window.dispatch_event(gpui_kit::PlatformInput::MouseDown(down), cx);
    window.dispatch_event(gpui_kit::PlatformInput::MouseUp(up), cx);
}

/// Whether `inner` is inside `outer`, to half a point.
fn within(inner: (f32, f32, f32, f32), outer: (f32, f32, f32, f32)) -> bool {
    inner.0 >= outer.0 - 0.5 && inner.1 >= outer.1 - 0.5 && inner.0 + inner.2 <= outer.0 + outer.2 + 0.5 && inner.1 + inner.3 <= outer.1 + outer.3 + 0.5
}

#[gpui_kit::test]
fn a_press_on_the_chip_opens_the_first_menu_of_rows_and_a_press_on_a_row_opens_its_list_beside_it_level_with_it(cx: &mut TestAppContext) {
    let items = fixtures::learned(&fixtures::claude_code());
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    cx.update_window(handle, |_, window, cx| {
        pane(window, cx, 860.0);
        tell(window, cx, &terminal, &view, "Claude", &items);
        assert!(!drawn_again(window, cx).contains_key("chat-model-menu"), "nothing is open before the chip is pressed");
        let first = press_chip(window, cx, &items);
        let (menu, effort, model) = (first["chat-model-menu"], first["chat-model-row-effort"], first["chat-model-row-model"]);
        assert!(!first.contains_key("chat-model-row-context"), "Claude Code has no choice of the window, so no row for it: {:?}", names_with(&first, "chat-model-"));
        assert!(effort.1 < model.1 && within(effort, menu) && within(model, menu), "Effort is over Model, inside the menu: {effort:?} {model:?} {menu:?}");
        assert!((effort.3 - crate::controls::MENU_ROW).abs() < 0.5 && (model.3 - effort.3).abs() < 0.5, "a row is as high as every menu's row: {effort:?}");
        assert!(!first.contains_key("chat-model-side"), "no list is open until a row is pressed or the pointer rests: {:?}", names_with(&first, "chat-"));
        assert!(!first.contains_key("chat-model-row-effort-lit") && !first.contains_key("chat-model-row-model-lit"), "no row is lit yet");

        click_on(window, cx, "chat-model-row-effort");
        let side = drawn_again(window, cx);
        // MENDED (design16_effort_slider): the row of Effort opens the effort card, not a list of rows. The card stands at the right of the menu and
        // close, as a list does, but it has a head over its track, so its first stop is not level with the row: it is the card's TOP that is level
        // with the menu's top, and the stops are inside it. The stops keep the names that the rows of the list had.
        let (list, card, level) = (side["chat-model-side"], side["chat-effort-card"], side["chat-model-side-row-0"]);
        assert!(list.0 >= menu.0 + menu.2 - 0.5 && list.0 <= menu.0 + menu.2 + 8.0, "the card is at the right of the menu, and close: {list:?} {menu:?}");
        assert!((card.1 - menu.1).abs() <= 2.0 && within(level, card), "the card's top is level with the menu's and its first stop is inside it: {level:?} {card:?} {menu:?}");
        assert!(side.contains_key("chat-model-row-effort-lit") && !side.contains_key("chat-model-row-model-lit"), "the lit row is the open one");
        assert!(side.contains_key("chat-model-menu"), "the first menu stays while its card is open");
        let levels = names_with(&side, "chat-setting-effort-");
        assert_eq!(levels.len(), 5, "the five levels of Claude Code are the stops of the card, in the order of the track: {levels:?}");
        assert!(names_with(&side, "chat-setting-model-").is_empty(), "the list of models is not open: {:?}", names_with(&side, "chat-"));
        assert!(!side.keys().any(|name| name.starts_with("chat-level-")), "no track of levels: {:?}", names_with(&side, "chat-level"));

        // The other row opens its own list in place of the first, level with itself.
        click_on(window, cx, "chat-model-row-model");
        let other = drawn_again(window, cx);
        let (list, row, level) = (other["chat-model-side"], other["chat-model-row-model"], other["chat-model-side-row-0"]);
        assert!((level.1 - row.1).abs() <= 2.0 && list.0 >= menu.0 + menu.2 - 0.5, "{level:?} {row:?} {list:?}");
        assert!(other.contains_key("chat-model-row-model-lit") && !other.contains_key("chat-model-row-effort-lit"), "the lit row went with the list");
        assert!(names_with(&other, "chat-setting-effort-").is_empty() && names_with(&other, "chat-setting-model-").len() == 3, "{:?}", names_with(&other, "chat-"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_first_menu_is_as_wide_for_every_agent_whatever_its_model_is_called(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let mut widths = Vec::new();
    for (case, who, items) in the_seven() {
        shut(cx, handle);
        let opened = step(cx, handle, |window, cx| {
            pane(window, cx, 860.0);
            tell(window, cx, &terminal, &view, who, &items);
            press_chip(window, cx, &items).get("chat-model-menu").map(|menu| menu.2)
        });
        if let Some(width) = opened {
            widths.push((case, width));
        }
    }
    assert!(widths.len() >= 4, "most agents have more than one row: {widths:?}");
    assert!(widths.iter().all(|(_, width)| (width - widths[0].1).abs() < 0.5), "the menu does not widen and narrow with the words in it: {widths:?}");
}

// Mended for `build16_form_calm` (it was `every_agent_has_the_rows_that_the_plan_says_and_one_that_has_one_row_opens_that_list_at_once`): the menu has
// the rows that the rule of the bar gives it below its second hairline (`calm::plan`), the mode first, so an agent that has one row to choose and
// something below it (every agent of these has a mode) opens the menu and not the list; only one that has nothing below opens the list at once.
#[gpui_kit::test]
fn every_agent_has_the_rows_that_the_plan_says_and_the_ones_below_its_second_hairline_and_one_with_one_row_and_none_below_opens_that_list_at_once(cx: &mut TestAppContext) {
    use model_menu::{Opens, Part};
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let mut every = the_seven();
    every.push(("Gemini CLI", "Gemini CLI", fixtures::learned(&fixtures::gemini())));
    for (case, who, items) in every {
        shut(cx, handle);
        step(cx, handle, |window, cx| {
            pane(window, cx, 860.0);
            tell(window, cx, &terminal, &view, who, &items);
            let control = crate::chat_options::footer(who, &items).model.expect("a chip of the model");
            let rows = model_menu::rows(&control);
            // What the rule says is below the second hairline of this Thread, row by row, as the names that a script knows them by.
            let setup = view.read(cx).setup(cx);
            let below: Vec<String> = calm::plan(&setup.facts())
                .lower
                .into_iter()
                .filter_map(|lower| calm::row_words(lower, &setup.facts()))
                .map(|words| format!("chat-model-row-{}", words.key))
                .collect();
            let boxes = press_chip(window, cx, &items);
            let drawn: Vec<String> = names_with(&boxes, "chat-model-row-").into_iter().filter(|name| !name.ends_with("-lit")).collect();
            match model_menu::opens_with(&rows, below.len()) {
                Opens::Menu => {
                    let mut wanted: Vec<String> = rows.iter().map(|row| format!("chat-model-row-{}", row.part.probe())).collect();
                    wanted.extend(below.iter().cloned());
                    assert_eq!(drawn, wanted, "{case}: a row for each part the agent has, from the top, and the rows of its settings under them");
                    assert!(!boxes.contains_key("chat-model-row-context"), "{case}: none of these says it has a choice of the window");
                    assert!(below.iter().any(|row| row == "chat-model-row-mode") || case == "Pi", "{case}: the mode is a row of it, where the agent has one");
                }
                Opens::List(part) => {
                    assert!(drawn.is_empty() && !boxes.contains_key("chat-model-menu"), "{case}: a menu of one row is not made: {drawn:?}");
                    assert_eq!(part, Part::Model, "{case}");
                    assert!(!names_with(&boxes, "chat-setting-model-").is_empty(), "{case}: the list of models is open at once: {:?}", names_with(&boxes, "chat-"));
                }
                Opens::Nothing => assert!(!boxes.contains_key("chat-model-menu"), "{case}"),
            }
        });
    }
    shut(cx, handle);
}

#[gpui_kit::test]
fn an_agent_that_says_it_has_a_choice_of_the_window_has_it_as_the_first_row_and_what_it_chooses_is_asked_of_the_agent(cx: &mut TestAppContext) {
    let items = with_all_three();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    step(cx, handle, |window, cx| {
        pane(window, cx, 860.0);
        tell(window, cx, &terminal, &view, "Claude", &items);
        let first = press_chip(window, cx, &items);
        let (context, effort, model) = (first["chat-model-row-context"], first["chat-model-row-effort"], first["chat-model-row-model"]);
        assert!(context.1 < effort.1 && effort.1 < model.1, "Context, Effort, then Model: {context:?} {effort:?} {model:?}");
        // The rule that sets Model apart from what is chosen about it is between Effort and Model: the gap there is wider than between the others.
        assert!(model.1 - (effort.1 + effort.3) > effort.1 - (context.1 + context.3) + 1.0, "a hairline before Model: {context:?} {effort:?} {model:?}");
        click_on(window, cx, "chat-model-row-context");
        let side = drawn_again(window, cx);
        assert_eq!(names_with(&side, "chat-setting-context-"), ["chat-setting-context-200k", "chat-setting-context-1m"], "the two sizes, from the top");
        assert!(side.contains_key("chat-model-row-context-lit"));
        assert!((side["chat-model-side-row-0"].1 - side["chat-model-row-context"].1).abs() <= 2.0, "level with its row");
        forget_told();
        click_on(window, cx, "chat-setting-context-1m");
        assert_eq!(said_so(), [chat::Input::Set { id: "context".into(), value: "1m".into() }], "the window is asked for as the agent's own option");
    });
    let after = seen(cx, handle);
    assert!(!after.contains_key("chat-model-menu") && names_with(&after, "chat-setting-context-").is_empty(), "a choice shuts the menu: {:?}", names_with(&after, "chat-"));
}

#[gpui_kit::test]
fn a_model_that_is_listed_with_a_long_window_as_well_has_the_window_as_a_row_that_asks_for_the_other_id(cx: &mut TestAppContext) {
    let items = fixtures::learned(&json!({
        "sessionId": "claude-s3",
        "configOptions": [
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "sonnet", "options": [
                {"value": "sonnet", "name": "Sonnet"}, {"value": "sonnet[1m]", "name": "Sonnet (1M context)"}, {"value": "opus", "name": "Opus"}
            ]},
            {"id": "effort", "name": "Effort", "category": "thought_level", "type": "select", "currentValue": "high", "options": [
                {"value": "low", "name": "Low"}, {"value": "high", "name": "High"}, {"value": "max", "name": "Max"}
            ]},
        ]
    }));
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    step(cx, handle, |window, cx| {
        pane(window, cx, 860.0);
        tell(window, cx, &terminal, &view, "Claude", &items);
        let first = press_chip(window, cx, &items);
        assert!(first.contains_key("chat-model-row-context"), "a model with a long window has the row: {:?}", names_with(&first, "chat-model-"));
        click_on(window, cx, "chat-model-row-model");
        let models = names_with(&drawn_again(window, cx), "chat-setting-model-");
        assert_eq!(models.len(), 2, "the two ids of one model are one row in the list of models: {models:?}");
        click_on(window, cx, "chat-model-row-context");
        let sizes = names_with(&drawn_again(window, cx), "chat-setting-model-");
        assert_eq!(sizes.len(), 2, "its two sizes: {sizes:?}");
        forget_told();
        click_on(window, cx, &sizes[1]);
        assert_eq!(said_so(), [chat::Input::Set { id: "model".into(), value: "sonnet[1m]".into() }], "the long window is the other id of the model");
    });
}

#[gpui_kit::test]
fn the_pointer_at_rest_on_a_row_opens_its_list_and_one_that_only_passes_over_a_row_opens_nothing(cx: &mut TestAppContext) {
    let items = fixtures::learned(&fixtures::claude_code());
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    cx.update_window(handle, |_, window, cx| {
        pane(window, cx, 860.0);
        tell(window, cx, &terminal, &view, "Claude", &items);
        press_chip(window, cx, &items);
    })
    .unwrap();
    let moves = crate::widgets::moves();
    // A pointer that comes to a row and stays opens its list once it has rested; where nothing moves (reduced motion) it opens at once.
    cx.update_window(handle, |_, window, cx| point_at(window, cx, "chat-model-row-effort")).unwrap();
    if moves {
        cx.update_window(handle, |_, window, cx| {
            let early = drawn_again(window, cx);
            assert!(!early.contains_key("chat-model-side") && early.contains_key("chat-model-row-effort-lit"), "the row is lit at once and its list waits: {:?}", names_with(&early, "chat-"));
        })
        .unwrap();
        cx.executor().advance_clock(REST - Duration::from_millis(40));
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| assert!(!drawn_again(window, cx).contains_key("chat-model-side"), "not yet")).unwrap();
        cx.executor().advance_clock(Duration::from_millis(60));
        cx.run_until_parked();
    }
    cx.update_window(handle, |_, window, cx| {
        let open = drawn_again(window, cx);
        assert!(open.contains_key("chat-model-side") && names_with(&open, "chat-setting-effort-").len() == 5, "the list of Effort is open: {:?}", names_with(&open, "chat-"));
        // The pointer goes to the other row and passes: nothing of Model opens before it has rested, and the list of Effort stays until it does.
        point_at(window, cx, "chat-model-row-model");
    })
    .unwrap();
    if moves {
        cx.executor().advance_clock(Duration::from_millis(60));
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            let passing = drawn_again(window, cx);
            assert!(names_with(&passing, "chat-setting-model-").is_empty() && !names_with(&passing, "chat-setting-effort-").is_empty(), "{:?}", names_with(&passing, "chat-"));
            // And it leaves for Effort again before the rest: Model's list never opens.
            point_at(window, cx, "chat-model-row-effort");
        })
        .unwrap();
        cx.executor().advance_clock(REST + Duration::from_millis(60));
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            let after = drawn_again(window, cx);
            assert!(names_with(&after, "chat-setting-model-").is_empty() && names_with(&after, "chat-setting-effort-").len() == 5, "{:?}", names_with(&after, "chat-"));
            point_at(window, cx, "chat-model-row-model");
        })
        .unwrap();
        cx.executor().advance_clock(REST + Duration::from_millis(60));
        cx.run_until_parked();
    }
    cx.update_window(handle, |_, window, cx| {
        let rested = drawn_again(window, cx);
        assert!(names_with(&rested, "chat-setting-effort-").is_empty() && names_with(&rested, "chat-setting-model-").len() == 3, "the list of Model has taken its place: {:?}", names_with(&rested, "chat-"));
        assert!(rested.contains_key("chat-model-row-model-lit") && !rested.contains_key("chat-model-row-effort-lit"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_arrows_walk_the_rows_and_right_opens_the_list_of_the_row_that_is_lit_and_return_does_the_same(cx: &mut TestAppContext) {
    let items = with_all_three();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let lit = |boxes: &Boxes| -> Vec<String> { names_with(boxes, "chat-model-row-").into_iter().filter(|name| name.ends_with("-lit")).collect() };
    step(cx, handle, |window, cx| {
        pane(window, cx, 860.0);
        tell(window, cx, &terminal, &view, "Claude", &items);
        press_chip(window, cx, &items);
    });
    assert!(lit(&seen(cx, handle)).is_empty(), "the menu opens with no row lit");
    press(cx, handle, "down");
    assert_eq!(lit(&seen(cx, handle)), ["chat-model-row-context-lit"], "down goes to the first row");
    press(cx, handle, "down");
    press(cx, handle, "down");
    assert_eq!(lit(&seen(cx, handle)), ["chat-model-row-model-lit"], "and down again to the last of the three above the second hairline");
    // Mended for `build16_form_calm`: the mode is a row under the second hairline (the one row below it for this agent: no usage and no plan was
    // said), and the keys walk through it as through the rows above, so the walk goes round after it and not after the model.
    press(cx, handle, "down");
    assert_eq!(lit(&seen(cx, handle)), ["chat-model-row-mode-lit"], "and on to the row of the mode below the second hairline");
    press(cx, handle, "down");
    assert_eq!(lit(&seen(cx, handle)), ["chat-model-row-context-lit"], "and round to the first");
    press(cx, handle, "up");
    assert_eq!(lit(&seen(cx, handle)), ["chat-model-row-mode-lit"], "up goes round the other way, to the last row");
    press(cx, handle, "up");
    let at_model = seen(cx, handle);
    assert_eq!(lit(&at_model), ["chat-model-row-model-lit"], "and up again to the model");
    assert!(!at_model.contains_key("chat-model-side"), "walking opens nothing: the pointer's rest and a press do");

    // Right opens the list of the lit row, and the keyboard is in it: the list opens with its first row lit, so one Down is the second,
    // and Return chooses it.
    press(cx, handle, "right");
    let open = seen(cx, handle);
    assert_eq!(names_with(&open, "chat-setting-model-").len(), 3, "the models: {:?}", names_with(&open, "chat-"));
    assert_eq!(lit(&open), ["chat-model-row-model-lit"], "the row of the open list stays lit");
    press(cx, handle, "down");
    forget_told();
    press(cx, handle, "enter");
    assert_eq!(said_so(), [chat::Input::Set { id: "model".into(), value: "sonnet".into() }], "the second model is chosen with the keyboard");
    let after = seen(cx, handle);
    assert!(!after.contains_key("chat-model-menu"), "a choice shuts the whole menu: {:?}", names_with(&after, "chat-"));

    // Return on a row opens its list as Right does.
    step(cx, handle, |window, cx| press_chip(window, cx, &items));
    press(cx, handle, "down");
    press(cx, handle, "down");
    press(cx, handle, "enter");
    let open = seen(cx, handle);
    assert_eq!(names_with(&open, "chat-setting-effort-").len(), 4, "Return on Effort opens its four levels: {:?}", names_with(&open, "chat-"));
    shut(cx, handle);
    shut(cx, handle);
}

#[gpui_kit::test]
fn left_and_escape_shut_the_list_first_and_the_menu_next(cx: &mut TestAppContext) {
    let items = with_all_three();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let has_menu = |boxes: &Boxes| boxes.contains_key("chat-model-menu");
    let has_list = |boxes: &Boxes| boxes.contains_key("chat-model-side");
    let lit = |boxes: &Boxes| names_with(boxes, "chat-model-row-").into_iter().filter(|name| name.ends_with("-lit")).count();
    step(cx, handle, |window, cx| {
        pane(window, cx, 860.0);
        tell(window, cx, &terminal, &view, "Claude", &items);
        press_chip(window, cx, &items);
    });
    // Left from a list: the list is shut and the menu stays, with the keyboard on the rows again.
    click(cx, handle, "chat-model-row-effort");
    assert!(has_list(&seen(cx, handle)));
    press(cx, handle, "left");
    let after = seen(cx, handle);
    assert!(has_menu(&after) && !has_list(&after), "Left shuts the list and not the menu: {:?}", names_with(&after, "chat-"));
    press(cx, handle, "down");
    assert_eq!(lit(&seen(cx, handle)), 1, "the arrows walk the rows again");
    // Escape from a list: the list, then the menu.
    click(cx, handle, "chat-model-row-model");
    assert!(has_list(&seen(cx, handle)));
    press(cx, handle, "escape");
    let after = seen(cx, handle);
    assert!(has_menu(&after) && !has_list(&after), "the first Escape shuts the list: {:?}", names_with(&after, "chat-"));
    forget_told();
    press(cx, handle, "escape");
    let after = seen(cx, handle);
    assert!(!has_menu(&after) && !has_list(&after), "the second Escape shuts the menu: {:?}", names_with(&after, "chat-"));
    assert!(said_so().is_empty(), "Escape asks the agent for nothing: {:?}", said_so());
    // With the list opened by the keys, Escape does the same.
    step(cx, handle, |window, cx| press_chip(window, cx, &items));
    press(cx, handle, "down");
    press(cx, handle, "right");
    assert!(has_list(&seen(cx, handle)));
    press(cx, handle, "escape");
    let after = seen(cx, handle);
    assert!(has_menu(&after) && !has_list(&after));
    press(cx, handle, "escape");
    assert!(!has_menu(&seen(cx, handle)));
    // And a list that is opened and left again, row after row, leaves nothing open.
    step(cx, handle, |window, cx| press_chip(window, cx, &items));
    for row in ["context", "effort", "model"] {
        click(cx, handle, &format!("chat-model-row-{row}"));
        press(cx, handle, "left");
    }
    let after = seen(cx, handle);
    assert!(has_menu(&after) && !has_list(&after));
    shut(cx, handle);
    assert!(!has_menu(&seen(cx, handle)));
}

#[gpui_kit::test]
fn typing_in_the_list_of_models_goes_to_the_search_and_narrows_it(cx: &mut TestAppContext) {
    let items = vec![thirty_models(), levels_of("medium")];
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    step(cx, handle, |window, cx| {
        pane(window, cx, 860.0);
        tell(window, cx, &terminal, &view, "omp", &items);
        press_chip(window, cx, &items);
    });
    press(cx, handle, "down");
    press(cx, handle, "down");
    press(cx, handle, "right");
    let open = seen(cx, handle);
    assert!(open.contains_key("chat-model-search"), "thirty models have a field: {:?}", names_with(&open, "chat-model-"));
    let all = names_with(&open, "chat-setting-model-").len();
    assert!(all > 3, "{all}");
    step(cx, handle, |window, cx| window.input("flash", cx));
    let typed = seen(cx, handle);
    let left = names_with(&typed, "chat-setting-model-");
    assert_eq!(left.len(), 3, "three models have the word: {left:?}");
    assert!(left.iter().all(|name| name.contains("flash")), "{left:?}");
    // Escape takes the list away and the menu stays; the next Escape takes the menu.
    press(cx, handle, "escape");
    let after = seen(cx, handle);
    assert!(after.contains_key("chat-model-menu") && !after.contains_key("chat-model-side"), "{:?}", names_with(&after, "chat-"));
    press(cx, handle, "escape");
    assert!(!seen(cx, handle).contains_key("chat-model-menu"));
}

#[gpui_kit::test]
fn a_press_on_the_row_of_a_long_list_of_models_puts_the_keyboard_in_its_field(cx: &mut TestAppContext) {
    let items = vec![thirty_models(), levels_of("medium")];
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    step(cx, handle, |window, cx| {
        pane(window, cx, 860.0);
        tell(window, cx, &terminal, &view, "omp", &items);
        press_chip(window, cx, &items);
    });
    click(cx, handle, "chat-model-row-model");
    let open = seen(cx, handle);
    assert!(open.contains_key("chat-model-search"), "thirty models have a field: {:?}", names_with(&open, "chat-model-"));
    assert!(names_with(&open, "chat-setting-model-").len() > 3);
    // What is typed after the press is searched, with no arrow and no Right before it.
    step(cx, handle, |window, cx| window.input("flash", cx));
    let left = names_with(&seen(cx, handle), "chat-setting-model-");
    assert_eq!(left.len(), 3, "three models have the word: {left:?}");
    shut(cx, handle);
    shut(cx, handle);
}

#[gpui_kit::test]
fn a_choice_sends_what_it_always_sent_the_chip_says_it_and_the_menu_is_shut(cx: &mut TestAppContext) {
    let items = fixtures::learned(&fixtures::claude_code());
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let before = step(cx, handle, |window, cx| {
        pane(window, cx, 860.0);
        tell(window, cx, &terminal, &view, "Claude", &items);
        drawn_again(window, cx)["chat-model-name"].2
    });
    step(cx, handle, |window, cx| press_chip(window, cx, &items));
    click(cx, handle, "chat-model-row-model");
    forget_told();
    click(cx, handle, "chat-setting-model-opus");
    assert_eq!(said_so(), [chat::Input::Set { id: "model".into(), value: "opus".into() }], "the model is asked of the agent as it always was");
    let after = seen(cx, handle);
    assert!(!after.contains_key("chat-model-menu") && names_with(&after, "chat-setting-model-").is_empty(), "the menu is shut: {:?}", names_with(&after, "chat-"));
    // The agent says what it is at now, and the chip says it.
    let mut now = items.clone();
    now.iter_mut().find(|setting| setting.id == "model").expect("a model").current = "opus".into();
    let chip = step(cx, handle, |window, cx| {
        tell(window, cx, &terminal, &view, "Claude", &now);
        drawn_again(window, cx)["chat-model-name"].2
    });
    assert!(chip < before, "`Opus` is shorter than `Default (recommended)`: {chip} against {before}");
    // How much it thinks is a level of the same kind.
    step(cx, handle, |window, cx| press_chip(window, cx, &now));
    click(cx, handle, "chat-model-row-effort");
    forget_told();
    click(cx, handle, "chat-setting-effort-low");
    assert_eq!(said_so(), [chat::Input::Set { id: "effort".into(), value: "low".into() }]);
    // MENDED (design16_effort_slider): a press on a stop of the effort card chooses and the card STAYS OPEN, so that the choice (and the show of the
    // top stop) is seen. Return is the end of the whole menu and Escape shuts the card, as `window_tests/effort_card.rs` pins; the lists of the other
    // rows are shut by a choice as they were.
    let kept = seen(cx, handle);
    assert!(kept.contains_key("chat-model-menu") && kept.contains_key("chat-effort-card"), "the card and the menu stay: {:?}", names_with(&kept, "chat-"));
    let mut low = now.clone();
    low.iter_mut().find(|setting| setting.id == "effort").expect("an effort").current = "low".into();
    let boxes = step(cx, handle, |window, cx| {
        tell(window, cx, &terminal, &view, "Claude", &low);
        drawn_again(window, cx)
    });
    assert!(boxes.contains_key("chat-model-level"), "the chip says the level after the name: {:?}", names_with(&boxes, "chat-model-"));
}

#[gpui_kit::test]
fn a_press_away_from_the_menu_shuts_it_and_a_press_on_the_list_that_is_not_on_a_row_does_not(cx: &mut TestAppContext) {
    let items = fixtures::learned(&fixtures::claude_code());
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    step(cx, handle, |window, cx| {
        pane(window, cx, 860.0);
        tell(window, cx, &terminal, &view, "Claude", &items);
        press_chip(window, cx, &items);
    });
    click(cx, handle, "chat-model-row-effort");
    let open = seen(cx, handle);
    // On the edge of the list, between its rows and its frame, nothing is shut.
    let list = open["chat-model-side"];
    step(cx, handle, |window, cx| press_at(window, cx, list.0 + list.2 - 2.0, list.1 + list.3 / 2.0));
    assert!(seen(cx, handle).contains_key("chat-model-menu"), "a press on the edge of the list is not a press away");
    // A press in the corner of the pane is away from both (the field is not: the list is over it): the whole menu is shut, and the agent
    // is asked nothing.
    forget_told();
    step(cx, handle, |window, cx| press_at(window, cx, 20.0, 20.0));
    let after = seen(cx, handle);
    assert!(!after.contains_key("chat-model-menu") && !after.contains_key("chat-model-side"), "{:?}", names_with(&after, "chat-"));
    assert!(said_so().is_empty(), "{:?}", said_so());
}

#[gpui_kit::test]
fn in_a_narrow_pane_the_menu_and_its_list_stay_inside_the_window_and_the_list_goes_where_there_is_room(cx: &mut TestAppContext) {
    let items = with_all_three();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    for width in [860.0f32, 520.0, 410.0, 350.0] {
        let window_box = (0.0, 0.0, width, 760.0);
        for (at, part) in ["context", "effort", "model"].into_iter().enumerate() {
            shut(cx, handle);
            let first = step(cx, handle, |window, cx| {
                pane(window, cx, width);
                tell(window, cx, &terminal, &view, "Claude", &items);
                press_chip(window, cx, &items)
            });
            assert!(within(first["chat-model-menu"], window_box), "{width}: the first menu is inside the window: {:?}", first["chat-model-menu"]);
            // The keys open the list: where it has no room beside the menu it covers the row, and a press at the row's middle (the pointer's
            // own way) would be a press on its first line.
            for _ in 0..=at {
                press(cx, handle, "down");
            }
            press(cx, handle, "right");
            let open = seen(cx, handle);
            let (menu, list) = (open["chat-model-menu"], open["chat-model-side"]);
            assert!(within(list, window_box), "{width}: the list of {part} is inside the window: {list:?}");
            assert!(open.contains_key("chat-model-side-row-0"), "{width}: its rows are drawn");
            // At the right of the menu where there is room for the list at its least width, at its left where there is room only there, and
            // where there is none on either side the list is pushed in from the window's edge and may cover the menu.
            // MENDED (design16_effort_slider): the card of Effort is as wide as it is made, 288, where the list was 180 at the least: the room
            // that the card needs beside the menu is its own width (`least_width` in `model_menu.rs`).
            let least = match part {
                "model" => 260.0,
                "effort" => crate::chat_ui::effort_card::CARD_W,
                _ => 180.0,
            };
            let (right, left) = (list.0 >= menu.0 + menu.2 - 0.5, list.0 + list.2 <= menu.0 + 0.5);
            let (room_right, room_left) = (menu.0 + menu.2 + 2.0 + least + 4.0 <= width, menu.0 - 2.0 - least >= 4.0);
            if room_right {
                assert!(right, "{width}: the list of {part} is at the right of the menu: {list:?} {menu:?}");
            } else if room_left {
                assert!(left, "{width}: the list of {part} is at the left of the menu where there is no room at the right: {list:?} {menu:?}");
            }
        }
    }
    shut(cx, handle);
    shut(cx, handle);
}

#[gpui_kit::test]
fn an_agent_with_one_row_opens_its_list_at_once_with_the_keys_of_every_menu(cx: &mut TestAppContext) {
    let items = vec![models_of(&[("g", "m1", "Model One", "Quick"), ("g", "m2", "Model Two", "Careful")], "m1")];
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let open = step(cx, handle, |window, cx| {
        pane(window, cx, 860.0);
        tell(window, cx, &terminal, &view, "Claude", &items);
        press_chip(window, cx, &items)
    });
    assert!(!open.contains_key("chat-model-menu"), "a menu of one row is not made: {:?}", names_with(&open, "chat-"));
    assert_eq!(names_with(&open, "chat-setting-model-").len(), 2, "the models are open at once: {:?}", names_with(&open, "chat-"));
    press(cx, handle, "escape");
    assert!(names_with(&seen(cx, handle), "chat-setting-model-").is_empty(), "one Escape shuts it: there is no list behind it");
    step(cx, handle, |window, cx| press_chip(window, cx, &items));
    forget_told();
    click(cx, handle, "chat-setting-model-m2");
    assert_eq!(said_so(), [chat::Input::Set { id: "model".into(), value: "m2".into() }]);
    assert!(names_with(&seen(cx, handle), "chat-setting-model-").is_empty());
}

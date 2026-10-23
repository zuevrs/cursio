//! How much the model thinks, as the track that the menu of the model's chip holds (`level_slider`): what a press on it lands in, what
//! each key does while it has the keyboard, and what a drag, a refusal and a pair of levels that is an on and an off do. No agent runs: the
//! link is down (what is said goes nowhere, and `said_so` has it) or up with nothing at the other end, and the answers that the engine
//! would give are told to the pane by hand, in the order the engine tells them.

use super::*;

/// Three models, so that the menu has no field to search in and the track has the keyboard as the menu opens.
fn three_models() -> chat::Setting {
    models_of(&[("", "a", "Alpha", ""), ("", "b", "Beta", ""), ("", "c", "Gamma", "")], "a")
}

/// What the stand-in agents of the pictures say for the levels: `(value, name, note)`.
const THREE: [(&str, &str, &str); 3] = [("low", "Low", ""), ("medium", "Medium", ""), ("high", "High", "")];
const FOUR: [(&str, &str, &str); 4] = [("low", "Low", ""), ("medium", "Medium", ""), ("high", "High", ""), ("xhigh", "Extra high", "")];
const FIVE: [(&str, &str, &str); 5] = [("default", "Default", ""), ("low", "Low", ""), ("medium", "Medium", ""), ("high", "High", ""), ("max", "Max", "")];
const SIX: [(&str, &str, &str); 6] =
    [("off", "Off", ""), ("minimal", "Minimal", ""), ("low", "Low", ""), ("medium", "Medium", ""), ("high", "High", ""), ("xhigh", "Xhigh", "")];

/// How far the middle of the knob at an end stop is from the end of the pill: the pill's own radius, the knob standing inside the half-circle
/// that ends it with a gap of 2 round it (build14_slider_calm mended the pins that said 16, the knob's radius, when the knob was 32 and stood
/// proud of a pill of 28; the stops are where they were, 14 points further in from the ends of the pill than the pill's end is).
const END_STOP: f32 = 14.0;

/// The settings of an agent whose model has these levels, `current` lit.
fn settings_with(list: &[(&str, &str, &str)], current: &str) -> Vec<chat::Setting> {
    vec![three_models(), levels_among("effort", list, current)]
}

/// A press and a let-go of the left button at a point of the window, by the real input path.
fn press_at(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    mouse_down(window, cx, x, y);
    mouse_up(window, cx, x, y);
}

fn mouse_down(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    let position = gpui_kit::point(px(x), px(y));
    let down = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false };
    window.dispatch_event(gpui_kit::PlatformInput::MouseDown(down), cx);
}

fn mouse_up(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    let position = gpui_kit::point(px(x), px(y));
    let up = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 };
    window.dispatch_event(gpui_kit::PlatformInput::MouseUp(up), cx);
}

/// The pointer moved to a point with the left button held down, as a hand drags.
fn mouse_drag_to(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    let position = gpui_kit::point(px(x), px(y));
    let moved = gpui_kit::MouseMoveEvent { position, pressed_button: Some(gpui_kit::MouseButton::Left), modifiers: gpui_kit::Modifiers::none() };
    window.dispatch_event(gpui_kit::PlatformInput::MouseMove(moved), cx);
}

/// The name that a script knows the stop of a level by.
fn stop_name(value: &str) -> String {
    format!("chat-level-stop-{}", crate::probe::slug(value, || "value".to_string()))
}

fn middle(at: (f32, f32, f32, f32)) -> (f32, f32) {
    (at.0 + at.2 / 2.0, at.1 + at.3 / 2.0)
}

fn set(id: &str, value: &str) -> chat::Input {
    chat::Input::Set { id: id.into(), value: value.into() }
}

#[gpui_kit::test]
fn the_stops_are_the_zones_that_a_press_lands_in_and_each_is_a_finger_wide_from_two_levels_to_six(cx: &mut TestAppContext) {
    // The link is up, so that a choice is asked of the agent and nothing says a word of the notes of the window: what a press chose is
    // what `said_so` has. Each set is opened twice, with the first level lit and with the last, so that every stop is pressed for a choice
    // (a press on the stop that is lit asks for nothing).
    // A stop's value and the box of its zone.
    type Zone<'a> = (&'a str, (f32, f32, f32, f32));
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    for (what, list) in [("three", THREE.to_vec()), ("four", FOUR.to_vec()), ("five", FIVE.to_vec()), ("six", SIX.to_vec())] {
        for lit in [list[0].0, list[list.len() - 1].0] {
            let items = settings_with(&list, lit);
            let boxes = menu_boxes(cx, handle, &terminal, &view, "Claude", &items, 0);
            let track = *boxes.get("chat-level-track").unwrap_or_else(|| panic!("{what}: no track in {boxes:?}"));
            let zones: Vec<Zone> = list
                .iter()
                .map(|(value, _, _)| (*value, *boxes.get(&stop_name(value)).unwrap_or_else(|| panic!("{what}: no stop for {value} in {boxes:?}"))))
                .collect();
            // Each zone is a finger wide and a finger high: no row of `NOT_PRESSED` is made for a stop.
            for (value, zone) in &zones {
                assert!(zone.2 >= crate::controls::HIT - 0.01 && zone.3 >= crate::controls::HIT, "{what}: the zone of {value} is {} by {}, a finger needs {}", zone.2, zone.3, crate::controls::HIT);
            }
            // The zones lie side by side from one end of the track to the other, with no gap and no overlap (the window names its boxes
            // in whole points, a left edge and a width each, so two that meet may be a point apart in what is read).
            let mut end = track.0;
            for (value, zone) in &zones {
                assert!((zone.0 - end).abs() <= 1.01, "{what}: the zone of {value} begins at {} where the one before ended at {end}", zone.0);
                end = zone.0 + zone.2;
            }
            assert!((end - (track.0 + track.2)).abs() <= 1.01, "{what}: the last zone ends at {end}, the track at {}", track.0 + track.2);
            // A press at every point of the track is the stop whose zone it is in: the boxes are the real zones, to the point. A press is
            // an update of the window of its own, and what it chose is read in the next: the kit's track says the stop as the update ends.
            let y = track.1 + track.3 / 2.0;
            let lit_at = list.iter().position(|(value, _, _)| *value == lit).unwrap();
            let mut wrong = Vec::new();
            let mut x = track.0 + 0.5;
            while x < track.0 + track.2 {
                // The boxes that the window names are whole points: where one zone ends and the next begins is known to a point, and a
                // press within a point of that place is not asked.
                if zones.iter().skip(1).any(|(_, zone)| (zone.0 - x).abs() < 1.0) {
                    x += 1.0;
                    continue;
                }
                let at = zones.iter().position(|(_, zone)| x >= zone.0 && x < zone.0 + zone.2).expect("every point of the track is in a zone");
                cx.update_window(handle, |_, window, cx| {
                    forget_told();
                    press_at(window, cx, x, y);
                })
                .unwrap();
                let told = cx
                    .update_window(handle, |_, window, cx| {
                        // The kit's track learns where it is as a frame is drawn, and a press of a hand has a frame between it and the next.
                        window.render_frame(cx);
                        said_so()
                    })
                    .unwrap();
                let expected = if at == lit_at { Vec::new() } else { vec![set("effort", list[at].0)] };
                if told != expected {
                    wrong.push(format!("x {x}: {told:?}, expected {expected:?}"));
                }
                x += 1.0;
            }
            assert!(wrong.is_empty(), "{what}, {lit} lit: {} presses are not the stop whose zone they are in, the first: {:?}", wrong.len(), &wrong[..wrong.len().min(3)]);
        }
    }
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

// ---- the keys

/// The menu of the model's chip open over `list`, `lit` lit, after the keyboard was put in the field to write in (where it is when a Thread
/// opens). What is drawn is given back.
fn menu_over(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, list: &[(&str, &str, &str)], lit: &str) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
    })
    .unwrap();
    menu_boxes(cx, handle, terminal, view, "Claude", &settings_with(list, lit), 0)
}

/// A key, through the window's own input path. What it did is read in the next update: the menu and the kit do their part as one ends.
fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| window.press(keys, cx)).unwrap();
}

/// What the window draws now, after the frame that follows what was done.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap()
}

/// Where the middle of the knob is, along the window.
fn knob_at(boxes: &Boxes) -> f32 {
    let knob = boxes.get("chat-level-knob").unwrap_or_else(|| panic!("no knob in {boxes:?}"));
    knob.0 + knob.2 / 2.0
}

/// The middle of the zone of a level, which is the place of its stop for every level but the first and the last.
fn stop_at(boxes: &Boxes, value: &str) -> f32 {
    middle(*boxes.get(&stop_name(value)).unwrap_or_else(|| panic!("no stop {value} in {boxes:?}"))).0
}

#[gpui_kit::test]
fn right_takes_the_knob_one_stop_up_and_has_nowhere_to_go_from_the_last(cx: &mut TestAppContext) {
    // The link is up, so that the knob goes where it was asked to and waits there for the agent (which says nothing here): two presses
    // that come before the engine has answered are two stops, and not the same stop twice.
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let boxes = menu_over(cx, handle, &terminal, &view, &FIVE, "medium");
    assert!((knob_at(&boxes) - stop_at(&boxes, "medium")).abs() <= 1.5, "the knob stands on the level that is in use: {boxes:?}");
    cx.update_window(handle, |_, _, _| forget_told()).unwrap();
    key(cx, handle, "right");
    let boxes = drawn(cx, handle);
    assert_eq!(said_so(), [set("effort", "high")], "one stop up, and the agent is asked for it");
    assert!((knob_at(&boxes) - stop_at(&boxes, "high")).abs() <= 1.5, "and the knob is there, where the agent will say it is: {boxes:?}");
    key(cx, handle, "right");
    let boxes = drawn(cx, handle);
    assert_eq!(said_so(), [set("effort", "high"), set("effort", "max")], "the next press is the next stop");
    let track = boxes["chat-level-track"];
    assert!((knob_at(&boxes) - (track.0 + track.2 - END_STOP)).abs() <= 1.5, "and the knob is at the last stop, the pill's radius from the end of the pill: {boxes:?}");
    key(cx, handle, "right");
    drawn(cx, handle);
    assert_eq!(said_so().len(), 2, "there is no stop after the last: nothing more is asked: {:?}", said_so());
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn left_takes_the_knob_one_stop_down_and_has_nowhere_to_go_from_the_first(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    menu_over(cx, handle, &terminal, &view, &FIVE, "medium");
    cx.update_window(handle, |_, _, _| forget_told()).unwrap();
    key(cx, handle, "left");
    let boxes = drawn(cx, handle);
    assert_eq!(said_so(), [set("effort", "low")], "one stop down");
    assert!((knob_at(&boxes) - stop_at(&boxes, "low")).abs() <= 1.5, "and the knob is there: {boxes:?}");
    key(cx, handle, "left");
    let boxes = drawn(cx, handle);
    assert_eq!(said_so(), [set("effort", "low"), set("effort", "default")], "the next press is the next stop, the agent's own choice at the end");
    let track = boxes["chat-level-track"];
    assert!((knob_at(&boxes) - (track.0 + END_STOP)).abs() <= 1.5, "the knob is at the first stop, the pill's radius from the end of the pill: {boxes:?}");
    key(cx, handle, "left");
    drawn(cx, handle);
    assert_eq!(said_so().len(), 2, "there is no stop before the first: nothing more is asked: {:?}", said_so());
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn home_goes_to_the_first_stop_and_end_to_the_last_in_one_press_each(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    menu_over(cx, handle, &terminal, &view, &FIVE, "high");
    cx.update_window(handle, |_, _, _| forget_told()).unwrap();
    key(cx, handle, "home");
    let boxes = drawn(cx, handle);
    assert_eq!(said_so(), [set("effort", "default")], "Home is the first stop, over the ones between");
    assert!((knob_at(&boxes) - (boxes["chat-level-track"].0 + END_STOP)).abs() <= 1.5, "and the knob is there: {boxes:?}");
    key(cx, handle, "home");
    drawn(cx, handle);
    assert_eq!(said_so().len(), 1, "a second Home asks for nothing: the knob is there");
    key(cx, handle, "end");
    let boxes = drawn(cx, handle);
    assert_eq!(said_so(), [set("effort", "default"), set("effort", "max")], "End is the last stop, over all the ones between");
    let track = boxes["chat-level-track"];
    assert!((knob_at(&boxes) - (track.0 + track.2 - END_STOP)).abs() <= 1.5, "and the knob is there: {boxes:?}");
    key(cx, handle, "end");
    drawn(cx, handle);
    assert_eq!(said_so().len(), 2, "a second End asks for nothing");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn up_and_down_are_the_menus_and_leave_the_track_for_the_model_rows(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, false, vec![]);
    menu_over(cx, handle, &terminal, &view, &FIVE, "medium");
    cx.update_window(handle, |_, window, _| assert_eq!(lit_row(window), None, "no row is lit as the menu opens, and the track has the keyboard")).unwrap();
    cx.update_window(handle, |_, _, _| forget_told()).unwrap();
    // The models are the rows 0, 1 and 2 of the menu; the track is no row that a key can light, so Down goes through the three and comes
    // round to the first, and Up from the first goes to the last.
    let mut lit = Vec::new();
    for keys in ["down", "down", "down", "down", "up", "up"] {
        key(cx, handle, keys);
        lit.push(cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            lit_row(window)
        })
        .unwrap());
    }
    assert_eq!(lit, [Some(0), Some(1), Some(2), Some(0), Some(2), Some(1)], "Down and Up walk the three models and never light the track");
    assert!(said_so().is_empty(), "and nothing was asked of the agent by walking: {:?}", said_so());
    let boxes = drawn(cx, handle);
    assert!(boxes.contains_key("chat-level-slider"), "the menu is still open");
    // Enter chooses the model that is lit, as it does in every menu.
    key(cx, handle, "enter");
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(said_so(), [set("model", "b")], "Enter takes the lit model");
        assert!(!drawn_again(window, cx).contains_key("chat-level-slider"), "and shuts the menu");
    })
    .unwrap();
}

#[gpui_kit::test]
fn escape_shuts_the_menu_and_gives_the_keyboard_back_to_where_it_was_when_the_menu_was_opened(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, false, vec![]);
    menu_over(cx, handle, &terminal, &view, &FIVE, "medium");
    cx.update_window(handle, |_, window, cx| {
        assert!(!view.read(cx).focus.is_focused(window), "the track has the keyboard while the menu is open, and the field has not");
    })
    .unwrap();
    key(cx, handle, "escape");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert!(!boxes.contains_key("chat-level-slider"), "Escape shuts the menu: {boxes:?}");
        assert!(view.read(cx).focus.is_focused(window), "and the keyboard is in the field again, where it was, and not on the first stop of the window");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_menu_that_return_opened_from_the_chip_gives_the_keyboard_back_to_the_chip_on_escape(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, false, vec![]);
    cx.update(crate::app::bind_keys);
    // The way a keyboard gets to the chip: the walk of the Tab key from the field, and Return on the chip that it stops at.
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        terminal.update(cx, |terminal, cx| {
            let hello = Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
            terminal.hears(&[hello, Event::Settings { items: settings_with(&FIVE, "medium") }], cx);
        });
        view.update(cx, |_, cx| cx.notify());
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        window.render_frame(cx);
        let mut walked = Vec::new();
        while crate::controls::stop_here(window).as_deref() != Some("chat-setting-model") {
            assert!(walked.len() < 12, "the walk of the Tab key does not come to the model's chip: {walked:?}");
            window.press("tab", cx);
            walked.push(crate::controls::stop_here(window));
        }
    })
    .unwrap();
    key(cx, handle, "enter");
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert!(boxes.contains_key("chat-level-slider"), "Return on the chip opens its menu: {boxes:?}");
        forget_told();
    })
    .unwrap();
    key(cx, handle, "right");
    cx.update_window(handle, |_, _, _| assert_eq!(said_so(), [set("effort", "high")], "the track has the keyboard in a menu that Return opened")).unwrap();
    key(cx, handle, "escape");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert!(!boxes.contains_key("chat-level-slider"), "Escape shuts the menu: {boxes:?}");
        assert_eq!(crate::controls::stop_here(window).as_deref(), Some("chat-setting-model"), "and the keyboard is on the chip, where the walk left it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn tab_does_not_take_the_keyboard_out_of_the_menu_and_escape_after_it_gives_it_back_to_the_stop_it_came_from(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, false, vec![]);
    // The keys of the app, as it binds them: the window root's Tab is the kit's, and the track takes it away in its own context.
    cx.update(crate::app::bind_keys);
    // The keyboard is on a stop that Tab walks to (the first one), as a person who walked there leaves it before opening the menu.
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        window.press("tab", cx);
        window.render_frame(cx);
        assert_eq!(crate::controls::stop_here(window).as_deref(), Some("chat-attach"), "the walk begins at the attach button");
    })
    .unwrap();
    menu_boxes(cx, handle, &terminal, &view, "Claude", &settings_with(&FIVE, "medium"), 0);
    for keys in ["tab", "shift-tab"] {
        key(cx, handle, keys);
        cx.update_window(handle, |_, window, cx| {
            let boxes = drawn_again(window, cx);
            assert!(boxes.contains_key("chat-level-slider"), "{keys}: the menu is open still");
            assert_eq!(crate::controls::stop_here(window), None, "{keys}: and the keyboard is in it, not on a stop of the window");
            forget_told();
        })
        .unwrap();
        key(cx, handle, "right");
        cx.update_window(handle, |_, _, _| assert_eq!(said_so(), [set("effort", "high")], "{keys}: the track has the keyboard still: Right is a stop")).unwrap();
    }
    key(cx, handle, "escape");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert!(!boxes.contains_key("chat-level-slider"), "Escape shuts the menu: {boxes:?}");
        assert_eq!(crate::controls::stop_here(window).as_deref(), Some("chat-attach"), "and the keyboard is on the stop it came from, not on the first of the window");
    })
    .unwrap();
}

#[gpui_kit::test]
fn in_a_menu_with_a_field_to_search_in_the_field_keeps_the_keyboard_and_the_arrows_do_not_move_the_knob(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let items = vec![thirty_models(), levels_of("medium")];
    menu_boxes(cx, handle, &terminal, &view, "omp", &items, 0);
    cx.update_window(handle, |_, _, _| forget_told()).unwrap();
    key(cx, handle, "right");
    key(cx, handle, "end");
    let boxes = drawn(cx, handle);
    assert!(said_so().is_empty(), "the keys went to the field to search in, and the track asked for nothing: {:?}", said_so());
    assert!(boxes.contains_key("chat-model-search") && boxes.contains_key("chat-level-slider"), "the menu is open, with its field and its track");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

// ---- the decisions

#[gpui_kit::test]
fn a_model_with_only_two_levels_one_of_them_off_has_a_switch_called_thinking_and_no_track(cx: &mut TestAppContext) {
    // D1. Two levels are a switch in disguise: Cursor's On and Off, and omp's Off and Auto on a model that does not reason. The link is up so
    // that a press is asked of the agent. The words of the chip are the ones it had (`Thinking on`, `Thinking off`, and none for the
    // agent's own choice): the switch changes what the menu draws and nothing the bar says.
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    for (who, list, lit, other, chip) in [
        ("Cursor", [("true", "On", ""), ("false", "Off", "")], "true", "false", Some("Thinking on")),
        ("Cursor", [("true", "On", ""), ("false", "Off", "")], "false", "true", Some("Thinking off")),
        ("omp", [("off", "Off", ""), ("auto", "Auto", "")], "off", "auto", Some("Thinking off")),
        ("omp", [("off", "Off", ""), ("auto", "Auto", "")], "auto", "off", None),
    ] {
        let items = vec![three_models(), levels_among("thinking", &list, lit)];
        let boxes = menu_boxes(cx, handle, &terminal, &view, who, &items, 0);
        for gone in ["chat-level-slider", "chat-level-track", "chat-level-knob", "chat-level-name", "chat-model-thinking"] {
            assert!(!boxes.contains_key(gone), "{who} {lit}: two levels draw no track, and {gone} is drawn: {boxes:?}");
        }
        assert!(names_with(&boxes, "chat-level-stop-").is_empty(), "{who} {lit}: no stops: {boxes:?}");
        let row = *boxes.get("chat-setting-thinking-switch").unwrap_or_else(|| panic!("{who} {lit}: no switch row in {boxes:?}"));
        assert!(row.3 >= crate::controls::HIT, "{who} {lit}: the row is {} high, a finger needs {}", row.3, crate::controls::HIT);
        assert!(boxes.contains_key("chat-menu-thinking-switch-title"), "{who} {lit}: the row says what it is: {boxes:?}");
        let model = crate::chat_options::footer(who, &items).model.expect("the agent has a model chip");
        assert_eq!(model.level.as_deref(), chip, "{who} {lit}: what the chip says of how much it thinks");
        // A press on the row asks the agent for the other of the two levels, and shuts the menu, as the rows of every switch do.
        cx.update_window(handle, |_, window, cx| {
            forget_told();
            click_on(window, cx, "chat-setting-thinking-switch");
        })
        .unwrap();
        cx.update_window(handle, |_, window, cx| {
            assert_eq!(said_so(), [set("thinking", other)], "{who} {lit}: a press is the other level");
            assert!(!drawn_again(window, cx).contains_key("chat-setting-thinking-switch"), "{who} {lit}: and the menu is shut");
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn a_drag_asks_nothing_while_the_hand_holds_the_knob_and_one_choice_where_it_lets_go(cx: &mut TestAppContext) {
    // D2. The mock asked the agent four times for one drag, a level at every stop that the hand went over, and each was an answer to wait
    // for. The hand moves in updates of its own, as it does, and what was asked is read after each.
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let boxes = menu_over(cx, handle, &terminal, &view, &FIVE, "medium");
    let track = boxes["chat-level-track"];
    let (y, ends) = (track.1 + track.3 / 2.0, (track.0 + END_STOP, track.0 + track.2 - END_STOP));
    let on = |value: &str| stop_at(&boxes, value);
    cx.update_window(handle, |_, _, _| forget_told()).unwrap();
    // The hand takes the knob where it stands (a press on the stop that is lit asks for nothing: that is the letting go).
    cx.update_window(handle, |_, window, cx| mouse_down(window, cx, on("medium"), y)).unwrap();
    // The first move that goes past two points is what starts a drag in the window; the ones after it are the drag.
    cx.update_window(handle, |_, window, cx| mouse_drag_to(window, cx, on("medium") + 4.0, y)).unwrap();
    let between = (on("medium") + on("high")) / 2.0 + 5.0;
    for (x, what) in [(on("high"), "over high"), (between, "between medium and high"), (on("high"), "back on high"), (on("low"), "over low"), (track.0 + track.2 - 3.0, "past the last stop")] {
        cx.update_window(handle, |_, window, cx| mouse_drag_to(window, cx, x, y)).unwrap();
        let now = drawn(cx, handle);
        assert!(said_so().is_empty(), "the hand is {what} and nothing is asked of the agent yet: {:?}", said_so());
        // The knob goes where the hand goes, between the stops too, and no further than the ends of its way.
        let want = x.clamp(ends.0, ends.1);
        assert!((knob_at(&now) - want).abs() <= 1.5, "the knob follows the hand {what}: it is at {}, the hand at {x}, and the ends are {ends:?}", knob_at(&now));
    }
    // The hand comes back to low and lets go a little off its middle: the stop that it lets go on is the one choice.
    let letting_go = on("low") + 6.0;
    cx.update_window(handle, |_, window, cx| mouse_drag_to(window, cx, letting_go, y)).unwrap();
    cx.update_window(handle, |_, window, cx| mouse_up(window, cx, letting_go, y)).unwrap();
    let after = drawn(cx, handle);
    assert_eq!(said_so(), [set("effort", "low")], "one choice, and it is the stop that the hand let go on");
    assert!((knob_at(&after) - on("low")).abs() <= 1.5, "the knob rests on that stop and waits for the agent there: {after:?}");
    // A drag that goes out and comes back to the stop that is lit asks for nothing at all.
    cx.update_window(handle, |_, window, cx| mouse_down(window, cx, on("medium"), y)).unwrap();
    cx.update_window(handle, |_, window, cx| mouse_drag_to(window, cx, on("medium") + 4.0, y)).unwrap();
    cx.update_window(handle, |_, window, cx| mouse_drag_to(window, cx, on("high"), y)).unwrap();
    cx.update_window(handle, |_, window, cx| mouse_drag_to(window, cx, on("medium"), y)).unwrap();
    cx.update_window(handle, |_, window, cx| mouse_up(window, cx, on("medium"), y)).unwrap();
    drawn(cx, handle);
    assert_eq!(said_so(), [set("effort", "low")], "the way out and back is no choice: only the first drag asked");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn the_fill_has_the_pills_own_end_wherever_the_hand_leaves_the_knob_and_there_is_none_with_the_knob_on_the_first_stop(cx: &mut TestAppContext) {
    // The fill runs from the pill's left end to 14 points past the knob's middle (the knob stands inside the end of it with the gap round it, as
    // it stands in the pill's) and is never shorter than the pill is high (28), so that its end is the pill's own half-circle: a shorter box has
    // smaller corners, which stood out of the pill. With the knob on the first stop it is in the pill's own end and nothing is drawn.
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let boxes = menu_over(cx, handle, &terminal, &view, &FIVE, "default");
    assert!(!boxes.contains_key("chat-level-fill"), "the knob is on the first stop: no fill: {boxes:?}");
    let track = boxes["chat-level-track"];
    let (y, first, way) = (track.1 + track.3 / 2.0, knob_at(&boxes), track.2 - 2.0 * END_STOP);
    cx.update_window(handle, |_, _, _| forget_told()).unwrap();
    cx.update_window(handle, |_, window, cx| mouse_down(window, cx, first, y)).unwrap();
    // The first move that goes past two points starts the drag; the ones after it carry the knob, and the fill is read at each place.
    cx.update_window(handle, |_, window, cx| mouse_drag_to(window, cx, first + 3.0, y)).unwrap();
    for (travel, what) in [(4.0, "4 points"), (9.0, "5 percent of the way"), (12.0, "12 points"), (20.0, "20 points"), (way, "the last stop")] {
        cx.update_window(handle, |_, window, cx| mouse_drag_to(window, cx, first + travel, y)).unwrap();
        let now = drawn(cx, handle);
        let fill = *now.get("chat-level-fill").unwrap_or_else(|| panic!("the knob is {what} from the first stop and no fill is drawn: {now:?}"));
        // From the pill's left end, as high as the pill, and as long as the knob's middle is from that end and 14 more, which is never shorter than it is high.
        assert!((fill.0 - track.0).abs() <= 1.01 && (fill.3 - 28.0).abs() <= 1.01, "{what}: the fill begins at the pill's end and is as high as the pill: {fill:?} in {track:?}");
        assert!(fill.2 >= 28.0 - 1.01, "{what}: the fill is {} long, and no shorter than the pill is high", fill.2);
        let ends = knob_at(&now) + END_STOP;
        assert!((fill.0 + fill.2 - ends).abs() <= 1.5, "{what}: it ends 14 points past the knob's middle, the knob's radius and the gap round it: {fill:?}, the knob at {}", knob_at(&now));
    }
    // The hand comes back to the first stop and the fill goes; it lets go there, which is the level in use and asks for nothing.
    cx.update_window(handle, |_, window, cx| mouse_drag_to(window, cx, first, y)).unwrap();
    let back = drawn(cx, handle);
    assert!(!back.contains_key("chat-level-fill"), "the hand is back on the first stop: no fill: {back:?}");
    cx.update_window(handle, |_, window, cx| mouse_up(window, cx, first, y)).unwrap();
    drawn(cx, handle);
    assert!(said_so().is_empty(), "nothing was asked of the agent by any of it: {:?}", said_so());
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn a_level_that_the_agent_refuses_takes_the_knob_back_and_the_agents_words_stand_under_the_track(cx: &mut TestAppContext) {
    // D3. The engine takes a level at once, and when the agent says no it puts the old level back and adds a red note to the end of the
    // Thread (`changed` in `acp/engine/session.rs`: `{id} did not change to {value}: {the agent's words}`). The track says the same under
    // itself, where the hand is, in the place of the names of its two ends; the note of the Thread is the engine's and stays.
    // Mended with the new room (build10_new_thread): the Thread has had a message. The red note of the refusal is the first thing in a Thread
    // that has nothing in it, and brings its field down from the middle to the foot with the menu open, so the track would be measured again.
    let said = vec![
        Event::User { text: "hello".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let boxes = menu_over(cx, handle, &terminal, &view, &FIVE, "medium");
    assert!(boxes.contains_key("chat-level-ends") && !boxes.contains_key("chat-level-refusal"), "at rest the track names its ends: {boxes:?}");
    let track = boxes["chat-level-track"];
    let y = track.1 + track.3 / 2.0;
    let stop = |value: &str| (stop_at(&boxes, value), y);
    let tell = |cx: &mut TestAppContext, events: Vec<Event>| cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&events, cx)));
    let refusal_of = |value: &str, said: &str| Event::Note { text: format!("effort did not change to {value}: {said}"), bad: true };

    // Max is pressed, and the knob goes there and waits.
    cx.update_window(handle, |_, window, cx| {
        forget_told();
        let (x, y) = stop("max");
        press_at(window, cx, x, y);
    })
    .unwrap();
    let now = drawn(cx, handle);
    assert_eq!(said_so(), [set("effort", "max")], "the press asks for the top level");
    assert!((knob_at(&now) - (track.0 + track.2 - END_STOP)).abs() <= 1.5, "and the knob is there: {now:?}");
    // The engine takes it at once (it is optimistic), the knob stays and nothing is said.
    tell(cx, vec![Event::Settings { items: settings_with(&FIVE, "max") }]);
    let now = drawn(cx, handle);
    assert!((knob_at(&now) - (track.0 + track.2 - END_STOP)).abs() <= 1.5 && !now.contains_key("chat-level-refusal"), "taken at once: the knob stays: {now:?}");
    // The agent says no: the settings go back, and the note of the engine comes after them.
    tell(cx, vec![Event::Settings { items: settings_with(&FIVE, "medium") }, refusal_of("max", "no such level")]);
    let now = drawn(cx, handle);
    assert!((knob_at(&now) - stop_at(&now, "medium")).abs() <= 1.5, "refused: the knob is back on the level that is in use: {now:?}");
    assert!(now.contains_key("chat-level-refusal") && !now.contains_key("chat-level-ends"), "and the agent's words are under the track, where the ends were: {now:?}");
    let refusal = now["chat-level-refusal"];
    assert!(refusal.0 >= track.0 - 0.5 && refusal.0 + refusal.2 <= track.0 + track.2 + 0.5, "the words stay inside the pill's width, and wrap: {refusal:?} under {track:?}");
    assert_eq!(cx.update(|cx| notes(&terminal, cx)), ["effort did not change to max: no such level"], "the Thread's own red note is still there: the track adds to it and takes nothing from it");

    // Another press is another asking: the words of the old one are gone and the ends are back.
    cx.update_window(handle, |_, window, cx| {
        forget_told();
        let (x, y) = stop("high");
        press_at(window, cx, x, y);
    })
    .unwrap();
    let now = drawn(cx, handle);
    assert_eq!(said_so(), [set("effort", "high")]);
    assert!(now.contains_key("chat-level-ends") && !now.contains_key("chat-level-refusal"), "a new asking has no refusal yet: {now:?}");

    // The agent's no can come in one batch with the settings that took the level, with no frame between: the knob never stays on it.
    cx.update_window(handle, |_, window, cx| {
        forget_told();
        let (x, y) = stop("low");
        press_at(window, cx, x, y);
    })
    .unwrap();
    drawn(cx, handle);
    assert_eq!(said_so(), [set("effort", "low")]);
    tell(cx, vec![Event::Settings { items: settings_with(&FIVE, "low") }, Event::Settings { items: settings_with(&FIVE, "medium") }, refusal_of("low", "not on this model")]);
    let now = drawn(cx, handle);
    assert!((knob_at(&now) - stop_at(&now, "medium")).abs() <= 1.5, "one batch of the take and the refusal: the knob is on the level in use: {now:?}");
    assert!(now.contains_key("chat-level-refusal"), "and the words are there: {now:?}");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

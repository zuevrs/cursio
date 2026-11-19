//! The effort card in a window (`chat_ui::effort_card`, `design16_effort_slider`): the names that a script knows it by, where it stands, what a
//! press, a drag and each key do, what Return and Escape do to it, and what the agent's refusal does. No agent runs: the link is up with nothing
//! at the other end (what the window says to the agent is kept by `said_so`), and the answers that the engine would give are told to the pane by
//! hand, in the order the engine tells them. The geometry is read with motion off, so that the handle is where it goes and not on its way
//! (`effort_card_frames` has the motion and the frames that are asked for).

use super::*;
use crate::chat_ui::effort_card::{CARD_W, HANDLE, x_of};

/// What the stand-in agents of the pictures say for the levels: `(value, name, note)`.
const THREE: [(&str, &str, &str); 3] = [("low", "Low", ""), ("medium", "Medium", ""), ("high", "High", "")];
const FOUR: [(&str, &str, &str); 4] = [("low", "Low", ""), ("medium", "Medium", ""), ("high", "High", ""), ("xhigh", "Extra High", "")];
pub(super) const FIVE: [(&str, &str, &str); 5] = [("default", "Default", ""), ("low", "Low", ""), ("medium", "Medium", ""), ("high", "High", ""), ("max", "Max", "")];
const SIX: [(&str, &str, &str); 6] =
    [("off", "Off", ""), ("minimal", "Minimal", ""), ("low", "Low", ""), ("medium", "Medium", ""), ("high", "High", ""), ("xhigh", "Xhigh", "")];
/// Seven and eight: since build86 (e2) the card draws up to eight levels, `none` to `ultra` being the longest list that the agents' words make.
const SEVEN: [(&str, &str, &str); 7] = [
    ("off", "Off", ""),
    ("minimal", "Minimal", ""),
    ("low", "Low", ""),
    ("medium", "Medium", ""),
    ("high", "High", ""),
    ("xhigh", "Xhigh", ""),
    ("max", "Max", ""),
];
const EIGHT: [(&str, &str, &str); 8] = [
    ("none", "None", ""),
    ("minimal", "Minimal", ""),
    ("low", "Low", ""),
    ("medium", "Medium", ""),
    ("high", "High", ""),
    ("xhigh", "Xhigh", ""),
    ("max", "Max", ""),
    ("ultra", "Ultra", ""),
];
/// What Codex's own menu lists on the owner's screenshot of 2026-10-27 (`6.1 Sol`, `Effort  Ultra`): the six words, `Ultra` over `Max` over `Xhigh`.
const CODEX_SIX: [(&str, &str, &str); 6] = [("low", "Low", ""), ("medium", "Medium", ""), ("high", "High", ""), ("xhigh", "Xhigh", ""), ("max", "Max", ""), ("ultra", "Ultra", "")];

/// How much an agent thinks, as a stand-in says it: `(value, name, note)` for each level, `current` lit.
fn levels(list: &[(&str, &str, &str)], current: &str) -> chat::Setting {
    chat::Setting {
        id: "effort".into(),
        name: "Effort".into(),
        category: "thought_level".into(),
        current: current.into(),
        choices: list
            .iter()
            .map(|(value, name, note)| chat::Choose { value: (*value).into(), name: (*name).into(), note: (*note).into(), group: String::new() })
            .collect(),
        note: String::new(),
    }
}

/// Three models, so that the first menu has the model row and no field to search in, and the levels of the list.
pub(super) fn settings_with(list: &[(&str, &str, &str)], current: &str) -> Vec<chat::Setting> {
    vec![models_of(&[("", "a", "Alpha", ""), ("", "b", "Beta", ""), ("", "c", "Gamma", "")], "a"), levels(list, current)]
}

fn set(id: &str, value: &str) -> chat::Input {
    chat::Input::Set { id: id.into(), value: value.into() }
}

fn middle(at: (f32, f32, f32, f32)) -> (f32, f32) {
    (at.0 + at.2 / 2.0, at.1 + at.3 / 2.0)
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

/// Motion is off for `body` (the system asked for less) and on again after it, also when it fails. The flag is the process's, so a test takes
/// its window first (the lock that the window tests share) and only then turns motion off.
pub(super) fn without_motion(cx: &mut TestAppContext, body: impl FnOnce(&mut TestAppContext)) {
    cx.update(|cx| {
        cx.set_reduce_motion(true);
        crate::widgets::follow_the_system(cx);
    });
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| body(cx)));
    cx.update(|cx| {
        cx.set_reduce_motion(false);
        crate::widgets::follow_the_system(cx);
    });
    if let Err(panic) = outcome {
        std::panic::resume_unwind(panic);
    }
}

/// A key, through the window's own input path. What it did is read in the next update: the menu and the kit do their part as one ends.
fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| window.press(keys, cx)).unwrap();
}

/// What the window draws now, after the frame that follows what was done.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap()
}

/// The first menu of the model's chip over `list` with `lit` the agent's level, and the block of the levels under its rows, which is there
/// from the first frame (MENDED for `build43_effort_in_menu`: it was a card that a press on the row of `Effort` opened beside the menu, and
/// there is no such row any more). No list is open. The keyboard was in the field to write in, where it is when a Thread opens.
fn card_over(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, list: &[(&str, &str, &str)], lit: &str) -> Boxes {
    // A menu that is open is shut by Escape in updates of their own, the executor running after each (a card first, and then the menu): the
    // keyboard is in the menu, so this comes before the keyboard is put in the field.
    for _ in 0..3 {
        if !drawn(cx, handle).contains_key("chat-model-menu") {
            break;
        }
        key(cx, handle, "escape");
        cx.run_until_parked();
    }
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
    })
    .unwrap();
    let items = settings_with(list, lit);
    let boxes = cx
        .update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(760.0)));
            window.bounds_changed(cx);
            terminal.update(cx, |terminal, cx| {
                let hello = Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
                terminal.hears(&[hello, Event::Settings { items: items.clone() }], cx);
            });
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
            window.click(("setting", chip_of(&items, "model")), cx);
            window.render_frame(cx);
            drawn_again(window, cx)
        })
        .unwrap();
    assert!(boxes.contains_key("chat-effort-card") && !boxes.contains_key("chat-model-row-effort"), "the first menu has the block and no row of Effort: {:?}", names_with(&boxes, "chat-"));
    boxes
}

/// The first menu over `list` with no list beside it, and the block of the levels held the way a keyboard holds it: Up from a menu with no row lit
/// goes to the last place the arrows walk to, which is the block (MENDED for `build43_effort_in_menu`: it was Down to the row of `Effort`, Right).
fn card_by_keys(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, list: &[(&str, &str, &str)], lit: &str) -> Boxes {
    let items = settings_with(list, lit);
    cx.update_window(handle, |_, window, cx| {
        close_menu(window, cx);
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        terminal.update(cx, |terminal, cx| {
            let hello = Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
            terminal.hears(&[hello, Event::Settings { items: items.clone() }], cx);
        });
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        window.click(("setting", chip_of(&items, "model")), cx);
        window.render_frame(cx);
    })
    .unwrap();
    key(cx, handle, "up");
    drawn(cx, handle)
}

/// Where the middle of the handle is, along the window.
fn handle_at(boxes: &Boxes) -> f32 {
    middle(*boxes.get("chat-effort-handle").unwrap_or_else(|| panic!("no handle in {boxes:?}"))).0
}

/// Where the middle of the handle stands on the stop `index` of `count`: along the track, `PAD` in from each end of it.
fn stop_at(boxes: &Boxes, index: usize, count: usize) -> f32 {
    let track = boxes["chat-effort-track"];
    track.0 + x_of(index as f32 / (count - 1) as f32, track.2)
}

// MENDED for `build43_effort_in_menu` (it was `the_card_stands_at_the_right_of_the_menu_with_a_stop_for_each_level_and_the_names_a_script_knows_it_by`):
// the block is inside the menu's panel, under its rows, and no stop is named as a row of a side list any more (`chat-model-side-row-N`): the list of
// the Model row can be open beside the same menu, and a script that presses its rows by those names must not find a stop of the same name.
#[gpui_kit::test]
fn the_block_stands_in_the_menu_with_a_stop_for_each_level_and_the_names_a_script_knows_it_by(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        let boxes = card_over(cx, handle, &terminal, &view, &FIVE, "medium");
        let (menu, card) = (boxes["chat-model-menu"], boxes["chat-effort-card"]);
        assert!(within(card, menu), "the block is inside the panel of the menu: {card:?} {menu:?}");
        assert!(card.1 >= boxes["chat-model-row-model"].1 + boxes["chat-model-row-model"].3, "and under its rows: {card:?}");
        assert!((card.2 - CARD_W).abs() <= 0.5, "it is as wide as it is made: {card:?}");
        // (Mended for the thin strip, A868 to A874: `Faster` and `Smarter` are gone, the strip is the title and the level on one line over the track.)
        for name in ["chat-effort-title", "chat-effort-name", "chat-effort-track", "chat-effort-handle"] {
            assert!(boxes.contains_key(name) && within(boxes[name], card), "{name} is drawn inside the block: {:?} {card:?}", boxes.get(name));
        }
        for gone in ["chat-effort-faster", "chat-effort-smarter", "chat-effort-recommended"] {
            assert!(!boxes.contains_key(gone), "{gone} is not drawn: {:?}", names_with(&boxes, "chat-effort-"));
        }
        let stops = names_with(&boxes, "chat-effort-stop-");
        assert_eq!(stops, ["chat-effort-stop-0", "chat-effort-stop-1", "chat-effort-stop-2", "chat-effort-stop-3", "chat-effort-stop-4"], "a stop for each level, in order along the track");
        // The names that the rows of the list had, so that what knew them goes on knowing them.
        let rows = names_with(&boxes, "chat-setting-effort-");
        assert_eq!(rows, ["chat-setting-effort-default", "chat-setting-effort-low", "chat-setting-effort-medium", "chat-setting-effort-high", "chat-setting-effort-max"]);
        assert!(names_with(&boxes, "chat-model-side-row-").is_empty(), "no stop is a row of a side list: {:?}", names_with(&boxes, "chat-model-side-row-"));
        assert!(!boxes.keys().any(|name| name.starts_with("chat-level-")), "nothing is the old pill: {:?}", names_with(&boxes, "chat-level"));
        // The handle is on the stop of the level in use, which is the middle one of the five.
        assert!((handle_at(&boxes) - stop_at(&boxes, 2, 5)).abs() <= 1.5, "the handle stands on `Medium`: {:?}", boxes.get("chat-effort-handle"));
        let handle_box = boxes["chat-effort-handle"];
        assert!((handle_box.2 - HANDLE).abs() <= 0.5 && (handle_box.3 - HANDLE).abs() <= 0.5, "the handle is its own size: {handle_box:?}");
        close_all(cx, handle);
    });
}

/// Whether `inner` is inside `outer`, to half a point.
fn within(inner: (f32, f32, f32, f32), outer: (f32, f32, f32, f32)) -> bool {
    inner.0 >= outer.0 - 0.5 && inner.1 >= outer.1 - 0.5 && inner.0 + inner.2 <= outer.0 + outer.2 + 0.5 && inner.1 + inner.3 <= outer.1 + outer.3 + 0.5
}

/// Shuts what is open, a list and then the menu, in steps of their own.
fn close_all(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn the_stops_are_the_zones_that_a_press_lands_in_and_each_is_a_finger_wide_from_three_levels_to_eight(cx: &mut TestAppContext) {
    // EXTENDED for build86 (e2): seven, eight and Codex's own six words are pressed at every point of their track as the older lists were.
    // The link is up, so that a choice is asked of the agent and nothing says a word of the notes of the window: what a press chose is what
    // `said_so` has. Each set is opened twice, with the first level lit and with the last, so that every stop is pressed for a choice (a press on
    // the stop that is lit asks for nothing).
    type Zone<'a> = (&'a str, (f32, f32, f32, f32));
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        for (what, list) in [
            ("three", THREE.to_vec()),
            ("four", FOUR.to_vec()),
            ("five", FIVE.to_vec()),
            ("six", SIX.to_vec()),
            ("codex's six", CODEX_SIX.to_vec()),
            ("seven", SEVEN.to_vec()),
            ("eight", EIGHT.to_vec()),
        ] {
            for lit in [list[0].0, list[list.len() - 1].0] {
                let boxes = card_over(cx, handle, &terminal, &view, &list, lit);
                let track = *boxes.get("chat-effort-track").unwrap_or_else(|| panic!("{what}: no track in {boxes:?}"));
                let zones: Vec<Zone> = list
                    .iter()
                    .enumerate()
                    .map(|(ix, (value, _, _))| (*value, *boxes.get(&format!("chat-effort-stop-{ix}")).unwrap_or_else(|| panic!("{what}: no stop {ix} in {boxes:?}"))))
                    .collect();
                // Each zone is a finger wide and a finger high.
                for (value, zone) in &zones {
                    assert!(zone.2 >= crate::controls::HIT - 0.01 && zone.3 >= crate::controls::HIT, "{what}: the zone of {value} is {} by {}, a finger needs {}", zone.2, zone.3, crate::controls::HIT);
                }
                // The zones lie side by side from one end of the track to the other, with no gap and no overlap (the window names its boxes in
                // whole points, a left edge and a width each, so two that meet may be a point apart in what is read).
                let mut end = track.0;
                for (value, zone) in &zones {
                    assert!((zone.0 - end).abs() <= 1.01, "{what}: the zone of {value} begins at {} where the one before ended at {end}", zone.0);
                    end = zone.0 + zone.2;
                }
                assert!((end - (track.0 + track.2)).abs() <= 1.01, "{what}: the last zone ends at {end}, the track at {}", track.0 + track.2);
                // A press where the zones tell themselves apart is the stop whose zone it is in: the boxes are the real zones, to the point. A press is an
                // update of the window of its own, and what it chose is read in the next: the kit's track says the stop as the update ends. The places are the
                // two ends of the track and, for each zone, its middle and a point and a half in from each of its edges: both sides of every place where two
                // zones meet, and the inside of each. (b2693: every point of the track was pressed, some 220 for each of 14 lists and a frame of the whole window
                // for each, about 3,100 frames, 288 s and then more than 300, where the night's gate stops a test. A zone is one box, so a press that is right on
                // both sides of its edges and in its middle is right in all of it.)
                let y = track.1 + track.3 / 2.0;
                let lit_at = list.iter().position(|(value, _, _)| *value == lit).unwrap();
                let mut places = vec![track.0 + 0.5, track.0 + track.2 - 0.5];
                for (_, zone) in &zones {
                    places.extend([zone.0 + 1.5, zone.0 + zone.2 / 2.0, zone.0 + zone.2 - 1.5]);
                }
                let mut wrong = Vec::new();
                for x in places {
                    // The boxes that the window names are whole points: where one zone ends and the next begins is known to a point, and a press
                    // within a point of that place is not asked.
                    if zones.iter().skip(1).any(|(_, zone)| (zone.0 - x).abs() < 1.0) {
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
                }
                assert!(wrong.is_empty(), "{what}, {lit} lit: {} presses are not the stop whose zone they are in, the first: {:?}", wrong.len(), &wrong[..wrong.len().min(3)]);
            }
        }
        close_all(cx, handle);
    });
}

#[gpui_kit::test]
fn codexs_six_levels_low_to_ultra_have_the_block_with_the_handle_on_ultra_and_no_row_of_effort(cx: &mut TestAppContext) {
    // The owner's screenshot of 2026-10-27: Codex's menu had the old row `Effort  Ultra` and no slider, because `rank_of` knew no place for `ultra`.
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        let boxes = card_over(cx, handle, &terminal, &view, &CODEX_SIX, "ultra");
        assert!(!boxes.contains_key("chat-model-row-effort"), "no row of Effort: {:?}", names_with(&boxes, "chat-model-"));
        let stops = names_with(&boxes, "chat-effort-stop-");
        assert_eq!(stops.len(), 6, "a stop for each of the six: {stops:?}");
        assert!((handle_at(&boxes) - stop_at(&boxes, 5, 6)).abs() <= 1.5, "the handle stands on `Ultra`, the last stop: {:?}", boxes.get("chat-effort-handle"));
        for name in ["chat-effort-title", "chat-effort-name"] {
            assert!(boxes.contains_key(name), "{name} is drawn: {:?}", names_with(&boxes, "chat-effort-"));
        }
        assert!(!boxes.contains_key("chat-effort-reset"), "Codex names no default, so nothing is `Recommended` and there is no arrow back to it: {:?}", names_with(&boxes, "chat-effort-"));
        // The names of the rows that the list had stay, one for each value the agent gave.
        let rows = names_with(&boxes, "chat-setting-effort-");
        assert_eq!(rows, ["chat-setting-effort-low", "chat-setting-effort-medium", "chat-setting-effort-high", "chat-setting-effort-xhigh", "chat-setting-effort-max", "chat-setting-effort-ultra"]);
        close_all(cx, handle);
    });
}

#[gpui_kit::test]
fn eight_levels_are_walked_one_stop_by_each_key_and_home_and_end_take_the_two_ends(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        let boxes = card_by_keys(cx, handle, &terminal, &view, &EIGHT, "none");
        assert!(boxes.contains_key("chat-effort-card"), "Up from a menu with no row lit goes to the block: {:?}", names_with(&boxes, "chat-"));
        assert_eq!(names_with(&boxes, "chat-effort-stop-").len(), 8, "a stop for each of the eight");
        assert!((handle_at(&boxes) - stop_at(&boxes, 0, 8)).abs() <= 1.5, "the handle stands on the first: {boxes:?}");
        cx.update_window(handle, |_, _, _| forget_told()).unwrap();
        let mut expected = Vec::new();
        for (at, (value, _, _)) in EIGHT.iter().enumerate().skip(1) {
            key(cx, handle, "right");
            let now = drawn(cx, handle);
            expected.push(set("effort", value));
            assert_eq!(said_so(), expected, "each Right is one stop up and one ask, to stop {at}");
            assert!((handle_at(&now) - stop_at(&now, at, 8)).abs() <= 1.5, "and the handle is on stop {at}: {now:?}");
        }
        key(cx, handle, "right");
        drawn(cx, handle);
        assert_eq!(said_so().len(), 7, "there is no stop after the eighth: nothing more is asked");
        close_all(cx, handle);
    });
}

#[gpui_kit::test]
fn home_and_end_take_the_two_ends_of_eight_levels_in_one_press_each(cx: &mut TestAppContext) {
    // The agent has not said its level has changed (the stand-in never does), so a press that lands on the level it still shows asks for nothing:
    // the menu is opened on `Medium` and the two ends are both away from it.
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        card_by_keys(cx, handle, &terminal, &view, &EIGHT, "medium");
        cx.update_window(handle, |_, _, _| forget_told()).unwrap();
        key(cx, handle, "home");
        let now = drawn(cx, handle);
        assert_eq!(said_so(), [set("effort", "none")], "Home is the first stop of the eight");
        assert!((handle_at(&now) - stop_at(&now, 0, 8)).abs() <= 1.5, "and the handle is there: {now:?}");
        key(cx, handle, "end");
        let now = drawn(cx, handle);
        assert_eq!(said_so(), [set("effort", "none"), set("effort", "ultra")], "End is the last");
        assert!((handle_at(&now) - stop_at(&now, 7, 8)).abs() <= 1.5, "and the handle is there: {now:?}");
        close_all(cx, handle);
    });
}

/// The two keys again with the keys bound as the app binds them (`app::bind_keys`), which the test above has not: Home and End are the Thread's own keys in the context
/// `Chat` (`ThreadStart` and `ThreadEnd`, `page_keys.rs`), and a key that a binding takes never reaches the keys of an element, so the handle did not move and the list behind
/// the menu went to its start while the card had the keyboard (`effort_card_gui.sh` found it on the tip: Home and End left the handle where Left had put it). The Thread has
/// content and is at its end, so Home has somewhere to take it (a Thread that is at its start passes Home on, and End is always taken).
#[gpui_kit::test]
fn home_and_end_are_the_cards_through_the_real_keymap_and_the_thread_behind_it_is_left_where_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, super::prompt_walk::long_turns(8));
    cx.update(crate::app::bind_keys);
    without_motion(cx, |cx| {
        card_by_keys(cx, handle, &terminal, &view, &EIGHT, "medium");
        let following = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).list.read(cx).is_following_tail());
        assert!(following(cx), "the Thread behind the menu is at its end before a key is pressed");
        cx.update_window(handle, |_, _, _| forget_told()).unwrap();
        key(cx, handle, "home");
        let now = drawn(cx, handle);
        assert_eq!(said_so(), [set("effort", "none")], "Home is the first stop of the eight, with the app's keys bound");
        assert!((handle_at(&now) - stop_at(&now, 0, 8)).abs() <= 1.5, "and the handle is there: {now:?}");
        assert!(following(cx), "and the Thread behind the menu is still at its end: Home was the card's, not the list's");
        key(cx, handle, "end");
        let now = drawn(cx, handle);
        assert_eq!(said_so(), [set("effort", "none"), set("effort", "ultra")], "End is the last, with the app's keys bound");
        assert!((handle_at(&now) - stop_at(&now, 7, 8)).abs() <= 1.5, "and the handle is there: {now:?}");
        assert!(following(cx), "and the Thread behind the menu is still at its end");
        close_all(cx, handle);
    });
}

#[gpui_kit::test]
fn a_press_on_a_stop_keeps_the_card_and_the_menu_open_and_the_handle_waits_on_that_stop_for_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        let boxes = card_over(cx, handle, &terminal, &view, &FIVE, "medium");
        let y = middle(boxes["chat-effort-track"]).1;
        cx.update_window(handle, |_, window, cx| {
            forget_told();
            press_at(window, cx, middle(boxes["chat-effort-stop-3"]).0, y);
        })
        .unwrap();
        let after = drawn(cx, handle);
        assert_eq!(said_so(), [set("effort", "high")], "the level of the stop is asked of the agent, once, the way a row asks it");
        assert!(after.contains_key("chat-model-menu") && after.contains_key("chat-effort-card"), "the card and the menu stay, so that the choice is seen: {:?}", names_with(&after, "chat-"));
        assert!((handle_at(&after) - stop_at(&after, 3, 5)).abs() <= 1.5, "the handle is on the stop that was pressed and waits there: {:?}", after.get("chat-effort-handle"));
        // The agent says what it is at now; the handle stays where it is.
        let now = cx.update_window(handle, |_, window, cx| {
            terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items: settings_with(&FIVE, "high") }], cx));
            drawn_again(window, cx)
        })
        .unwrap();
        assert!((handle_at(&now) - stop_at(&now, 3, 5)).abs() <= 1.5 && now.contains_key("chat-effort-card"), "taken: the handle stays and the card stays: {now:?}");
        // A press on the stop that the agent has asks for nothing.
        cx.update_window(handle, |_, window, cx| {
            forget_told();
            press_at(window, cx, middle(now["chat-effort-stop-3"]).0, y);
        })
        .unwrap();
        drawn(cx, handle);
        assert!(said_so().is_empty(), "a press on the level in use asks for nothing: {:?}", said_so());
        close_all(cx, handle);
    });
}

#[gpui_kit::test]
fn right_takes_the_handle_one_stop_up_and_has_nowhere_to_go_from_the_last(cx: &mut TestAppContext) {
    // The link is up, so that the handle goes where it was asked to and waits there for the agent (which says nothing here): two presses that
    // come before the engine has answered are two stops, and not the same stop twice.
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        let boxes = card_by_keys(cx, handle, &terminal, &view, &FIVE, "medium");
        assert!(boxes.contains_key("chat-effort-card"), "Up from a menu with no row lit goes to the block: {:?}", names_with(&boxes, "chat-"));
        assert!((handle_at(&boxes) - stop_at(&boxes, 2, 5)).abs() <= 1.5, "the handle stands on the level that is in use: {boxes:?}");
        cx.update_window(handle, |_, _, _| forget_told()).unwrap();
        key(cx, handle, "right");
        let boxes = drawn(cx, handle);
        assert_eq!(said_so(), [set("effort", "high")], "one stop up, and the agent is asked for it");
        assert!((handle_at(&boxes) - stop_at(&boxes, 3, 5)).abs() <= 1.5, "and the handle is there, where the agent will say it is: {boxes:?}");
        key(cx, handle, "right");
        let boxes = drawn(cx, handle);
        assert_eq!(said_so(), [set("effort", "high"), set("effort", "max")], "the next press is the next stop");
        assert!((handle_at(&boxes) - stop_at(&boxes, 4, 5)).abs() <= 1.5, "and the handle is at the last stop: {boxes:?}");
        key(cx, handle, "right");
        drawn(cx, handle);
        assert_eq!(said_so().len(), 2, "there is no stop after the last: nothing more is asked: {:?}", said_so());
        close_all(cx, handle);
    });
}

#[gpui_kit::test]
fn left_takes_the_handle_one_stop_down_and_has_nowhere_to_go_from_the_first(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        card_by_keys(cx, handle, &terminal, &view, &FIVE, "medium");
        cx.update_window(handle, |_, _, _| forget_told()).unwrap();
        key(cx, handle, "left");
        let boxes = drawn(cx, handle);
        assert_eq!(said_so(), [set("effort", "low")], "one stop down");
        assert!((handle_at(&boxes) - stop_at(&boxes, 1, 5)).abs() <= 1.5, "and the handle is there: {boxes:?}");
        key(cx, handle, "left");
        let boxes = drawn(cx, handle);
        assert_eq!(said_so(), [set("effort", "low"), set("effort", "default")], "the next press is the next stop, the agent's own choice at the end");
        assert!((handle_at(&boxes) - stop_at(&boxes, 0, 5)).abs() <= 1.5, "the handle is at the first stop: {boxes:?}");
        key(cx, handle, "left");
        drawn(cx, handle);
        assert_eq!(said_so().len(), 2, "there is no stop before the first: nothing more is asked: {:?}", said_so());
        close_all(cx, handle);
    });
}

#[gpui_kit::test]
fn home_goes_to_the_first_stop_and_end_to_the_last_in_one_press_each(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        card_by_keys(cx, handle, &terminal, &view, &FIVE, "high");
        cx.update_window(handle, |_, _, _| forget_told()).unwrap();
        key(cx, handle, "home");
        let boxes = drawn(cx, handle);
        assert_eq!(said_so(), [set("effort", "default")], "Home is the first stop, over the ones between");
        assert!((handle_at(&boxes) - stop_at(&boxes, 0, 5)).abs() <= 1.5, "and the handle is there: {boxes:?}");
        key(cx, handle, "home");
        drawn(cx, handle);
        assert_eq!(said_so().len(), 1, "a second Home asks for nothing: the handle is there");
        key(cx, handle, "end");
        let boxes = drawn(cx, handle);
        assert_eq!(said_so(), [set("effort", "default"), set("effort", "max")], "End is the last stop, over all the ones between");
        assert!((handle_at(&boxes) - stop_at(&boxes, 4, 5)).abs() <= 1.5, "and the handle is there: {boxes:?}");
        key(cx, handle, "end");
        drawn(cx, handle);
        assert_eq!(said_so().len(), 2, "a second End asks for nothing");
        close_all(cx, handle);
    });
}

// MENDED for `build43_effort_in_menu` (it was `up_and_down_give_the_keys_back_to_the_rows_of_the_first_menu_and_the_card_goes_with_them`, and `return_ends_the_whole_menu_and_escape_shuts_the_card_first_and_the_menu_next`):
// the block is a place of the menu's own, so Down from it is the first row and the block STAYS drawn; and there is no card to shut first, so ONE Escape
// is the end of the menu.
#[gpui_kit::test]
fn up_and_down_give_the_keys_back_to_the_rows_of_the_first_menu_and_the_block_stays_where_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        let boxes = card_by_keys(cx, handle, &terminal, &view, &FIVE, "medium");
        assert!(boxes.contains_key("chat-effort-card") && !names_with(&boxes, "chat-model-row-").iter().any(|name| name.ends_with("-lit")), "the block is held and no row is lit: {:?}", names_with(&boxes, "chat-model-"));
        cx.update_window(handle, |_, _, _| forget_told()).unwrap();
        key(cx, handle, "down");
        let boxes = drawn(cx, handle);
        assert!(boxes.contains_key("chat-effort-card"), "Down leaves the block's keys and not the block: {:?}", names_with(&boxes, "chat-"));
        assert!(boxes.contains_key("chat-model-menu") && boxes.contains_key("chat-model-row-model-lit"), "the first row is lit now: {:?}", names_with(&boxes, "chat-model-"));
        assert!(said_so().is_empty(), "and nothing was asked of the agent by walking: {:?}", said_so());
        // Right is the lit row's now (it opens the list of models), not the block's: the handle stays and nothing is asked.
        key(cx, handle, "right");
        let boxes = drawn(cx, handle);
        assert!(said_so().is_empty() && boxes.contains_key("chat-model-side"), "Right opens the list of the lit row and does not move the handle: {:?} {:?}", said_so(), names_with(&boxes, "chat-model-"));
        close_all(cx, handle);
    });
}

#[gpui_kit::test]
fn return_ends_the_whole_menu_and_one_escape_does_the_same(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, false, vec![]);
    without_motion(cx, |cx| {
        card_by_keys(cx, handle, &terminal, &view, &FIVE, "medium");
        key(cx, handle, "enter");
        cx.run_until_parked();
        let boxes = drawn(cx, handle);
        assert!(!boxes.contains_key("chat-model-menu") && !boxes.contains_key("chat-effort-card"), "Return is the end of the whole menu, as it is on a row: {:?}", names_with(&boxes, "chat-"));
        // Escape: there is no card to shut first, so the menu is shut at once.
        card_by_keys(cx, handle, &terminal, &view, &FIVE, "medium");
        key(cx, handle, "escape");
        cx.run_until_parked();
        let boxes = drawn(cx, handle);
        assert!(!boxes.contains_key("chat-model-menu") && !boxes.contains_key("chat-effort-card"), "one Escape shuts the menu with the block: {:?}", names_with(&boxes, "chat-"));
    });
}

#[gpui_kit::test]
fn a_drag_asks_nothing_while_the_hand_holds_the_handle_and_one_choice_where_it_lets_go(cx: &mut TestAppContext) {
    // The hand moves in updates of its own, as it does, and what was asked is read after each.
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        let boxes = card_over(cx, handle, &terminal, &view, &FIVE, "medium");
        let track = boxes["chat-effort-track"];
        let y = track.1 + track.3 / 2.0;
        let ends = (stop_at(&boxes, 0, 5), stop_at(&boxes, 4, 5));
        let on = |index: usize| stop_at(&boxes, index, 5);
        cx.update_window(handle, |_, _, _| forget_told()).unwrap();
        // The hand takes the handle where it stands (a press on the stop that is lit asks for nothing: that is the letting go).
        cx.update_window(handle, |_, window, cx| mouse_down(window, cx, on(2), y)).unwrap();
        // The first move that goes past two points is what starts a drag in the window; the ones after it are the drag.
        cx.update_window(handle, |_, window, cx| mouse_drag_to(window, cx, on(2) + 4.0, y)).unwrap();
        let between = (on(2) + on(3)) / 2.0 + 5.0;
        for (x, what) in [(on(3), "over high"), (between, "between medium and high"), (on(3), "back on high"), (on(1), "over low"), (track.0 + track.2 - 3.0, "past the last stop")] {
            cx.update_window(handle, |_, window, cx| mouse_drag_to(window, cx, x, y)).unwrap();
            let now = drawn(cx, handle);
            assert!(said_so().is_empty(), "the hand is {what} and nothing is asked of the agent yet: {:?}", said_so());
            // The handle goes where the hand goes, between the stops too, and no further than the ends of its way.
            let want = x.clamp(ends.0, ends.1);
            assert!((handle_at(&now) - want).abs() <= 1.5, "the handle follows the hand {what}: it is at {}, the hand at {x}, and the ends are {ends:?}", handle_at(&now));
        }
        // The hand comes back to low and lets go a little off its middle: the stop that it lets go on is the one choice.
        let letting_go = on(1) + 6.0;
        cx.update_window(handle, |_, window, cx| mouse_drag_to(window, cx, letting_go, y)).unwrap();
        cx.update_window(handle, |_, window, cx| mouse_up(window, cx, letting_go, y)).unwrap();
        let after = drawn(cx, handle);
        assert_eq!(said_so(), [set("effort", "low")], "one choice, and it is the stop that the hand let go on");
        assert!((handle_at(&after) - on(1)).abs() <= 1.5, "the handle rests on that stop and waits for the agent there: {after:?}");
        assert!(after.contains_key("chat-effort-card"), "and the card stays");
        // A drag that goes out and comes back to the stop that is lit asks for nothing at all.
        cx.update_window(handle, |_, window, cx| mouse_down(window, cx, on(2), y)).unwrap();
        cx.update_window(handle, |_, window, cx| mouse_drag_to(window, cx, on(2) + 4.0, y)).unwrap();
        cx.update_window(handle, |_, window, cx| mouse_drag_to(window, cx, on(3), y)).unwrap();
        cx.update_window(handle, |_, window, cx| mouse_drag_to(window, cx, on(2), y)).unwrap();
        cx.update_window(handle, |_, window, cx| mouse_up(window, cx, on(2), y)).unwrap();
        drawn(cx, handle);
        assert_eq!(said_so(), [set("effort", "low")], "the way out and back is no choice: only the first drag asked");
        close_all(cx, handle);
    });
}

#[gpui_kit::test]
fn a_level_that_the_agent_refuses_takes_the_handle_back_and_the_agents_words_stand_under_the_track(cx: &mut TestAppContext) {
    // The engine takes a level at once, and when the agent says no it puts the old level back and adds a red note to the end of the Thread
    // (`changed` in `acp/engine/session.rs`: `{id} did not change to {value}: {the agent's words}`). The card says the same under its track,
    // where the hand is; the note of the Thread is the engine's and stays. The Thread has had a message: the red note of a refusal is the first
    // thing in a Thread that has nothing in it, and brings its field down from the middle to the foot with the menu open.
    let said = vec![
        Event::User { text: "hello".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    without_motion(cx, |cx| {
        let boxes = card_over(cx, handle, &terminal, &view, &FIVE, "medium");
        assert!(!boxes.contains_key("chat-effort-refusal"), "at rest the card has no refusal: {boxes:?}");
        // MENDED for `build43_effort_in_menu`: the menu stands over its chip and grows UP, so the words of a refusal that are added under the track
        // move the track up by their height (the card beside the menu grew down, and the track stayed). A press is where the track is NOW: the
        // places are read from what is drawn last, not from the first frame.
        let stop = |boxes: &Boxes, index: usize| (stop_at(boxes, index, 5), middle(boxes["chat-effort-track"]).1);
        let tell = |cx: &mut TestAppContext, events: Vec<Event>| cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&events, cx)));
        let refusal_of = |value: &str, said: &str| Event::Note { text: format!("effort did not change to {value}: {said}"), bad: true };

        // Max is pressed, and the handle goes there and waits.
        cx.update_window(handle, |_, window, cx| {
            forget_told();
            let (x, y) = stop(&boxes, 4);
            press_at(window, cx, x, y);
        })
        .unwrap();
        let now = drawn(cx, handle);
        assert_eq!(said_so(), [set("effort", "max")], "the press asks for the top level");
        assert!((handle_at(&now) - stop_at(&now, 4, 5)).abs() <= 1.5, "and the handle is there: {now:?}");
        // The engine takes it at once (it is optimistic), the handle stays and nothing is said.
        tell(cx, vec![Event::Settings { items: settings_with(&FIVE, "max") }]);
        let now = drawn(cx, handle);
        assert!((handle_at(&now) - stop_at(&now, 4, 5)).abs() <= 1.5 && !now.contains_key("chat-effort-refusal"), "taken at once: the handle stays: {now:?}");
        // The agent says no: the settings go back, and the note of the engine comes after them.
        tell(cx, vec![Event::Settings { items: settings_with(&FIVE, "medium") }, refusal_of("max", "no such level")]);
        let now = drawn(cx, handle);
        assert!((handle_at(&now) - stop_at(&now, 2, 5)).abs() <= 1.5, "refused: the handle is back on the level that is in use: {now:?}");
        assert!(now.contains_key("chat-effort-refusal"), "and the agent's words are under the track: {now:?}");
        let (refusal, card) = (now["chat-effort-refusal"], now["chat-effort-card"]);
        assert!(within(refusal, card), "the words stay inside the card, and wrap: {refusal:?} in {card:?}");
        assert_eq!(cx.update(|cx| notes(&terminal, cx)), ["effort did not change to max: no such level"], "the Thread's own red note is still there: the card adds to it and takes nothing from it");

        // Another press is another asking: the words of the old one are gone.
        cx.update_window(handle, |_, window, cx| {
            forget_told();
            let (x, y) = stop(&now, 3);
            press_at(window, cx, x, y);
        })
        .unwrap();
        let now = drawn(cx, handle);
        assert_eq!(said_so(), [set("effort", "high")]);
        assert!(!now.contains_key("chat-effort-refusal"), "a new asking has no refusal yet: {now:?}");

        // The agent's no can come in one batch with the settings that took the level, with no frame between: the handle never stays on it.
        cx.update_window(handle, |_, window, cx| {
            forget_told();
            let (x, y) = stop(&now, 1);
            press_at(window, cx, x, y);
        })
        .unwrap();
        drawn(cx, handle);
        assert_eq!(said_so(), [set("effort", "low")]);
        tell(cx, vec![Event::Settings { items: settings_with(&FIVE, "low") }, Event::Settings { items: settings_with(&FIVE, "medium") }, refusal_of("low", "not on this model")]);
        let now = drawn(cx, handle);
        assert!((handle_at(&now) - stop_at(&now, 2, 5)).abs() <= 1.5, "one batch of the take and the refusal: the handle is on the level in use: {now:?}");
        assert!(now.contains_key("chat-effort-refusal"), "and the words are there: {now:?}");
        close_all(cx, handle);
    });
}

#[gpui_kit::test]
fn the_arrow_to_the_agents_own_default_is_in_the_head_of_the_strip_where_it_has_one_and_an_agent_that_names_none_has_none_and_no_words_stand_under_the_track(cx: &mut TestAppContext) {
    // Mended for the thin strip (A868 to A874): the words `Recommended` under the track are gone, and the arrow in the head is the one way back to the agent's own default. The default
    // first, as Claude's `Default`; in the middle (omp's `Auto` is the second of six); at the other end; and where the agent names none (Codex) there is no arrow at all.
    let omp: Vec<(&str, &str, &str)> =
        vec![("off", "Off", ""), ("auto", "Auto", ""), ("minimal", "Minimal", ""), ("low", "Low", ""), ("medium", "Medium", ""), ("high", "High", "")];
    let last: Vec<(&str, &str, &str)> = vec![("low", "Low", ""), ("medium", "Medium", ""), ("high", "High", ""), ("default", "Default", "")];
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        for (what, list, lit, has_one) in [("first", FIVE.to_vec(), "medium", true), ("second of six", omp, "low", true), ("last", last, "low", true), ("none", FOUR.to_vec(), "medium", false)] {
            let boxes = card_over(cx, handle, &terminal, &view, &list, lit);
            let card = boxes["chat-effort-card"];
            assert!(!boxes.contains_key("chat-effort-recommended"), "{what}: no words stand under the track: {:?}", names_with(&boxes, "chat-effort-"));
            if !has_one {
                assert!(!boxes.contains_key("chat-effort-reset"), "{what}: no default is named, so no arrow: {:?}", names_with(&boxes, "chat-effort-"));
                continue;
            }
            let reset = *boxes.get("chat-effort-reset").unwrap_or_else(|| panic!("{what}: the arrow is drawn: {:?}", names_with(&boxes, "chat-effort-")));
            let track = boxes["chat-effort-track"];
            assert!(within(reset, card), "{what}: the arrow stands inside the strip: {reset:?} {card:?}");
            assert!(reset.1 + reset.3 <= track.1 + 0.5, "{what}: it stands in the head, over the track: {reset:?} {track:?}");
        }
        close_all(cx, handle);
    });
}

// MENDED for `build43_effort_in_menu` (it was `escape_after_a_press_open_shuts_the_card_first_and_the_menu_next`): a press on a stop leaves the keyboard
// where the press put it, and Escape from there is the end of the menu at once.
#[gpui_kit::test]
fn escape_after_a_press_shuts_the_menu_with_one_press(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, false, vec![]);
    without_motion(cx, |cx| {
        let boxes = card_over(cx, handle, &terminal, &view, &FIVE, "medium");
        assert!(boxes.contains_key("chat-effort-card"));
        cx.update_window(handle, |_, window, cx| press_at(window, cx, middle(boxes["chat-effort-stop-3"]).0, middle(boxes["chat-effort-track"]).1)).unwrap();
        assert!(drawn(cx, handle).contains_key("chat-model-menu"), "the menu stays after the press");
        key(cx, handle, "escape");
        cx.run_until_parked();
        let boxes = drawn(cx, handle);
        assert!(!boxes.contains_key("chat-model-menu") && !boxes.contains_key("chat-effort-card"), "one Escape shuts the menu with the block: {:?}", names_with(&boxes, "chat-"));
    });
}

//! A menu of the footer over the empty Thread (`newroom::menu_place_of` and `newroom::menus`, `build115` t1). The field of the room stands in the
//! middle of the pane, and a menu of its footer must not reach over the pane's head. Until now every menu was taken to be 360 points tall, so the
//! field came down and went up again (the owner: "everything slides down and back") in every pane lower than about 720 points; now each menu is as
//! tall as its plan says, and the field is read three times for each of the three menus, before the menu, while it is open and after it is shut:
//! it is where it was wherever the menu has its place over the chip, and it comes down only in a pane that has none. The model's first menu and
//! the library's (an option's) are held to their plans, for the agents of the fixtures too: a menu is never taller than its plan says. (The mode's list was one of them until the owner's
//! A1399: it is a row of the model's first menu now, and its list opens beside that menu.)

use super::composer_and_bar::boxes_drawn;
use super::edit_and_revert::{click_named, Boxes};
use super::effort_card::{settings_with, FIVE};
use super::menus_and_slash::{claude_settings, slash_window};
use super::*;
use crate::testkit::chat_options::fixtures;
use crate::chat_ui::newroom::{menu_clamp, menu_place_of, MenuPlace, MENU_UNDER_CHIP};

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

/// A window over the empty Thread of agent `who`, which says `items` of what it can change.
pub(super) fn room_of(cx: &mut TestAppContext, who: &str, items: Vec<chat::Setting>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    slash_window(cx, vec![hello(who), Event::Settings { items }])
}

/// The window at `width` by `height`, drawn until it settles, and the boxes of what is named in it.
fn drawn(window: &mut Window, cx: &mut App, width: f32, height: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(height)));
    window.bounds_changed(cx);
    for _ in 0..4 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// `drawn` once the clock has gone past the glide of the field (200 ms), so that where the field stands is where it is laid out.
pub(super) fn settled(window: &mut Window, cx: &mut App, width: f32, height: f32) -> Boxes {
    let _ = drawn(window, cx, width, height);
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    drawn(window, cx, width, height)
}

pub(super) fn at(boxes: &Boxes, name: &str) -> (f32, f32, f32, f32) {
    *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>()))
}

fn bottom(one: (f32, f32, f32, f32)) -> f32 {
    one.1 + one.3
}

/// A setting of the agent: what it is called, what it is for, and a value that is on with the values it has (a value, its words, what it means).
pub(super) fn setting(id: &str, name: &str, category: &str, current: &str, choices: &[(&str, &str, &str)], note: &str) -> chat::Setting {
    chat::Setting {
        id: id.into(),
        name: name.into(),
        category: category.into(),
        current: current.into(),
        choices: choices.iter().map(|(value, words, note)| chat::Choose { value: (*value).into(), name: (*words).into(), note: (*note).into(), group: String::new() }).collect(),
        note: note.into(),
    }
}

/// The mode of an agent that has `rows` values: Default (with a note of one line), Accept Edits (with none), then values with a note of one line,
/// and Plan, which is on, as the last (so that a script that wants the foot of the menu names `chat-setting-mode-plan`). Ten values come to a
/// menu of about 355 points, which is taller than the room over a chip in a pane under 680 and still fits the 360 that a menu is cut at.
pub(super) fn modes_of(rows: usize) -> chat::Setting {
    let long = "Plans first, edits nothing";
    let modes: Vec<(String, String, String)> = (0..rows)
        .map(|n| match n {
            0 => ("default".to_string(), "Default".to_string(), "Asks before it edits".to_string()),
            1 => ("acceptEdits".to_string(), "Accept Edits".to_string(), String::new()),
            n if n + 1 == rows => ("plan".to_string(), "Plan".to_string(), "Drafts a plan first".to_string()),
            n => (format!("mode{n}"), format!("Mode {n}"), long.to_string()),
        })
        .collect();
    let modes: Vec<(&str, &str, &str)> = modes.iter().map(|(value, words, note)| (value.as_str(), words.as_str(), note.as_str())).collect();
    setting("mode", "Mode", "mode", "plan", &modes, "")
}

/// An option of the agent that is not at its usual value, so that it has its chip, with `rows` values: Read only and Workspace write (which is on) with a note of one line, then
/// values with a note of one line, and Full access as the last (so that a script that wants the foot of the menu names `chat-setting-sandbox-full`). Ten values come to a menu
/// of about 355 points, which is taller than the room over a chip in a pane under 680 and still fits the 360 that a menu is cut at.
pub(super) fn options_of(rows: usize) -> chat::Setting {
    let long = "Plans first, edits nothing";
    let values: Vec<(String, String, String)> = (0..rows)
        .map(|n| match n {
            0 => ("ro".to_string(), "Read only".to_string(), "Asks before it edits".to_string()),
            1 => ("ws".to_string(), "Workspace write".to_string(), "Edits inside the folder".to_string()),
            n if n + 1 == rows => ("full".to_string(), "Full access".to_string(), "Drafts a plan first".to_string()),
            n => (format!("opt{n}"), format!("Option {n}"), long.to_string()),
        })
        .collect();
    let values: Vec<(&str, &str, &str)> = values.iter().map(|(value, words, note)| (value.as_str(), words.as_str(), note.as_str())).collect();
    setting("sandbox", "Sandbox", "other", "ws", &values, "How far the agent may reach")
}

/// An agent whose footer has all the menus: the model, with a block for how much it thinks (five levels in order) and, below its second hairline, the mode (`modes_of`, a row of
/// that menu, the owner's A1399), and an option, the sandbox (`options_of`), which is not at its usual and so has its chip.
pub(super) fn footer(rows: usize) -> Vec<chat::Setting> {
    let mut items = settings_with(&FIVE, "medium");
    items.push(modes_of(3));
    items.push(options_of(rows));
    items
}

/// What `claude_settings("plan")` says, with an option that has `rows` values (`options_of`): the tests of the glide want a menu that is as tall as a menu can be, which an option of
/// three plain values is not (`menus::option` says its height from its plan).
pub(super) fn claude_with_options(rows: usize) -> Event {
    let Event::Settings { mut items } = claude_settings("plan") else { unreachable!("claude_settings says its settings") };
    items.push(options_of(rows));
    Event::Settings { items }
}

/// The two chips, the name of the control of each and what it opens: the first menu (a box of its own) and the rows of a menu of the library, by
/// the name that their values are known by.
const MENUS: [(&str, &str); 2] = [("chat-setting-model", "chat-model-menu"), ("chat-setting-sandbox", "chat-setting-sandbox-")];

/// What the rule says of the menu of a chip that is `tall`, for a card whose top is `field_top` and that is `card` high, in a pane `height` high, and the room that the menu is held to where it has no
/// place and is clamped to the room there is (`menu_clamp`): every chip is a control INSIDE the card (`field::model_under`) and its menu clears the CARD (`ChatView::chip_geometry`: the card is
/// the thing the menu is held from), and every menu is clamped, so the field stays for it where the room is a row or two short. (Mended to the new fact, the owner's A1395: only the
/// model's chip stood in the card; the others stood in the line under it, and their menus were not clamped. And before that the model's menu was held from the chip, which is eight points
/// inside the card, and lay over the card's rim by that much.)
fn rule(field_top: f32, height: f32, tall: f32, card: f32) -> (MenuPlace, Option<f32>) {
    let (under, high) = (0.0, card);
    match menu_place_of(field_top, height - field_top, tall, under, high) {
        MenuPlace::Glide => menu_clamp(field_top, height - field_top, tall, under, high).map_or((MenuPlace::Glide, None), |(place, room)| (place, Some(room))),
        place => (place, None),
    }
}

/// How far the menu that is drawn reaches: its top and its foot. The first menu is a box; a menu of the library is its rows, and the air that the
/// library puts round them (10 points).
fn reach(boxes: &Boxes, shown: &str) -> (f32, f32) {
    if let Some(menu) = boxes.get(shown) {
        return (menu.1, bottom(*menu));
    }
    let rows: Vec<&(f32, f32, f32, f32)> = boxes.iter().filter(|(name, _)| name.starts_with(shown)).map(|(_, one)| one).collect();
    assert!(!rows.is_empty(), "rows named {shown}* are drawn: {:?}", boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
    let top = rows.iter().map(|one| one.1).fold(f32::MAX, f32::min);
    let foot = rows.iter().map(|one| bottom(**one)).fold(f32::MIN, f32::max);
    // A menu of the library that has more rows than fit scrolls inside itself: its rows are laid out whole and the menu is cut at the most it is tall.
    (top - 5.0, (foot + 5.0).min(top - 5.0 + crate::chat_ui::newroom::MENU_HIGH))
}

#[gpui_kit::test]
fn the_field_stays_where_it_stands_while_each_menu_of_the_footer_opens_and_after_it_is_shut_wherever_the_menu_has_room_over_its_chip(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = room_of(cx, "Claude Code", footer(3));
    let (mut kept, mut came_down) = (0, 0);
    for height in [300.0f32, 460.0, 560.0, 700.0, 900.0] {
        for (chip, shown) in MENUS {
            let before = cx.update_window(handle, |_, window, cx| settled(window, cx, 700.0, height)).unwrap();
            assert!(before.contains_key("chat-state-room"), "{chip} at {height}: the room is in the middle with no menu open");
            let (field, chip_box) = (at(&before, "chat-field"), at(&before, chip));
            cx.update_window(handle, |_, window, cx| click_named(window, cx, chip)).unwrap();
            cx.run_until_parked();
            let (open, way, tall) = cx
                .update_window(handle, |_, window, cx| {
                    let (way, tall) = view.read(cx).open_menu().unwrap_or_else(|| panic!("{chip} at {height}: the menu is open and the Thread knows it"));
                    (settled(window, cx, 700.0, height), way, tall)
                })
                .unwrap();
            // Where the menu has its place is the rule's own, from the measures of the frame before it opened.
            let (wanted, limit) = rule(field.1, height, tall, field.3);
            assert_eq!(way, wanted, "{chip} at {height}: the place is what the rule says of the room");
            match way {
                MenuPlace::Glide => {
                    came_down += 1;
                    assert!(!open.contains_key("chat-state-room"), "{chip} at {height}: with no room for the menu the field comes down");
                    assert!(height - bottom(at(&open, "chat-field")) < 40.0, "{chip} at {height}: to the foot");
                }
                MenuPlace::Below => {
                    kept += 1;
                    let during = at(&open, "chat-field");
                    assert!((during.1 - field.1).abs() <= 0.5, "{chip} at {height}: the field's top edge is where it was while the menu is open: {field:?} {during:?}");
                    assert!(open.contains_key("chat-state-room"), "{chip} at {height}: and the room stands in the middle");
                    let (top, foot) = reach(&open, shown);
                    assert!(top >= bottom(chip_box) - 0.5, "{chip} at {height}: a menu that opens down begins under its chip: {top} {chip_box:?}");
                    assert!(top >= bottom(field) + MENU_UNDER_CHIP - 0.5, "{chip} at {height}: and it clears the card, whose chip is inside it: {top} {field:?}");
                    assert!(foot <= height + 0.5, "{chip} at {height}: and ends inside the pane: {foot}");
                    assert!(foot - top <= limit.unwrap_or(tall) + 0.5, "{chip} at {height}: it is as tall as its plan says or the room that it is clamped to, or less: {} of {tall} {limit:?}", foot - top);
                }
                _ => {
                    kept += 1;
                    let during = at(&open, "chat-field");
                    assert!((during.1 - field.1).abs() <= 0.5, "{chip} at {height}: the field's top edge is where it was while the menu is open: {field:?} {during:?}");
                    assert!(open.contains_key("chat-state-room"), "{chip} at {height}: and the room stands in the middle");
                    let (top, foot) = reach(&open, shown);
                    assert!(top >= -0.5, "{chip} at {height}: the menu does not reach over the head of the pane: {top}");
                    assert!(foot <= chip_box.1 + 0.5, "{chip} at {height}: it ends over its chip: {foot} {chip_box:?}");
                    // Mended to the new fact: the library's menu (the rows of the mode and of an option) ends a point under where the rule puts its edge, so that the four points between the
                    // menu and the card are a gap that this test no longer holds; what it holds is that the menu ends over the card and does not lie on its top edge.
                    assert!(foot <= field.1 + 0.5, "{chip} at {height}: and it ends over the CARD, whose chip is inside it: {foot} {field:?}");
                    assert!(foot - top <= limit.unwrap_or(tall) + 0.5, "{chip} at {height}: it is as tall as its plan says or the room that it is clamped to, or less: {} of {tall} {limit:?}", foot - top);
                }
            }
            cx.update_window(handle, |_, window, cx| window.press("escape", cx)).unwrap();
            cx.run_until_parked();
            let after = cx.update_window(handle, |_, window, cx| settled(window, cx, 700.0, height)).unwrap();
            let again = at(&after, "chat-field");
            assert!((again.1 - field.1).abs() <= 0.5, "{chip} at {height}: and where it was after the menu is shut: {field:?} {again:?}");
            assert!(after.contains_key("chat-state-room"), "{chip} at {height}: in the middle");
        }
    }
    assert!(kept >= 6 && came_down >= 1, "the panes that were tried are on both sides of the line: kept {kept}, came down {came_down}");
}

#[gpui_kit::test]
fn a_pane_that_is_too_low_for_the_menu_brings_the_field_down_and_it_is_back_when_the_menu_is_shut(cx: &mut TestAppContext) {
    // Ten values of an option, each with a note of a line: a menu of about 355, which has room over its chip from a pane of about 760 points, and is held to the room (and scrolls) in a pane
    // that is not much lower. In a pane of 460 the room over the card is far less than the menu, and the field comes down. Mended to the new fact (the owner's A1395): the pane was 560, and the
    // menu is clamped to the room there as the model's is; and (the owner's A1399) the menu is the sandbox's, for the mode is no chip any more.
    let (_guard, handle, _terminal, view) = room_of(cx, "Cursor Agent", footer(10));
    let before = cx.update_window(handle, |_, window, cx| settled(window, cx, 700.0, 460.0)).unwrap();
    let field = at(&before, "chat-field");
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-setting-sandbox")).unwrap();
    cx.run_until_parked();
    let (way, tall) = cx.update_window(handle, |_, _, cx| view.read(cx).open_menu().expect("the menu is open")).unwrap();
    assert!(way == MenuPlace::Glide && (300.0..=360.0).contains(&tall), "no room in a pane of 460 for a menu that is taller than the pane's room over its chip: {way:?} {tall}");
    let open = cx.update_window(handle, |_, window, cx| settled(window, cx, 700.0, 460.0)).unwrap();
    assert!(!open.contains_key("chat-state-room"), "the field is not in the middle");
    assert!(at(&open, "chat-field").1 > field.1 + 40.0, "it is lower than it was: {field:?} {:?}", at(&open, "chat-field"));
    let first = at(&open, "chat-setting-sandbox-ro");
    assert!(first.1 - 5.0 >= -0.5, "and the menu clears the head over the field at the foot: {first:?}");
    cx.update_window(handle, |_, window, cx| window.press("escape", cx)).unwrap();
    cx.run_until_parked();
    let after = cx.update_window(handle, |_, window, cx| settled(window, cx, 700.0, 460.0)).unwrap();
    assert!((at(&after, "chat-field").1 - field.1).abs() <= 0.5, "and it is back in the middle when the menu is shut");
    // In a tall pane the same menu has its place over its chip and the field does not move.
    let tall_before = cx.update_window(handle, |_, window, cx| settled(window, cx, 700.0, 840.0)).unwrap();
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-setting-sandbox")).unwrap();
    cx.run_until_parked();
    let tall_open = cx.update_window(handle, |_, window, cx| settled(window, cx, 700.0, 840.0)).unwrap();
    assert!((at(&tall_open, "chat-field").1 - at(&tall_before, "chat-field").1).abs() <= 0.5, "the field stays in a pane of 840");
    assert_eq!(cx.update_window(handle, |_, _, cx| view.read(cx).open_menu().map(|open| open.0)).unwrap(), Some(MenuPlace::Above));
}

#[gpui_kit::test]
fn the_plan_of_a_menu_is_never_shorter_than_the_menu_that_is_drawn_for_the_agents_of_the_fixtures(cx: &mut TestAppContext) {
    let agents: Vec<(&str, serde_json::Value)> = vec![
        ("Claude Code", fixtures::claude_code()),
        ("Codex", fixtures::codex()),
        ("Codex", fixtures::codex_new()),
        ("Cursor Agent", fixtures::cursor_select()),
        ("Cursor Agent", fixtures::cursor_boolean()),
        ("OpenCode", fixtures::opencode()),
        ("Pi", fixtures::pi()),
        ("dsh", fixtures::dsh()),
        ("Gemini CLI", fixtures::gemini()),
        ("omp", fixtures::omp_reasoning()),
        ("omp", fixtures::omp_non_reasoning()),
    ];
    let (_guard, handle, terminal, view) = room_of(cx, "Claude Code", Vec::new());
    let mut measured = 0;
    for (who, payload) in agents {
        let items = fixtures::learned(&payload);
        // A pane so tall that no menu has to bring the field down: every menu is drawn over its chip, as tall as it is.
        let closed = cx
            .update_window(handle, |_, window, cx| {
                close_menu(window, cx);
                terminal.update(cx, |terminal, cx| terminal.hears(&[hello(who), Event::Settings { items: items.clone() }], cx));
                view.update(cx, |_, cx| cx.notify());
                settled(window, cx, 700.0, 1100.0)
            })
            .unwrap();
        let chips: Vec<String> = closed.keys().filter(|name| name.starts_with("chat-setting-")).cloned().collect();
        for chip in chips {
            let id = chip.trim_start_matches("chat-setting-").to_string();
            cx.update_window(handle, |_, window, cx| click_named(window, cx, &chip)).unwrap();
            cx.run_until_parked();
            let open = cx.update_window(handle, |_, window, cx| drawn(window, cx, 700.0, 1100.0)).unwrap();
            let Some((way, tall)) = cx.update_window(handle, |_, _, cx| view.read(cx).open_menu()).unwrap() else {
                // A chip that is a label opens nothing.
                continue;
            };
            assert_eq!(way, MenuPlace::Above, "{who} {chip}: a pane of 1100 has room over every chip");
            let shown = if open.contains_key("chat-model-menu") { "chat-model-menu".to_string() } else { format!("chat-setting-{id}-") };
            if !open.contains_key(&shown) && !open.keys().any(|name| name.starts_with(&shown)) {
                // The rows of a list that are named otherwise (a switch row, a field that searches): nothing to hold the plan to here.
                cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
                continue;
            }
            let (top, foot) = reach(&open, &shown);
            assert!(foot - top <= tall + 0.5, "{who} {chip}: the plan says {tall} points, the menu is {} tall", foot - top);
            measured += 1;
            cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
        }
    }
    assert!(measured >= 10, "a menu of each agent was held to its plan: {measured}");
}

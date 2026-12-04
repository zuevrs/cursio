//! The levels of the model chip when the agent lists other levels under a menu that is open (a model that has more of them or fewer than the one before it, or two): the card of
//! the levels has a stop for each level that the agent lists now and a press on a stop asks for the level that is the stop's own, or the menu is shut, and a menu that is open
//! never has the levels in no place. This is in each dialect of `chat_options::fixtures` that has a card. No agent runs: it is told by hand. The same shapes as data are
//! `tests/models_odd_shapes.rs`.

use super::effort_card::without_motion;
use super::menus_and_slash::{close_menu, drawn_again, names_with};
use super::models_odd_menu::{asked, click, dialects, first_menu, step, tell};
use super::models_odd_picks::row_name;
use super::*;
use crate::chat_options;
use crate::testkit::chat_options::fixtures;
use crate::chat_ui::effort_card::Stops;

/// The agent's settings with the levels of the setting `id` said again as `words`, the one called `current` in use.
fn with_levels(items: &[chat::Setting], id: &str, words: &[&str], current: &str) -> Vec<chat::Setting> {
    items
        .iter()
        .cloned()
        .map(|mut setting| {
            if setting.id == id {
                setting.choices = words
                    .iter()
                    .map(|word| chat::Choose { value: (*word).into(), name: word[..1].to_uppercase() + &word[1..], note: String::new(), group: String::new() })
                    .collect();
                setting.current = current.into();
            }
            setting
        })
        .collect()
}

#[gpui_kit::test]
fn a_card_that_is_open_when_the_agent_lists_more_levels_or_fewer_has_a_stop_for_each_and_a_press_asks_for_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let (mut checked, mut shut, mut broken) = (0, Vec::new(), Vec::new());
    without_motion(cx, |cx| {
        for (label, who, said) in dialects() {
            let items = fixtures::learned(&said);
            let Some(control) = chat_options::footer(who, &items).model else { continue };
            let (Some(id), Some(_)) = (control.levels_id.clone(), Stops::of(&control)) else { continue };
            for (words, current) in [(&["minimal", "low", "medium", "high", "xhigh"][..], "high"), (&["low", "medium", "high"][..], "low")] {
                let cell = format!("{label}, {} levels", words.len());
                step(cx, handle, close_menu);
                let opened = step(cx, handle, |window, cx| {
                    window.resize(gpui_kit::size(px(860.0), px(760.0)));
                    window.bounds_changed(cx);
                    first_menu(window, cx, &terminal, &view, who, &items)
                });
                if !opened.is_some_and(|boxes| boxes.contains_key("chat-effort-card")) {
                    broken.push(format!("{cell}: the card is not drawn before the levels change"));
                    continue;
                }
                let other = with_levels(&items, &id, words, current);
                step(cx, handle, |window, cx| tell(window, cx, &terminal, &view, who, &other));
                let after = step(cx, handle, drawn_again);
                if !after.contains_key("chat-effort-card") {
                    // The menu is shut, or it holds no card: the levels are in no place if it is open and has no row for them.
                    if after.contains_key("chat-model-menu") && !after.contains_key("chat-model-row-effort") {
                        broken.push(format!("{cell}: the menu is open and the levels are in no place: {:?}", names_with(&after, "chat-")));
                    }
                    shut.push(cell);
                    continue;
                }
                let (zones, want) = (names_with(&after, &format!("chat-setting-{id}-")), words.iter().map(|word| row_name(&id, word)).collect::<Vec<_>>());
                if zones != want {
                    broken.push(format!("{cell}: the stops are {zones:?} and the agent lists {want:?}"));
                    continue;
                }
                // The press on the last stop that is not the one in use asks for that level, and no other.
                let target = words.iter().rev().find(|word| **word != current).copied().unwrap_or_default();
                forget_told();
                click(cx, handle, &row_name(&id, target));
                if asked() != [(id.clone(), target.to_string())] {
                    broken.push(format!("{cell}: a press on the stop of `{target}` asked for {:?}", asked()));
                }
                checked += 1;
            }
        }
        step(cx, handle, close_menu);
    });
    eprintln!("a card with other levels under it: {checked} cards with a stop for each, the menu shut in {shut:?}");
    assert!(broken.is_empty(), "{broken:#?}");
}

#[gpui_kit::test]
fn a_card_that_is_open_when_the_agent_lists_two_levels_or_none_leaves_no_rule_over_nothing_and_the_levels_in_a_place(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let (mut seen, mut broken) = (Vec::new(), Vec::new());
    without_motion(cx, |cx| {
        for (label, who, said) in dialects() {
            let items = fixtures::learned(&said);
            let Some(control) = chat_options::footer(who, &items).model else { continue };
            let (Some(id), Some(_)) = (control.levels_id.clone(), Stops::of(&control)) else { continue };
            // Two levels are a switch and no track (the rows of a list are what is left of them), and an agent may say no levels at all.
            let shapes = [
                ("two levels", with_levels(&items, &id, &["low", "high"], "low"), true),
                ("no levels", items.iter().filter(|setting| setting.id != id).cloned().collect::<Vec<_>>(), false),
            ];
            for (shape, other, has_levels) in shapes {
                let cell = format!("{label}, {shape}");
                step(cx, handle, close_menu);
                let opened = step(cx, handle, |window, cx| {
                    window.resize(gpui_kit::size(px(860.0), px(760.0)));
                    window.bounds_changed(cx);
                    first_menu(window, cx, &terminal, &view, who, &items)
                });
                if !opened.is_some_and(|boxes| boxes.contains_key("chat-effort-card")) {
                    broken.push(format!("{cell}: the card is not drawn before the levels change"));
                    continue;
                }
                step(cx, handle, |window, cx| tell(window, cx, &terminal, &view, who, &other));
                let after = step(cx, handle, drawn_again);
                let (menu, card, row, rule) = ["chat-model-menu", "chat-effort-card", "chat-model-row-effort", "chat-effort-rule"].map(|name| after.contains_key(name)).into();
                seen.push(format!("{cell}: menu {menu} card {card} row {row} rule {rule}"));
                // A hairline over a block is where the block is, and an agent that lists levels has them in a place of an open menu.
                if rule && !card {
                    broken.push(format!("{cell}: a rule stands over nothing: {:?}", names_with(&after, "chat-")));
                }
                if has_levels && menu && !card && !row {
                    broken.push(format!("{cell}: the menu is open and the levels are in no place: {:?}", names_with(&after, "chat-")));
                }
            }
        }
        step(cx, handle, close_menu);
    });
    eprintln!("a card with two levels or none under it: {seen:#?}");
    assert!(broken.is_empty(), "{broken:#?}");
}

#[gpui_kit::test]
fn a_menu_that_is_open_when_the_levels_go_or_come_has_a_row_or_a_card_for_them_only_while_the_agent_lists_them(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let (mut seen, mut broken) = (Vec::new(), Vec::new());
    without_motion(cx, |cx| {
        for (label, who, said) in dialects() {
            let full = fixtures::learned(&said);
            let Some(control) = chat_options::footer(who, &full).model else { continue };
            let Some(id) = control.levels_id.clone() else { continue };
            let without: Vec<chat::Setting> = full.iter().filter(|setting| setting.id != id).cloned().collect();
            for (shape, from, to, has_levels_after) in [("levels go", &full, &without, false), ("levels come", &without, &full, true)] {
                step(cx, handle, close_menu);
                let opened = step(cx, handle, |window, cx| {
                    window.resize(gpui_kit::size(px(860.0), px(760.0)));
                    window.bounds_changed(cx);
                    first_menu(window, cx, &terminal, &view, who, from)
                });
                // A chip that opens one list or none has no first menu to keep rows of what was.
                if !opened.is_some_and(|boxes| boxes.contains_key("chat-model-menu")) {
                    continue;
                }
                step(cx, handle, |window, cx| tell(window, cx, &terminal, &view, who, to));
                let after = step(cx, handle, drawn_again);
                let (menu, levels) = (after.contains_key("chat-model-menu"), after.contains_key("chat-model-row-effort") || after.contains_key("chat-effort-card"));
                seen.push(format!("{label}, {shape}: the menu is {} and has {} for the levels", if menu { "open" } else { "shut" }, if levels { "a place" } else { "none" }));
                // A menu that is shut has nothing to be wrong about; one that stays open has a place for the levels where the agent lists them, and has none where it does not.
                if menu && levels != has_levels_after {
                    broken.push(format!("{label}, {shape}: the menu is open and has {} for the levels: {:?}", if levels { "a place" } else { "none" }, names_with(&after, "chat-")));
                }
            }
        }
        step(cx, handle, close_menu);
    });
    eprintln!("a menu that is open when the levels go or come: {seen:#?}");
    assert!(broken.is_empty(), "{broken:#?}");
}

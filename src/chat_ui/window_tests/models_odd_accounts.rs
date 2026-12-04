//! The list of models that is open in the first menu of each dialect of `chat_options::fixtures` that has one (a short list, and one of sixty models with the field to search in)
//! when the agent says another account's models under it: no row of the old account is left to be pressed, the keys choose only what the agent lists now, and the next list that a
//! hand opens is the new account's. No agent runs: it is told by hand. omp's row of the models opens its own window and no list, so omp has none of these. One agent's own
//! shapes (the row of tabs, a list that is the whole menu) are in `models_odd_menu.rs`.

use super::menus_and_slash::{close_menu, menu_boxes, names_with, open_part};
use super::models_odd_menu::{asked, chip_at, click, dialects, first_menu, key, listed, model_id, seen, shut, step, tell, with_sixty};
use super::*;
use crate::chat_options;
use crate::testkit::chat_options::fixtures;

/// The agent's settings with the models of another account in the place of its own: two of them, `beta-0` and `beta-1`, the first in use.
fn another_account(items: &[chat::Setting]) -> Vec<chat::Setting> {
    items
        .iter()
        .cloned()
        .map(|mut setting| {
            if setting.id == "model" || setting.category == "model" {
                setting.choices = (0..2).map(|at| chat::Choose { value: format!("beta-{at}"), name: format!("Beta model {at}"), note: String::new(), group: String::new() }).collect();
                setting.current = "beta-0".into();
            }
            setting
        })
        .collect()
}

/// What was asked of the agent since `forget_told` that `items` do not list, as `setting=value`.
fn unlisted(items: &[chat::Setting]) -> Vec<String> {
    let listed = listed(items);
    asked().into_iter().filter(|(_, value)| !listed.contains(value)).map(|(id, value)| format!("{id}={value}")).collect()
}

/// The dialects that have a list of models in the menu, each with a short list and with sixty models.
fn lists() -> Vec<(String, &'static str, Vec<chat::Setting>)> {
    let mut out = Vec::new();
    for (label, who, said) in dialects().into_iter().filter(|(_, who, _)| *who != "omp") {
        out.push((format!("{label}, a short list"), who, fixtures::learned(&said)));
        out.push((format!("{label}, sixty models"), who, with_sixty(fixtures::learned(&said))));
    }
    out
}

#[gpui_kit::test]
fn a_list_of_models_that_is_open_when_the_account_is_switched_has_no_row_of_the_old_account_and_the_next_list_is_the_new_one_in_every_dialect(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let (mut opened, mut broken) = (0, Vec::new());
    for (case, who, items) in lists() {
        let (id, other) = (model_id(who, &items), another_account(&items));
        let rows = |boxes: &Boxes| names_with(boxes, &format!("chat-setting-{id}-"));
        let before = menu_boxes(cx, handle, &terminal, &view, who, &items, chip_at(who, &items));
        if rows(&before).is_empty() {
            broken.push(format!("{case}: no list of models is drawn: {:?}", names_with(&before, "chat-")));
            shut(cx, handle);
            continue;
        }
        opened += 1;
        // The account is switched under the list that is open, and a press on a row that is left of it asks for a model that the new account lists.
        step(cx, handle, |window, cx| tell(window, cx, &terminal, &view, who, &other));
        let after = seen(cx, handle);
        let left: Vec<String> = rows(&after).into_iter().filter(|name| !name.ends_with("-beta-0") && !name.ends_with("-beta-1")).collect();
        if !left.is_empty() {
            broken.push(format!("{case}: rows of the old account are left in the list: {left:?}"));
        }
        forget_told();
        if let Some(last) = rows(&after).last() {
            click(cx, handle, last);
        }
        let bad = unlisted(&other);
        if !bad.is_empty() {
            broken.push(format!("{case}: a press asked for what the new account does not list: {bad:?}"));
        }
        shut(cx, handle);
        // The next list that a hand opens is the new account's.
        let next = menu_boxes(cx, handle, &terminal, &view, who, &other, chip_at(who, &other));
        if rows(&next) != [format!("chat-setting-{id}-beta-0"), format!("chat-setting-{id}-beta-1")] {
            broken.push(format!("{case}: the next list is not the new account's: {:?}", rows(&next)));
        }
        shut(cx, handle);
    }
    assert!(broken.is_empty(), "{broken:#?}");
    assert!(opened >= 16, "lists were opened ({opened})");
}

#[gpui_kit::test]
fn a_menu_that_is_open_while_the_models_load_is_shut_or_has_a_row_for_them_when_they_come_and_the_same_list_twice_changes_nothing_in_every_dialect(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let (mut outcomes, mut broken) = (Vec::new(), Vec::new());
    for (label, who, said) in dialects() {
        let loaded = fixtures::learned(&said);
        let loading: Vec<chat::Setting> = loaded.iter().filter(|setting| setting.id != "model" && setting.category != "model").cloned().collect();
        let has_models = chat_options::footer(who, &loaded).model.is_some_and(|control| !control.rows.is_empty());
        // The agent has said what it has so far and not its models: the chip is pressed, and what opens (a menu, a list of levels, nothing) is open while they come.
        step(cx, handle, close_menu);
        let opened = step(cx, handle, |window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(760.0)));
            window.bounds_changed(cx);
            first_menu(window, cx, &terminal, &view, who, &loading)
        });
        let before = opened.map(|boxes| boxes.contains_key("chat-model-menu"));
        step(cx, handle, |window, cx| tell(window, cx, &terminal, &view, who, &loaded));
        let once = seen(cx, handle);
        step(cx, handle, |window, cx| tell(window, cx, &terminal, &view, who, &loaded));
        let twice = seen(cx, handle);
        if names_with(&once, "chat-") != names_with(&twice, "chat-") {
            broken.push(format!("{label}: the same list twice changed what is drawn: {:?} then {:?}", names_with(&once, "chat-"), names_with(&twice, "chat-")));
        }
        let (menu, row) = (twice.contains_key("chat-model-menu"), twice.contains_key("chat-model-row-model"));
        outcomes.push(format!("{label}: a menu before {before:?}, a menu after {menu}, a row for the models {row}"));
        // A menu that is still open has a row for the models that came, and a press on the last of them asks for a model that the agent lists.
        if menu && has_models && !row {
            broken.push(format!("{label}: the menu is open, the models came and it has no row for them: {:?}", names_with(&twice, "chat-")));
        }
        forget_told();
        if menu && row && who != "omp" {
            let boxes = step(cx, handle, |window, cx| open_part(window, cx, "model"));
            let id = model_id(who, &loaded);
            if let Some(last) = names_with(&boxes, &format!("chat-setting-{id}-")).last() {
                click(cx, handle, last);
            }
        }
        let bad = unlisted(&loaded);
        if !bad.is_empty() {
            broken.push(format!("{label}: a press asked for what the agent does not list: {bad:?}"));
        }
        shut(cx, handle);
    }
    eprintln!("the models came while a menu was open: {outcomes:#?}");
    assert!(broken.is_empty(), "{broken:#?}");
}

#[gpui_kit::test]
fn the_keys_in_a_list_of_models_that_is_open_when_the_account_is_switched_choose_only_what_the_new_account_lists_in_every_dialect(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let (mut opened, mut broken) = (0, Vec::new());
    for (case, who, items) in lists() {
        let (id, other) = (model_id(who, &items), another_account(&items));
        let before = menu_boxes(cx, handle, &terminal, &view, who, &items, chip_at(who, &items));
        if names_with(&before, &format!("chat-setting-{id}-")).is_empty() {
            broken.push(format!("{case}: no list of models is drawn: {:?}", names_with(&before, "chat-")));
            shut(cx, handle);
            continue;
        }
        opened += 1;
        // A word is typed where there is a field, the account is switched, and the keys go on: down to a row and Return.
        if before.contains_key("chat-model-search") {
            step(cx, handle, |window, cx| view.update(cx, |view, cx| view.type_text("model", window, cx)));
        }
        step(cx, handle, |window, cx| tell(window, cx, &terminal, &view, who, &other));
        forget_told();
        for name in ["down", "down", "enter"] {
            key(cx, handle, name);
        }
        let bad = unlisted(&other);
        if !bad.is_empty() {
            broken.push(format!("{case}: the keys asked for what the new account does not list: {bad:?}"));
        }
        // Escape shuts what is left open, a list first and then the menu: three presses at most.
        shut(cx, handle);
        let after = seen(cx, handle);
        if after.contains_key("chat-model-menu") || !names_with(&after, &format!("chat-setting-{id}-")).is_empty() {
            broken.push(format!("{case}: Escape leaves something open: {:?}", names_with(&after, "chat-")));
        }
    }
    assert!(broken.is_empty(), "{broken:#?}");
    assert!(opened >= 16, "lists were opened ({opened})");
}

#[gpui_kit::test]
fn a_list_of_models_that_is_open_stays_open_when_the_agent_says_its_models_again_or_another_of_them_in_use_in_every_dialect(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let (mut opened, mut broken) = (0, Vec::new());
    for (case, who, items) in lists() {
        let id = model_id(who, &items);
        let rows = |boxes: &Boxes| names_with(boxes, &format!("chat-setting-{id}-"));
        let before = menu_boxes(cx, handle, &terminal, &view, who, &items, chip_at(who, &items));
        if rows(&before).is_empty() {
            broken.push(format!("{case}: no list of models is drawn: {:?}", names_with(&before, "chat-")));
            shut(cx, handle);
            continue;
        }
        opened += 1;
        // The same models said again change nothing of the list, and neither does another of them said to be in use.
        step(cx, handle, |window, cx| tell(window, cx, &terminal, &view, who, &items));
        let again = seen(cx, handle);
        if rows(&again) != rows(&before) {
            broken.push(format!("{case}: the same models said again changed the list: {} rows, then {}", rows(&before).len(), rows(&again).len()));
        }
        let mut moved = items.clone();
        for setting in moved.iter_mut().filter(|setting| setting.id == id) {
            if let Some(last) = setting.choices.last() {
                setting.current = last.value.clone();
            }
        }
        step(cx, handle, |window, cx| tell(window, cx, &terminal, &view, who, &moved));
        if rows(&seen(cx, handle)).is_empty() {
            broken.push(format!("{case}: the list shut when another of the models was said to be in use"));
        }
        shut(cx, handle);
    }
    assert!(broken.is_empty(), "{broken:#?}");
    assert!(opened >= 16, "lists were opened ({opened})");
}

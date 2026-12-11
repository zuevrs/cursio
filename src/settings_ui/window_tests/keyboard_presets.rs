//! The presets of the Keyboard page (k4 of `build83_keys_layer`): a choice only looks, what would change is said before anything is written, Apply is
//! one pick and Cancel none, Back to Cursio puts the whole table back, the keys that already are a preset are not offered again, a search finds the
//! presets by the name of a terminal, and the choices and the lines of what changes fit in a window of 410 points.

use super::keyboard_page::{given, open, touch};
use super::welcome_settings::narrow;
use super::*;
use crate::config::KeysConfig;
use crate::keymap::presets::{self, KITTY};

/// The text of a config file that has a preset applied to the table's own keys, the way the window writes it.
fn applied(preset: &'static presets::Preset) -> String {
    let plan = presets::plan(preset, &KeysConfig::default());
    crate::config_edit::apply("", &Pick::Keys(plan.rows).changes()).expect("the rows are written")
}

#[gpui_kit::test]
fn the_page_has_a_choice_of_presets_and_looking_at_one_writes_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // The choice stands behind `More`.
    let boxes = drawn_to(cx, handle, &view, "key-preset-cursio");
    for preset in presets::ALL {
        assert!(boxes.has(&format!("key-preset-{}", preset.id)), "{} is a choice", preset.name);
    }
    assert!(!boxes.has("key-preset-apply") && !boxes.has("key-preset-cancel"), "nothing is looked at yet");
    assert!(!said(cx, &view).contains("looking at"), "{}", said(cx, &view));
    touch(cx, handle, &view, "key-preset-kitty");
    let plan = presets::plan(&KITTY, &KeysConfig::default());
    let said_now = said(cx, &view);
    assert!(said_now.contains(&format!("keys: looking at kitty: {}", plan.summary())), "{said_now}");
    assert!(plan.summary().starts_with("12 commands change; "), "{}", plan.summary());
    let boxes = drawn(cx, handle);
    assert!(boxes.has("key-preset-summary") && boxes.has("key-preset-apply") && boxes.has("key-preset-cancel"), "what changes, and the two buttons");
    assert!(picked.borrow().is_empty(), "a look is not a write");
    // Another choice looks at that one instead.
    touch(cx, handle, &view, "key-preset-ghostty");
    assert!(said(cx, &view).contains("keys: looking at ghostty: "), "{}", said(cx, &view));
    assert!(!said(cx, &view).contains("looking at kitty"), "one look at a time");
}

#[gpui_kit::test]
fn apply_writes_the_keys_of_the_plan_as_one_pick_and_the_look_ends(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "key-preset-kitty");
    touch(cx, handle, &view, "key-preset-apply");
    let plan = presets::plan(&KITTY, &KeysConfig::default());
    assert_eq!(*picked.borrow(), [Pick::Keys(plan.rows.clone())], "the rows of the plan, whole, in one pick");
    assert!(!said(cx, &view).contains("looking at"), "{}", said(cx, &view));
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("key-preset-apply") && !boxes.has("key-preset-cancel"), "the look is over");
}

#[gpui_kit::test]
fn cancel_writes_nothing_and_ends_the_look(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // Mended to the new fact (b3527): kitty, which has something to apply, in place of Ghostty, which has not.
    touch(cx, handle, &view, "key-preset-kitty");
    touch(cx, handle, &view, "key-preset-cancel");
    assert!(picked.borrow().is_empty());
    assert!(!said(cx, &view).contains("looking at"), "{}", said(cx, &view));
    assert!(!drawn(cx, handle).has("key-preset-apply"));
}

#[gpui_kit::test]
fn back_to_cursio_takes_the_whole_table_out_in_one_pick(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &given("[keys]\nnew-tab = [\"cmd-shift-x\"]\nquit = []\n"));
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "key-preset-cursio");
    let said_now = said(cx, &view);
    assert!(said_now.contains("keys: looking at cursio: 2 commands go back to the keys Cursio gives"), "{said_now}");
    touch(cx, handle, &view, "key-preset-apply");
    assert_eq!(*picked.borrow(), [Pick::KeysRestore]);
}

#[gpui_kit::test]
fn the_keys_that_already_are_a_preset_are_not_looked_at_again(cx: &mut TestAppContext) {
    // Mended to the new fact (b3527): applying Ghostty writes nothing now, so the keys of kitty stand for the keys of a preset.
    let (_guard, handle, view) = open(cx, &given(&applied(&KITTY)));
    touch(cx, handle, &view, "key-preset-kitty");
    assert!(!said(cx, &view).contains("looking at"), "{}", said(cx, &view));
    assert!(!drawn(cx, handle).has("key-preset-apply"), "there is nothing to apply");
}

#[gpui_kit::test]
fn cursios_own_keys_are_the_default_and_choosing_them_looks_at_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    touch(cx, handle, &view, "key-preset-cursio");
    assert!(!said(cx, &view).contains("looking at"), "{}", said(cx, &view));
    assert!(!drawn(cx, handle).has("key-preset-apply"));
}

#[gpui_kit::test]
fn a_preset_that_adds_nothing_to_your_own_keys_is_said_and_has_no_apply(cx: &mut TestAppContext) {
    // Every key of kitty's is there, and one command is the person's own: the keys are no preset's, and kitty has nothing to add.
    let text = format!("{}quit = []\n", applied(&KITTY));
    let (_guard, handle, view) = open(cx, &given(&text));
    touch(cx, handle, &view, "key-preset-kitty");
    let said_now = said(cx, &view);
    assert!(said_now.contains("keys: looking at kitty: No command changes; "), "{said_now}");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("key-preset-cancel") && !boxes.has("key-preset-apply"), "only a way out");
}

#[gpui_kit::test]
fn a_preset_is_added_to_the_keys_a_person_changed_and_takes_none_away(cx: &mut TestAppContext) {
    let now = given("[keys]\nnew-tab = [\"cmd-shift-x\"]\n");
    let (_guard, handle, view) = open(cx, &now);
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "key-preset-kitty");
    touch(cx, handle, &view, "key-preset-apply");
    let plan = presets::plan(&KITTY, &now.keys);
    assert_eq!(*picked.borrow(), [Pick::Keys(plan.rows.clone())]);
    let new_tab = plan.rows.iter().find(|(id, _)| *id == "new-tab").and_then(|(_, list)| list.clone()).expect("New tab is written");
    assert_eq!(new_tab, ["cmd-shift-x", "cmd-t", "ctrl-shift-t"].map(String::from), "the key it had stays first, and the keys of kitty follow");
}

#[gpui_kit::test]
fn the_choices_and_the_lines_of_a_look_fit_in_a_window_of_410_points(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    touch(cx, handle, &view, "key-preset-kitty");
    let boxes = narrow(cx, handle, 410.0, 900.0);
    let body = boxes.at("settings-body");
    for name in ["key-preset-cursio", "key-preset-ghostty", "key-preset-kitty"] {
        let spot = boxes.at(name);
        assert!(spot.x >= body.x - 0.5 && spot.x + spot.w <= body.x + body.w + 0.5, "{name} is inside the body: {spot:?} in {body:?}");
    }
    for name in ["key-preset-summary", "key-preset-apply", "key-preset-cancel"] {
        let spot = boxes.at(name);
        assert!(spot.x >= body.x - 0.5 && spot.x + spot.w <= body.x + body.w + 0.5, "{name} is inside the body: {spot:?} in {body:?}");
        assert!(spot.h >= 20.0, "{name} has room: {spot:?}");
    }
    for name in ["key-preset-apply", "key-preset-cancel"] {
        let spot = boxes.at(name);
        assert!(spot.h >= 24.0 && spot.w >= 24.0, "{name} has room for a finger: {spot:?}");
    }
}

#[gpui_kit::test]
fn a_search_finds_the_presets_by_the_name_of_a_terminal(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    for query in ["ghostty", "kitty", "preset"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            });
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(hits.iter().any(|(page, title, _)| *page == Page::Shortcuts && *title == "Preset"), "{query:?} finds the presets: {hits:?}");
    }
}

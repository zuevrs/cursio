//! The laws of the keys over the keymap itself, the component library's own keys left out. In one context a chord is one action's, on every layout with its twins bound beside the keys
//! of the window; every action that the window binds to a chord is a row of the table (which the Keyboard page lists) or a key of a text field; and on the four Cyrillic layouts of the
//! study (`keymap/cyrillic_fixtures_tests.rs`), as on the nine of `layout_keys_tests`, every command has a press that runs it where it is bound. The laws that need no window are in
//! `keymap/key_laws_tests.rs`.

use super::layout_keys::install;
use super::layout_keys_tests::{bound, commands, some_press_runs};
use crate::keymap::cyrillic_fixtures_tests::four;
use crate::keymap::layout_fixtures_tests::nine;
use crate::keymap::table;
use gpui_kit::{Action, TestAppContext};

/// The chords that two actions share in one context, each as `chord -> action and action in "context"`, among the window's own bindings that the keymap holds now. A key that frees a key of the
/// library and one that keeps a key from running anything are no command, and a chord that is bound twice to the same action is one.
fn shared_chords(cx: &mut TestAppContext, library: usize) -> Vec<String> {
    cx.update(|cx| {
        let held: Vec<gpui_kit::KeyBinding> = cx.key_bindings().borrow().bindings().skip(library).cloned().collect();
        let mut seen: Vec<(String, String, Box<dyn Action>)> = Vec::new();
        let mut shared = Vec::new();
        for binding in &held {
            let action = binding.action();
            if action.as_any().is::<gpui_kit::Unbind>() || action.as_any().is::<gpui_kit::NoAction>() {
                continue;
            }
            let [stroke] = binding.keystrokes() else { continue };
            let chord = stroke.inner().unparse(crate::testkit::keys::MAC);
            let context = binding.predicate().map(|predicate| predicate.to_string()).unwrap_or_default();
            match seen.iter().find(|(there, at, _)| *there == context && *at == chord) {
                Some((_, _, other)) if !other.partial_eq(action) => shared.push(format!("{chord} -> {} and {} in {context:?}", other.name(), action.name())),
                Some(_) => {}
                None => seen.push((context, chord, action.boxed_clone())),
            }
        }
        shared
    })
}

#[gpui_kit::test]
fn no_two_actions_share_a_chord_in_one_context_with_or_without_the_twins_of_any_layout(cx: &mut TestAppContext) {
    let library = bound(cx);
    assert_eq!(shared_chords(cx, library), Vec::<String>::new(), "the keys of the window as they are bound");
    // A twin never takes a chord that another binding of the context has: on each layout the keymap is still one action to a chord.
    for (who, layout) in nine().into_iter().chain(four()) {
        cx.update(|cx| install(cx, library, Some(&layout)));
        assert_eq!(shared_chords(cx, library), Vec::<String>::new(), "{who}: with the twins of the layout");
    }
}

#[gpui_kit::test]
fn every_action_that_the_window_binds_to_a_chord_is_a_row_of_the_table_or_a_key_of_a_field(cx: &mut TestAppContext) {
    let library = bound(cx);
    // The rows are what the Keyboard page lists, the palette runs and a person can give other keys; the fields' are fixed, as a text field's keys are. The key of the
    // remark sheet is outside the table on purpose, and only a trial window has it (`remark_ui::bindings`).
    let known: Vec<Box<dyn Action>> = table::all()
        .iter()
        .map(|row| row.action())
        .chain(super::field_keys_as(false).iter().map(|binding| binding.action().boxed_clone()))
        .chain([Box::new(crate::actions::OpenRemark) as Box<dyn Action>])
        .collect();
    let mut loose = Vec::new();
    for (chord, action, context) in commands(cx, library) {
        if !known.iter().any(|row| row.partial_eq(action.as_ref())) {
            loose.push(format!("{} -> {} in {context:?}", chord.unparse(), action.name()));
        }
    }
    assert!(loose.is_empty(), "a key that no row of the table and no text field has:\n{}", loose.join("\n"));
}

/// The check of one of the four layouts, as `layout_keys_tests` makes it for the nine: with the twins of the layout bound, every command of the window has a press that runs it where it is
/// bound. Each of the four reads its chords from the same Command row as the Russian layout, which has no command without a key, and so has none of them.
fn every_command_has_a_key_on(who: &str, cx: &mut TestAppContext) {
    let library = bound(cx);
    let layout = four().into_iter().find(|(name, _)| *name == who).unwrap_or_else(|| panic!("no layout {who}")).1;
    cx.update(|cx| install(cx, library, Some(&layout)));
    let mut stranded = Vec::new();
    for (chord, action, context) in commands(cx, library) {
        if !some_press_runs(cx, &layout, &chord, action.as_ref(), &context) {
            stranded.push(format!("{} -> {} in {context:?}", chord.unparse(), action.name()));
        }
    }
    assert_eq!(stranded, Vec::<String>::new(), "{who}: no key runs these");
}

#[gpui_kit::test]
fn every_command_has_a_key_on_the_bulgarian_keyboard(cx: &mut TestAppContext) {
    every_command_has_a_key_on("Bulgarian", cx);
}

#[gpui_kit::test]
fn every_command_has_a_key_on_the_bulgarian_phonetic_keyboard(cx: &mut TestAppContext) {
    every_command_has_a_key_on("Bulgarian Phonetic", cx);
}

#[gpui_kit::test]
fn every_command_has_a_key_on_the_macedonian_keyboard(cx: &mut TestAppContext) {
    every_command_has_a_key_on("Macedonian", cx);
}

#[gpui_kit::test]
fn every_command_has_a_key_on_the_serbian_keyboard(cx: &mut TestAppContext) {
    every_command_has_a_key_on("Serbian", cx);
}

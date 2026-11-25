//! The keymap of a window while its keys are edited (k3 of `build83_keys_layer`): which command a press runs now (`edit::taken_by`, what the page asks
//! before it gives a key to a command), and the keys bound again when the file says other keys (`rebind_keys`) with the component library's own keys
//! left where they are, the menus and the hints following at once.

use super::layout_keys::{self, install};
use super::layout_keys_tests::{bound, held, layout, runs};
use super::*;
use crate::config::KeysConfig;
use crate::keymap::chord::Chord;
use crate::keymap::edit;
use crate::keymap::table::row_of;
use gpui_kit::{Keystroke, TestAppContext};

fn press(text: &str) -> Keystroke {
    crate::testkit::keys::parse(text).unwrap_or_else(|error| panic!("{text}: {error}"))
}

fn given(rows: &[(&str, &[&str])]) -> KeysConfig {
    KeysConfig { rows: rows.iter().map(|(id, words)| (id.to_string(), words.iter().map(|word| word.to_string()).collect())).collect(), ..KeysConfig::default() }
}

/// The id of the command that `taken_by` finds for a press, when it is asked for the command `id`.
fn taken(cx: &mut TestAppContext, id: &str, text: &str) -> Option<&'static str> {
    cx.update(|cx| edit::taken_by(cx, row_of(id).expect("a command of the table"), &press(text)).map(|row| row.id))
}

fn runs_id(cx: &mut TestAppContext, text: &str, context: &str) -> Option<&'static str> {
    let found = runs(cx, &press(text), context)?;
    crate::keymap::table::ROWS.iter().find(|row| (row.make)().partial_eq(found.as_ref())).map(|row| row.id)
}

#[gpui_kit::test]
fn a_press_belongs_to_the_command_that_the_keymap_runs_for_it_and_the_commands_own_key_is_its_own(cx: &mut TestAppContext) {
    bound(cx);
    assert_eq!(taken(cx, "split-right", "cmd-t"), Some("new-tab"), "the key of New tab is not free for Split right");
    assert_eq!(taken(cx, "new-tab", "cmd-t"), None, "a command's own key is no conflict");
    assert_eq!(taken(cx, "find", "cmd-w"), Some("close-pane"));
    assert_eq!(taken(cx, "new-tab", "cmd-shift-x"), None, "a key that nothing has");
    // The terminal's own use of a key shadows a command of the window that is given it: the window's command would never run in a pane.
    assert_eq!(taken(cx, "find", "cmd-k"), Some("clear-screen"));
    // And the keys of the palette in a Thread: the Thread has cmd-k for the palette, which is where a command of the window is heard too.
    assert_eq!(taken(cx, "clear-screen", "cmd-k"), None);
}

#[gpui_kit::test]
fn a_press_that_a_twin_runs_on_another_keyboard_is_met_as_well(cx: &mut TestAppContext) {
    let library = bound(cx);
    let french = layout("French AZERTY");
    cx.update(|cx| install(cx, library, Some(&french)));
    let chord = Chord::parse("cmd-shift-]").unwrap();
    let twin = french.twin_of(&chord).expect("a French keyboard types no `]` under Command: the chord has a twin");
    assert_eq!(taken(cx, "find", &twin.unparse()), Some("next-tab"), "the press that stands for Next tab on that keyboard is Next tab's");
}

#[gpui_kit::test]
fn the_keys_are_bound_again_as_the_file_says_and_the_librarys_own_stay(cx: &mut TestAppContext) {
    let library = bound(cx);
    cx.update(|cx| layout_keys::follow(cx, library));
    let before = held(cx);
    let library_before: Vec<String> = cx.update(|cx| cx.key_bindings().borrow().bindings().take(library).map(|binding| binding.action().name().to_string()).collect());
    assert_eq!(runs_id(cx, "cmd-t", "Workspace"), Some("new-tab"));

    cx.update(|cx| rebind_keys(cx, &given(&[("new-tab", &["cmd-shift-x"]), ("split-down", &[])])));
    assert_eq!(runs_id(cx, "cmd-shift-x", "Workspace"), Some("new-tab"), "the new key runs it");
    assert_eq!(runs_id(cx, "cmd-t", "Workspace"), None, "the old one does not");
    assert_eq!(runs_id(cx, "cmd-shift-d", "Workspace"), None, "a command with no key has none");
    assert_eq!(runs_id(cx, "cmd-d", "Workspace"), Some("split-right"), "the others are as they were");
    let library_after: Vec<String> = cx.update(|cx| cx.key_bindings().borrow().bindings().take(library).map(|binding| binding.action().name().to_string()).collect());
    assert_eq!(library_after, library_before, "the component library's keys are where they were");

    // The hints that the palette and the menus say follow the same file.
    assert_eq!(crate::keymap::live::hint("new-tab"), Some("\u{21e7}\u{2318}X"));
    assert_eq!(crate::keymap::live::hint("split-down"), None);

    cx.update(|cx| rebind_keys(cx, &KeysConfig::default()));
    assert_eq!(runs_id(cx, "cmd-t", "Workspace"), Some("new-tab"), "back as Cursio gives it");
    assert_eq!(runs_id(cx, "cmd-shift-x", "Workspace"), None);
    assert_eq!(held(cx), before, "the keymap is not longer for having been changed twice");
    assert_eq!(crate::keymap::live::hint("new-tab"), Some("\u{2318}T"));
}

#[gpui_kit::test]
fn a_command_given_the_key_of_another_wins_where_it_is_bound_later_and_the_twins_follow(cx: &mut TestAppContext) {
    let library = bound(cx);
    cx.update(|cx| layout_keys::follow(cx, library));
    // Both have cmd-t now: the page would have asked, but a hand in the file may do it, and the keymap must still be one that answers.
    cx.update(|cx| rebind_keys(cx, &given(&[("split-right", &["cmd-t"])])));
    let found = runs_id(cx, "cmd-t", "Workspace");
    assert!(matches!(found, Some("new-tab" | "split-right")), "{found:?}");
    let lines = edit::problems(&given(&[("split-right", &["cmd-t"])]));
    assert!(lines.iter().any(|line| line.contains("both have")), "{lines:?}");
}

#[gpui_kit::test]
fn a_key_that_two_commands_have_in_two_places_is_named_by_the_order_of_the_commands_and_not_of_the_places(cx: &mut TestAppContext) {
    bound(cx);
    // Command-L is Quote the selection's in the bar of a Thread and Add to prompt's in a change that is looked at, and neither can be changed. The table lists the two commands in that order, and the
    // places in an order that the keys of another command move (Select all has keys in a change too), so what the page names must follow the commands.
    assert_eq!(taken(cx, "new-tab", "cmd-l"), Some("quote-selection"));
    let held: Vec<&str> = cx.update(|cx| edit::holders(cx, row_of("new-tab").expect("a command of the table"), &press("cmd-l")).iter().map(|row| row.id).collect());
    assert_eq!(held, ["quote-selection", "add-to-prompt"], "both hold it, each once, in the table's order of commands");
}

#[gpui_kit::test]
fn a_command_that_cannot_be_changed_is_named_before_one_that_can_because_a_replace_would_not_free_the_key(cx: &mut TestAppContext) {
    let library = bound(cx);
    cx.update(|cx| layout_keys::follow(cx, library));
    // Split right is given Command-L by a hand in the file: it has the key in the whole window, where the two commands that cannot be changed have it in their places.
    cx.update(|cx| rebind_keys(cx, &given(&[("split-right", &["cmd-l"])])));
    let held: Vec<&str> = cx.update(|cx| edit::holders(cx, row_of("new-tab").expect("a command of the table"), &press("cmd-l")).iter().map(|row| row.id).collect());
    assert!(held.contains(&"split-right") && held.contains(&"quote-selection"), "{held:?}");
    assert_eq!(taken(cx, "new-tab", "cmd-l"), Some("quote-selection"), "the page offers a Replace for the one it names, so that one must be the one a Replace cannot move");
}

//! The key of `Insert recent path...` (`build186`, l2). The command has a row in the table of keys so that a person can change its key on the Keyboard page
//! or through `Change keybinding...`. The row had no chord at first; it has Control-Command-I now (a chord with Command in it costs a program in a pane nothing), and
//! a person's own chord, or none, replaces it.

use super::bindings::bindings;
use super::edit::clashes;
use super::live::{remember, shown};
use super::table::{Group, row_of};
use crate::config::KeysConfig;

fn own(rows: &[(&str, &[&str])]) -> KeysConfig {
    KeysConfig { rows: rows.iter().map(|(id, chords)| (id.to_string(), chords.iter().map(|chord| chord.to_string()).collect())).collect(), ..KeysConfig::default() }
}

/// The bindings of the action of the command, as `chord TAB action TAB context` lines. The kit's loader reads the app's key mapper and its host,
/// so it needs an app.
fn lines_of_the_action(cx: &gpui_kit::TestAppContext, keys: &KeysConfig) -> Vec<String> {
    cx.update(|cx| bindings(keys, cx))
        .iter()
        .filter(|binding| binding.action().name() == "cursio::InsertRecentPath")
        .map(|binding| {
            let chord = binding.keystrokes().iter().map(|stroke| stroke.inner().unparse(crate::testkit::keys::MAC)).collect::<Vec<_>>().join(" ");
            format!("{chord}\t{}\t{}", binding.action().name(), binding.predicate().map(|predicate| predicate.to_string()).unwrap_or_default())
        })
        .collect()
}

#[test]
fn the_row_is_a_place_for_a_key_in_the_workspace_with_control_command_i_and_a_person_can_change_it() {
    let row = row_of("insert-recent-path").expect("the command has a row: a key is something a person gives it");
    assert_eq!(row.words, "Insert recent path", "the palette's words for the command, without the dots of its chevron");
    assert!(row.group == Group::GoTo, "it is listed with the lists that the keys open");
    assert!(row.rebindable, "the Keyboard page lets a person give it a key");
    assert!(!row.quiet, "as the other lists, its key is heard with the palette open and takes the palette's place");
    let places: Vec<(&str, &[&str])> = row.binds.iter().map(|bind| (bind.context, bind.chords)).collect();
    assert_eq!(places, [("Workspace", &["ctrl-cmd-i"][..])], "mended to the new fact: it had a place and no chord, and has Control-Command-I");
    assert_eq!(row.default_chords(), ["ctrl-cmd-i"]);
}

#[gpui_kit::test]
fn the_keymap_that_cursio_gives_binds_control_command_i_to_it_and_clashes_with_nothing(cx: &mut gpui_kit::TestAppContext) {
    assert_eq!(lines_of_the_action(cx, &KeysConfig::default()), ["ctrl-cmd-i\tcursio::InsertRecentPath\tWorkspace".to_string()], "mended to the new fact: it had no default key");
    let pairs: Vec<String> = clashes(&KeysConfig::default())
        .into_iter()
        .filter(|(first, second, _)| first.id == "insert-recent-path" || second.id == "insert-recent-path")
        .map(|(first, second, chord)| format!("{} and {} on {chord:?}", first.id, second.id))
        .collect();
    assert!(pairs.is_empty(), "{pairs:?}");
}

#[gpui_kit::test]
fn a_chord_that_a_person_gives_is_bound_for_the_workspace_and_stays_heard_with_the_palette_open(cx: &mut gpui_kit::TestAppContext) {
    let keys = own(&[("insert-recent-path", &["alt-cmd-j"])]);
    assert_eq!(lines_of_the_action(cx, &keys), ["alt-cmd-j\tcursio::InsertRecentPath\tWorkspace".to_string()]);
    let quiet = cx
        .update(|cx| bindings(&keys, cx))
        .iter()
        .filter(|binding| binding.keystrokes().iter().map(|stroke| stroke.inner().unparse(crate::testkit::keys::MAC)).collect::<Vec<_>>() == ["alt-cmd-j"])
        .any(|binding| binding.action().name() == "zed::NoAction");
    assert!(!quiet, "no quiet line for the palette: the key opens this list in the place of the one that is open");
}

#[test]
fn the_hint_is_the_default_key_until_one_is_given_and_follows_the_file_after() {
    remember(&KeysConfig::default());
    assert_eq!(shown("insert-recent-path"), "\u{2303}\u{2318}I", "mended to the new fact: the palette's row said none before the row had a chord");
    remember(&own(&[("insert-recent-path", &["cmd-alt-j"])]));
    assert_eq!(shown("insert-recent-path"), "\u{2325}\u{2318}J", "the key a person gave, as a Mac writes it");
    remember(&own(&[("insert-recent-path", &[])]));
    assert_eq!(shown("insert-recent-path"), "", "a person may take the key off");
    remember(&KeysConfig::default());
}

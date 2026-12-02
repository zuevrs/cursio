//! The key of the head's switch between a Thread and the agent's own screen (`build133` t5). The button can be hidden now (the calm set hides it, and
//! the owner's pictures 02 and 03 showed it alone at the far right of an empty head), so the switch has its other doors first: this key, the line of
//! the palette and the line of the `...` menu. It is one row of the table with one chord in the Workspace context, a chord that nothing else has, and
//! the hint that the button's tip, the palette and the menu say is read from the same table, so a person who changes the key sees the change in all
//! three.

use super::bindings::bindings;
use super::edit::clashes;
use super::live::{remember, shown};
use super::table::{Group, ROWS, row_of};
use crate::config::KeysConfig;

fn own(rows: &[(&str, &[&str])]) -> KeysConfig {
    KeysConfig { rows: rows.iter().map(|(id, chords)| (id.to_string(), chords.iter().map(|chord| chord.to_string()).collect())).collect(), ..KeysConfig::default() }
}

#[test]
fn control_command_t_is_switch_thread_and_terminal_a_row_that_a_person_can_change() {
    let row = row_of("switch-form").expect("the switch is a row of the table: its key is one of its three doors");
    assert_eq!(row.words, "Switch Thread and Terminal", "the one name of the act, which the Customize View line and the palette's line use too");
    assert!(row.group == Group::Panes, "it is listed with the keys that act on the pane in front");
    assert!(row.rebindable, "a person can give it another key on the Keyboard page");
    let places: Vec<(&str, &[&str])> = row.binds.iter().map(|bind| (bind.context, bind.chords)).collect();
    assert_eq!(places, [("Workspace", &["ctrl-cmd-t"][..])], "one chord, in the context that every pane of the window has");
}

#[test]
fn no_other_row_has_the_chord_and_it_clashes_with_nothing_in_a_default_file() {
    let rows: Vec<&str> = ROWS.iter().filter(|row| row.default_chords().contains(&"ctrl-cmd-t")).map(|row| row.id).collect();
    assert_eq!(rows, ["switch-form"], "no second row has the chord (`⌥⌘T` is New Terminal and `⌃⌘P` Pop out pane: this is the third of the letters)");
    let pairs: Vec<String> = clashes(&KeysConfig::default())
        .into_iter()
        .filter(|(first, second, _)| first.id == "switch-form" || second.id == "switch-form")
        .map(|(first, second, chord)| format!("{} and {} on {chord:?}", first.id, second.id))
        .collect();
    assert!(pairs.is_empty(), "the key clashes with another: {pairs:?}");
}

// Mended to the new fact in b4778 (no key of the window acts behind an open menu): the chord has a quiet line behind a menu as it has one behind the palette, so the list is three and not two.
#[gpui_kit::test]
fn the_chord_is_bound_for_the_workspace_with_a_quiet_line_in_the_palette_and_behind_a_menu_and_for_nothing_else(cx: &mut gpui_kit::TestAppContext) {
    let mut places: Vec<(String, String)> = cx
        .update(|cx| bindings(&KeysConfig::default(), cx))
        .iter()
        .filter(|binding| binding.keystrokes().iter().map(|stroke| stroke.inner().unparse(crate::testkit::keys::MAC)).collect::<Vec<_>>() == ["ctrl-cmd-t"])
        .map(|binding| (binding.action().name().to_string(), binding.predicate().map(|predicate| predicate.to_string()).unwrap_or_default()))
        .collect();
    places.sort();
    assert_eq!(
        places,
        [
            ("cursio::SwitchForm".to_string(), "Workspace".to_string()),
            ("zed::NoAction".to_string(), "Palette".to_string()),
            ("zed::NoAction".to_string(), "PopupMenu".to_string()),
        ],
        "the act in the window, and the quiet lines that keep the palette's own list and an open menu from changing the pane behind them"
    );
}

#[test]
fn the_hint_is_the_key_as_a_mac_writes_it_and_follows_a_file_that_changes_or_takes_it_away() {
    remember(&KeysConfig::default());
    assert_eq!(shown("switch-form"), "\u{2303}\u{2318}T", "what the button's tip, the palette's line and the menu's line say");
    remember(&own(&[("switch-form", &["cmd-alt-j"])]));
    assert_eq!(shown("switch-form"), "\u{2325}\u{2318}J", "a key a person gave is the one shown");
    remember(&own(&[("switch-form", &[])]));
    assert_eq!(shown("switch-form"), "", "a person who took the key away has none shown: the sentence that names it names the palette's line then");
    remember(&KeysConfig::default());
}

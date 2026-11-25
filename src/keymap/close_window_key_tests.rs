//! The keys of `Close window` (b3536) and `Close tab` (b3822). Rex Beta's `client.window.close` and Cursor's `closeWindow` are on Shift-Command-W, so the window has that key; Close tab has Option-Command-W, which
//! is the key that Ghostty has for it. The window's key works wherever the keyboard is, as Minimize's does, and the Keyboard page lets a person change both.

use super::bindings::bindings;
use super::edit::clashes;
use super::table::{Group, row_of};
use crate::config::KeysConfig;
use crate::palette::Command;

#[test]
fn close_window_is_a_row_that_works_anywhere_on_shift_command_w_and_the_page_may_change_it() {
    let row = row_of("close-window").expect("the window has a row of its own among the keys");
    assert_eq!(Command::CloseWindow.key_id(), Some("close-window"), "the palette's row reads its key from this one");
    assert!(row.group == Group::App, "it is listed with Minimize and the full screen, the commands of the window itself");
    assert!(row.rebindable, "the Keyboard page lets a person change the key");
    let places: Vec<(&str, &[&str])> = row.binds.iter().map(|bind| (bind.context, bind.chords)).collect();
    assert_eq!(places, [("", &["cmd-shift-w"][..])], "one chord, heard wherever the keyboard is");
    assert_eq!(row.default_chords(), ["cmd-shift-w"]);
}

#[test]
fn close_tab_is_on_option_command_w_alone_and_the_page_may_change_it() {
    let row = row_of("close-tab").expect("Close tab has its row");
    assert_eq!(Command::CloseTab.key_id(), Some("close-tab"), "the palette's row reads its key from this one");
    assert!(row.rebindable, "the Keyboard page lets a person change the key");
    let places: Vec<(&str, &[&str])> = row.binds.iter().map(|bind| (bind.context, bind.chords)).collect();
    assert_eq!(places, [("Workspace", &["alt-cmd-w"][..])], "one chord, heard in the window's own keys");
    assert_eq!(row.default_chords(), ["alt-cmd-w"], "Shift-Command-W is the window's");
}

#[gpui_kit::test]
fn the_keymap_that_cursio_gives_binds_shift_command_w_to_the_window_and_option_command_w_to_the_tab_and_clashes_with_nothing(cx: &mut gpui_kit::TestAppContext) {
    let all = cx.update(|cx| bindings(&KeysConfig::default(), cx));
    let lines_of = |action: &str| -> Vec<String> {
        all.iter()
            .filter(|binding| binding.action().name() == action)
            .map(|binding| {
                let chord = binding.keystrokes().iter().map(|stroke| stroke.inner().unparse(crate::testkit::keys::MAC)).collect::<Vec<_>>().join(" ");
                format!("{chord}\t{}", binding.predicate().map(|predicate| predicate.to_string()).unwrap_or_default())
            })
            .collect()
    };
    assert_eq!(lines_of("cursio::CloseWindow"), ["cmd-shift-w\t".to_string()], "one binding, in no context: the whole window hears it");
    assert_eq!(lines_of("cursio::CloseTab"), ["alt-cmd-w\tWorkspace".to_string()], "one binding, in the window's own context");
    let pairs: Vec<String> = clashes(&KeysConfig::default())
        .into_iter()
        .filter(|(first, second, _)| ["close-window", "close-tab"].iter().any(|id| first.id == *id || second.id == *id))
        .map(|(first, second, chord)| format!("{} and {} on {chord:?}", first.id, second.id))
        .collect();
    assert!(pairs.is_empty(), "{pairs:?}");
}

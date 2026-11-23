//! The key of `Close window` (b3536). Rex Beta's `client.window.close` and Cursor's `closeWindow` are on Shift-Command-W, which is Close tab's here, so the window
//! has Control-Command-W: a chord with Command in it costs a program in a pane nothing, and `⌃⌘F` (the full screen) and `⌃⌘T` (the switch) are its neighbours.
//! It works wherever the keyboard is, as Minimize does, and the Keyboard page lets a person change it.

use super::bindings::bindings;
use super::edit::clashes;
use super::table::{Group, row_of};
use crate::config::KeysConfig;
use crate::palette::Command;

#[test]
fn close_window_is_a_row_that_works_anywhere_on_control_command_w_and_the_page_may_change_it() {
    let row = row_of("close-window").expect("the window has a row of its own among the keys");
    assert_eq!(Command::CloseWindow.key_id(), Some("close-window"), "the palette's row reads its key from this one");
    assert!(row.group == Group::App, "it is listed with Minimize and the full screen, the commands of the window itself");
    assert!(row.rebindable, "the Keyboard page lets a person change the key");
    let places: Vec<(&str, &[&str])> = row.binds.iter().map(|bind| (bind.context, bind.chords)).collect();
    assert_eq!(places, [("", &["ctrl-cmd-w"][..])], "one chord, heard wherever the keyboard is");
    assert_eq!(row.default_chords(), ["ctrl-cmd-w"]);
    // Close tab keeps both of its chords: the window did not take Shift-Command-W.
    assert_eq!(row_of("close-tab").expect("Close tab has its row").default_chords(), ["cmd-shift-w", "alt-cmd-w"]);
}

#[gpui_kit::test]
fn the_keymap_that_cursio_gives_binds_control_command_w_to_it_and_clashes_with_nothing(cx: &mut gpui_kit::TestAppContext) {
    let lines: Vec<String> = cx
        .update(|cx| bindings(&KeysConfig::default(), cx))
        .iter()
        .filter(|binding| binding.action().name() == "cursio::CloseWindow")
        .map(|binding| {
            let chord = binding.keystrokes().iter().map(|stroke| stroke.inner().unparse(crate::testkit::keys::MAC)).collect::<Vec<_>>().join(" ");
            format!("{chord}\t{}", binding.predicate().map(|predicate| predicate.to_string()).unwrap_or_default())
        })
        .collect();
    assert_eq!(lines, ["ctrl-cmd-w\t".to_string()], "one binding, in no context: the whole window hears it");
    let pairs: Vec<String> = clashes(&KeysConfig::default())
        .into_iter()
        .filter(|(first, second, _)| first.id == "close-window" || second.id == "close-window")
        .map(|(first, second, chord)| format!("{} and {} on {chord:?}", first.id, second.id))
        .collect();
    assert!(pairs.is_empty(), "{pairs:?}");
}

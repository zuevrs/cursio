//! The keys that change the window are quiet behind an open menu as they are behind the palette (b4778): the model's menu with its levels of effort and the library's drop-down (the mode's chip and every
//! other chip of the foot line) have the keyboard while they are open, and a chord of the window that reached it changed the tabs and the panes behind a menu that a person was choosing in. The window
//! test of what each key does is `workspace::menu_keys_window_tests`; this reads the lines of the keymap that make it so.

use super::bindings::bindings;
use super::table::MENUS_ARE_QUIET_IN;
use crate::config::KeysConfig;
use gpui_kit::TestAppContext;

/// The chords of the lines that bind no action in `context`, as GPUI writes them, sorted.
fn quiet_in(cx: &mut TestAppContext, keys: &KeysConfig, context: &str) -> Vec<String> {
    let mut chords: Vec<String> = cx
        .update(|cx| bindings(keys, cx))
        .iter()
        .filter(|binding| binding.action().name() == "zed::NoAction" && binding.predicate().map(|predicate| predicate.to_string()).as_deref() == Some(context))
        .map(|binding| binding.keystrokes().iter().map(|stroke| stroke.inner().unparse(crate::testkit::keys::MAC)).collect::<Vec<_>>().join(" "))
        .collect();
    chords.sort();
    chords
}

#[gpui_kit::test]
fn a_menu_is_quiet_for_the_chords_that_the_palette_is_quiet_for_and_leaves_tab_and_its_own_keys_alone(cx: &mut TestAppContext) {
    let keys = KeysConfig::default();
    // Tab and Shift-Tab are the palette's own rule (`TAB_STAYS_IN`), not a quiet row's: a menu keeps them for itself.
    let palette: Vec<String> = quiet_in(cx, &keys, "Palette").into_iter().filter(|chord| chord != "tab" && chord != "shift-tab").collect();
    assert!(palette.len() > 90, "the palette is quiet for the keys of the window: {}", palette.len());
    for context in MENUS_ARE_QUIET_IN {
        let menu = quiet_in(cx, &keys, context);
        assert_eq!(menu, palette, "{context} is quiet for every chord that the palette is quiet for, and for no other");
        // The keys that a menu uses itself (the library binds the arrows, Return and Escape in it) and the ones that are typed in it are never made quiet.
        for own in ["enter", "escape", "up", "down", "left", "right", "tab", "shift-tab", "space", "home", "end", "pageup", "pagedown"] {
            assert!(!menu.iter().any(|chord| chord == own), "{own} is the menu's, and a quiet line for it would take it away: {context}");
        }
        // The five keys that act on the window as a whole are among them.
        for chord in ["cmd-shift-]", "cmd-shift-[", "cmd-w", "cmd-1", "ctrl-cmd-t"] {
            assert!(menu.iter().any(|quiet| quiet == chord), "{chord} is quiet behind {context}");
        }
    }
}

#[gpui_kit::test]
fn a_row_that_is_not_quiet_behind_the_palette_is_not_quiet_behind_a_menu_either(cx: &mut TestAppContext) {
    // New Thread's keys are not quiet behind the palette (the row says so: it starts a Thread from wherever the keyboard is), and the same rows give a menu no line.
    let menu = quiet_in(cx, &KeysConfig::default(), "PopupMenu");
    for chord in ["cmd-n", "alt-cmd-n"] {
        assert!(!menu.iter().any(|quiet| quiet == chord), "{chord} is not a quiet row's");
    }
}

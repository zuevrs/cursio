//! The moved keys of the digits (b314, `fix93_tern_faults` t5): `cmd-1` to `cmd-9` on a keyboard that types another character for the digit
//! under Command. A French keyboard is not at hand, so the table that GPUI keeps for the layout in use (Apple's moved shortcuts,
//! `PlatformKeyboardMapper::get_key_equivalents`) is given to the code as a function, the way `layout_keys::rebind` reads it from the app, and the
//! French row of `layout_keys_tests` is the keyboard: what each key types with Shift and without it.

use super::layout_keys::{bind, follow, moved};
use super::layout_keys_tests::{FRENCH, TURKISH, delivered, french, tab_selected};
use super::*;
use gpui_kit::{KeyContext, Keystroke, TestAppContext};

/// How many bindings the window's keymap holds.
fn held(cx: &mut TestAppContext) -> usize {
    cx.update(|cx| cx.key_bindings().borrow().bindings().count())
}

/// The tab that the press selects with the palette open over the window: the keys belong to the palette then, and none selects a tab.
fn tab_selected_over_the_palette(cx: &mut TestAppContext, press: &Keystroke) -> Option<usize> {
    cx.update(|cx| {
        let (mut window, mut palette) = (KeyContext::default(), KeyContext::default());
        window.add("Workspace");
        palette.add("Palette");
        let keymap = cx.key_bindings();
        let (found, _) = keymap.borrow().bindings_for_input(std::slice::from_ref(press), &[window, palette]);
        found.iter().find_map(|binding| binding.action().as_any().downcast_ref::<SelectTab>().map(|select| select.0))
    })
}

#[test]
fn a_digit_moves_where_the_layout_types_it_under_command_and_stays_where_it_is_typed_as_itself() {
    let keys: Vec<(String, usize)> = moved(french, "cmd");
    let written: Vec<&str> = keys.iter().map(|(keys, _)| keys.as_str()).collect();
    assert_eq!(written, ["cmd-&", "cmd-\u{e9}", "cmd-\"", "cmd-'", "cmd-(", "cmd-\u{a7}", "cmd-\u{e8}", "cmd-!", "cmd-\u{e7}"]);
    assert_eq!(keys.iter().map(|(_, tab)| *tab).collect::<Vec<_>>(), (0..9).collect::<Vec<_>>(), "each moved key is its digit's tab");
    // The keys that the window has read swapped back (`swap_ctrl_cmd`) are Control's.
    assert_eq!(moved(french, "ctrl")[0].0, "ctrl-&");
    // A layout with no table, and one that types the digit, move nothing; and a digit that goes to another digit is a number row, not a moved shortcut.
    assert!(moved(|_| None, "cmd").is_empty());
    assert!(moved(Some, "cmd").is_empty());
    assert!(moved(|digit| char::from_digit(digit.to_digit(10).unwrap() % 9 + 1, 10), "cmd").is_empty());
    // A layout that moves only some of them moves those.
    assert_eq!(moved(|digit| (digit == '3').then_some('\u{b0}'), "cmd"), [("cmd-\u{b0}".to_string(), 2)]);
}

#[gpui_kit::test]
fn on_french_the_key_of_each_digit_selects_its_tab_with_shift_and_without_it_and_the_palette_keeps_the_keys(cx: &mut TestAppContext) {
    cx.update(bind_keys);
    cx.update(|cx| bind(cx, moved(french, "cmd")));
    for (index, keys) in FRENCH.iter().enumerate() {
        assert_eq!(tab_selected(cx, &delivered(*keys, false)), Some(index), "Command and {}", keys.0);
        assert_eq!(tab_selected(cx, &delivered(*keys, true)), Some(index), "Command, Shift and {}", keys.0);
        // With the palette open neither the moved key nor the digit changes the tab behind it.
        assert_eq!(tab_selected_over_the_palette(cx, &delivered(*keys, false)), None, "the palette is open: Command and {}", keys.0);
        assert_eq!(tab_selected_over_the_palette(cx, &delivered(*keys, true)), None, "the palette is open: Command, Shift and {}", keys.0);
    }
}

#[gpui_kit::test]
fn the_moved_keys_follow_the_layout_and_the_keymap_does_not_grow_with_each_change(cx: &mut TestAppContext) {
    cx.update(bind_keys);
    let base = held(cx);
    cx.update(|cx| bind(cx, moved(french, "cmd")));
    let with_french = held(cx);
    assert_eq!(with_french, base + 18, "a binding for the tab and one for the palette, for each of the nine");
    // The person changes the keyboard to one that types the digits: the moved keys are gone and the keymap is what it was.
    cx.update(|cx| bind(cx, moved(|_| None, "cmd")));
    assert_eq!(held(cx), base);
    for keys in FRENCH {
        assert_eq!(tab_selected(cx, &delivered(keys, false)), None, "the layout types the digits now: Command and {}", keys.0);
    }
    for (index, keys) in TURKISH.iter().enumerate() {
        assert_eq!(tab_selected(cx, &delivered(*keys, false)), Some(index), "Command and {}", keys.0);
    }
    // And back, as often as it is asked.
    for _ in 0..3 {
        cx.update(|cx| bind(cx, moved(french, "cmd")));
        assert_eq!(held(cx), with_french);
    }
    assert_eq!(tab_selected(cx, &delivered(FRENCH[4], false)), Some(4));
}

#[gpui_kit::test]
fn the_window_binds_nothing_more_where_the_platform_has_no_table(cx: &mut TestAppContext) {
    // GPUI's test platform has no table (`DummyKeyboardMapper`): the moved keys are none, and the keymap is as `bind_keys` left it. What `follow`
    // asks again when the system says the layout is another is the same table, through the same `bind`, which the test above drives by hand.
    cx.update(bind_keys);
    let base = held(cx);
    cx.update(follow);
    assert_eq!(held(cx), base);
    for (index, keys) in TURKISH.iter().enumerate() {
        assert_eq!(tab_selected(cx, &delivered(*keys, false)), Some(index), "Command and {}", keys.0);
    }
}

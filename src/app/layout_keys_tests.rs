//! Which of the window's own keys fire on a keyboard that is not the US one, for the keys that have a digit in them: `cmd-1` to `cmd-9`, which
//! select a tab. They have no item in a menu (`SelectTab` is bound in `bind_keys` and nowhere else), so what the system does for the shortcut of
//! a menu item, which AppKit matches by the layout, is not there for them: the keymap of the window matches them by the character the key types.
//!
//! What a press is told as comes from the system's own function, GPUI's `parse_keystroke` (`gpui-pre-macos-0.3.9/src/events.rs`), which names a key
//! by the character it makes with Command held, and with Shift too when Shift is held, taking Shift away: so Command-Shift-& on a French keyboard
//! is `cmd-1`, and nothing in the event says where on the keyboard the key was. Each layout below is the two characters that the key which is
//! the digit's on a US keyboard makes there (what the layouts type: Apple's own table of shortcuts that move, in `keyboard.rs` of the same
//! crate, has `('1', '&')` and the rest for `French`, and none for digits on `German` and `Turkish`, where the digits are typed as they are).

use super::*;
use gpui_kit::{KeyContext, Keystroke, Modifiers, TestAppContext};

/// The keys of the row of digits, from 1 to 9, as `(without Shift, with Shift)`.
pub(super) type Row = [(&'static str, &'static str); 9];

pub(super) const US: Row = [("1", "!"), ("2", "@"), ("3", "#"), ("4", "$"), ("5", "%"), ("6", "^"), ("7", "&"), ("8", "*"), ("9", "(")];
pub(super) const TURKISH: Row = [("1", "!"), ("2", "'"), ("3", "^"), ("4", "+"), ("5", "%"), ("6", "&"), ("7", "/"), ("8", "("), ("9", ")")];
pub(super) const GERMAN: Row = [("1", "!"), ("2", "\""), ("3", "§"), ("4", "$"), ("5", "%"), ("6", "&"), ("7", "/"), ("8", "("), ("9", ")")];
pub(super) const FRENCH: Row = [("&", "1"), ("é", "2"), ("\"", "3"), ("'", "4"), ("(", "5"), ("§", "6"), ("è", "7"), ("!", "8"), ("ç", "9")];

/// What the French keyboard types under Command for a digit: the plain character of that key, which is what Apple's table of moved shortcuts
/// (`get_key_equivalents` of the layout, kept by GPUI) says for `1` to `9` on AZERTY.
pub(super) fn french(digit: char) -> Option<char> {
    let at = (digit as usize).checked_sub('1' as usize)?;
    FRENCH.get(at)?.0.chars().next()
}

/// What the system tells of Command and a key of the row, with Shift held or not: the character of the key with Shift or without it, and no
/// Shift (it is taken away when it made another character).
pub(super) fn delivered((plain, shifted): (&str, &str), shift: bool) -> Keystroke {
    Keystroke { modifiers: Modifiers::command(), key: if shift { shifted } else { plain }.into(), key_char: None }
}

/// The tab that the window's keys select for this press, in the context that the window has.
pub(super) fn tab_selected(cx: &mut TestAppContext, press: &Keystroke) -> Option<usize> {
    cx.update(|cx| {
        let mut context = KeyContext::default();
        context.add("Workspace");
        let keymap = cx.key_bindings();
        let (found, _) = keymap.borrow().bindings_for_input(std::slice::from_ref(press), &[context]);
        found.iter().find_map(|binding| binding.action().as_any().downcast_ref::<SelectTab>().map(|select| select.0))
    })
}

#[gpui_kit::test]
fn command_and_a_digit_selects_the_tab_where_the_layout_types_the_digit_with_command(cx: &mut TestAppContext) {
    cx.update(bind_keys);
    for (name, row) in [("US", US), ("Turkish", TURKISH), ("German", GERMAN)] {
        for (index, keys) in row.iter().enumerate() {
            assert_eq!(tab_selected(cx, &delivered(*keys, false)), Some(index), "{name}: Command and {}", keys.0);
        }
    }
}

#[gpui_kit::test]
fn command_shift_and_a_digit_of_those_layouts_is_a_symbol_and_selects_nothing(cx: &mut TestAppContext) {
    // No tab, that is: a symbol may be bound to something else (`cmd-+` of the Turkish row is the font size), which is not what is asked here.
    cx.update(bind_keys);
    for (name, row) in [("US", US), ("Turkish", TURKISH), ("German", GERMAN)] {
        for keys in row {
            assert_eq!(tab_selected(cx, &delivered(keys, true)), None, "{name}: Command, Shift and {}", keys.0);
        }
    }
}

#[gpui_kit::test]
fn on_a_french_keyboard_the_key_of_a_digit_selects_the_tab_with_shift_held_and_without_it_once_the_moved_keys_are_bound(cx: &mut TestAppContext) {
    // `bind_keys` alone knows the digits, as it always did (NOT DONE in fix93, t5): the key types `&` under Command, which is the shortcut that the
    // system's own menus give to `cmd-1` on this layout, and the digit comes with Shift. MENDED (b314): `layout_keys` binds the moved key beside the
    // digit from the table of the layout in use, so that the key selects the tab with Shift held and without it (`layout_digits_tests.rs` has the rest).
    cx.update(bind_keys);
    for (index, keys) in FRENCH.iter().enumerate() {
        assert_eq!(tab_selected(cx, &delivered(*keys, false)), None, "French, the digits alone: Command and {}", keys.0);
        assert_eq!(tab_selected(cx, &delivered(*keys, true)), Some(index), "French: Command, Shift and {}", keys.0);
    }
    cx.update(|cx| super::layout_keys::bind(cx, super::layout_keys::moved(french, "cmd")));
    for (index, keys) in FRENCH.iter().enumerate() {
        assert_eq!(tab_selected(cx, &delivered(*keys, false)), Some(index), "French, the moved keys bound: Command and {}", keys.0);
        assert_eq!(tab_selected(cx, &delivered(*keys, true)), Some(index), "French, the moved keys bound: Command, Shift and {}", keys.0);
    }
}

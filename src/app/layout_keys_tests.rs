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
type Row = [(&'static str, &'static str); 9];

const US: Row = [("1", "!"), ("2", "@"), ("3", "#"), ("4", "$"), ("5", "%"), ("6", "^"), ("7", "&"), ("8", "*"), ("9", "(")];
const TURKISH: Row = [("1", "!"), ("2", "'"), ("3", "^"), ("4", "+"), ("5", "%"), ("6", "&"), ("7", "/"), ("8", "("), ("9", ")")];
const GERMAN: Row = [("1", "!"), ("2", "\""), ("3", "§"), ("4", "$"), ("5", "%"), ("6", "&"), ("7", "/"), ("8", "("), ("9", ")")];
const FRENCH: Row = [("&", "1"), ("é", "2"), ("\"", "3"), ("'", "4"), ("(", "5"), ("§", "6"), ("è", "7"), ("!", "8"), ("ç", "9")];

/// What the system tells of Command and a key of the row, with Shift held or not: the character of the key with Shift or without it, and no
/// Shift (it is taken away when it made another character).
fn delivered((plain, shifted): (&str, &str), shift: bool) -> Keystroke {
    Keystroke { modifiers: Modifiers::command(), key: if shift { shifted } else { plain }.into(), key_char: None }
}

/// The tab that the window's keys select for this press, in the context that the window has.
fn tab_selected(cx: &mut TestAppContext, press: &Keystroke) -> Option<usize> {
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
fn on_a_french_keyboard_the_key_of_a_digit_selects_the_tab_only_with_shift_held(cx: &mut TestAppContext) {
    cx.update(bind_keys);
    for (index, keys) in FRENCH.iter().enumerate() {
        // NOT DONE (fix93, t5), as it is: the key types `&` under Command, which is the shortcut that the system's own menus give to `cmd-1` on this
        // layout, and no key of the window's knows it; the digit comes with Shift. What mends it is to bind these nine through GPUI's
        // `use_key_equivalents` and `cx.keyboard_mapper()` (and again when `cx.on_keyboard_layout_change` says the layout is another), which only
        // a keyboard of this layout can show to be right. When that is done this line says `Some(index)`, as the line of the US layout does.
        assert_eq!(tab_selected(cx, &delivered(*keys, false)), None, "French: Command and {}", keys.0);
        assert_eq!(tab_selected(cx, &delivered(*keys, true)), Some(index), "French: Command, Shift and {}", keys.0);
    }
}

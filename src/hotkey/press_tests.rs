//! The recorder of a shortcut names the key that was pressed, not the character it made (b314, `fix93_tern_faults` t5).

use super::*;

fn with(code: u32, ctrl: bool, shift: bool) -> Press {
    Press { code, ctrl, alt: false, shift, cmd: false }
}

#[test]
fn ctrl_shift_two_on_a_turkish_keyboard_is_the_key_of_two_and_not_the_key_of_the_quote() {
    // GPUI tells the press by its character: Shift and `2` make `'` there, and Control is held, so it arrives as `ctrl-'`. By the character
    // that is the key of the quote (what `spec_for` gives, and what the recorder wrote before): another key, so the shortcut that the recorder
    // showed back was not the one that the person pressed, and the key they pressed did nothing.
    assert_eq!(spec_for("'", true, false, false, false), Ok("ctrl-'".to_string()));
    assert_ne!(parse("ctrl-'").unwrap().code, 0x13);
    // By where the key sits, it is `2`, with Control and Shift held.
    assert_eq!(spec_for_press(with(0x13, true, true)), Ok("ctrl-shift-2".to_string()));
    assert_eq!(parse("ctrl-shift-2"), Ok(Hotkey { code: 0x13, modifiers: CTRL | SHIFT }));
}

#[test]
fn a_key_that_types_another_character_on_the_layout_in_use_is_still_the_key_that_the_system_listens_for() {
    // On Dvorak the key that sits where `w` does on a US keyboard types a comma; on a Russian one it types `ц`. Each is the key code 0x0D.
    let spec = spec_for_press(with(0x0D, true, false)).unwrap();
    assert_eq!(spec, "ctrl-w");
    assert_eq!(parse(&spec).unwrap().code, 0x0D);
}

#[test]
fn every_key_that_a_shortcut_may_be_comes_back_as_itself_from_where_it_sits() {
    for (name, code, _) in KEYS {
        let press = Press { code: *code, ctrl: true, alt: false, shift: false, cmd: false };
        assert_eq!(spec_for_press(press), Ok(format!("ctrl-{name}")), "the key {name}");
        assert_eq!(parse(&spec_for_press(press).unwrap()).unwrap().code, *code, "the key {name} listens for itself");
    }
}

#[test]
fn a_key_with_no_place_in_the_table_and_a_press_with_nothing_held_are_refused_in_words() {
    assert_eq!(spec_for_press(with(0x7F, true, false)), Err("That key cannot be a shortcut".to_string()));
    // Typing is left alone: no key goes with Shift alone, and the words say what to hold.
    let refused = spec_for_press(with(0x13, false, true)).unwrap_err();
    assert!(refused.contains('\u{2303}') && refused.contains('\u{2318}'), "{refused}");
}

#[test]
fn where_the_system_has_no_press_to_give_the_character_names_the_key_as_it_always_did() {
    // A test has no event in hand, nor does a script: the recorder goes by the character, as before.
    // b3118, mended to the new fact (the line said that `press_in_hand` is none on a PC, whatever it is asked): a PC's press is the keys that are down in the input state of the thread,
    // so the test puts none down (`key_place_tests::with_down`) and the character is what is left to go by. Elsewhere it is none, as it was.
    #[cfg(windows)]
    let (press, spec, russian) = super::key_place_tests::with_down(&[], || {
        (press_in_hand(), spec_for_pressed("i", true, true, false, false), spec_for_pressed("\u{448}", true, true, false, false))
    });
    #[cfg(not(windows))]
    let (press, spec, russian) = (press_in_hand(), spec_for_pressed("i", true, true, false, false), spec_for_pressed("\u{448}", true, true, false, false));
    assert_eq!(press, None);
    assert_eq!(spec, Ok("ctrl-alt-i".to_string()));
    assert_eq!(russian, Ok("ctrl-alt-i".to_string()));
}

#[test]
fn the_press_wins_over_the_character_and_a_key_of_the_keypad_stays_with_its_character() {
    // The Turkish press: the character says the quote, the key says two.
    assert_eq!(spec_from(Some(with(0x13, true, true)), "'", true, false, false, false), Ok("ctrl-shift-2".to_string()));
    // The key `1` of the keypad (code 0x53) has no place in the table: it was told by its character before, and is now.
    assert_eq!(spec_from(Some(with(0x53, true, false)), "1", true, false, false, false), Ok("ctrl-1".to_string()));
    assert_eq!(spec_from(None, "1", true, false, false, false), Ok("ctrl-1".to_string()));
}

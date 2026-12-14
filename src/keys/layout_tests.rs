//! The letters that only some layouts have are told as the keys they stand on when that layout is the active one, and as nothing on any other. Where each stands was read from the system's own
//! layout data (`UCKeyTranslate` over every layout installed, macOS 26.5.1) and not from a belief about the layouts: the Russian layout has other letters on those keys; the plain Ukrainian layout
//! puts `і` where the Russian one has `и` and `и` where it has `ы`; the Ukrainian-PC layout puts `і` where the Russian one has `ы`; and the Belarusian layout (`Byelorussian` for the system) puts `і`
//! where the Russian one has `и` and `ў` where it has `щ`. The layout is asked only for these letters and for `и`, and the other letters of the Russian layout never ask.

use super::*;

fn on(layout: &'static str) -> impl FnOnce() -> Option<String> {
    move || Some(layout.to_string())
}

#[test]
fn the_letters_that_only_some_layouts_have_are_the_keys_the_system_puts_them_on() {
    let ukrainian = "com.apple.keylayout.Ukrainian";
    let ukrainian_pc = "com.apple.keylayout.Ukrainian-PC";
    let belarusian = "com.apple.keylayout.Byelorussian";
    for (layout, letter, key) in [
        (ukrainian, 'і', 'b'),
        (ukrainian, 'ї', ']'),
        (ukrainian, 'є', '\''),
        (ukrainian_pc, 'і', 's'),
        (ukrainian_pc, 'ї', ']'),
        (ukrainian_pc, 'є', '\''),
        (belarusian, 'і', 'b'),
        (belarusian, 'ў', 'o'),
    ] {
        assert_eq!(latin_for_cyrillic_on(letter, on(layout)), Some(key), "{layout}: {letter}");
        let capital = letter.to_uppercase().next().unwrap();
        assert_eq!(latin_for_cyrillic_on(capital, on(layout)), Some(key), "{layout}: a capital is the same key as its small letter: {capital}");
    }
}

#[test]
fn the_russian_i_is_on_another_key_only_on_the_plain_ukrainian_layout() {
    for letter in ['и', 'И'] {
        assert_eq!(latin_for_cyrillic_on(letter, on("com.apple.keylayout.Ukrainian")), Some('s'), "the plain Ukrainian layout has it where the Russian one has ы");
        for layout in ["com.apple.keylayout.Ukrainian-PC", "com.apple.keylayout.Russian", "com.apple.keylayout.RussianWin", "com.apple.keylayout.Ukrainian-QWERTY", ""] {
            assert_eq!(latin_for_cyrillic_on(letter, on(layout)), Some('b'), "{layout:?}");
        }
        assert_eq!(latin_for_cyrillic_on(letter, || None), Some('b'), "a layout that cannot be read leaves the Russian key, as before");
    }
}

#[test]
fn another_layout_or_none_known_leaves_these_letters_as_they_are() {
    for layout in ["com.apple.keylayout.Russian", "com.apple.keylayout.RussianWin", "com.apple.keylayout.ABC", "com.apple.keylayout.Ukrainian-QWERTY", ""] {
        for letter in ['і', 'ї', 'є', 'ў'] {
            assert_eq!(latin_for_cyrillic_on(letter, on(layout)), None, "{layout:?}: {letter} is no key there that this table knows");
        }
    }
    assert_eq!(latin_for_cyrillic_on('і', || None), None, "a layout that cannot be read says nothing, as before");
}

#[test]
fn a_layout_that_does_not_have_a_letter_does_not_tell_it_as_a_key() {
    assert_eq!(latin_for_cyrillic_on('ў', on("com.apple.keylayout.Ukrainian")), None);
    assert_eq!(latin_for_cyrillic_on('ў', on("com.apple.keylayout.Ukrainian-PC")), None);
    assert_eq!(latin_for_cyrillic_on('ї', on("com.apple.keylayout.Byelorussian")), None);
    assert_eq!(latin_for_cyrillic_on('є', on("com.apple.keylayout.Byelorussian")), None);
}

#[test]
fn the_letters_of_the_russian_layout_never_ask_which_layout_is_active() {
    // `и` is the one that asks (`the_russian_i_is_on_another_key_only_on_the_plain_ukrainian_layout`).
    for letter in "йцукенгшщзхъфывапролджэячсмтьбюё".chars() {
        assert!(latin_for_cyrillic_on(letter, || panic!("{letter} asked for the layout")).is_some(), "{letter} is a key of the Russian layout");
    }
    assert_eq!(latin_for_cyrillic_on('a', || panic!("a Latin letter asked for the layout")), None);
    assert_eq!(latin_for_cyrillic_on('ґ', || None), None, "a letter that no table has is no key");
}

#[test]
fn a_test_has_no_layout_to_ask_and_the_old_answers_stand() {
    assert_eq!(active_layout(), None);
    assert_eq!(latin_for_cyrillic('ы'), Some('s'));
    assert_eq!(latin_for_cyrillic('и'), Some('b'));
    assert_eq!(latin_for_cyrillic('і'), None);
}

#[test]
fn the_key_code_and_the_search_read_the_one_table_of_the_russian_layout() {
    // Key by key, as the rows of a keyboard: the key code (`latin_for_cyrillic_on`, with no layout to ask) and the search's table (`fuzzy::layout`) say the same key for every letter,
    // small or capital, so that a second copy of the table cannot drift from the first.
    let english = "qwertyuiop[]asdfghjkl;'zxcvbnm,.`";
    let russian = "йцукенгшщзхъфывапролджэячсмитьбюё";
    assert_eq!(english.chars().count(), russian.chars().count());
    for (key, letter) in english.chars().zip(russian.chars()) {
        let capital = letter.to_uppercase().next().unwrap();
        for letter in [letter, capital] {
            assert_eq!(crate::fuzzy::layout::english_key(letter), Some(key), "{letter}");
            assert_eq!(latin_for_cyrillic_on(letter, || None), Some(key), "{letter}");
        }
    }
    assert_eq!(crate::fuzzy::layout::english_key('і'), None, "a letter of another layout is on no key of this one");
}

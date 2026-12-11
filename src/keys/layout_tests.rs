//! The letters that only the Ukrainian layout has are told as the keys they stand on when that layout is the active one, and as nothing on any other: the Russian layout puts other letters
//! there, and the Belarusian layout puts `і` on another key again. The layout is asked only for these letters, and the letters of the Russian layout never ask.

use super::*;

fn on(layout: &'static str) -> impl FnOnce() -> Option<String> {
    move || Some(layout.to_string())
}

#[test]
fn the_three_letters_of_the_ukrainian_layout_are_the_keys_they_stand_on() {
    for layout in ["com.apple.keylayout.Ukrainian", "com.apple.keylayout.Ukrainian-PC"] {
        assert_eq!(latin_for_cyrillic_on('і', on(layout)), Some('s'), "{layout}: the key of the Russian ы");
        assert_eq!(latin_for_cyrillic_on('ї', on(layout)), Some(']'), "{layout}: the key of the Russian ъ");
        assert_eq!(latin_for_cyrillic_on('є', on(layout)), Some('\''), "{layout}: the key of the Russian э");
    }
}

#[test]
fn a_capital_letter_is_the_same_key_as_its_small_one() {
    assert_eq!(latin_for_cyrillic_on('І', on("com.apple.keylayout.Ukrainian")), Some('s'));
    assert_eq!(latin_for_cyrillic_on('Ї', on("com.apple.keylayout.Ukrainian")), Some(']'));
    assert_eq!(latin_for_cyrillic_on('Є', on("com.apple.keylayout.Ukrainian")), Some('\''));
}

#[test]
fn another_layout_or_none_known_leaves_the_letters_of_the_ukrainian_layout_as_they_are() {
    for layout in ["com.apple.keylayout.Russian", "com.apple.keylayout.Belarusian", "com.apple.keylayout.ABC", ""] {
        for letter in ['і', 'ї', 'є'] {
            assert_eq!(latin_for_cyrillic_on(letter, on(layout)), None, "{layout:?}: {letter} is no key there that this table knows");
        }
    }
    assert_eq!(latin_for_cyrillic_on('і', || None), None, "a layout that cannot be read says nothing, as before");
}

#[test]
fn the_letters_of_the_russian_layout_never_ask_which_layout_is_active() {
    for letter in "йцукенгшщзхъфывапролджэячсмитьбюё".chars() {
        assert!(latin_for_cyrillic_on(letter, || panic!("{letter} asked for the layout")).is_some(), "{letter} is a key of the Russian layout");
    }
    assert_eq!(latin_for_cyrillic_on('a', || panic!("a Latin letter asked for the layout")), None);
    assert_eq!(latin_for_cyrillic_on('ґ', || None), None, "a letter that no table has is no key");
}

#[test]
fn a_test_has_no_layout_to_ask_and_the_old_answers_stand() {
    assert_eq!(active_layout(), None);
    assert_eq!(latin_for_cyrillic('ы'), Some('s'));
    assert_eq!(latin_for_cyrillic('і'), None);
}

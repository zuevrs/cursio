//! The Russian layout (`key_name`): a letter of it is the key that sits where the Latin letter of a US keyboard does, in either case, and that holds for every
//! letter that the layout has and not for a few of them.

use super::*;

/// The letter rows of the two layouts, key under key: where a US keyboard writes the brackets, the semicolon, the quote, the comma, the full stop and the backtick,
/// the Russian one has a letter.
const PLACES: [(&str, &str); 4] = [("qwertyuiop[]", "йцукенгшщзхъ"), ("asdfghjkl;'", "фывапролджэ"), ("zxcvbnm,.", "ячсмитьбю"), ("`", "ё")];

#[test]
fn every_letter_of_the_russian_layout_names_the_key_of_its_place_in_either_case() {
    let mut named = 0;
    for (latin, russian) in PLACES {
        assert_eq!(latin.chars().count(), russian.chars().count(), "{latin}: one letter for each key");
        for (key, letter) in latin.chars().zip(russian.chars()) {
            let place = key_name(&key.to_string());
            assert!(place.is_some(), "{key} is a key of the table");
            for spelled in [letter.to_string(), letter.to_uppercase().collect::<String>()] {
                assert_eq!(key_name(&spelled), place, "{spelled} sits where {key} does");
            }
            named += 1;
        }
    }
    assert_eq!(named, 33, "the layout has thirty-three letters");
}

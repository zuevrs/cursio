//! A task is named from the words of its prompt, and a word is a run of letters and digits. A letter that is written as itself (the keyboard's `й`) and the same letter written as a letter and its mark
//! (the name of a file out of a zip or off an older disk, pasted into the prompt) are one letter: they make one name, and the mark does not end a word.

use super::*;

/// The same words written whole, and with each accented letter in two parts.
const PAIRS: [(&str, &str); 4] = [
    ("\u{439}\u{43e}\u{433}\u{430} \u{43f}\u{43e}\u{440}\u{442}", "\u{438}\u{306}\u{43e}\u{433}\u{430} \u{43f}\u{43e}\u{440}\u{442}"),
    ("\u{451}\u{436} \u{438} \u{43a}\u{43e}\u{442}", "\u{435}\u{308}\u{436} \u{438} \u{43a}\u{43e}\u{442}"),
    ("fix the caf\u{e9} menu", "fix the cafe\u{301} menu"),
    ("\u{d55c}\u{ae00} \u{c774}\u{b984}", "\u{1112}\u{1161}\u{11ab}\u{1100}\u{1173}\u{11af} \u{110b}\u{1175}\u{1105}\u{1173}\u{11b7}"),
];

#[test]
fn a_prompt_written_in_two_ways_makes_one_name() {
    for (whole, parts) in PAIRS {
        assert_ne!(whole, parts, "the pair is two spellings");
        let name = name_from_prompt(whole);
        assert!(name.is_some(), "{whole:?} has words");
        assert_eq!(name_from_prompt(parts), name, "{parts:?} is {whole:?}");
        assert_eq!(words_of(parts), words_of(whole));
    }
}

#[test]
fn a_letter_with_its_mark_apart_does_not_end_the_word() {
    assert_eq!(name_from_prompt("\u{438}\u{306}\u{43e}\u{433}\u{430}"), Some("\u{439}\u{43e}\u{433}\u{430}".to_string()), "one word, not `\u{438}-\u{43e}\u{433}\u{430}`");
    assert_eq!(name_for("\u{438}\u{306}\u{43e}\u{433}\u{430}", |name| name == "\u{439}\u{43e}\u{433}\u{430}"), "\u{439}\u{43e}\u{433}\u{430}-2", "and it is the name that the whole letter has");
}

/// The letters of the table that every place that matches text is held against (`fold::SPELLINGS`), each as the first letter of the first word of a prompt.
#[test]
fn every_letter_of_the_shared_table_makes_one_name_in_either_of_its_spellings() {
    for (what, whole, parts) in crate::fold::SPELLINGS {
        let name = name_from_prompt(&format!("{whole}x port"));
        assert!(name.is_some(), "{what}: the prompt has words");
        assert_eq!(name_from_prompt(&format!("{parts}x port")), name, "{what}");
    }
}

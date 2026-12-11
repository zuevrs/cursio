//! The word that a double click takes in a field (`word_around`, `in_a_word`). The editing library counts the letters of the Latin and the Cyrillic alphabets as the letters of a word and nothing
//! else, so it takes one letter of a Greek, Hebrew, Arabic or Armenian word and a whole word of the two it knows. What the logic owes is the whole word for the first, the library's own choice
//! (not a char more, not a char less) for the second, and the one letter that was taken before for the scripts that have no spaces between their words, where "the word" would be a whole line.

use super::*;

/// The one char that the library's own click takes at byte `at` of `text` where it does not know the letter.
fn one_char(text: &str, at: usize) -> Range<usize> {
    at..at + text[at..].chars().next().map_or(0, char::len_utf8)
}

/// Each char of each of the words of `text`, which spaces part: a double click that took only that char takes the word.
fn each_letter_takes_its_word(text: &str) {
    let mut from = 0;
    for word in text.split(' ') {
        for (at, _) in word.char_indices() {
            assert_eq!(word_around(text, &one_char(text, from + at)), Some(from..from + word.len()), "{text:?} at {}", from + at);
        }
        from += word.len() + 1;
    }
}

#[test]
fn a_letter_of_a_greek_hebrew_arabic_or_armenian_word_takes_the_whole_word() {
    for text in ["καλημέρα κόσμε", "שלום עולם", "مرحبا بالعالم", "բարեւ աշխարհ"] {
        each_letter_takes_its_word(text);
    }
}

#[test]
fn the_other_scripts_that_put_spaces_between_their_words_take_the_whole_word_too() {
    for text in ["안녕하세요 세계", "გამარჯობა მსოფლიო", "ሰላም ዓለም"] {
        each_letter_takes_its_word(text);
    }
}

#[test]
fn the_marks_that_sit_on_a_letter_and_the_joiners_inside_a_word_do_not_cut_it() {
    // Arabic vowel signs and a Hebrew point, each a char of its own that is drawn on the letter before it.
    for text in ["مَرْحَبًا بِكَ", "שָׁלוֹם עוֹלָם", "caf\u{65}\u{301}s \u{3b1}\u{301}\u{3b2}", "می\u{200C}خواهم خانه"] {
        each_letter_takes_its_word(text);
    }
}

#[test]
fn digits_and_the_underscore_belong_to_the_word_they_stand_in() {
    let text = "όνομα_2 \u{628}\u{661}\u{662}";
    assert_eq!(word_around(text, &one_char(text, 0)), Some(0..text.find(' ').unwrap()));
    let arabic = text.find(' ').unwrap() + 1;
    assert_eq!(word_around(text, &one_char(text, arabic)), Some(arabic..text.len()), "a letter and two Arabic-Indic digits are one word");
}

#[test]
fn what_the_field_took_of_a_word_it_knows_is_left_as_it_is() {
    for (text, taken) in [("hello world", 0..5), ("hello world", 6..11), ("привет мир", 0..12), ("café au lait", 0..5), ("snake_case_name x", 0..15)] {
        assert_eq!(word_around(text, &taken), None, "{text:?} {taken:?}");
    }
}

#[test]
fn a_word_that_is_part_known_and_part_not_is_taken_to_its_both_ends() {
    // The library took the Latin run `abc` and stopped at the first Greek letter, and the other way round.
    let text = "abcαβγ δ";
    assert_eq!(word_around(text, &(0..3)), Some(0..9));
    assert_eq!(word_around("αβγabc δ", &(6..9)), Some(0..9));
    // The multiplication sign is a letter of the library's words, and it is no letter of ours: its longer word stays.
    assert_eq!(word_around("2×3", &(0..4)), None);
}

#[test]
fn a_space_a_stop_a_line_end_and_an_emoji_are_no_word_and_are_left_to_the_field() {
    let text = "αβγ, δ\nε \u{1F600} ζ";
    // The comma, the space after it, the line end, the space after the next letter, and the emoji.
    for place in [6..7, 7..8, 10..11, 13..14, 14..18] {
        assert!(text.get(place.clone()).is_some(), "{place:?} is a char of {text:?}");
        assert_eq!(word_around(text, &place), None, "{place:?} of {text:?}");
    }
}

#[test]
fn nothing_taken_and_a_place_that_is_no_char_leave_the_field_alone() {
    let text = "αβγ δ";
    assert_eq!(word_around(text, &(2..2)), None, "an empty selection: the pointer was past the end of the words");
    assert_eq!(word_around(text, &(1..2)), None, "a place in the middle of a char");
    assert_eq!(word_around(text, &(40..41)), None, "a place past the end of the text");
    assert_eq!(word_around("", &(0..0)), None);
}

#[test]
fn scripts_with_no_spaces_between_their_words_keep_the_one_letter_that_the_field_took() {
    for text in ["日本語のテスト", "汉字测试", "สวัสดีครับ", "ကျွန်တော်", "សួស្តី", "ພາສາລາວ"] {
        for (at, _) in text.char_indices() {
            assert_eq!(word_around(text, &one_char(text, at)), None, "{text:?} at {at}");
        }
    }
}

#[test]
fn no_place_of_a_mixed_text_is_a_panic_and_a_word_is_never_smaller_than_what_the_field_took() {
    let text = "a\u{3b1}\u{3b2} \u{5e9}\u{5dc}\u{5d5}\u{5dd}, \u{645}\u{631}\u{62d} \u{1F468}\u{200D}\u{1F469} _\u{565}_ \u{65e5}\u{672c} \u{e9}\u{301}";
    let at: Vec<usize> = (0..=text.len()).filter(|at| text.is_char_boundary(*at)).collect();
    for &start in &at {
        for &end in &at {
            if start > end {
                continue;
            }
            let taken = start..end;
            if let Some(word) = word_around(text, &taken) {
                assert!(word.start <= taken.start && taken.end <= word.end, "{taken:?} -> {word:?}");
                assert!(text.is_char_boundary(word.start) && text.is_char_boundary(word.end), "{taken:?} -> {word:?}");
                assert_ne!(word, taken, "a word that is what was taken is no change");
            }
        }
    }
}

#[test]
fn a_long_unbroken_run_of_letters_is_a_word_whole() {
    let word = "λ".repeat(5000);
    let text = format!("{word} {word}");
    assert_eq!(word_around(&text, &one_char(&text, 2 * 2500)), Some(0..word.len()), "the middle of the first word");
    assert_eq!(word_around(&text, &one_char(&text, text.len() - 2)), Some(word.len() + 1..text.len()), "the last letter of the second");
}

//! Which words of a field are asked about, where a word is found from a place in the text, and how much of the text goes to the checker with it. The checker itself is the system's and has no test; the
//! menu that a field builds from a checker is in `window_tests/spelling_menu.rs`.

use super::*;

fn found(text: &str, at: usize) -> Option<&str> {
    word_at(text, at).map(|range| &text[range])
}

#[test]
fn a_word_is_found_from_any_place_inside_it_and_from_either_end() {
    let text = "I recieve teh files.";
    for at in 2..=9 {
        assert_eq!(found(text, at), Some("recieve"), "at {at}");
    }
    for at in 10..=13 {
        assert_eq!(found(text, at), Some("teh"), "at {at}");
    }
    assert_eq!(found(text, 14), Some("files"));
    assert_eq!(found(text, 19), Some("files"), "the end of the word, before the full stop");
    assert_eq!(found(text, 20), None, "after the full stop is no longer on the word");
    assert_eq!(found(text, 0), None, "a single letter is not asked about");
    assert_eq!(word_at(text, 10), Some(10..13));
}

#[test]
fn what_stands_around_a_word_is_not_part_of_it() {
    for (text, word) in [
        ("(teh)", "teh"),
        ("\u{201c}teh\u{201d}", "teh"),
        ("teh,", "teh"),
        ("teh?!", "teh"),
        ("'teh'", "teh"),
        ("\"teh\"", "teh"),
        ("say: teh...", "teh"),
        ("don't", "don't"),
        ("don\u{2019}t", "don\u{2019}t"),
    ] {
        let at = text.find(word).unwrap() + 1;
        assert_eq!(found(text, at), Some(word), "{text}");
    }
}

#[test]
fn a_word_is_found_across_lines_and_in_any_script() {
    let text = "first line\nteh next\tone";
    assert_eq!(found(text, 12), Some("teh"));
    assert_eq!(found(text, 10), Some("line"), "the place before the newline is the end of `line`");
    let russian = "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}, \u{43c}\u{438}\u{440}";
    assert_eq!(found(russian, 3), Some("\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}"), "a place in the middle of a letter is the letter before it");
    assert_eq!(found(russian, 16), Some("\u{43c}\u{438}\u{440}"));
    assert_eq!(found("", 0), None);
    assert_eq!(found("   ", 1), None);
    assert_eq!(found("teh", 99), Some("teh"), "a place past the end is the end");
}

#[test]
fn names_commands_numbers_and_code_are_not_asked_about() {
    for text in [
        "src/main.rs",
        "snake_case",
        "kebab-case",
        "v2",
        "100",
        "--release",
        "@file",
        "/compact",
        "#42",
        "$HOME",
        "ChatView",
        "iPhone",
        "McDonald",
        "API",
        "HTTP",
        "`code`",
        "`code",
        "code`",
        "a.b",
        "http://example.com",
        "x",
        "'",
        "\u{2026}",
    ] {
        let at = text.chars().count().min(2).min(text.len());
        assert_eq!(found(text, at), None, "{text}");
    }
}

#[test]
fn a_capital_at_the_start_is_a_word_and_a_capital_inside_is_a_name() {
    assert_eq!(found("Teh", 1), Some("Teh"));
    assert_eq!(found("tEh", 1), None);
    assert_eq!(found("TEh", 1), None);
    assert_eq!(found("TEH", 1), None, "all capitals: an abbreviation");
    assert_eq!(found("\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}", 2), Some("\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}"));
}

#[test]
fn the_apostrophe_is_part_of_a_word_only_between_two_letters() {
    for text in ["'", "''", "a'", "'a", "a''b", "a'-b"] {
        assert!(!is_word(text), "{text}");
    }
    for text in ["it's", "o'clock", "rock\u{2019}n"] {
        assert!(is_word(text), "{text}");
    }
}

#[test]
fn a_selection_is_a_word_only_when_all_of_it_is_one() {
    let text = "I recieve teh files";
    assert_eq!(word_selected(text, &(10..13)), Some(10..13));
    assert_eq!(word_selected(text, &(2..13)), None, "two words");
    assert_eq!(word_selected(text, &(10..12)), Some(10..12), "a part of a word is a word to the checker, which may know it");
    assert_eq!(word_selected(text, &(10..99)), None, "a range that is not in the text");
    assert_eq!(word_selected("\u{43f}\u{440}", &(1..2)), None, "a range that cuts a letter in two");
}

fn around(text: &str, word: &str) -> String {
    let at = text.find(word).unwrap();
    let range = context_around(text, &(at..at + word.len()));
    assert!(range.start <= at && at + word.len() <= range.end, "the word is inside what is handed over: {range:?}");
    text[range].to_string()
}

#[test]
fn a_text_that_is_not_long_goes_to_the_checker_whole() {
    let text = "Fix the build. I recieve teh files.\nThen stop.";
    assert_eq!(around(text, "teh"), text);
    assert_eq!(around("teh", "teh"), "teh", "a field of one word");
}

#[test]
fn a_long_text_is_cut_to_what_stands_around_the_word_and_never_inside_a_letter() {
    let long = format!("{}teh{}", "word ".repeat(500), " word".repeat(500));
    let text = around(&long, "teh");
    assert!(text.len() <= 2 * MOST_AROUND + "teh".len(), "{} bytes", text.len());
    assert!(text.len() > MOST_AROUND, "enough of it to tell the language by: {} bytes", text.len());
    let russian = format!("{}\u{43f}\u{440}\u{432}\u{438}\u{435}\u{442}{}", "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442} ".repeat(300), " \u{43c}\u{438}\u{440}".repeat(300));
    let text = around(&russian, "\u{43f}\u{440}\u{432}\u{438}\u{435}\u{442}");
    assert!(text.len() <= 2 * MOST_AROUND + 12, "{} bytes", text.len());
    assert!(text.contains("\u{43f}\u{440}\u{432}\u{438}\u{435}\u{442}"));
}

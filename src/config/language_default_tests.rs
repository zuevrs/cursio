//! `language` (his A1062: «какого хуя ты пишешь на русском в англоязычной раскладке приложения», 2026-11-22): a Cursio that was never told a language is English. His Mac
//! speaks only `ru-RU`, so the old default `auto` made every Russian line of a table that is not finished come out inside an English window, and he had never asked for Russian.
//! `ru` and `auto` are still what a file can ask for; the logic of `auto` is `i18n::decide`'s own tests.

use super::*;

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn a_file_that_says_nothing_of_the_language_is_english_and_the_other_two_words_are_still_read() {
    assert_eq!(Config::default().language, Language::En);
    assert_eq!(Language::default(), Language::En);
    assert_eq!(Config::parse("").unwrap().language, Language::En, "an empty file");
    assert_eq!(Config::parse("theme = \"dark\"\n").unwrap().language, Language::En, "a file that has other keys");
    for (word, language) in [("en", Language::En), ("ru", Language::Ru), ("auto", Language::Auto)] {
        assert_eq!(Config::parse(&format!("language = \"{word}\"\n")).unwrap().language, language, "{word}");
    }
}

#[test]
fn the_template_and_the_reference_name_english_as_the_default() {
    assert_eq!(TEMPLATE.lines().filter(|line| *line == "# language = \"en\"").count(), 1, "the template has the key at its default, once");
    assert!(!TEMPLATE.lines().any(|line| line == "# language = \"auto\""), "and no longer at auto");
    let row = REFERENCE.lines().find(|line| line.starts_with("| `language` |")).expect("the table has a row for language");
    assert!(row.starts_with("| `language` | `\"en\"` |"), "the default of the row is English: {row}");
}

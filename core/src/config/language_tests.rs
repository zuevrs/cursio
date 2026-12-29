//! The key `language`: which language the window's words are in (`i18n.rs`). `auto` follows the system's list, `en` and `ru` fix it. It is written by the choice of Settings, General
//! (`Pick::Language`) in all three words, `auto` too, and nothing else writes it; the window reads it once, when Cursio starts.

use super::*;
use crate::config_edit::{Pick, apply};

#[test]
fn each_choice_says_the_word_that_the_file_reads_back() {
    for (choice, word) in [(Language::Auto, "auto"), (Language::En, "en"), (Language::Ru, "ru")] {
        assert_eq!(choice.word(), word);
        let read = Config::parse(&format!("language = \"{word}\"")).unwrap();
        assert_eq!(read.language, choice, "{word}");
    }
    assert_eq!(Config::parse("").unwrap().language, Config::default().language, "a file that says nothing leaves the choice as the program has it");
}

#[test]
fn the_choice_writes_its_key_once_and_it_is_read_back() {
    for start in [TEMPLATE, "font_size = 14\n", ""] {
        let mut text = start.to_string();
        // Each word after each other, in the one file: a press and a press again change one key in place.
        for choice in [Language::Ru, Language::En, Language::Auto, Language::Ru] {
            text = apply(&text, &Pick::Language(choice).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().language, choice, "{text}");
            assert_eq!(text.lines().filter(|line| line.starts_with("language = ")).count(), 1, "{text}");
            assert!(text.contains(&format!("language = \"{}\"", choice.word())), "{text}");
        }
    }
}

#[test]
fn the_choice_leaves_the_rest_of_the_file_as_the_person_wrote_it() {
    let start = "# my own note\nfont_size = 14\n\n[notifications]\nenabled = true\n\n[voice]\nlanguage = \"ru-RU\"\n";
    let on = apply(start, &Pick::Language(Language::En).changes()).unwrap();
    for kept in ["# my own note", "font_size = 14", "[notifications]", "enabled = true", "[voice]", "language = \"ru-RU\""] {
        assert!(on.contains(kept), "{kept} is gone from\n{on}");
    }
    let read = Config::parse(&on).unwrap();
    assert_eq!(read.language, Language::En);
    assert_eq!(read.voice.language, "ru-RU", "the language that dictation listens in is another key, and stays as it was");
    assert!(read.notifications.enabled);
}

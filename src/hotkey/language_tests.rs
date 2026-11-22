//! The words of a shortcut in the language of the window (`i18n_other_a`, his A1033): the name of a key that is a word (`Space`, the text of
//! the table of keys, asked for where the key is drawn) and the sentence that says why a shortcut is refused, with the key put in. What the
//! config names a key by is the same in every language. With Russian forced the tests read the real `i18n/ru.tsv`.

use super::*;
use crate::i18n::{self, Lang};

#[test]
fn with_english_the_words_of_a_shortcut_are_what_the_code_wrote() {
    assert_eq!(i18n::lang(), Lang::En);
    assert_eq!(parse("cmd-shift-space").unwrap().describe(), "\u{21e7}\u{2318}Space");
    assert_eq!(parse("ctrl-alt-flurb"), Err("`flurb` is not a key Cursio knows".to_string()));
    assert_eq!(parse(""), Err("no key is given".to_string()));
}

#[test]
fn with_russian_a_key_that_is_a_word_is_asked_for_where_it_is_drawn_and_a_sentence_has_the_key_put_in() {
    let _speaking = i18n::forced::speak(Lang::Ru);
    // `Space` is the text of a table (`tr_const!`) and the row of the language is looked up where the key is written out.
    assert_eq!(parse("cmd-shift-space").unwrap().describe(), "\u{21e7}\u{2318}Пробел");
    assert_eq!(pc_label("space", "Space"), "Пробел", "a PC says the same word for the same key");
    // A key that is a letter or a mark is no word: the table has nothing for it and it is drawn as it is.
    assert_eq!(parse("cmd-w").unwrap().describe(), "\u{2318}W");
    // The caps of a PC's keyboard are printed in Latin letters in every language, and a button that says Delete is not the Delete key.
    assert_eq!(["return", "delete", "pageup", "up"].map(|name| pc_label(name, "?")), ["Enter", "Delete", "Page Up", "Up"]);
    // The sentence is the row of the table with the key put in, and the key keeps the spelling that was typed.
    assert_eq!(parse("ctrl-alt-flurb"), Err("`flurb`: такой клавиши Cursio не знает".to_string()));
}

#[test]
fn what_the_config_names_a_key_by_does_not_follow_the_language() {
    let spec_in = |key: &str| spec_for(key, false, false, true, true);
    let english = (spec_in("space"), parse("shift-cmd-space"), parse("ctrl-pageup").map(|hotkey| hotkey.code));
    assert_eq!(english.0, Ok("shift-cmd-space".to_string()));
    let _speaking = i18n::forced::speak(Lang::Ru);
    assert_eq!((spec_in("space"), parse("shift-cmd-space"), parse("ctrl-pageup").map(|hotkey| hotkey.code)), english);
}

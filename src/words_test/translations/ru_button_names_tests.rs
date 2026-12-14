//! The names of buttons in a Russian sentence. A sentence that sends a person to a button by its label (`press Import`, `(Settings, Computers, Update Cursio)`) says in Russian the label that
//! the button has in Russian: a button that was given another word in one place and not in the other has a person look for a button that is not there. This reads the table alone and pins
//! no word of the window: the label is whatever the table says it is, and the sentence has to say the same.

use super::*;

/// The labels that an English text sends a person to: the last place of `(Settings, Page, Label)`, and the word after `press` where the clause ends there (`press Import.`, not `press Import
/// again`, which is another label's word).
fn labels_named(english: &str) -> Vec<String> {
    let mut labels = Vec::new();
    let mut rest = english;
    while let Some(at) = rest.find("(Settings, ") {
        let inside = &rest[at + 1..];
        let Some(end) = inside.find(')') else { break };
        let places: Vec<&str> = inside[..end].split(", ").collect();
        if places.len() >= 3 {
            labels.push(places[places.len() - 1].trim_matches('`').to_string());
        }
        rest = &inside[end..];
    }
    for (at, _) in english.match_indices("ress ") {
        if !english[..at].ends_with(['p', 'P']) {
            continue;
        }
        let after = &english[at + "ress ".len()..];
        let word: String = after.chars().take_while(char::is_ascii_alphabetic).collect();
        let next = after[word.len()..].chars().next();
        if word.starts_with(|first: char| first.is_ascii_uppercase()) && next.is_none_or(|next| matches!(next, '.' | ',' | ';' | ':' | ')')) {
            labels.push(word);
        }
    }
    labels
}

/// The rows of `table` whose English sends a person to a label that the table has a Russian word for, and whose Russian does not say that word in quotes: `(line, English, the Russian label)`,
/// and how many labels were held to it.
fn lost_names(table: &str) -> (Vec<(usize, String, String)>, usize) {
    let rows = i18n::rows(table);
    let mut said: BTreeMap<String, String> = BTreeMap::new();
    for (_, row) in &rows {
        if let Row::Words { key, words } = row {
            said.insert(i18n::unescape(key), i18n::unescape(words));
        }
    }
    let (mut lost, mut held) = (Vec::new(), 0);
    for (line, row) in &rows {
        let Row::Words { key, words } = row else { continue };
        let (english, russian) = (i18n::unescape(key), i18n::unescape(words));
        for label in labels_named(&english) {
            // A label with no row of its own, or one that is said the same in both languages (the name of a key), has no other word to hold the sentence to.
            let Some(ru_label) = said.get(&label).filter(|ru_label| **ru_label != label) else { continue };
            held += 1;
            let quoted = format!("«{}»", ru_label.trim_end_matches(['…', '.']));
            if !russian.contains(&quoted) {
                lost.push((*line, english.clone(), ru_label.clone()));
            }
        }
    }
    (lost, held)
}

#[test]
fn a_sentence_that_names_a_button_in_other_words_than_the_button_has_is_found_and_the_others_are_not() {
    let table = "Import\tИмпорт\n\
        Update Cursio\tОбновить Cursio\n\
        Enter\tEnter\n\
        Then press Import.\tНажмите «Импорт».\n\
        Now press Import.\tНажмите «Импортировать».\n\
        Press Enter to go on (Settings, Computers, Update Cursio)\tНажмите Enter (Настройки, Компьютеры, «Обновить Cursio»)\n\
        Then Press Enter.\tНажмите Enter.\n\
        Updating (Settings, Computers, `Update Cursio`) helps\tОбновите («Обновить там»), это поможет\n\
        Press Import again.\tСнова нажмите «Импортировать».\n\
        {n} thing\t{n} вещь\t{n} вещи\t{n} вещей\n";
    let (lost, held) = lost_names(table);
    let found: Vec<(usize, &str)> = lost.iter().map(|(line, english, _)| (*line, english.as_str())).collect();
    assert_eq!(
        found,
        [(5, "Now press Import."), (8, "Updating (Settings, Computers, `Update Cursio`) helps")],
        "a sentence that quotes another word than the label; a clause that goes on after the word is no name of a button; a name of a key is said the same in both"
    );
    assert_eq!(held, 4, "the labels that were held to the table: two of `press Import` and two of Update Cursio in a place");
}

#[test]
fn every_russian_sentence_that_names_a_button_says_the_label_that_the_button_has_in_russian() {
    let (lost, held) = lost_names(RU);
    assert!(held >= 5, "the table names buttons in {held} places: the reading of it found too few to say anything");
    assert!(
        lost.is_empty(),
        "A sentence that sends a person to a button says the Russian label of that button, in the quotes of the table. These say another word: (line, English, the label's Russian) {lost:#?}"
    );
}

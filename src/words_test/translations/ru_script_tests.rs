//! The script of the Russian table: a Russian word is written in Cyrillic letters whole. A letter that only LOOKS like a Cyrillic one (a Latin `C`, `a`, `o`, `e`, `p`, `x` or `y`) typed inside a
//! Russian word passes every eye and every test that reads the row as a text, and breaks whatever searches by the word, sorts by it or reads it aloud. So a word of the table (a run of
//! letters) is either Cyrillic only or has no Cyrillic letter at all: `Git`, `Claude Code` and a key such as `Ctrl-C` stand as they are written, and a Russian word with one Latin letter in it
//! is the fault. This pins the script of whatever the table says, and no word of the window.

use super::*;

/// Whether `letter` is in the blocks of Cyrillic (the letters of Russian, with `ё`, and the extended blocks that a pasted word may bring).
fn is_cyrillic(letter: char) -> bool {
    matches!(letter, '\u{0400}'..='\u{052F}' | '\u{1C80}'..='\u{1C8F}' | '\u{2DE0}'..='\u{2DFF}' | '\u{A640}'..='\u{A69F}')
}

/// The words of `text` (runs of letters) that have a Cyrillic letter and a letter of another script together. A cell is read as it is written in the table, where a line break is `\n`
/// and a tab `\t`: those two are signs between words, and their letter is no part of the word that comes after them.
fn mixed_words(text: &str) -> Vec<String> {
    let text = text.replace("\\n", "\n").replace("\\t", "\t");
    let mut found = Vec::new();
    let mut word = String::new();
    for letter in text.chars().chain(std::iter::once(' ')) {
        if letter.is_alphabetic() {
            word.push(letter);
        } else {
            if word.chars().any(is_cyrillic) && !word.chars().all(is_cyrillic) {
                found.push(word.clone());
            }
            word.clear();
        }
    }
    found
}

#[test]
fn a_word_with_a_latin_letter_among_cyrillic_ones_is_found_and_a_word_of_one_script_is_not() {
    // The Cyrillic letters are written by their code points, so that no look-alike can come in with the test: the first word is Es, Pe, I, Te; the second is the same with a Latin C first.
    let (cyrillic, latin_first) = ("\u{421}\u{43f}\u{438}\u{442}", "C\u{43f}\u{438}\u{442}");
    assert!(mixed_words(cyrillic).is_empty(), "a word of Cyrillic letters only is right");
    assert_eq!(mixed_words(latin_first), [latin_first], "a Latin letter among Cyrillic ones is found, as the word it is in, also when it ends the text");
    assert_eq!(mixed_words(&format!("{cyrillic} {latin_first}, {cyrillic}")), [latin_first], "and only that word of a line");
    // A line break that the table writes as `\n` is a sign between two words, and its letter is no part of the word after it.
    assert!(mixed_words(&format!("{cyrillic}\\n{cyrillic}\\t{cyrillic}")).is_empty());
    // A word of Latin letters only, a key, a name with a Cyrillic ending after a sign and a number in a word are no fault.
    assert!(mixed_words(&format!("Git, Claude Code, Ctrl-C, {{count}}, {cyrillic}-Git, Git-{cyrillic}, {cyrillic}\u{2019}Git, 3{cyrillic}")).is_empty());
}

#[test]
fn no_word_of_the_russian_table_mixes_cyrillic_letters_with_letters_of_another_script() {
    let mut wrong = Vec::new();
    for (line, row) in i18n::rows(RU) {
        let cells: Vec<&str> = match row {
            Row::Words { words, .. } => vec![words],
            Row::Counted { forms, .. } => forms.to_vec(),
            Row::Bad => Vec::new(),
        };
        for cell in cells {
            for word in mixed_words(cell) {
                wrong.push(format!(
                    "i18n/ru.tsv:{line}: {word:?} has Cyrillic letters and others in one word: write it with Cyrillic letters only (a Latin C, a, o, e, p, x or y looks the same and is not one)"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

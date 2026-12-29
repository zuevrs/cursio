//! The look into the text of files holds both sides in the one form (`fold::lower`) wherever a line has a letter that is not plain ASCII: words of plain letters find the line
//! that spells them with the dotted capital I or the sign of the Kelvin, and a letter with its mark is found as the one character is.

use super::*;
use crate::testkit::scratch;
use std::fs;
use std::path::{Path, PathBuf};

/// A project of files, each with its text.
fn project(files: &[(&str, &str)]) -> PathBuf {
    let root = scratch::fresh("text-find-folding");
    for (name, text) in files {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    root
}

/// The numbers of the lines that a look tells, file after file.
fn numbers(root: &Path, words: &str) -> Vec<usize> {
    find(root, words, &|| false).files.iter().flat_map(|file| file.lines.iter().map(|line| line.number)).collect()
}

#[test]
fn words_of_plain_letters_find_a_line_that_has_the_dotted_capital_i_or_the_sign_of_the_kelvin() {
    // The dotted capital I is small as `i` and the sign of the Kelvin as `k`, and nobody has a key for either: a line that has one says the word that a person types.
    // The file has a letter that is not ASCII, so that each of its lines is held up in the one form.
    let root = project(&[("a.txt", "first\n\u{130}stanbul is here\nlast\nISTANBUL\n100 \u{212a}elvin\nkelvin\n")]);
    for words in ["istanbul", "ISTANBUL", "\u{130}stanbul", "\u{130}STANBUL"] {
        assert_eq!(numbers(&root, words), [2, 4], "{words:?}");
    }
    for words in ["kelvin", "KELVIN", "\u{212a}elvin"] {
        assert_eq!(numbers(&root, words), [5, 6], "{words:?}");
    }
}

#[test]
fn a_line_with_a_letter_and_its_mark_is_found_as_the_line_with_the_one_character_is() {
    // `café` is one character for the e with its acute on the first line and an e and a mark on the second. They look the same, so whatever finds the one finds the other:
    // `cafe` does either for both of them or for neither.
    let root = project(&[("a.txt", "caf\u{e9} au lait\ncafe\u{301} au lait\ncafe au lait\n")]);
    let plain = numbers(&root, "cafe");
    assert_eq!(plain.contains(&1), plain.contains(&2), "the two spellings of one letter are one: {plain:?}");
    assert!(plain.contains(&3), "{plain:?}");
    for words in ["caf\u{e9}", "cafe\u{301}"] {
        assert_eq!(numbers(&root, words), [1, 2], "{words:?}");
    }
}

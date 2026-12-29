//! What the look into the text of files does with the words of other alphabets, held against the table that every place that matches a person's words is held against
//! (`testkit::text_folding_pairs`). A file is read as bytes and a line that has a letter that is not plain ASCII is held up in the one form with the words (`fold::lower`), so a
//! capital is its small letter, a letter and its mark are one letter, the dotted capital I is an `i`; what it does not do is told in the names that the line of the table is read against.
//! The marks that the row gives (`marks`) are held to the rule of the table: between characters of the row, in order, never empty.

use super::*;
use crate::testkit::scratch;
use crate::testkit::text_folding_pairs::{self as pairs, Outcome, Pair};
use std::fs;
use std::ops::Range;

/// What the look tells of a text that stands on the second line of a file, when the words of the pair are looked for: the row as it is shown, and the letters of it that are marked.
fn in_a_file(pair: &Pair) -> Outcome {
    let root = scratch::fresh("text-find-matrix");
    fs::write(root.join("a.txt"), format!("first line\n{}\nlast line\n", pair.text)).unwrap();
    let found = find(&root, pair.query, &|| false);
    match found.files.first().and_then(|file| file.lines.first()) {
        Some(line) => {
            let places: Vec<Range<usize>> = marks(pair.query, &line.text).into_iter().map(|at| at..at + 1).collect();
            Outcome::found_in(line.text.clone(), pairs::byte_ranges(&line.text, &places))
        }
        None => Outcome::not_found(),
    }
}

#[test]
fn the_look_into_files_finds_the_words_of_the_table_as_a_reader_of_each_alphabet_expects() {
    // The pairs that a reader expects to find and the look does not are the ones whose words are one letter, which are not looked for in files (`LEAST_LETTERS`: a Korean syllable
    // and its three jamo, a letter that has a form of its own for a capital and a numeral), the one that has an invisible letter in the middle of a word, and the one that has a
    // no-break space where the words have a space. The flag of a country across two others is found, which no reader expects.
    let golden = "YYY--YYY-YYYY--YYY--Y-YYYYYYYYY--YY--------Y--Y-YYY-Y--YY--";
    let deviations = [
        "ko_syllable_prefix",
        "ko_jamo_query_for_syllables",
        "dz_capital_for_titlecase",
        "roman_numeral_case",
        "circled_letter_case",
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
        "no_break_space_typed_as_space",
    ];
    pairs::run("text find", golden, &deviations, in_a_file);
}

#[test]
fn a_letter_with_its_mark_is_found_in_either_spelling_and_a_mark_is_never_half_of_it() {
    pairs::spellings("text find", in_a_file);
}

#[test]
fn ten_thousand_lines_of_the_hostile_kinds_are_looked_through_in_a_bounded_time() {
    let text = pairs::entries(10_000).join("\n").into_bytes();
    pairs::within("text find", 8, || {
        for query in pairs::QUERIES {
            // One letter is not looked for (`ß`).
            let Some(needle) = Needle::new(query) else { continue };
            if let Some((lines, more, _)) = scan(&text, &needle) {
                assert!(lines.len() <= MOST_LINES, "{query:?}: {} lines and {more} more", lines.len());
            }
        }
    });
}

//! What the one search (⌘P, ⇧⌘O, ⇧⌘S, the prefixes) does with the words of other alphabets: a title is found by letters in order (`fuzzy`), a
//! second line and the keywords by the beginning of a word (`loose`), a file by its name and its folders, a command that was run by its line.
//! Each is held against the table of `testkit::text_folding_pairs`: what is found, the marks lie between characters of the text that was
//! given and are the letters that were typed, nothing panics, and ten thousand entries are looked through in a bounded time of CPU.
//!
//! The title, the files and the lines fold a letter by letter (`lower`, which is `fold::letter`: `İ` is `i`, and a capital sigma, `σ` and the `ς` that ends a
//! word are one letter, b2728); the second line and the keywords fold the whole text (`fold::lower`: a sigma that ends a word is `ς` in both, and `İ` is `i`
//! with its dot let go). `ё` is never `е` and a letter with a mark is never the letter apart from it; but a letter written as itself and the
//! same letter written as a base and its mark are one letter (fix153 t3: both sides go through `crate::fold` first), and a mark is told of the text
//! as it was given, every character of the letter.
use super::*;
use crate::testkit::text_folding_pairs::{self as pairs, Outcome, Pair};

/// The letters that were typed, as `fuzzy` holds them: in the one form (`crate::fold`), no white space, each folded by itself.
fn typed(query: &str) -> String {
    crate::fold::fold(query).text.chars().filter(|ch| !ch.is_whitespace()).map(lower).collect()
}

/// The one row that `goto::rank` is given. MENDED: the ranker may read its rows a second time (a query typed on the other layout), so what it is given is `Clone`.
fn one_title<'a>(pair: &'a Pair) -> impl Iterator<Item = goto::Cand<'a>> + Clone {
    std::iter::once(goto::Cand { title: pair.text, detail: "", keywords: "" })
}

/// The title of a row, as the palette ranks and marks it.
fn by_title(pair: &Pair) -> Outcome {
    match goto::rank(pair.query, one_title(pair), 10).best.first() {
        Some(found) if found.in_title => Outcome::found(highlight_ranges(pair.text, &title_marks(pair.query, pair.text))),
        Some(_) => Outcome::found(Vec::new()),
        None => Outcome::not_found(),
    }
}

/// The quieter second line of a row: it is found, and never marked.
fn by_second_line(pair: &Pair) -> Outcome {
    let cands = std::iter::once(goto::Cand { title: "", detail: pair.text, keywords: "" });
    if goto::rank(pair.query, cands, 10).best.is_empty() { Outcome::not_found() } else { Outcome::found(Vec::new()) }
}

/// The other words that a row can be found by.
fn by_keywords(pair: &Pair) -> Outcome {
    let cands = std::iter::once(goto::Cand { title: "", detail: "", keywords: pair.text });
    if goto::rank(pair.query, cands, 10).best.is_empty() { Outcome::not_found() } else { Outcome::found(Vec::new()) }
}

/// A file in a folder: the marks of the folders and of the name, as byte ranges of the whole path.
fn by_path(pair: &Pair) -> Outcome {
    let rel = format!("docs/{}", pair.text);
    let ranked = goto::rank_paths(pair.query, std::slice::from_ref(&rel), 10);
    let Some(found) = ranked.best.first() else { return Outcome::not_found() };
    let (in_name, in_dir) = path_marks(pair.query, &rel, found.in_title);
    let cut = rel.rfind('/').map_or(0, |slash| slash + 1);
    let (dir, name) = rel.split_at(cut);
    let mut ranges = highlight_ranges(dir, &in_dir);
    ranges.extend(highlight_ranges(name, &in_name).into_iter().map(|range| range.start + cut..range.end + cut));
    Outcome::found_in(rel, ranges)
}

/// A command that was run, newest first: its line is its title.
fn by_command_line(pair: &Pair) -> Outcome {
    let lines = [pair.text.to_string()];
    if goto::rank_lines(pair.query, &lines, 10).best.is_empty() {
        return Outcome::not_found();
    }
    Outcome::found(highlight_ranges(pair.text, &title_marks(pair.query, pair.text)))
}

/// The marked letters are the letters that were typed, said as the search folds them.
fn assert_marks_are_what_was_typed(surface: &str, outcomes: &[Outcome]) {
    for (pair, outcome) in pairs::PAIRS.iter().zip(outcomes) {
        if !outcome.marked.is_empty() {
            let shown = outcome.shown.as_deref().unwrap_or(pair.text);
            let marked: String = outcome.marked.iter().map(|range| &shown[range.clone()]).collect();
            // fix153 t3: what is marked is of the text as it was given, so a letter that was two characters is marked whole; it is read in the one form.
            assert_eq!(typed(&marked), typed(pair.query), "{surface}: {}: the marks are not the letters that were typed", pair.name);
        }
    }
}

/// What one field of a row is asked for a pair of the table.
type Ask = fn(&Pair) -> Outcome;

/// b2728: a sigma that ends a word is the sigma that stands in the middle of one, and the dotted capital of Turkish is the `i`, in every field of a row and whichever way round: the five
/// pairs of the table that are those, held against the title, the second line, the keywords, a file and a command that was run.
#[test]
fn a_final_sigma_and_the_dotted_capital_are_found_in_each_others_form_in_every_field_of_a_row() {
    let wanted = ["tr_dotted_capital_for_i", "tr_i_for_dotted_capital", "el_final_sigma_for_capital", "el_capital_for_final_sigma", "el_medial_and_final_sigma"];
    let asks: [(&str, Ask); 5] = [("title", by_title), ("second line", by_second_line), ("keywords", by_keywords), ("file", by_path), ("command line", by_command_line)];
    let mut missed = Vec::new();
    for name in wanted {
        let pair = pairs::PAIRS.iter().find(|pair| pair.name == name).expect("a pair of the table");
        for (field, ask) in asks {
            if !ask(pair).found {
                missed.push(format!("{field}: {name}"));
            }
        }
    }
    assert!(missed.is_empty(), "not found: {missed:?}");
}

#[test]
fn a_title_is_found_by_letters_in_order_with_each_letter_folded_by_itself() {
    let golden = "YYY--YYYYYYYY--YYY--Y-YYYYYYYYYYYYY---YY-Y-YY-YYYYYYYYYYYYY";
    let deviations = [
        "flag_across_two_flags",
    ];
    let outcomes = pairs::run("palette title", golden, &deviations, by_title);
    assert_marks_are_what_was_typed("palette title", &outcomes);
}

#[test]
fn a_second_line_is_found_by_the_beginning_of_a_word_with_the_whole_text_folded() {
    // Mended to the new fact (words typed in any order, `goto_terms_tests`): a query of several words that the line does not hold whole is looked for word by word, so five
    // pairs the line spelled in another shape than the query (stacked Vietnamese capitals and the typed one, a no-break space or a line separator for a space) are found now,
    // and the reader found them too: they leave `deviations`. The rest are still lost to the whole-text fold.
    let golden = "YYY--YYY-YYYY--YYY--Y-YYYYYYYYYYYYY---YY-Y----Y---YYY--YYYY";
    let deviations = ["emoji_skin_whole", "flag_whole", "zero_width_space_in_a_word"];
    pairs::run("palette second line", golden, &deviations, by_second_line);
}

#[test]
fn the_keywords_of_a_row_are_found_as_its_second_line_is() {
    // Mended to the new fact, as the second line's pin above says: the keywords are found word by word too, so the same five pairs are found and leave `deviations`.
    let golden = "YYY--YYY-YYYY--YYY--Y-YYYYYYYYYYYYY---YY-Y----Y---YYY--YYYY";
    let deviations = ["emoji_skin_whole", "flag_whole", "zero_width_space_in_a_word"];
    let by_words = pairs::run("palette keywords", golden, &deviations, by_keywords);
    let by_line = pairs::PAIRS.iter().map(by_second_line).collect::<Vec<_>>();
    for ((pair, words), line) in pairs::PAIRS.iter().zip(&by_words).zip(&by_line) {
        assert_eq!(words.found, line.found, "{}: the keywords and the second line are folded by one function", pair.name);
    }
}

#[test]
fn a_file_is_found_by_its_name_and_by_its_folders_with_each_letter_folded_by_itself() {
    let golden = "YYY--YYYYYYYY--YYY--Y-YYYYYYYYYYYYY---YY-Y-YY-YYYYYYYYYYYYY";
    let deviations = [
        "flag_across_two_flags",
    ];
    let outcomes = pairs::run("palette file", golden, &deviations, by_path);
    assert_marks_are_what_was_typed("palette file", &outcomes);
}

#[test]
fn a_command_that_was_run_is_found_by_its_line_with_each_letter_folded_by_itself() {
    let golden = "YYY--YYYYYYYY--YYY--Y-YYYYYYYYYYYYY---YY-Y-YY-YYYYYYYYYYYYY";
    let deviations = [
        "flag_across_two_flags",
    ];
    let outcomes = pairs::run("palette command line", golden, &deviations, by_command_line);
    assert_marks_are_what_was_typed("palette command line", &outcomes);
}

#[test]
fn ten_thousand_rows_files_and_lines_are_looked_through_in_a_bounded_time() {
    let texts = pairs::entries(10_000);
    let paths: Vec<String> = texts.iter().enumerate().map(|(n, text)| format!("src/{}/{text}", n % 40)).collect();
    pairs::within("palette", 10, || {
        for query in pairs::QUERIES {
            let cands = texts.iter().map(|text| goto::Cand { title: text, detail: text, keywords: text });
            let ranked = goto::rank(query, cands, 24);
            assert!(ranked.best.len() <= 24, "{query:?}");
            let ranked = goto::rank_paths(query, &paths, 24);
            assert!(ranked.best.len() <= 24, "{query:?}");
            let ranked = goto::rank_lines(query, &texts, 24);
            assert!(ranked.best.len() <= 24, "{query:?}");
        }
    });
}

#[test]
fn letters_in_order_through_a_long_text_cost_what_the_text_and_the_query_make_together() {
    // The worst text for `fuzzy` is a long run of the first letter that has the second letter only at its very end: every start finds the
    // second letter after reading to the end. The text of a title or of a path is far shorter than this; a command line pasted whole is not.
    // The three counts are one sixteenth apart in size, so the three times say whether the cost grows with the square.
    for len in [4_000usize, 16_000, 64_000] {
        let text = format!("{}s", "i".repeat(len));
        let began = crate::testkit::mutate::thread_cpu_time();
        let found = fuzzy("is", &text);
        let spent = crate::testkit::mutate::thread_cpu_time().saturating_sub(began);
        println!("FOLDING palette long text | {len} letters | {} ms of CPU", spent.as_millis());
        assert!(found.is_some(), "{len}");
        assert!(spent < std::time::Duration::from_secs(20), "{len} letters took {spent:?} of CPU");
    }
}

#[test]
fn the_recent_list_keeps_a_key_as_it_was_given_so_a_word_in_two_forms_or_two_cases_is_two_keys() {
    // The list is ordered by when a key was last used and never by its letters, so a Cyrillic name has no order to be wrong in; what it does
    // compare is the key itself, byte for byte: the same file with `й` as one character and as `и` and a breve is two keys, and so is `Йод` and `йод`.
    let keys = ["file:/p/\u{419}\u{43e}\u{434}.rs", "file:/p/\u{418}\u{306}\u{43e}\u{434}.rs", "file:/p/\u{439}\u{43e}\u{434}.rs"];
    let mut recent = goto::Recent::default();
    for key in keys {
        assert!(recent.touch(key), "{key:?} is a new key");
    }
    assert_eq!(recent.list(), [keys[2], keys[1], keys[0]], "the last used first, and three keys");
    assert!(!recent.touch(keys[2]), "the same bytes are the same key");
}

#[test]
fn a_letter_and_its_mark_apart_are_one_letter_in_every_place_of_the_palette() {
    pairs::spellings("palette title", by_title);
    pairs::spellings("palette second line", by_second_line);
    pairs::spellings("palette keywords", by_keywords);
    pairs::spellings("palette file", by_path);
    pairs::spellings("palette command line", by_command_line);
}

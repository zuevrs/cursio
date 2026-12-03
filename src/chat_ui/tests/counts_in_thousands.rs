//! A count from 1,000 up is written with its commas (b215, fix95 p4): `diff::thousands` is the one way to write a count in the window, and these
//! places of the Thread wrote the number as it came, `1234` and `12345`. One test for each group of places, each with the two sizes that a turn
//! that formatted a whole project or made a lockfile reaches. A number that cannot reach 1,000 (a pane count, a page count) is not here.

use super::*;

/// The sizes, as numbers and as they are written.
const BIG: [(usize, &str); 2] = [(1_234, "1,234"), (12_345, "12,345")];

#[test]
fn the_count_of_changed_lines_of_a_row_a_card_and_its_list_has_its_commas() {
    let theme = Theme::new(Appearance::Dark);
    for (count, said) in BIG {
        // The sign of the lines taken away is told as a real minus whichever glyph the Thread draws (b4869): what is held is the comma.
        let words: Vec<String> = rows::count_pieces((count, count), theme).into_iter().map(|(words, _)| words.replace('-', "\u{2212}")).collect();
        assert_eq!(words, [format!("+{said}"), format!("\u{2212}{said}")], "the count {count}");
    }
}

#[test]
fn the_way_to_the_whole_of_a_print_and_the_rows_for_lines_that_are_left_out_have_their_commas() {
    for (count, said, twice) in [(1_234_usize, "1,234", "2,468"), (12_345, "12,345", "24,690")] {
        assert_eq!(rows::all_words(count, 0), format!("Show all {said} lines"));
        assert_eq!(rows::all_words(count, count), format!("Show {said} of {twice} lines"));
        assert_eq!(rows::gap_words(&Detail::Skip(count)), Some(format!("{said} unchanged lines")));
        assert_eq!(rows::gap_words(&Detail::More(count)), Some(format!("{said} more lines")));
        assert_eq!(rows::gap_words(&Detail::Left(count)), Some(format!("{said} lines left out")));
    }
    // A row that is not a gap says none, and a small number is written as it was.
    assert_eq!(rows::gap_words(&Detail::Output("x".into())), None);
    assert_eq!(rows::gap_words(&Detail::Skip(999)), Some("999 unchanged lines".to_string()));
}

#[test]
fn what_a_turn_changed_is_said_with_commas_in_the_card_at_its_end() {
    for (count, said) in BIG {
        assert_eq!(turn::changed_words(count), format!("{said} files changed"));
        assert_eq!(turn::more_words(count), format!("and {said} more in Review"));
        assert_eq!(turn::show_more_words(count), format!("Show {said} more"));
    }
}

#[test]
fn the_weight_of_an_attached_file_and_the_pill_of_a_revert_have_their_commas() {
    for (count, said) in BIG {
        assert_eq!(cards::weight_words(None, Some(count)).as_deref(), Some(format!("{said} lines").as_str()));
        let names: Vec<String> = (0..count).map(|at| format!("f{at}")).collect();
        assert_eq!(cards::dirty_words(&names), format!("{said} dirty files would be overwritten"));
        assert_eq!(cards::and_more_words(count), format!("and {said} more"));
    }
    // One dirty file is said by its name.
    assert_eq!(cards::dirty_words(&["a.rs".to_string()]), "Dirty file conflicts: a.rs");
}

#[test]
fn what_a_search_a_hunk_a_table_and_a_helper_say_of_their_numbers_has_commas() {
    for (count, said) in BIG {
        assert_eq!(rich::results_words(count), format!("{said} results"));
        assert_eq!(rich::more_places_words(count), format!("\u{2026} {said} more places"));
        assert_eq!(rich::skip_words(count), format!("+{said} lines"));
        assert_eq!(rich::metrics_words(count as u64, count as u64), format!("{said} tools \u{b7} {said} tokens"));
        assert_eq!(visual::about_words(count, false, 3), format!("{said} rows \u{b7} 3 columns"));
        assert_eq!(visual::about_words(count, true, count), format!("{said}+ rows \u{b7} {said} columns"));
    }
    assert_eq!((rich::results_words(0).as_str(), rich::results_words(1).as_str()), ("No results", "1 result"));
    assert_eq!(visual::about_words(1, false, 1), "1 row \u{b7} 1 column");
}

#[test]
fn the_pill_of_a_patch_that_is_attached_has_its_commas() {
    for (count, said) in [(1_234_usize, "1,234"), (12_345, "12,345")] {
        assert_eq!(context::diff_label(count, count * 2, count * 3, false), format!("{said} files +{} -{}", crate::diff::thousands(count * 2), crate::diff::thousands(count * 3)));
    }
    assert_eq!(context::diff_label(1_234, 0, 12_345, true), "Branch: 1,234 files +0 -12,345");
    // One file is said as one, and a small count as it was.
    assert_eq!(context::diff_label(1, 999, 1, false), "1 file +999 -1");
}

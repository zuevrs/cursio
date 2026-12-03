//! The words of the column cut where their tables are (`cut_at_tables`, b4543): the table is a plate that stands out of the edge of the words, so it is a view of its own,
//! and the words round it are the views that keep the edge. The window's side of it is `window_tests/table_edges.rs`.

use super::cut_at_tables;

/// The parts as the text of each and whether it is a table.
fn parts_of(text: &str) -> Vec<(&str, bool)> {
    cut_at_tables(text).expect("a text with a table in it").into_iter().map(|(place, table)| (&text[place], table)).collect()
}

const GRID: &str = "| Date | Commit |\n| --- | --- |\n| 2026-11-05 | 0a1b2c3 |\n| 2026-11-04 | 9fceb02 |";

#[test]
fn a_table_between_two_paragraphs_is_cut_out_with_the_words_on_each_side() {
    let text = format!("Here is what changed:\n\n{GRID}\n\nThat is all of it.");
    assert_eq!(parts_of(&text), vec![("Here is what changed:", false), (GRID, true), ("That is all of it.", false)]);
}

#[test]
fn a_table_at_the_start_or_the_end_of_the_words_has_no_words_on_that_side() {
    assert_eq!(parts_of(&format!("{GRID}\n\nAfter it.")), vec![(GRID, true), ("After it.", false)]);
    assert_eq!(parts_of(&format!("Before it.\n\n{GRID}\n")), vec![("Before it.", false), (GRID, true)]);
    assert_eq!(parts_of(GRID), vec![(GRID, true)], "the whole of the words is the table: one part, and no words");
    assert_eq!(parts_of(&format!("\n\n{GRID}\n\n\n")), vec![(GRID, true)], "blank lines are no words");
}

#[test]
fn two_tables_are_cut_apart_and_the_words_between_them_are_kept() {
    let other = "| A | B |\n|---|---|\n| 1 | 2 |";
    let text = format!("One.\n\n{GRID}\n\nBetween the two.\nOn two lines.\n\n{other}\n\nLast.");
    assert_eq!(
        parts_of(&text),
        vec![("One.", false), (GRID, true), ("Between the two.\nOn two lines.", false), (other, true), ("Last.", false)]
    );
}

#[test]
fn a_table_that_leans_on_the_line_over_it_is_cut_at_its_head() {
    // GFM lets a table interrupt a paragraph: the line over the head is words, and the head is where the table begins.
    let text = format!("The numbers:\n{GRID}\nand more words.");
    assert_eq!(parts_of(&text), vec![("The numbers:", false), (GRID, true), ("and more words.", false)]);
}

#[test]
fn the_rows_of_a_table_that_have_no_pipe_at_the_start_are_in_the_table() {
    let bare = "Skill | what it gives\n--- | ---\n**one** | first\n_two_ | second";
    assert_eq!(parts_of(&format!("Before.\n\n{bare}\n\nAfter.")), vec![("Before.", false), (bare, true), ("After.", false)]);
}

#[test]
fn a_table_that_is_being_said_is_cut_as_far_as_it_is_there() {
    let half = "| Date | Commit |\n| --- | --- |\n| 2026-11-05 | 0a1b";
    assert_eq!(parts_of(&format!("Before.\n\n{half}")), vec![("Before.", false), (half, true)]);
    // A head with its delimiter row and no rows is a table already: the library draws the head.
    let head = "| Date | Commit |\n| --- | --- |";
    assert_eq!(parts_of(&format!("Before.\n\n{head}")), vec![("Before.", false), (head, true)]);
}

#[test]
fn what_is_no_table_is_not_cut() {
    assert_eq!(cut_at_tables(""), None);
    assert_eq!(cut_at_tables("Words with no pipe in them.\n\nAnd another paragraph."), None);
    assert_eq!(cut_at_tables("a | b | c\nis a line with pipes in it, and no table\n"), None);
    // A table in a block of code is code, and a block of code is no place to cut.
    assert_eq!(cut_at_tables("```\n| Date | Commit |\n| --- | --- |\n| 2026-11-05 | 0a1b2c3 |\n```\n"), None);
}

#[test]
fn a_table_after_a_block_of_code_is_cut_and_the_code_is_not() {
    let text = format!("```\n| x | y |\n| - | - |\n```\n\n{GRID}");
    assert_eq!(parts_of(&text), vec![("```\n| x | y |\n| - | - |\n```", false), (GRID, true)]);
}

#[test]
fn the_parts_lie_in_order_and_the_text_between_them_is_blank() {
    let text = format!("  Indented words.\r\n\r\n{GRID}\r\n\r\nLast words.  \r\n");
    let places = cut_at_tables(&text).unwrap();
    let mut end = 0;
    for (place, _) in &places {
        assert!(place.start >= end, "no part begins before the one over it ended");
        assert!(text[end..place.start].trim().is_empty(), "only blank lines lie between two parts: {:?}", &text[end..place.start]);
        end = place.end;
    }
    assert!(text[end..].trim().is_empty(), "nothing but blank is left after the last part");
    // The words keep the room that their first line stands in, and lose the room after their last.
    assert_eq!(&text[places[0].0.clone()], "  Indented words.");
    assert_eq!(&text[places[2].0.clone()], "Last words.");
}

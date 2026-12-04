//! What `cursio` does when it is told the name of a pane or a tab in other alphabets (`cursio send NAME`, `cursio tab focus NAME`): the name is
//! looked for whole and then as the beginning of a name that no other has, each folded as a whole (`fold::lower`: small letters, a letter and its
//! mark written apart are the letter, `İ` is `i`, a sigma that ends a word is `ς`). A name is found by its beginning only, so a query that is in the middle of one is not it, and that is said here
//! in the one pair that is in the middle (`line_separator_between_words`). The name that is looked in is what the entry made of it
//! (`wire::tidy_name` for a pane, `tabs::clean_name` for a tab: a line separator is a blank there and a mark that turns the text round is gone),
//! because a name never gets here as it was typed.
use super::*;
use crate::testkit::text_folding_pairs::{self as pairs, Outcome, Pair};
use crate::wire::pane_info_for_test;

fn in_a_pane_name(pair: &Pair) -> Outcome {
    let Some(name) = crate::wire::tidy_name(pair.text) else { return Outcome::not_found() };
    let mut pane = pane_info_for_test(7);
    pane.name = Some(name);
    if find(&[pane], pair.query).is_ok() { Outcome::found(Vec::new()) } else { Outcome::not_found() }
}

#[cfg(feature = "gui")]
fn in_a_tab_name(pair: &Pair) -> Outcome {
    let Some(name) = crate::tab_names::clean_name(pair.text) else { return Outcome::not_found() };
    let tabs = [TabSummary { tab: 3, name: Some(name), panes: vec![7], folder: None }];
    if find_tab(&tabs, pair.query).is_ok() { Outcome::found(Vec::new()) } else { Outcome::not_found() }
}

#[test]
fn a_pane_is_named_by_its_whole_name_or_the_beginning_of_it_folded_as_a_whole() {
    let golden = "YYY--YYY-YYYY--YYY--Y-YYYYYY---YYYY---YY-Y-YY-Y-Y-Y-YY-----";
    let deviations = [
        "vi_stacked_capital",
        "vi_stacked_apart_in_text",
        "vi_stacked_apart_in_query",
        "zero_width_space_in_a_word",
        "byte_order_mark_before_text",
        "line_separator_between_words",
        "no_break_space_typed_as_space",
    ];
    pairs::run("pane name", golden, &deviations, in_a_pane_name);
}

#[cfg(feature = "gui")]
#[test]
fn a_tab_is_named_by_its_whole_name_or_the_beginning_of_it_folded_as_a_whole() {
    // Mended to the NEW fact (b4904): a tab's name keeps the joiners that hold the members of a family of emoji together (`tabs::clean_name`), so the family is found by the family
    // and `family_whole` is no longer a pair that the line does not find.
    let golden = "YYY--YYY-YYYY--YYY--Y-YYYYYYYYYYYYY---YY-Y-YY-Y-Y-Y-YYYY-YY";
    let deviations = ["line_separator_between_words"];
    pairs::run("tab name", golden, &deviations, in_a_tab_name);
}

/// b2729: a name is held up against the query in the one form (`fold::lower`), as the other places that look for a person's words do: a letter written as itself and the same letter
/// written as a letter and its mark are one letter, in the name of a pane and in the name of a tab, whichever of the two the name has and whichever the person types.
#[test]
fn a_pane_or_a_tab_is_found_by_a_name_whose_letters_are_written_apart_and_the_other_way_round() {
    let (one, apart) = ("\u{419}\u{43e}\u{434}", "\u{418}\u{306}\u{43e}\u{434}");
    let (syllables, jamo) = ("\u{d55c}\u{ad6d}", "\u{1112}\u{1161}\u{11ab}\u{1100}\u{116e}\u{11a8}");
    let (stacked, apart_stacked) = ("\u{1ea4}n", "\u{c2}\u{301}n");
    for (name, query) in [(one, apart), (apart, one), (syllables, jamo), (jamo, syllables), (stacked, apart_stacked), (apart_stacked, stacked)] {
        let mut pane = pane_info_for_test(7);
        pane.name = Some(name.to_string());
        assert_eq!(find(&[pane], query).map(|found| found.id), Ok(7), "the pane {name:?} for {query:?}");
        let tabs = [TabSummary { tab: 3, name: Some(name.to_string()), panes: vec![7], folder: None }];
        assert_eq!(find_tab(&tabs, query).map(|found| found.tab), Ok(3), "the tab {name:?} for {query:?}");
    }
}

#[test]
fn a_tab_that_is_the_beginning_of_another_is_found_whole_in_any_alphabet_by_the_command_line() {
    // The tool of an agent (`mcp::tab_panes_meant`) takes it the same way (b2729): its test says so.
    let tab = |tab: u32, name: &str| TabSummary { tab, name: Some(name.into()), panes: vec![tab + 3], folder: None };
    let tabs = [tab(1, "\u{419}\u{43e}\u{434}"), tab(2, "\u{419}\u{43e}\u{434}\u{43b}\u{44c}")];
    assert_eq!(find_tab(&tabs, "\u{439}\u{43e}\u{434}").map(|found| found.tab), Ok(1));
}

#[test]
fn ten_thousand_panes_are_looked_through_in_a_bounded_time() {
    let panes: Vec<PaneInfo> = pairs::entries(10_000)
        .into_iter()
        .enumerate()
        .map(|(n, name)| PaneInfo { name: Some(name), ..pane_info_for_test(n as u32 + 1) })
        .collect();
    pairs::within("pane name", 8, || {
        for query in pairs::QUERIES {
            let _ = find(&panes, query);
        }
    });
}

#[test]
fn the_table_of_panes_has_each_column_at_one_cell_in_every_row_whatever_room_a_name_takes() {
    let panes: Vec<PaneInfo> = pairs::COLUMN_NAMES
        .iter()
        .enumerate()
        .map(|(n, name)| PaneInfo { name: Some(name.to_string()), process: "zsh@".into(), ..pane_info_for_test(n as u32 + 1) })
        .collect();
    let text = table(&panes, None);
    let at: Vec<usize> = text.lines().skip(1).map(|line| pairs::cell_of(line, "zsh@")).collect();
    assert!(at.windows(2).all(|two| two[0] == two[1]), "the program starts at one cell in every row: {at:?}\n{text}");
}

//! What the tools of an agent do when they are told the name of a pane or a tab in other alphabets (`pane_meant`, `tab_panes_meant`): the name is
//! looked for whole and then as the beginning of a name that no other has. The pane's name is made small as a whole (`str::to_lowercase`) for the
//! whole and for the beginning; the tab's name is made small as a whole for the beginning, but its WHOLE name is compared with
//! `eq_ignore_ascii_case`, so a name of another alphabet is whole only in the very case it was made in (pinned by the last test here). The name
//! that is looked in is what the entry made of it (`wire::tidy_name` for a pane, `tabs::clean_name` for a tab), because a name never gets here as
//! it was typed.
use super::*;
use crate::testkit::text_folding_pairs::{self as pairs, Outcome, Pair};
use serde_json::json;

fn in_a_pane_name(pair: &Pair) -> Outcome {
    let Some(name) = crate::wire::tidy_name(pair.text) else { return Outcome::not_found() };
    if pane_meant(&json!([{"pane": 7, "name": name}]), pair.query) == Some(7) { Outcome::found(Vec::new()) } else { Outcome::not_found() }
}

#[cfg(feature = "gui")]
fn in_a_tab_name(pair: &Pair) -> Outcome {
    let Some(name) = crate::tabs::clean_name(pair.text) else { return Outcome::not_found() };
    if tab_panes_meant(&json!([{"tab": 3, "name": name, "panes": [7]}]), pair.query) == Some(vec![7]) { Outcome::found(Vec::new()) } else { Outcome::not_found() }
}

#[test]
fn a_tool_names_a_pane_by_its_whole_name_or_the_beginning_of_it_folded_as_a_whole() {
    let golden = "YYY--Y---Y--Y--YYY--Y-YYYYYY---Y--Y---YY-Y-YY-Y-Y-Y-YY-----";
    let deviations = [
        "ru_short_i_two_in_text",
        "ru_short_i_two_in_query",
        "tr_dotted_capital_for_i",
        "tr_i_for_dotted_capital",
        "vi_stacked_capital",
        "vi_stacked_apart_in_text",
        "vi_stacked_apart_in_query",
        "ko_jamo_query_for_syllables",
        "ko_syllable_query_for_jamo",
        "zero_width_space_in_a_word",
        "byte_order_mark_before_text",
        "line_separator_between_words",
        "no_break_space_typed_as_space",
    ];
    pairs::run("mcp pane name", golden, &deviations, in_a_pane_name);
}

#[cfg(feature = "gui")]
#[test]
fn a_tool_names_a_tab_by_the_beginning_of_its_name_folded_as_a_whole() {
    // Unlike `cursio tab focus`, which says there is no tab 1, the tool goes on to the names when no tab has the number it was given, so `1` finds
    // a tab whose name begins with a keycap one (pair 52, a choice: the one letter of this line that differs from the command line's).
    let golden = "YYY--Y---Y--Y--YYY--Y-YYYYYYY--Y--Y---YY-Y-YY---Y-YYYYYY-YY";
    let deviations = [
        "ru_short_i_two_in_text",
        "ru_short_i_two_in_query",
        "tr_dotted_capital_for_i",
        "tr_i_for_dotted_capital",
        "vi_stacked_apart_in_text",
        "vi_stacked_apart_in_query",
        "ko_jamo_query_for_syllables",
        "ko_syllable_query_for_jamo",
        "family_whole",
        "line_separator_between_words",
    ];
    pairs::run("mcp tab name", golden, &deviations, in_a_tab_name);
}

#[test]
fn the_whole_name_of_a_tab_beats_a_longer_one_that_begins_with_it_in_the_letters_of_ascii_only() {
    // `cursio tab focus` (`control::find_tab`) takes the whole name first in any alphabet. The tool of an agent compares the whole name with
    // `eq_ignore_ascii_case`: a Latin name is whole in any case, a name of another alphabet only in the case it was made in, and typed in small
    // letters it is the beginning of two tabs and is refused. This pins what is, and the day the tool follows the command line this line is mended.
    let latin = json!([{"tab": 1, "name": "Iod", "panes": [4]}, {"tab": 2, "name": "Iodine", "panes": [5]}]);
    assert_eq!(tab_panes_meant(&latin, "iod"), Some(vec![4]), "a Latin name in other letters is whole");
    let cyrillic = json!([{"tab": 1, "name": "\u{419}\u{43e}\u{434}", "panes": [4]}, {"tab": 2, "name": "\u{419}\u{43e}\u{434}\u{43b}\u{44c}", "panes": [5]}]);
    assert_eq!(tab_panes_meant(&cyrillic, "\u{419}\u{43e}\u{434}"), Some(vec![4]), "a name typed as it was made is whole");
    assert_eq!(tab_panes_meant(&cyrillic, "\u{439}\u{43e}\u{434}"), None, "in small letters it is the beginning of two");
    let panes = json!([{"pane": 4, "name": "\u{419}\u{43e}\u{434}"}, {"pane": 5, "name": "\u{419}\u{43e}\u{434}\u{43b}\u{44c}"}]);
    assert_eq!(pane_meant(&panes, "\u{439}\u{43e}\u{434}"), Some(4), "a pane is whole in small letters, as the command line takes it");
}

#[test]
fn ten_thousand_panes_and_tabs_are_looked_through_in_a_bounded_time() {
    let names = pairs::entries(10_000);
    let panes = serde_json::Value::Array(names.iter().enumerate().map(|(n, name)| json!({"pane": n + 1, "name": name})).collect());
    let tabs = serde_json::Value::Array(names.iter().enumerate().map(|(n, name)| json!({"tab": n + 1, "name": name, "panes": [n + 1]})).collect());
    pairs::within("mcp pane name", 8, || {
        for query in pairs::QUERIES {
            let _ = pane_meant(&panes, query);
        }
    });
    pairs::within("mcp tab name", 8, || {
        for query in pairs::QUERIES {
            let _ = tab_panes_meant(&tabs, query);
        }
    });
}

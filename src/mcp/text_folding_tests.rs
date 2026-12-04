//! What the tools of an agent do when they are told the name of a pane or a tab in other alphabets (`pane_meant`, `tab_panes_meant`): the name is
//! looked for whole and then as the beginning of a name that no other has. The name of a pane and the name of a tab are folded as a whole in the
//! one form (`fold::lower`), for the whole and for the beginning, as `cursio send` and `cursio tab focus` take them (b2729: the whole name of a tab
//! was compared with `eq_ignore_ascii_case`, so a name of another alphabet was whole only in the very case it was made in, and the names of a
//! letter and its mark written apart were two). The name that is looked in is what the entry made of it (`wire::tidy_name` for a pane,
//! `tabs::clean_name` for a tab), because a name never gets here as it was typed.
use super::*;
use crate::testkit::text_folding_pairs::{self as pairs, Outcome, Pair};
use serde_json::json;

fn in_a_pane_name(pair: &Pair) -> Outcome {
    let Some(name) = crate::wire::tidy_name(pair.text) else { return Outcome::not_found() };
    if pane_meant(&json!([{"pane": 7, "name": name}]), pair.query) == Some(7) { Outcome::found(Vec::new()) } else { Outcome::not_found() }
}

#[cfg(feature = "gui")]
fn in_a_tab_name(pair: &Pair) -> Outcome {
    let Some(name) = crate::tab_names::clean_name(pair.text) else { return Outcome::not_found() };
    if tab_panes_meant(&json!([{"tab": 3, "name": name, "panes": [7]}]), pair.query) == Some(vec![7]) { Outcome::found(Vec::new()) } else { Outcome::not_found() }
}

#[test]
fn a_tool_names_a_pane_by_its_whole_name_or_the_beginning_of_it_folded_as_a_whole() {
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
    pairs::run("mcp pane name", golden, &deviations, in_a_pane_name);
}

#[cfg(feature = "gui")]
#[test]
fn a_tool_names_a_tab_by_the_beginning_of_its_name_folded_as_a_whole() {
    // Unlike `cursio tab focus`, which says there is no tab 1, the tool goes on to the names when no tab has the number it was given, so `1` finds
    // a tab whose name begins with a keycap one (pair 52, a choice: the one letter of this line that differs from the command line's).
    // Mended to the NEW fact (b4904): a tab's name keeps the joiners that hold the members of a family of emoji together (`tabs::clean_name`), so the family is found by the family
    // and `family_whole` is no longer a pair that the line does not find.
    let golden = "YYY--YYY-YYYY--YYY--Y-YYYYYYYYYYYYY---YY-Y-YY-Y-Y-YYYYYY-YY";
    let deviations = ["line_separator_between_words"];
    pairs::run("mcp tab name", golden, &deviations, in_a_tab_name);
}

#[test]
fn the_whole_name_of_a_tab_beats_a_longer_one_that_begins_with_it_in_any_alphabet() {
    // `cursio tab focus` (`control::find_tab`) takes the whole name first in any alphabet, and the tool of an agent now does the same (b2729: it
    // compared the whole name with `eq_ignore_ascii_case`, so a name of another alphabet was whole only in the case it was made in, and typed in
    // small letters it was the beginning of two tabs and was refused).
    let latin = json!([{"tab": 1, "name": "Iod", "panes": [4]}, {"tab": 2, "name": "Iodine", "panes": [5]}]);
    assert_eq!(tab_panes_meant(&latin, "iod"), Some(vec![4]), "a Latin name in other letters is whole");
    let cyrillic = json!([{"tab": 1, "name": "\u{419}\u{43e}\u{434}", "panes": [4]}, {"tab": 2, "name": "\u{419}\u{43e}\u{434}\u{43b}\u{44c}", "panes": [5]}]);
    assert_eq!(tab_panes_meant(&cyrillic, "\u{419}\u{43e}\u{434}"), Some(vec![4]), "a name typed as it was made is whole");
    assert_eq!(tab_panes_meant(&cyrillic, "\u{439}\u{43e}\u{434}"), Some(vec![4]), "in small letters it is whole too, as a Latin name is");
    let panes = json!([{"pane": 4, "name": "\u{419}\u{43e}\u{434}"}, {"pane": 5, "name": "\u{419}\u{43e}\u{434}\u{43b}\u{44c}"}]);
    assert_eq!(pane_meant(&panes, "\u{439}\u{43e}\u{434}"), Some(4), "a pane is whole in small letters, as the command line takes it");
}

/// b2729: the tools hold the name up against what they are told in the one form (`fold::lower`), as `cursio send` and `cursio tab focus` do: a letter written apart is the letter, and
/// the WHOLE name of a tab is its name in any case of any alphabet (a tab called `Проект` is whole for `проект`, and `Проект два` is not what it is the beginning of).
#[test]
fn a_tool_finds_a_pane_and_a_tab_by_a_name_whose_letters_are_written_apart_and_a_tab_by_its_whole_name_in_small_letters() {
    let (one, apart) = ("\u{419}\u{43e}\u{434}", "\u{418}\u{306}\u{43e}\u{434}");
    let (syllables, jamo) = ("\u{d55c}\u{ad6d}", "\u{1112}\u{1161}\u{11ab}\u{1100}\u{116e}\u{11a8}");
    for (name, query) in [(one, apart), (apart, one), (syllables, jamo), (jamo, syllables)] {
        assert_eq!(pane_meant(&json!([{"pane": 7, "name": name}]), query), Some(7), "the pane {name:?} for {query:?}");
        assert_eq!(tab_panes_meant(&json!([{"tab": 3, "name": name, "panes": [7]}]), query), Some(vec![7]), "the tab {name:?} for {query:?}");
    }
    let project = "\u{41f}\u{440}\u{43e}\u{435}\u{43a}\u{442}";
    let tabs = json!([{"tab": 1, "name": project, "panes": [4]}, {"tab": 2, "name": format!("{project} \u{434}\u{432}\u{430}"), "panes": [5]}]);
    for query in [project.to_lowercase(), project.to_uppercase(), project.to_string()] {
        assert_eq!(tab_panes_meant(&tabs, &query), Some(vec![4]), "the tab {project:?} is whole for {query:?}, though another tab's name begins with it");
    }
    assert_eq!(tab_panes_meant(&tabs, &format!("{} \u{434}", project.to_lowercase())), Some(vec![5]), "the beginning of the one name that begins so is still enough");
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

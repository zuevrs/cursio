//! The last words of a tab in its row at the side: as they were said, with no quotes of ours round them, and in the row of a stack of panes by the pane that said them (A1572).

use super::*;

fn said(text: &str, who: &str) -> Facts {
    Facts { last: Some(Last { text: text.to_string(), who: who.to_string(), at: Some(100) }), ..Facts::default() }
}

fn last_only() -> Shown {
    Shown::none().with(Fact::Last, true)
}

#[test]
fn a_stack_says_who_said_the_last_words_and_a_tab_of_one_pane_leaves_that_out() {
    let facts = said("Done!", "dsh");
    assert_eq!(plain(&line_by(&facts, last_only(), 40, true)), "dsh \u{b7} Done!");
    assert_eq!(plain(&line_by(&facts, last_only(), 40, false)), "Done!", "the one agent of a tab of one pane is the tab's own");
    assert_eq!(plain(&line(&facts, last_only(), 40)), "Done!");
    // Nobody to say it: the words stand alone, in a stack too.
    assert_eq!(plain(&line_by(&said("Done!", " "), last_only(), 40, true)), "Done!");
}

#[test]
fn the_name_of_who_spoke_is_never_the_part_that_is_cut() {
    let facts = said("A long answer that does not fit", "dsh");
    for room in 8..40 {
        let text = plain(&line_by(&facts, last_only(), room, true));
        assert!(text.chars().count() <= room, "{room}: {text}");
        assert!(text.is_empty() || text.starts_with("dsh \u{b7} "), "{room}: the name stands whole before the words: {text}");
    }
}

#[test]
fn no_quotes_of_ours_go_round_the_words_and_a_quote_in_them_is_the_speakers() {
    let facts = said("\"quoted\" and plain", "claude");
    let line = plain(&line(&facts, last_only(), 60));
    assert_eq!(line, "\"quoted\" and plain");
    let plain_words = plain(&line_by(&said("no quotes here", "claude"), last_only(), 60, false));
    assert!(!plain_words.contains('"') && !plain_words.contains('\u{201c}'), "{plain_words}");
    // The card's row says them as they were said too.
    let rows = card(&said("no quotes here", "claude"), 1_000);
    assert_eq!(rows.iter().find(|row| row.label == "Last").map(|row| row.value.as_str()), Some("no quotes here"));
}

#[test]
fn words_that_are_empty_are_no_preview() {
    assert!(line_by(&said("  ", "dsh"), last_only(), 40, true).is_empty());
    assert!(line_by(&said("", ""), last_only(), 40, false).is_empty());
}

#[test]
fn words_said_more_than_a_day_ago_are_no_preview_and_words_of_no_known_time_are_kept() {
    let now = 1_000_000;
    let at = |at: Option<u64>| Facts { last: Some(Last { text: "Done".into(), who: "dsh".into(), at }), ..Facts::default() };
    assert!(at(Some(now - 60)).fresh(now).last.is_some(), "a minute old is news");
    assert!(at(Some(now - PREVIEW_STALE)).fresh(now).last.is_some(), "a day to the second is still news");
    assert!(at(Some(now - PREVIEW_STALE - 1)).fresh(now).last.is_none(), "older than a day is history");
    assert!(at(None).fresh(now).last.is_some(), "nothing says words of no known time are old");
    assert!(at(Some(now + 5)).fresh(now).last.is_some(), "a clock that is a little behind does not make news stale");
    // The rest of the facts go with it either way.
    let all = Facts { ports: vec![3000], ..at(Some(1)) };
    assert_eq!(all.fresh(now).ports, vec![3000]);
}

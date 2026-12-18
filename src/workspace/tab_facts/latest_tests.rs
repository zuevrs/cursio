//! The last words of a tab are the latest of any of its panes, with the name of the one that said them (A1572).

use super::*;

fn said(who: &str, at: Option<u64>) -> Last {
    Last { text: format!("{who} says"), who: who.to_string(), at }
}

#[test]
fn the_latest_of_the_panes_speaks_for_the_tab_and_not_the_pane_in_front() {
    // The pane in front (pi) first, as `tab_facts_of` lists them; the other agent (dsh) answered later.
    let latest = latest_of([said("pi", Some(100)), said("dsh", Some(160))]).expect("someone spoke");
    assert_eq!((latest.who.as_str(), latest.text.as_str()), ("dsh", "dsh says"));
    // The other way round it is the front pane's.
    assert_eq!(latest_of([said("pi", Some(200)), said("dsh", Some(160))]).map(|last| last.who), Some("pi".to_string()));
}

#[test]
fn without_news_the_pane_in_front_keeps_the_say_as_it_always_had() {
    // The same time, and no time at all for either: the first of them, which the one in front leads.
    assert_eq!(latest_of([said("pi", Some(100)), said("dsh", Some(100))]).map(|last| last.who), Some("pi".to_string()));
    assert_eq!(latest_of([said("pi", None), said("dsh", None)]).map(|last| last.who), Some("pi".to_string()));
    // Words that were there when the window began are older than any this window saw come.
    assert_eq!(latest_of([said("pi", None), said("dsh", Some(1))]).map(|last| last.who), Some("dsh".to_string()));
    assert_eq!(latest_of([said("pi", Some(1)), said("dsh", None)]).map(|last| last.who), Some("pi".to_string()));
}

#[test]
fn a_pane_that_said_nothing_leaves_the_say_to_the_others_and_none_says_none() {
    assert_eq!(latest_of([said("dsh", Some(5))]).map(|last| last.who), Some("dsh".to_string()));
    assert!(latest_of(Vec::new()).is_none());
}

#[test]
fn the_pane_that_said_the_latest_words_is_found_by_the_rule_that_finds_the_words() {
    // The card of a stack puts the words under the name of this pane: it is the one whose words `latest_of` gives, and of two said together the first.
    let lasts = [(1, said("pi", Some(100))), (2, said("dsh", Some(160))), (3, said("omp", Some(160)))];
    assert_eq!(latest_with_pane(lasts.clone()).map(|(pane, last)| (pane, last.who)), Some((2, "dsh".to_string())));
    assert_eq!(latest_with_pane([(4, said("pi", None)), (5, said("dsh", None))]).map(|(pane, _)| pane), Some(4));
    assert!(latest_with_pane(Vec::new()).is_none());
    assert_eq!(latest_with_pane(lasts.clone()).map(|(_, last)| last), latest_of(lasts.map(|(_, last)| last)));
}

fn said_facts(text: &str, who: &str) -> Facts {
    Facts { last: Some(Last { text: text.to_string(), who: who.to_string(), at: Some(900) }), ..Facts::default() }
}

#[test]
fn the_preview_of_a_row_hides_an_address_only_while_the_window_hides_what_is_private() {
    let now = 1_000;
    let facts = said_facts("Write to ann@example.com when it is done", "dsh");
    let shown = preview_of(&facts, now, false);
    assert_eq!(shown.last.as_ref().map(|last| last.text.as_str()), Some("Write to ann@example.com when it is done"));
    assert!(matches!(shown, std::borrow::Cow::Borrowed(_)), "nothing to change, nothing copied");
    let hidden = preview_of(&facts, now, true);
    let text = hidden.last.as_ref().map(|last| last.text.clone()).unwrap_or_default();
    assert!(text.contains(crate::privacy::EMAIL_MASK) && !text.contains("ann@example.com"), "{text}");
    // Words with no address are left alone while hiding, and who said them is not touched.
    assert!(matches!(preview_of(&said_facts("All done", "dsh"), now, true), std::borrow::Cow::Borrowed(_)));
    assert_eq!(hidden.last.as_ref().map(|last| last.who.as_str()), Some("dsh"));
}

#[test]
fn the_preview_of_a_row_is_no_preview_of_what_was_said_more_than_a_day_ago() {
    let facts = Facts { last: Some(Last { text: "Done".into(), who: "dsh".into(), at: Some(100) }), ..Facts::default() };
    assert!(preview_of(&facts, 100 + crate::facts::PREVIEW_STALE + 1, true).last.is_none());
    assert!(preview_of(&facts, 100 + 60, true).last.is_some());
}

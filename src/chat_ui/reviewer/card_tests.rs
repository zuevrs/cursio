//! What a card of a review says (item 4 of `build235_review_with_another_agent`): its name, the words it shows closed and open, and what `Send to` quotes into the field.

use super::card::*;
use super::verdicts::{State, TurnKey, Verdict};

fn card(state: State) -> Verdict {
    Verdict { id: 1, turn: TurnKey { n: 1, fp: 1 }, agent: "codex".into(), who: "Codex".into(), state }
}

#[test]
fn a_card_is_named_by_who_reviewed_who_is_reading_and_who_could_not() {
    assert_eq!(title_of(&card(State::Said("x".into()))), "Reviewed by Codex");
    assert_eq!(title_of(&card(State::Reading)), "Reviewing with Codex");
    assert_eq!(title_of(&card(State::Failed("it failed".into()))), "Codex could not review");
}

#[test]
fn closed_it_shows_the_first_paragraph_and_open_all_of_the_answer() {
    let answer = "The change drops a check.\n\nA second thing.\n\nA third.";
    assert_eq!(words_of(answer, false), "The change drops a check.");
    assert_eq!(words_of(answer, true), answer);
    assert!(has_more(answer));
    // An answer that is one paragraph has nothing more to open.
    assert!(!has_more("Nothing is wrong.\n"));
    assert_eq!(words_of("Nothing is wrong.\n", true), "Nothing is wrong.");
}

#[test]
fn a_first_paragraph_that_is_a_page_is_cut_at_a_whole_letter_with_an_ellipsis_and_has_more_to_open() {
    // A family of emoji stands where the cut falls: it is whole or not there.
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let long = format!("{}{family}{}", "a".repeat(FIRST_AT_MOST - 2), "b".repeat(300));
    let shown = words_of(&long, false);
    assert!(shown.ends_with('\u{2026}'), "{shown}");
    assert!(!shown.contains('\u{200D}'), "the cluster was left out whole");
    assert!(shown.chars().count() <= FIRST_AT_MOST + 1);
    assert!(has_more(&long));
    assert_eq!(words_of(&long, true), long.trim());
}

#[test]
fn what_is_sent_to_the_threads_agent_is_the_findings_quoted_line_by_line_behind_the_name_of_who_found_them() {
    let words = quote_of("Codex", "It drops a check.\n\n- one\n- two\n");
    assert_eq!(words, "Codex reviewed this turn and found:\n\n> It drops a check.\n>\n> - one\n> - two\n\n");
    // It ends with a blank line, so that the person's own words are written after it, as after any quote.
    assert!(words.ends_with("\n\n"));
}

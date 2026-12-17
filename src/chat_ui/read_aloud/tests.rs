//! What decides which paragraph is read and what a reading says when it ends: the plain functions of `read_aloud`, with no window. What the window does with them is in `window_tests/read_aloud*`.

use super::*;
use crate::voice::reader::passage::LeftOut;

fn said(text: &str) -> Item {
    Item::Said(text.into())
}

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

const REPLY: &str = "First we look at the build.\n\nThen the tests are run again.\n\nLast, the notes are written down.";

#[test]
fn the_paragraph_that_the_selection_begins_in_is_where_the_reading_begins() {
    let items = [user("how is it"), said(REPLY)];
    let chosen = chosen(&items, 1, "the tests are run", None).expect("the answer is found");
    assert_eq!(chosen.item, 1);
    assert_eq!(chosen.unit, 1, "the second paragraph, whole, though the selection began inside it");
    assert_eq!(chosen.length, REPLY.len());
    assert!(REPLY.starts_with(&chosen.prefix));
}

#[test]
fn a_selection_that_began_in_an_earlier_answer_reads_that_one_and_not_the_one_it_ended_in() {
    let items = [said("Alpha is the first letter of the Greek alphabet."), user("and then"), said(REPLY)];
    let chosen = chosen(&items, 2, "first letter of the Greek", None).expect("the answer is found");
    assert_eq!(chosen.item, 0, "its words are in the first answer");
    assert_eq!(chosen.unit, 0);
}

#[test]
fn the_answer_it_was_let_go_in_is_asked_first() {
    let twice = "Same words twice over.";
    let items = [said(twice), said(twice)];
    assert_eq!(chosen(&items, 1, "Same words", None).map(|chosen| chosen.item), Some(1));
}

#[test]
fn an_answer_further_back_than_the_look_back_is_not_asked() {
    let mut items = vec![said("The needle is in this one only.")];
    items.extend((0..LOOK_BACK + 1).map(|n| said(&format!("Other words number {n} are here."))));
    let last = items.len() - 1;
    let chosen = chosen(&items, last, "The needle is in this one only", None).expect("the answer it was let go in is read, from its start");
    assert_eq!(chosen.item, last);
    assert_eq!(chosen.unit, 0);
}

#[test]
fn words_that_are_nowhere_are_read_from_where_the_pointer_was_or_from_the_start() {
    let items = [said(REPLY)];
    let by_pointer = chosen(&items, 0, "words that the answer does not hold", Some(0.99)).expect("found");
    assert_eq!(by_pointer.unit, 2, "the last paragraph, for a pointer near the end of the answer");
    let from_the_start = chosen(&items, 0, "words that the answer does not hold", None).expect("found");
    assert_eq!(from_the_start.unit, 0);
}

#[test]
fn a_row_that_is_no_answer_is_read_from_nowhere() {
    let items = [user("fix the build"), said(REPLY)];
    assert!(chosen(&items, 0, "fix the build", None).is_none());
    assert!(chosen(&[], 0, "anything", None).is_none());
    assert!(chosen(&items, 9, "anything", None).is_none(), "a row that is past the log");
}

#[test]
fn a_reading_follows_the_answer_it_began_from_as_long_as_it_is_that_answer() {
    let prefix = head(REPLY).to_string();
    let items = [said(REPLY)];
    assert!(is_the_answer(&items, 0, REPLY.len(), &prefix));
    let longer = format!("{REPLY}\n\nAnd a line that came while it was being read.");
    assert!(is_the_answer(&[said(&longer)], 0, REPLY.len(), &prefix), "an answer that is still being written grows, which is no change");
    assert!(!is_the_answer(&[said("Another answer entirely, of another length.")], 0, REPLY.len(), &prefix));
    assert!(!is_the_answer(&[said(&REPLY[..20])], 0, REPLY.len(), &prefix), "an answer that became shorter is another");
    assert!(!is_the_answer(&[user(REPLY)], 0, REPLY.len(), &prefix), "so is a row that is no answer");
    assert!(!is_the_answer(&items, 3, REPLY.len(), &prefix), "so is a row that is gone");
}

#[test]
fn the_beginning_that_is_kept_is_cut_at_a_letter() {
    let long = "я".repeat(PREFIX);
    let kept = head(&long);
    assert!(kept.len() <= PREFIX && long.starts_with(kept) && !kept.is_empty());
    assert_eq!(head("short"), "short");
}

#[test]
fn a_reading_that_was_read_through_or_ended_by_the_person_says_nothing() {
    assert_eq!(end_words(&End::Done { skipped: vec![] }), None);
    assert_eq!(end_words(&End::Stopped), None);
    assert_eq!(end_words(&End::Taken), None);
    assert_eq!(end_words(&End::Closed), None);
}

#[test]
fn what_could_not_be_said_is_told_by_what_is_true_of_it() {
    let language = end_words(&End::Done { skipped: vec!["ru".into(), "de".into()] }).expect("a language was passed over");
    assert!(language.contains("ru") && language.contains("de"), "it names them: {language}");
    let none_for = why_words(&Why::Voice(NoVoice::Language("ru".into())));
    assert!(none_for.contains("ru"), "it names the language that has no voice: {none_for}");
    let all = [
        none_for,
        why_words(&Why::Voice(NoVoice::Unavailable)),
        why_words(&Why::Voice(NoVoice::Failed(String::new()))),
        why_words(&Why::Voice(NoVoice::Failed("the synthesizer said no".into()))),
        why_words(&Why::NothingToRead(LeftOut { code: true, ..LeftOut::default() })),
        why_words(&Why::NothingToRead(LeftOut::default())),
        language,
    ];
    for (n, words) in all.iter().enumerate() {
        assert!(!words.trim().is_empty(), "every cause has words: #{n}");
        assert!(all.iter().enumerate().all(|(m, other)| m == n || other != words), "and no two causes say the same: {words}");
    }
    assert!(all[3].contains("the synthesizer said no"), "the system's own words are kept");
}

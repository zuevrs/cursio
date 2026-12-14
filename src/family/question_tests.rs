//! What the head of the roster says while its list is shut (`Bar::folded_head`, `build214` t1): who asked last and what, so that a person does not open the list
//! to know who waits for him. Where none asks it is the head it always was.

use super::*;
use crate::rail::Look;

fn kin(pane: u32, name: &str, look: Look, said: Option<&str>, held: Option<u64>) -> Kin {
    Kin { pane, name: name.into(), look, said: said.map(str::to_string), offers: None, how: None, mark: None, held }
}

#[test]
fn a_shut_head_names_the_pane_that_asked_last_and_its_question() {
    let bar = Bar::new(
        vec![
            kin(4, "reviewer", Look::Waiting, Some("Run the tests before I merge?"), Some(30)),
            kin(5, "fixer", Look::Error, Some("Build failed"), None),
            kin(6, "builder", Look::Done, Some("Settings page written"), None),
        ],
        None,
    );
    assert_eq!(bar.folded_head(), "3 workers started \u{b7} reviewer asks: Run the tests before I merge?");
    // The open head is as it was: the counts.
    assert_eq!(bar.head(), "3 workers started \u{b7} 1 needs you, 1 failed, 1 done");
}

#[test]
fn of_two_that_ask_the_newer_question_is_named_and_the_other_is_counted() {
    let bar = Bar::new(
        vec![kin(4, "old", Look::Waiting, Some("Which branch?"), Some(600)), kin(5, "new", Look::Waiting, Some("Delete the folder?"), Some(12))],
        None,
    );
    assert_eq!(bar.newest_question().map(|kin| kin.name.as_str()), Some("new"));
    assert_eq!(bar.folded_head(), "2 workers started \u{b7} new asks: Delete the folder? (+1)");
    // Panes that are not told how long they have asked are as old as each other: the later in the roster is the newer.
    let bar = Bar::new(vec![kin(4, "one", Look::Waiting, Some("A?"), None), kin(5, "two", Look::Waiting, Some("B?"), None)], None);
    assert_eq!(bar.newest_question().map(|kin| kin.name.as_str()), Some("two"));
}

#[test]
fn a_shut_head_with_nothing_asked_in_words_is_the_head_of_the_counts() {
    let none = Bar::new(vec![kin(4, "builder", Look::Working, Some("Writing"), None), kin(5, "scout", Look::Done, None, None)], None);
    assert_eq!(none.folded_head(), none.head());
    // A pane that asks and has no words for it has nothing to name: the count that says it needs the person stays.
    let mute = Bar::new(vec![kin(4, "reviewer", Look::Waiting, None, None), kin(5, "scout", Look::Waiting, Some("   "), None)], None);
    assert_eq!(mute.folded_head(), mute.head());
    assert!(mute.folded_head().contains("2 need you"), "{}", mute.folded_head());
    // A chat that started nothing and was refused has the refusal for its head, shut or open.
    let refused = Bar::new(Vec::new(), Some("Not started: 8 agents are at work".into()));
    assert_eq!(refused.folded_head(), refused.head());
}

#[test]
fn a_question_is_one_line_cut_whole_and_a_cluster_of_letters_is_never_cut() {
    let long = "Which of the nine migrations should I run first, and should I take a copy of the database before it?";
    let bar = Bar::new(vec![kin(4, "reviewer", Look::Waiting, Some(long), None)], None);
    let head = bar.folded_head();
    let question = head.strip_prefix("1 worker started \u{b7} reviewer asks: ").expect(&head);
    assert!(question.ends_with('\u{2026}') && question.chars().count() <= QUESTION_CUT, "{question:?}");
    // The first line only, whatever follows it.
    let two = Bar::new(vec![kin(4, "reviewer", Look::Waiting, Some("Run it?\nIt takes an hour."), None)], None);
    assert_eq!(two.folded_head(), "1 worker started \u{b7} reviewer asks: Run it?");
    // A family of emoji at the edge of the cut stays whole (`graphemes`).
    let family = format!("{}\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} and more words after it", "a".repeat(QUESTION_CUT - 3));
    let cut = Bar::new(vec![kin(4, "reviewer", Look::Waiting, Some(&family), None)], None).folded_head();
    assert!(!cut.contains('\u{200d}') || cut.contains("\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}"), "{cut:?}");
}

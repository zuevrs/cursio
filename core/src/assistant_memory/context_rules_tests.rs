//! What an agent is told of the decisions when there are more than fit: a rule that a person marked as one is told before any note, so that what must be kept is never what a newer note pushed out.

use super::book::Book;
use super::fixtures::{empty, people, work};
use super::id::DecisionId;
use super::scope::Anchor;
use super::words::MOST_TEXT;
use super::{MOST_CONTEXT_ITEMS, MOST_CONTEXT_LETTERS};

/// A decision that was said yes to and is then marked as a rule that must be kept.
fn rule(book: &mut Book, at: &Anchor, words: &str, now: u64) -> DecisionId {
    let id = book.save(at, words, None, now).unwrap();
    let seen = book.get(&id).unwrap().revision;
    book.require(at, &id, seen, true, now + 1).unwrap();
    id
}

#[test]
fn a_rule_that_is_older_than_more_notes_than_fit_is_still_told_and_it_is_the_notes_that_are_left_out() {
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let mut book = empty();
    let oldest = rule(&mut book, &at, "Never publish from this Project", 1);
    for number in 0..MOST_CONTEXT_ITEMS + 4 {
        book.save(&at, &format!("note {number:02}"), None, 100 + number as u64).unwrap();
    }

    let told = book.context(&world.all, &work(&world, "task-1"));
    assert_eq!((told.items.len(), told.left_out), (MOST_CONTEXT_ITEMS, 5), "the bound is what it was: the rule and the newest notes that fit with it");
    assert!(told.items.iter().any(|item| item.decision == oldest), "the oldest of all is a rule, and it is in what is told");
    assert!(told.text.contains("note 27") && told.text.contains("note 05"), "the newest notes are the ones that go with it: {}", told.text);
    assert!(!told.text.contains("note 04") && !told.text.contains("note 00"), "and the oldest notes are the ones that are left out: {}", told.text);
    assert_eq!(told.text.lines().nth(1), Some("- Never publish from this Project"), "the words still stand oldest first: {}", told.text);
}

#[test]
fn the_letters_that_are_bounded_are_spent_on_a_rule_before_a_note() {
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let mut book = empty();
    let oldest = rule(&mut book, &at, &format!("R{}", "x".repeat(MOST_TEXT - 1)), 1);
    for number in 0..8u64 {
        book.save(&at, &format!("{number}{}", "y".repeat(MOST_TEXT - 1)), None, 100 + number).unwrap();
    }

    let told = book.context(&world.all, &work(&world, "task-1"));
    let fit = MOST_CONTEXT_LETTERS / MOST_TEXT;
    assert_eq!((told.items.len(), told.left_out), (fit, 9 - fit), "the letters are bounded as they were");
    assert!(told.items.iter().any(|item| item.decision == oldest), "and the rule is among the words that fit: {}", told.text);
    assert!(!told.text.contains(&format!("0{}", "y".repeat(8))), "the oldest note is the one that does not fit: {}", told.text);
}

#[test]
fn the_words_stand_oldest_first_whatever_order_a_rule_and_the_notes_were_chosen_in() {
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let mut book = empty();
    book.save(&at, "A first note", None, 1).unwrap();
    rule(&mut book, &at, "A rule", 2);
    book.save(&at, "A last note", None, 5).unwrap();

    let told = book.context(&world.all, &work(&world, "task-1"));
    assert!(told.text.ends_with("\n- A first note\n- A rule\n- A last note"), "told as they were made, oldest first, whatever the order they were chosen in: {}", told.text);
    assert_eq!((told.items.len(), told.left_out, told.already), (3, 0, 0));
}

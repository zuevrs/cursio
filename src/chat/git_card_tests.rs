//! The card of what a turn did in git as a row of the log (`b2072`, N17, `git_card.rs`): where it stands under its turn (after the checkpoint, before the next
//! turn), how a checkpoint that comes after it goes before it, how the cards are changed in place, and what the readers of the end of a turn make of a turn that has
//! one (the tries of a question that failed, the quiet switch of an agent).

use super::*;
use crate::gitops::turn::{Made, Turn};

fn made(oid: &str, subject: &str) -> Made {
    Made { oid: oid.repeat(40), short: oid.repeat(7), subject: subject.to_string(), files: 2, added: 4, removed: 1 }
}

fn row(root: &str, oid: &str) -> GitRow {
    GitRow::Turn(GitCard {
        root: root.into(),
        branch: Some("alpha".into()),
        turn: Turn { branch: Some("alpha".into()), commits: vec![made(oid, "Fix the parser")], more: 0, files: 2, added: 4, removed: 1 },
        pull: None,
        pushing: false,
        rejected: None,
    })
}

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn done(how: How) -> Event {
    Event::Done { how, words: "done".into(), secs: 1 }
}

fn checkpoint() -> Event {
    Event::Checkpoint { turn: 1, scope: "s".into(), root: "/w".into(), files: 2 }
}

/// What kind each row is, for reading the order.
fn kinds(log: &ChatLog) -> Vec<&'static str> {
    log.items
        .iter()
        .map(|item| match item {
            Item::User { .. } => "user",
            Item::Footer { .. } => "footer",
            Item::Checkpoint { .. } => "checkpoint",
            Item::Git(_) => "git",
            _ => "other",
        })
        .collect()
}

fn log_of(events: Vec<Event>) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

#[test]
fn the_card_stands_under_the_checkpoint_of_its_turn_and_over_the_next_turn() {
    let mut log = log_of(vec![user("commit it"), Event::Started, done(How::Fine), checkpoint(), user("and now the tests")]);
    assert_eq!(kinds(&log), ["user", "footer", "checkpoint", "user"]);
    assert!(log.put_under_turn(1, row("/w", "a")));
    assert_eq!(kinds(&log), ["user", "footer", "checkpoint", "git", "user"], "under its own turn, though the next one has begun");
    assert!(!log.put_under_turn(1, row("/w", "a")), "the same card is not put twice");
    assert_eq!(kinds(&log).iter().filter(|kind| **kind == "git").count(), 1);
    assert!(log.put_under_turn(1, row("/w", "b")), "another one for the same turn stands after the first");
    assert_eq!(kinds(&log), ["user", "footer", "checkpoint", "git", "git", "user"]);
    assert!(!log.put_under_turn(0, row("/w", "c")), "a row that is no footer is no end of a turn");
    assert!(!log.put_under_turn(40, row("/w", "c")), "nor is a place that is not there (a Thread that was told again)");
}

#[test]
fn a_checkpoint_that_comes_after_the_card_goes_before_it() {
    let mut log = log_of(vec![user("commit it"), Event::Started, done(How::Fine)]);
    assert!(log.put_under_turn(1, row("/w", "a")));
    assert_eq!(kinds(&log), ["user", "footer", "git"]);
    log.apply(checkpoint());
    assert_eq!(kinds(&log), ["user", "footer", "checkpoint", "git"], "the row that stands right under a footer is the checkpoint, for every reader of the rows");
}

#[test]
fn the_cards_are_changed_in_place_from_the_newest_on_and_the_log_says_whether_one_was() {
    let mut log = log_of(vec![user("one"), done(How::Fine), user("two")]);
    assert!(log.put_under_turn(1, row("/w", "a")));
    log.apply(done(How::Fine));
    assert_eq!(kinds(&log), ["user", "footer", "git", "user", "footer"]);
    assert!(log.put_under_turn(4, row("/w", "b")));
    assert!(log.put_under_turn(4, row("/other", "c")));
    let mut seen = Vec::new();
    assert!(!log.git_cards_edit(|card, newest| {
        seen.push((card.root.clone(), card.newest().map(|made| made.oid.chars().next().unwrap()), newest));
        false
    }));
    assert_eq!(
        seen,
        [("/other".to_string(), Some('c'), true), ("/w".to_string(), Some('b'), true), ("/w".to_string(), Some('a'), false)],
        "the newest card of each folder is told so"
    );
    let told = log.told;
    assert!(log.git_cards_edit(|card, newest| {
        if newest && card.root == "/w" {
            card.rejected = Some("refused".into());
            return true;
        }
        false
    }));
    assert!(log.told > told, "a change is news for the window");
    let rejected: Vec<Option<String>> = log.git_cards().map(|card| card.rejected.clone()).collect();
    assert_eq!(rejected, [None, Some("refused".to_string()), None], "only the newest card of /w changed");
}

#[test]
fn a_card_under_a_turn_that_failed_does_not_make_the_same_question_after_it_a_new_one() {
    // The question that failed and is said again as it was is one question tried twice, with what the window adds in between (a note, a checkpoint, and now a card).
    let mut log = log_of(vec![user("Fix the build"), Event::Started, done(How::Failed)]);
    assert!(log.put_under_turn(1, row("/w", "a")));
    log.apply(user("Fix the build"));
    let folds = folds(&log.items);
    assert_eq!(folds.last(), Some(&Fold::Again), "{folds:?}");
}

#[test]
fn a_card_that_comes_when_a_turn_after_its_own_has_ended_too_is_not_put() {
    let mut log = log_of(vec![user("one"), done(How::Fine), user("two"), done(How::Fine)]);
    assert!(!log.put_under_turn(1, row("/w", "a")), "the rows kept by their place after it would all move");
    assert_eq!(kinds(&log), ["user", "footer", "user", "footer"]);
    assert!(log.put_under_turn(3, row("/w", "a")), "the last turn's own is where it can be put");
}

#[test]
fn a_card_put_in_before_the_turn_that_goes_on_moves_what_is_kept_by_the_place_of_a_row() {
    let mut log = log_of(vec![user("one"), done(How::Fine), user("two"), user("and also")]);
    log.voices.push((2, "Claude".to_string()));
    log.steered.push((3, "and also".to_string()));
    let told = log.told;
    assert!(log.put_under_turn(1, row("/w", "a")));
    assert_eq!(kinds(&log), ["user", "footer", "git", "user", "user"]);
    assert_eq!(log.voices, [(3, "Claude".to_string())], "the card is the words of the run that ends with its turn");
    assert_eq!(log.steered, [(4, "and also".to_string())], "the message that was steered into the turn stands one place down");
    assert!(log.told > told, "it is news for the window");
}

//! Which exchanges of a side's log a Thread keeps for the card that is asked for again (b2432), as data: the questions that were asked and answered, in the order they were
//! asked, and the newest five of them.

use super::earlier::*;
use crate::chat::{How, Item};

fn user(text: &str, queued: bool) -> Item {
    Item::User { text: text.into(), queued, files: Vec::new() }
}

fn said(text: &str) -> Item {
    Item::Said(text.into())
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: String::new(), secs: 2 }
}

fn exchange(question: &str, answer: &str) -> Exchange {
    Exchange { question: question.into(), answer: answer.into() }
}

fn questions(kept: &Earlier) -> Vec<String> {
    kept.list().into_iter().map(|exchange| exchange.question).collect()
}

#[test]
fn a_question_with_its_answer_and_the_end_of_its_turn_is_an_exchange() {
    let items = [user("which file starts it?", false), said("src/main.rs starts it."), footer()];
    assert_eq!(answered(&items), [exchange("which file starts it?", "src/main.rs starts it.")]);
}

#[test]
fn the_words_of_one_turn_run_together_and_what_is_not_words_is_left_out() {
    let items = [user("q", false), Item::Thought("hm".into()), said("First."), Item::Note { text: "a note".into(), bad: false }, said("  Second.\n"), footer()];
    assert_eq!(answered(&items), [exchange("q", "First.\n\nSecond.")]);
}

#[test]
fn a_question_whose_answer_is_not_over_is_not_one_yet() {
    assert!(answered(&[user("q", false), said("half of an ans")]).is_empty(), "no footer: the answer is still being written");
    assert!(answered(&[user("q", false)]).is_empty(), "nothing was said");
    assert!(answered(&[user("q", false), footer()]).is_empty(), "a turn with no words has nothing to read again");
    assert!(answered(&[user("  \n", false), said("a"), footer()]).is_empty(), "a question of no words is none");
}

#[test]
fn a_question_that_waits_its_turn_is_not_a_question_and_what_it_waited_behind_is_whole() {
    let items = [user("first", false), said("one"), footer(), user("second", true)];
    assert_eq!(answered(&items), [exchange("first", "one")], "the second has not gone");
    // It goes while the first is answered: its row stands before the footer that ends the first turn, and the first is whole all the same.
    let items = [user("first", false), said("one"), user("second", true), footer()];
    assert_eq!(answered(&items), [exchange("first", "one")]);
}

#[test]
fn the_footer_that_ended_an_earlier_turn_does_not_end_the_turn_that_follows_it_in_the_list() {
    // The row of a question that waited stands before the footer of the turn it waited for, and its own answer comes after that footer.
    let items = [user("first", false), said("one"), user("second", false), footer(), said("tw")];
    assert_eq!(answered(&items), [exchange("first", "one")], "the second is still being answered");
    let items = [user("first", false), said("one"), user("second", false), footer(), said("two"), footer()];
    assert_eq!(answered(&items), [exchange("first", "one"), exchange("second", "two")], "and is an exchange when its own footer is there");
}

#[test]
fn the_newest_five_are_kept_in_the_order_they_were_asked() {
    let mut kept = Earlier::default();
    assert!(kept.list().is_empty(), "a Thread that was never asked on the side remembers nothing");
    kept.remember((1..=3).map(|n| exchange(&format!("q{n}"), "a")).collect());
    assert_eq!(questions(&kept), ["q1", "q2", "q3"]);
    kept.remember((4..=7).map(|n| exchange(&format!("q{n}"), "a")).collect());
    assert_eq!(questions(&kept), ["q3", "q4", "q5", "q6", "q7"], "the two oldest went");
    assert_eq!(kept.list().len(), KEPT);
}

#[test]
fn a_card_that_answered_more_than_five_leaves_its_newest_five() {
    let mut kept = Earlier::default();
    kept.remember(vec![exchange("old", "a")]);
    kept.remember((1..=KEPT + 2).map(|n| exchange(&format!("n{n}"), "a")).collect());
    assert_eq!(questions(&kept), ["n3", "n4", "n5", "n6", "n7"]);
}

#[test]
fn a_question_that_was_written_in_lines_is_shown_in_one() {
    assert_eq!(one_line("which file\n  starts   it?\n").to_string(), "which file starts it?");
}

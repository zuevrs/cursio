//! What an answer puts on the clipboard: one form, the words as the window shows them, wherever Copy stands (under the message, in its menu, at the end of the turn), and the Markdown that
//! the agent wrote as the second form, which the menu of a message offers as a line of its own. What another agent is given to read of a turn is still the Markdown.

use super::*;
use crate::chat::{How, Item};
use crate::chat_msgs::{copy_in, copy_markdown, copy_text, CopyForm};
use crate::chat_ui::rows::{turn_answer, turn_answer_place, turn_answer_words};

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn footer() -> Item {
    Item::Footer { how: How::Stopped, words: "stopped".into(), secs: 1 }
}

#[test]
fn what_the_agent_said_has_two_forms_the_words_as_shown_and_the_markdown_it_was_written_in() {
    let said = Item::Said("Run **cargo check**, then `cargo test`.\n\n- one\n- two".into());
    assert_eq!(copy_in(&said, CopyForm::Words).as_deref(), Some("Run cargo check, then cargo test.\n\n- one\n- two"));
    assert_eq!(copy_in(&said, CopyForm::Markdown).as_deref(), Some("Run **cargo check**, then `cargo test`.\n\n- one\n- two"));
    assert_eq!(copy_markdown(&said), Some("Run **cargo check**, then `cargo test`.\n\n- one\n- two"));
    assert_eq!(copy_in(&said, CopyForm::Words), copy_text(&said), "the first form is the one that Copy has always given under a message");
}

#[test]
fn what_a_person_typed_has_the_one_form_and_a_message_of_blanks_or_a_thought_has_none() {
    let typed = user("a **star** and `tick` as typed");
    assert_eq!(copy_in(&typed, CopyForm::Words).as_deref(), Some("a **star** and `tick` as typed"));
    assert_eq!(copy_in(&typed, CopyForm::Markdown), None, "what a person types is plain already: the one form is all of it");
    for item in [Item::Said("  \n ".into()), Item::Thought("hm".into())] {
        assert_eq!(copy_in(&item, CopyForm::Words), None, "{item:?}");
        assert_eq!(copy_in(&item, CopyForm::Markdown), None, "{item:?}");
    }
}

#[test]
fn copy_at_the_end_of_a_turn_gives_the_words_as_shown_of_every_answer_of_the_turn_with_a_blank_line_between() {
    let items = vec![
        user("a"),
        Item::Said("one **bold**".into()),
        footer(),
        user("b"),
        Item::Said("two `code`".into()),
        Item::Thought("hm".into()),
        Item::Said("three".into()),
        footer(),
    ];
    assert_eq!(turn_answer_words(&items, 2), "one bold");
    assert_eq!(Some(turn_answer_words(&items, 2)), copy_text(&items[1]), "a turn of one answer copies what the Copy under that answer copies");
    assert_eq!(turn_answer_words(&items, 7), "two code\n\nthree");
    assert_eq!(turn_answer_place(&items, 7), Some(6), "the button is named by the last of the messages");
    assert_eq!(turn_answer_place(&items, 2), Some(1));
    // What another agent is given to read of the turn is the Markdown, as it was.
    assert_eq!(turn_answer(&items, 7), Some((6, "two `code`\n\nthree".to_string())));
}

#[test]
fn a_turn_that_said_nothing_has_nothing_to_copy_and_a_message_of_blanks_is_left_out_of_what_is_copied() {
    let silent = [user("a"), footer()];
    assert_eq!(turn_answer_words(&silent, 1), "");
    assert_eq!(turn_answer_place(&silent, 1), None);
    let with_blank = [user("a"), Item::Said("one".into()), Item::Said("  ".into()), Item::Said("two".into()), footer()];
    assert_eq!(turn_answer_words(&with_blank, 4), "one\n\ntwo");
}

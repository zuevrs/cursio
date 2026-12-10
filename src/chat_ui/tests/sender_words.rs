//! A prompt that another agent sent has its mark in front of its words (`control::tagged`), and the row of the Thread says the words under a head that names the sender. The other places of the Thread
//! that say what a message asked say those words as well, and not the mark: the card that sticks to the top while its answer is read, the card of the strip at the side, and what a reader of the screen is told.

use super::*;
use crate::chat_ui::cursor::prompt_words;
use crate::chat_ui::history_rail::your_words;
use crate::chat_ui::screen_reader::voice_of;

const SENT: &str = "[cursio: from pane 3 (lead)] fix the build\nand run the tests";

fn asked(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

#[test]
fn the_cards_of_the_thread_say_the_words_of_a_prompt_that_another_agent_sent_and_not_the_mark_in_front_of_them() {
    assert_eq!(prompt_words(SENT, 0), "fix the build\nand run the tests", "the card that sticks to the top");
    assert_eq!(your_words(SENT, &[]), "fix the build \u{b7} and run the tests", "the card of the strip at the side");
    let heard = voice_of(&asked(SENT), "").map(|voice| voice.name);
    assert_eq!(heard.as_deref(), Some("You: fix the build and run the tests"), "what a reader of the screen is told");
}

#[test]
fn words_that_only_look_like_the_mark_are_the_persons_own_and_are_said_as_they_were_typed() {
    // The mark is Cursio's: a person has no pane to come from, and a mark with nothing behind it is no prompt.
    for typed in ["[cursio: from nowhere] hi", "[cursio: from pane x] hi", "[cursio: from pane 3 (lead)] "] {
        assert_eq!(prompt_words(typed, 0), typed.trim(), "the sticking card: {typed:?}");
        assert_eq!(your_words(typed, &[]), typed.trim(), "the card of the strip: {typed:?}");
        let heard = voice_of(&asked(typed), "").map(|voice| voice.name);
        assert_eq!(heard, Some(format!("You: {}", typed.trim())), "the reader of the screen: {typed:?}");
    }
}

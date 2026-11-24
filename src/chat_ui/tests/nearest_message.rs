//! Which message of the person `Edit the nearest message` opens (`prompt_walk::nearest`, b3594): from the rows that the last frame drew, the first message whose words are in sight; where
//! none are, the one that the answer in sight belongs to; and never one that cannot be opened. Pure: no window, no agent, no clock.

use super::*;
use crate::chat_ui::history_rail::marks_of;
use crate::chat_ui::prompt_index::PromptIndex;
use crate::chat_ui::prompt_walk::{Here, nearest};

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

/// Four turns of three items (the message, an answer, the line that ends the turn): the messages are the items 0, 3, 6 and 9.
fn four_turns() -> PromptIndex {
    let items: Vec<Item> = (0..4)
        .flat_map(|n| [user(&format!("message {n}")), Item::Said(format!("answer {n}")), Item::Footer { how: How::Fine, words: "done".into(), secs: 1 }])
        .collect();
    PromptIndex::made_of(&items, &marks_of(&items), Some)
}

/// The list as a frame drew it: the rows `(item, top, bottom)`; the height where a message that is gone to stands is 100.
fn here(rows: &[(usize, f32, f32)]) -> Here {
    Here { rows: rows.to_vec(), landing: 100.0, at_end: false }
}

fn all(_item: usize) -> bool {
    true
}

#[test]
fn the_nearest_message_is_the_first_whose_words_are_in_sight_from_the_top_of_the_list() {
    let index = four_turns();
    // Two messages are in sight: the first of them, from the top, is the nearest.
    let two = here(&[(3, 140.0, 200.0), (4, 200.0, 460.0), (5, 460.0, 490.0), (6, 490.0, 550.0)]);
    assert_eq!(nearest(&index, &two, all), Some((3, true)));
    // The words of a message are still in sight where only their last lines are, under the top of the list.
    let cut = here(&[(3, 40.0, 180.0), (4, 180.0, 460.0), (5, 460.0, 490.0), (6, 490.0, 550.0)]);
    assert_eq!(nearest(&index, &cut, all), Some((3, true)), "its bottom is under the place where a message lands");
    // A message whose words are over the top is not in sight, and the one under it is the nearest.
    let over = here(&[(0, 20.0, 90.0), (1, 90.0, 300.0), (2, 300.0, 330.0), (3, 330.0, 390.0)]);
    assert_eq!(nearest(&index, &over, all), Some((3, true)));
}

#[test]
fn where_no_words_are_in_sight_the_nearest_is_the_message_that_the_answer_in_sight_belongs_to() {
    let index = four_turns();
    // The reader is in the answer of the second message: its words went up out of the list, and the next message is further down.
    let reading = here(&[(4, 40.0, 260.0), (5, 260.0, 500.0)]);
    assert_eq!(nearest(&index, &reading, all), Some((3, false)), "it is not in sight: the key takes the list to it");
    // No frame has drawn the list yet: a Thread is read from its end, so the last message is the one that was answered.
    assert_eq!(nearest(&index, &here(&[]), all), Some((9, false)));
}

#[test]
fn a_message_that_cannot_be_opened_is_passed_over_and_a_thread_with_no_message_has_none() {
    let index = four_turns();
    let two = here(&[(3, 140.0, 200.0), (4, 200.0, 460.0), (5, 460.0, 490.0), (6, 490.0, 550.0)]);
    assert_eq!(nearest(&index, &two, |item| item != 3), Some((6, true)), "the first in sight that can be opened");
    let reading = here(&[(4, 40.0, 260.0), (5, 260.0, 500.0)]);
    assert_eq!(nearest(&index, &reading, |item| item != 3), Some((0, false)), "the message before it, where the one that was answered cannot be opened");
    assert_eq!(nearest(&index, &two, |_| false), None, "nothing can be opened");
    assert_eq!(nearest(&PromptIndex::default(), &two, all), None);
}

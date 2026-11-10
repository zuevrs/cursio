//! The keys between the person's messages (`prompt_walk.rs`): where a key takes the Thread from the rows that the last frame drew, and how far a glide has
//! come. Pure: no window, no agent, no clock.

use super::*;
use crate::chat_ui::history_rail::{SLACK, marks_of};
use crate::chat_ui::prompt_index::PromptIndex;
use crate::chat_ui::prompt_walk::{Here, Step, Toward, beside, glided, step};

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

/// Four turns of three items (the message, an answer, the line that ends the turn): the messages are the items 0, 3, 6 and 9. A Thread that was built from the item
/// `from` on has no row for the messages before it.
fn four_turns(from: usize) -> PromptIndex {
    let items: Vec<Item> = (0..4)
        .flat_map(|n| [user(&format!("message {n}")), Item::Said(format!("answer {n}")), Item::Footer { how: How::Fine, words: "done".into(), secs: 1 }])
        .collect();
    PromptIndex::made_of(&items, &marks_of(&items), |item| (item >= from).then_some(item))
}

/// The list as a frame drew it: the rows `(item, top, bottom)`, and the height where a message that is gone to stands.
fn here(rows: &[(usize, f32, f32)], at_end: bool) -> Here {
    Here { rows: rows.to_vec(), landing: 100.0, at_end }
}

#[test]
fn a_key_goes_to_the_message_before_or_after_the_place_that_is_read_and_the_last_one_to_the_end() {
    let index = four_turns(0);
    // The reader is in the answer of the second message: the answer is in sight, the third message is further down, and the first two are above the top.
    let reading = here(&[(4, 40.0, 260.0), (5, 260.0, 500.0), (6, 500.0, 560.0), (7, 560.0, 800.0)], false);
    assert_eq!(step(&index, Toward::Previous, &reading), Step::Message(3), "back goes to the message that the answer in sight belongs to, which is over the top");
    assert_eq!(step(&index, Toward::Next, &reading), Step::Message(6), "forward goes to the first message that is under the place");

    // The message is at its place: back goes to the one before it, forward to the one after it. `SLACK` is what a row that has landed is off its place by.
    let landed = |top: f32| here(&[(6, top, top + 60.0), (7, top + 60.0, top + 300.0)], false);
    for off in [0.0, SLACK - 0.5, -(SLACK - 0.5)] {
        assert_eq!(step(&index, Toward::Previous, &landed(100.0 + off)), Step::Message(3), "off by {off}: back from the message that was gone to");
        assert_eq!(step(&index, Toward::Next, &landed(100.0 + off)), Step::Message(9), "off by {off}: forward from it");
    }
    assert_eq!(step(&index, Toward::Previous, &landed(100.0 - SLACK - 1.0)), Step::Message(6), "a message that has gone up past its place is the one that back goes to");

    // The last message is at its place and its answer runs on under it: forward is the end of the Thread; at the end already it is nowhere.
    let last = here(&[(9, 100.0, 160.0), (10, 160.0, 900.0)], false);
    assert_eq!(step(&index, Toward::Next, &last), Step::End);
    assert_eq!(step(&index, Toward::Next, &here(&[(9, 100.0, 160.0), (10, 160.0, 400.0)], true)), Step::Stay);

    // Nothing before the first message, though the reader may be in its answer.
    assert_eq!(step(&index, Toward::Previous, &here(&[(0, 100.0, 160.0), (1, 160.0, 400.0)], false)), Step::Stay);
    assert_eq!(step(&index, Toward::Previous, &here(&[(1, 40.0, 400.0), (2, 400.0, 430.0)], false)), Step::Message(0));

    // A Thread built from its fifth item on has no row for the messages before: they are above the top, and back from the first row that is there goes to the nearest.
    let cut = four_turns(4);
    assert_eq!(step(&cut, Toward::Previous, &here(&[(4, 40.0, 260.0), (5, 260.0, 500.0)], false)), Step::Message(3));
    assert_eq!(step(&cut, Toward::Previous, &here(&[(6, 100.0, 160.0), (7, 160.0, 400.0)], false)), Step::Message(3));
    // No row was drawn yet: every message is behind the reader, and there is none after.
    assert_eq!(step(&index, Toward::Previous, &here(&[], false)), Step::Message(9));
    assert_eq!(step(&index, Toward::Next, &here(&[], false)), Step::End);
    // A Thread that holds no message of the person's walks nowhere, and forward is its end.
    let none = PromptIndex::default();
    assert_eq!(step(&none, Toward::Previous, &reading), Step::Stay);
    assert_eq!(step(&none, Toward::Next, &reading), Step::End);
}

#[test]
fn a_key_that_comes_before_the_frame_that_shows_the_last_one_walks_on_from_the_message_it_went_to() {
    let index = four_turns(0);
    assert_eq!(beside(&index, Toward::Previous, 6), Step::Message(3));
    assert_eq!(beside(&index, Toward::Previous, 0), Step::Stay);
    assert_eq!(beside(&index, Toward::Next, 6), Step::Message(9));
    assert_eq!(beside(&index, Toward::Next, 9), Step::End, "after the last message there is the end");
    // An item that is no message of the person's (the answer in sight) is placed between its neighbours.
    assert_eq!(beside(&index, Toward::Previous, 4), Step::Message(3));
    assert_eq!(beside(&index, Toward::Next, 4), Step::Message(6));
}

#[test]
fn a_glide_has_gone_none_of_the_way_at_its_start_and_all_of_it_at_its_end() {
    assert_eq!(glided(480.0, 0.0), 0.0);
    assert_eq!(glided(480.0, 1.0), 480.0);
    assert_eq!(glided(480.0, 1.5), 480.0, "a frame that comes late takes it the whole way and no more");
    assert_eq!(glided(-480.0, 1.0), -480.0, "up, as down");
    let (a, b, c) = (glided(480.0, 0.2), glided(480.0, 0.5), glided(480.0, 0.8));
    assert!(0.0 < a && a < b && b < c && c < 480.0, "it comes on and does not turn back: {a} {b} {c}");
    assert!(b > 240.0, "it leaves quickly and settles for the rest of its time (outCubic): {b}");
}

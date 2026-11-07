//! What the card by the lit tick says and where it stands (`history_rail/card.rs`, build167, the owner's A613): his words, then the start of the agent's answer to them, each on
//! two lines at the most; 300 points wide and 80 tall at the most, its top edge 5 points above the middle of the tick. No window is drawn here; the card drawn is
//! `window_tests/strip_card.rs`.

use super::*;
use crate::chat_ui::history_rail::*;

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn said(text: &str) -> Item {
    Item::Said(text.into())
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: "done".into(), secs: 1 }
}

/// Four turns, each his message, the answer and the end of the turn: his messages are the items 0, 3, 6 and 9 and the answers 1, 4, 7 and 10.
fn four_turns() -> Vec<Item> {
    (0..4).flat_map(|n| [user(&format!("message {n}")), said(&format!("answer {n}")), footer()]).collect()
}

#[test]
fn the_answer_after_a_message_is_the_first_the_agent_gave_before_his_next_message() {
    let items = four_turns();
    let (marks, says) = (marks_of(&items), answers_of(&items));
    assert_eq!(answer_after(&marks, &says, 0), Some(1));
    assert_eq!(answer_after(&marks, &says, 1), Some(4));
    assert_eq!(answer_after(&marks, &says, 3), Some(10), "the last message has the answer after it, whatever follows");
    assert_eq!(answer_after(&marks, &says, 4), None, "no such message");
}

#[test]
fn a_message_the_agent_has_not_answered_yet_has_no_answer_and_the_next_ones_is_not_its_own() {
    // His message 0 has no answer (the turn was stopped); the answer at 3 is to his message at 2.
    let items = vec![user("first"), footer(), user("second"), said("an answer"), footer()];
    let (marks, says) = (marks_of(&items), answers_of(&items));
    assert_eq!((marks.clone(), says.clone()), (vec![0, 2], vec![3]));
    assert_eq!(answer_after(&marks, &says, 0), None, "the answer after the second message is not the first one's");
    assert_eq!(answer_after(&marks, &says, 1), Some(3));
    // The last message while the agent works: nothing yet.
    let working = vec![user("one"), said("a"), footer(), user("two")];
    assert_eq!(answer_after(&marks_of(&working), &answers_of(&working), 1), None);
}

#[test]
fn of_two_answers_in_a_turn_the_card_says_the_first() {
    let items = vec![user("do it"), said("Let me look at the files."), Item::Thought("hm".into()), said("Done: the fix is in."), footer()];
    let (marks, says) = (marks_of(&items), answers_of(&items));
    assert_eq!(card_says(&items, &marks, &says, 0), Some(("do it".to_string(), Some("Let me look at the files.".to_string()))));
}

#[test]
fn the_card_says_his_words_and_the_start_of_the_answer_and_clamps_neither_itself() {
    let items = four_turns();
    let (marks, says) = (marks_of(&items), answers_of(&items));
    assert_eq!(card_says(&items, &marks, &says, 2), Some(("message 2".to_string(), Some("answer 2".to_string()))));
    // The cut to two lines is the card's text (`line_clamp`); what is handed to it is the row's own words, `WORDS` of them at the most, as the rows of a list were.
    let long = vec![user(&"word ".repeat(200)), said(&"answer ".repeat(200)), footer(), user("next"), said("a"), footer()];
    let (marks, says) = (marks_of(&long), answers_of(&long));
    let (you, agent) = card_says(&long, &marks, &says, 0).expect("the first message");
    assert_eq!(you.chars().count(), 160);
    assert_eq!(agent.expect("an answer").chars().count(), 160);
}

#[test]
fn an_answer_with_no_words_is_no_second_line_and_a_message_with_only_a_picture_says_image() {
    let items = vec![
        Item::User { text: "".into(), queued: false, files: vec!["/tmp/shot.png".into()] },
        said("```\n```"),
        footer(),
        user("second"),
        said("ok"),
        footer(),
    ];
    let (marks, says) = (marks_of(&items), answers_of(&items));
    assert_eq!(card_says(&items, &marks, &says, 0), Some(("Image".to_string(), None)), "an empty fence is not an answer");
    assert_eq!(card_says(&items, &marks, &says, 1), Some(("second".to_string(), Some("ok".to_string()))));
    assert_eq!(card_says(&items, &marks, &says, 2), None, "no such message");
}

#[test]
fn the_card_is_300_wide_and_at_most_80_tall_two_lines_of_each_part_four_between_and_six_above_and_below() {
    assert_eq!(CARD_W, 300.0);
    assert_eq!(CARD_LINES, 2);
    assert_eq!(CARD_MAX, 80.0, "2 x 16 + 4 + 2 x 16 + 2 x 6");
}

#[test]
fn the_card_hangs_five_points_above_the_middle_of_its_tick() {
    // 12 ticks in a room of 700: the frame is 132 high and centred, so it begins at 284; the middle of tick k is 284 + 6 + 10 k + 5.
    assert_eq!(card_top(700.0, 12, 0), 290.0);
    assert_eq!(card_top(700.0, 12, 5), 340.0);
    assert_eq!(card_top(700.0, 12, 11), 400.0);
}

#[test]
fn the_card_never_goes_above_the_top_of_the_room_nor_so_low_that_the_tallest_card_runs_past_its_foot() {
    // A room that is low for its ticks: the card of the last one would hang below the foot, so it stops one air above where the tallest card ends at the foot.
    let (room, shown) = (300.0, 25);
    let last = card_top(room, shown, shown - 1);
    assert_eq!(last, room - CARD_MAX - S2, "{last}");
    // A room that has hardly any height: the top is `S2` and not a point above it.
    assert_eq!(card_top(40.0, 3, 0), S2);
    // And a room of any size is no reason for a card to be above the tick it hangs from by more than 5 points where it can be there.
    for tick in 0..12 {
        let top = card_top(900.0, 12, tick);
        let middle = (900.0 - frame_height(12)) / 2.0 + 6.0 + 10.0 * tick as f32 + 5.0;
        assert_eq!(top, middle - 5.0);
    }
}

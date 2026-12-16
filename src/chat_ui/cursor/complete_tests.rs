//! What the rows say of where they are in a frame that laid only some of them out, and what the list says of all of them (`Spans::complete`): the message that sticks, the first row in sight and
//! whether a card is in sight are read from the rows of the list, whichever of them the frame laid out.

use super::*;
use crate::chat_ui::stand::pinned_item;

fn user() -> Item {
    Item::User { text: "a question".into(), queued: false, files: Vec::new() }
}

fn said() -> Item {
    Item::Said("an answer".into())
}

/// Two turns: his words (0), two answers (1, 2), his words (3), three answers (4, 5, 6).
fn two_turns() -> [Item; 7] {
    [user(), said(), said(), user(), said(), said(), said()]
}

#[test]
fn the_message_that_sticks_is_the_one_before_the_row_at_the_top_whichever_rows_the_frame_laid_out() {
    let items = two_turns();
    // The frame laid out the row of the first message, which is far over the top, and the rows under the box; it did not lay out the row of the second message (3), which is over the top as well
    // and nearer, nor the row at the top (4): they were kept as they were painted.
    let mut spans = Spans::default();
    spans.begin(0.0, 600.0);
    spans.note(0, -525.0, -440.0);
    spans.note(5, 90.0, 300.0);
    spans.note(6, 300.0, 500.0);
    assert_eq!(pinned_item(&items, spans.standing(), 0.0), Some(0), "of the rows that said, the first message is the last one at or over the top: the table is a part of the rows");
    // The list says the rows from the one at its top; it has no place for a row over the top.
    let listed = vec![(4, -30.0, 90.0), (5, 90.0, 300.0), (6, 300.0, 500.0)];
    spans.complete(listed, &[], Some(6));
    assert_eq!(pinned_item(&items, spans.standing(), 0.0), Some(3), "the message before the row at the top is the one that sticks, though no row of it was laid out");
    assert!(spans.shows(4) && spans.shows(5) && spans.shows(6), "the row at the top is among the rows that are shown now");
}

#[test]
fn a_row_that_said_where_it_is_stays_where_it_said_and_the_last_item_is_as_it_was_drawn() {
    let mut spans = Spans::default();
    spans.begin(0.0, 600.0);
    spans.note(4, 0.2, 90.2);
    spans.note(6, 300.0, 340.0);
    // The list keeps the row of the last item with the room under it in its own measure, and says a half point apart for a row that was painted on the pixel grid.
    spans.complete(vec![(4, 0.0, 90.0), (5, 90.0, 300.0), (6, 300.0, 540.0)], &[], Some(6));
    assert_eq!(spans.span_of(4), Some((0.2, 90.2)), "a row that was drawn is as it was drawn");
    assert_eq!(spans.span_of(5), Some((90.0, 300.0)), "a row that was not is where the list has it");
    assert_eq!(spans.span_of(6), Some((300.0, 340.0)), "the last item is as it was drawn, without the room under it");
    assert_eq!(spans.standing().iter().find(|row| row.0 == 6).copied(), Some((6, 300.0, 340.0)), "and so for the stand");
    assert_eq!(spans.rows().iter().map(|row| row.0).collect::<Vec<_>>(), [4, 5, 6], "each item once, in the order of the list");
}

#[test]
fn the_first_row_in_sight_is_the_first_of_all_the_rows_and_one_more_frame_is_asked_for_it_once() {
    let mut spans = Spans::default();
    spans.begin(100.0, 700.0);
    // The row at the top (4) was kept; the frame laid out the one under it. Read from what was laid out, the first row in sight would be the second.
    // Nothing was on show before this first frame, so the first row in sight asks for one more frame, once: the row after it asks for none.
    assert!(spans.note(5, 190.0, 400.0), "no card was on show yet");
    assert!(!spans.note(6, 400.0, 520.0), "once for a frame");
    spans.first_shown();
    assert_eq!(spans.first_in_sight(), Some(5));
    spans.begin(100.0, 700.0);
    assert!(!spans.note(5, 180.0, 390.0), "the card on show is made for it and it is the first that reaches below the top");
    let asked = spans.complete(vec![(4, 20.0, 180.0), (5, 180.0, 390.0)], &[], None);
    assert_eq!(spans.first_in_sight(), Some(4), "the list has a row that reaches below the top before it");
    assert!(asked, "the strip was made for the row that was not the first: one more frame");
    assert!(!spans.complete(vec![(4, 20.0, 180.0), (5, 180.0, 390.0)], &[], None), "and once, for a frame");
    // The strip is made for the row that was first, and the same rows in the next frame ask for no other.
    spans.first_shown();
    spans.begin(100.0, 700.0);
    assert!(!spans.note(4, 20.0, 180.0), "the card on show is made for it");
    assert!(!spans.note(5, 180.0, 390.0));
    assert!(!spans.complete(vec![(4, 20.0, 180.0), (5, 180.0, 390.0)], &[], None), "the same rows ask for no other frame");
}

#[test]
fn a_list_that_says_nothing_leaves_the_rows_as_the_frame_had_them() {
    let mut spans = Spans::default();
    spans.begin(0.0, 600.0);
    spans.note(2, 10.0, 80.0);
    assert!(!spans.complete(Vec::new(), &[], None));
    assert_eq!(spans.standing(), [(2, 10.0, 80.0)], "no row of the list, the rows that were drawn stand for it");
    assert_eq!(spans.rows(), [(2, 10.0, 80.0)]);
}

#[test]
fn a_card_that_the_frame_did_not_lay_out_is_in_sight_by_the_list_and_not_by_the_rows_that_said() {
    let mut spans = Spans::default();
    spans.begin(0.0, 600.0);
    spans.note(1, -300.0, -200.0);
    assert!(!spans.sighted(5), "of the rows that said, the card of the item 5 is not drawn: it is taken to be out of sight");
    spans.complete(vec![(3, 20.0, 160.0), (5, 200.0, 420.0)], &[], None);
    assert!(spans.sighted(5), "the list has it inside the box: it is in sight, whichever rows were laid out");
}

/// The frame that scrolled the list so that the first row (4) begins a padding under the top, with the row of the card (3) over it in the band: a list that keeps what it painted shows the card
/// there, from -34 to 116 at a top of 100 and a padding of 16, and no row of that frame said so.
fn the_card_in_the_band() -> ([(usize, f32, f32); 2], [(usize, f32, f32); 1]) {
    ([(4, 116.0, 266.0), (5, 266.0, 416.0)], [(3, -34.0, 116.0)])
}

#[test]
fn a_card_that_the_list_keeps_in_the_band_over_its_first_row_is_in_sight_in_a_frame_that_kept_it_as_it_was_in_the_frame_that_drew_it() {
    // The frame that drew the card (3) whole: it is in sight, and the window took it so (the line over the field is not shown for it).
    let mut spans = Spans::default();
    spans.begin(100.0, 700.0);
    spans.note(3, 100.0, 250.0);
    spans.note(4, 250.0, 400.0);
    spans.complete(vec![(3, 100.0, 250.0), (4, 250.0, 400.0), (5, 400.0, 550.0)], &[], None);
    assert!(spans.watch(3), "the card is in sight");
    // The list moved 134 points on and the frame kept every row: nothing said where any is, and the list has the rows from the first at its top.
    let (listed, over) = the_card_in_the_band();
    spans.begin(100.0, 700.0);
    spans.complete(listed.to_vec(), &[], None);
    assert!(!spans.shows(3) && !spans.sighted(3), "without the row over the first the card is gone from the table for this frame, and the line over the field comes for it");
    spans.begin(100.0, 700.0);
    spans.complete(listed.to_vec(), &over, None);
    assert!(spans.shows(3), "the padding of the list has the card in it: the card is among the rows in sight");
    assert!(spans.sighted(3), "and it was in sight and is: the line over the field has no word to say for it");
    assert_eq!(spans.span_of(3), Some((-34.0, 116.0)));
}

#[test]
fn a_row_in_the_band_over_the_first_row_is_never_the_first_row_in_sight_and_never_a_row_that_the_stand_goes_by() {
    let (listed, over) = the_card_in_the_band();
    let mut spans = Spans::default();
    spans.begin(100.0, 700.0);
    spans.complete(listed.to_vec(), &over, None);
    assert_eq!(spans.first_in_sight(), Some(4), "the drawer of the to-dos and what the strip over the field stands for go by the first row of the list, as they did");
    assert_eq!(spans.standing().iter().map(|row| row.0).collect::<Vec<_>>(), [4, 5], "and the stand goes by the rows that the list lays out");
    assert_eq!(spans.rows().iter().map(|row| row.0).collect::<Vec<_>>(), [3, 4, 5], "the row in the band is a row in sight, in the order of the list");
}

#[test]
fn a_row_that_was_drawn_in_the_frame_stays_as_it_was_drawn_and_a_list_that_says_nothing_tells_no_row_over_its_first() {
    let (listed, over) = the_card_in_the_band();
    let mut spans = Spans::default();
    spans.begin(100.0, 700.0);
    spans.note(3, -33.6, 116.2);
    spans.complete(listed.to_vec(), &over, None);
    assert_eq!(spans.span_of(3), Some((-33.6, 116.2)), "a row that said where it is stays where it said");
    let mut nothing = Spans::default();
    nothing.begin(100.0, 700.0);
    assert!(!nothing.complete(Vec::new(), &over, None));
    assert!(nothing.rows().is_empty() && !nothing.shows(3), "no row of the list, no place for a row over it");
}

#[test]
fn the_card_in_the_band_does_not_blink_in_the_record_of_the_frames_that_kept_it_and_a_frame_that_lost_it_does() {
    use crate::chat_ui::pin_flips::{Numbers, Watch};
    let now = Numbers { below: 812.5, viewport: 600.0, content: 4200.0, width: 860.0, high: 58.0, hand: false };
    let (listed, over) = the_card_in_the_band();
    // Five frames of the card of the item 3 at the foot of the answer: drawn, kept, kept, drawn, kept. The record asks the table whether the card was drawn in each.
    let frames = |tell: bool| {
        let watch = Watch::default();
        let mut blinks = Vec::new();
        let mut spans = Spans::default();
        for drawn in [true, false, false, true, false] {
            spans.begin(100.0, 700.0);
            if drawn {
                spans.note(3, -34.0, 116.0);
            }
            spans.complete(listed.to_vec(), if tell { &over } else { &[] }, None);
            let on = spans.shows(3).then_some(0);
            blinks.extend(watch.frame(on, now));
        }
        blinks
    };
    assert_eq!(frames(true), Vec::new(), "the table has the card in every frame");
    assert!(!frames(false).is_empty(), "a table that lacks it in a frame that kept it is a blink of the card: the record still sees a frame in which a card is missing");
}


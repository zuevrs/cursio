//! Where the end of the last row stood when the page gave it to the follow (`chat_ui/page.rs`, `Page::take_hand_over_stood`): the list is put to the end in that frame, and the rows
//! stand where they stood and come to their place as a move (`ChatView::rows_stand_on`) where they were taken up by the whole of the way in one frame, the end of the answer
//! jumping by what it had gone over and the line that the work keeps under it (the owner's A1254c, «дергается, скачет»).
//! No window here: the frames are told by hand, as in `page_over_air`; what the window does with the place is `window_tests/send_top/hand_over.rs`.

use super::page::{Frame, Page, Why};
use super::*;

/// The measures of a list whose box is 800 points tall from 100 on, 900 at its bottom.
const TOP: f32 = 100.0;
const BOTTOM: f32 = 900.0;

/// A frame in which the message (the item 5) is at its line and 40 points tall, the last row ends at `end` when it was drawn, and the conversation has `items` items.
fn frame(end: Option<f32>, working: bool, items: usize) -> Frame {
    Frame { top: TOP, bottom: BOTTOM, owner: Some((TOP + S4, TOP + S4 + 40.0)), end, items, last: None, working, folds: false, low: None, now: Instant::now(), moves: false, following: false, rest_room: 0.0, keeps: 0.0 }
}

/// Where the end of an answer is that is whole in the room with `spare` points over the line that the list keeps its last row from the foot by.
fn end_with(spare: f32) -> f32 {
    BOTTOM - END - spare
}

/// A page that holds for the item 5 of six, whose row was drawn at its line, in a turn at work whose answer ends `spare` points over that line.
fn holding_with(spare: f32) -> Page {
    let mut page = Page::default();
    page.begin(5, "the message", S4);
    assert!(page.frame(&frame(Some(TOP + S4 + 40.0), true, 6)).is_some());
    assert!(page.frame(&frame(Some(end_with(spare)), true, 6)).is_some());
    page
}

#[test]
fn an_answer_that_outgrows_the_room_in_one_breath_hands_the_end_over_with_the_place_it_stood_in() {
    let mut page = holding_with(20.0);
    // A block comes whole (a table, a code block) and the end is 30 points under the foot of the box: past the line that the follow keeps it from the foot by.
    let end = BOTTOM + 30.0;
    assert_eq!(page.frame(&frame(Some(end), true, 6)), None, "the answer outgrew the room");
    assert_eq!(page.why(), Some(Why::Followed));
    assert!(page.take_hand_over(), "the list is told to go to the end");
    assert_eq!(page.take_hand_over_stood(), Some(BOTTOM - END - end), "the rows stood 66 points short of the room that the follow gives them");
    assert_eq!(page.take_hand_over_stood(), None, "and it is told once");
}

#[test]
fn a_turn_that_ends_with_its_end_in_the_strip_over_the_field_hands_the_end_over_with_the_place_it_stood_in() {
    let mut page = holding_with(4.0);
    // The row that ends the turn is not drawn yet; then it is, and the end has come down into the strip that the list keeps under its last row.
    assert!(page.frame(&frame(None, false, 7)).is_some());
    let end = end_with(4.0) + 24.0;
    assert_eq!(page.frame(&frame(Some(end), false, 7)), Some(0.0));
    assert_eq!(page.why(), Some(Why::Over));
    assert!(page.take_hand_over());
    assert_eq!(page.take_hand_over_stood(), Some(-20.0), "the end stood 20 points into the strip");
}

#[test]
fn an_end_that_is_further_from_the_follows_place_than_the_list_is_seen_to_go_is_handed_over_with_no_place() {
    // At the longest way that is seen to go (160 points) the rows still stand where they stood; one point more and the list goes to the end at once.
    for (past, place) in [(160.0, Some(-160.0)), (161.0, None), (400.0, None)] {
        let mut page = holding_with(20.0);
        assert_eq!(page.frame(&frame(Some(BOTTOM - END + past), true, 6)), None, "{past} points past the place of the follow");
        assert!(page.take_hand_over(), "{past}: the list is told to go to the end");
        assert_eq!(page.take_hand_over_stood(), place, "{past} points past the place of the follow");
    }
}

#[test]
fn a_place_that_was_not_asked_for_is_forgotten_when_the_thread_is_cut_or_another_message_is_sent() {
    for cut in [true, false] {
        let mut page = holding_with(20.0);
        assert_eq!(page.frame(&frame(Some(BOTTOM + 30.0), true, 6)), None);
        if cut {
            page.switched();
        } else {
            page.sent(true, false, 7);
        }
        assert!(!page.take_hand_over(), "the Thread was cut: {cut}");
        assert_eq!(page.take_hand_over_stood(), None, "the Thread was cut: {cut}");
    }
}

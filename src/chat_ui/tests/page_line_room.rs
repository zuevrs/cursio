//! Where the page hands the end of an answer to the follow while the turn works (`chat_ui/page.rs`, `Held::outgrown`, `Frame::keeps`): the follow keeps the room of the line that says what the
//! agent does under the last row besides `END`, so an end that had come down to `END` first was taken up by that room and by what it had gone over (38 points and a few more in a recorded
//! run, the owner's A1254c, «дергается, скачет, текст поверх текста»), with its last lines over the strip of the field until it was. The page lets go where the follow would put the end.
//! No window here: the frames are told by hand, as in `page_hand_over_stood`; what the window does with the place is `window_tests/send_top/hand_over.rs`.

use super::live_line;
use super::page::{Frame, Page, Why};
use super::*;

/// The measures of a list whose box is 800 points tall from 100 on, 900 at its bottom.
const TOP: f32 = 100.0;
const BOTTOM: f32 = 900.0;

/// The room that the line keeps under the last row, from the code that draws it.
const LINE: f32 = live_line::ROOM;

/// A frame in which the message (the item 5) is at its line and 40 points tall, the last row ends at `end` when it was drawn, and the line keeps `keeps` points under the row.
fn frame(end: Option<f32>, working: bool, keeps: f32) -> Frame {
    Frame { top: TOP, bottom: BOTTOM, owner: Some((TOP + S4, TOP + S4 + 40.0)), end, items: 6, last: None, working, folds: false, low: None, now: Instant::now(), moves: false, following: false, rest_room: 0.0, keeps }
}

/// Where the follow puts the end of the last row while the line keeps its room: over `END` and over the line.
fn place() -> f32 {
    BOTTOM - END - LINE
}

/// A page that holds for the item 5 of six, whose row was drawn at its line, in a turn at work with `keeps` points of line under the row.
fn holding(keeps: f32) -> Page {
    let mut page = Page::default();
    page.begin(5, "the message", S4);
    assert!(page.frame(&frame(Some(TOP + S4 + 40.0), true, keeps)).is_some());
    page
}

#[test]
fn an_answer_that_comes_to_the_place_of_the_follow_while_the_line_keeps_its_room_is_handed_over_there() {
    let mut page = holding(LINE);
    // The answer grows into the room, up to the place where the follow puts the end: the page holds.
    for end in [300.0, 600.0, place() - 1.0, place()] {
        assert!(page.frame(&frame(Some(end), true, LINE)).is_some(), "the end is at {end}");
        assert!(page.holds(), "the end is at {end}");
    }
    // The next frame draws it a few points past that place, which is still over the strip of the field: the page lets go, and the rows stand where they are short of the place by what
    // the end had gone over, and that is all there is to move.
    assert_eq!(page.frame(&frame(Some(place() + 3.0), true, LINE)), None, "the end came 3 points past the place of the follow");
    assert_eq!(page.why(), Some(Why::Followed));
    assert!(page.take_hand_over(), "the list is told to go to the end");
    assert_eq!(page.take_hand_over_stood(), Some(LINE - 3.0), "the rows stood 3 points short of the room that the follow keeps under them");
}

#[test]
fn the_way_the_rows_have_to_move_at_the_hand_over_is_what_the_last_chunk_went_over_and_not_the_room_of_the_line_as_well() {
    // Whatever the words that come in one frame add to the end, the page held the end over the place of the follow in every frame before the last, so the rows stand short of the place
    // by what that chunk went over it, which is less than the chunk (and was that and the 38 points of the line as well).
    for chunk in [4.0, 12.0, 24.0, 48.0, 90.0] {
        let mut page = holding(LINE);
        let mut end = 300.0;
        while page.frame(&frame(Some(end), true, LINE)).is_some() {
            end += chunk;
        }
        assert_eq!(page.why(), Some(Why::Followed), "a chunk of {chunk}");
        assert!(page.take_hand_over(), "a chunk of {chunk}: the list is told to go to the end");
        let stood = page.take_hand_over_stood().expect("the rows stand where they stood");
        let way = LINE - stood;
        assert!(way > 0.5 && way <= chunk + 0.5, "a chunk of {chunk}: the rows had {way} points to go to their place, the end being at {end} and the place at {}", place());
    }
}

#[test]
fn where_the_line_keeps_no_room_the_end_is_handed_over_where_it_always_was() {
    let mut page = holding(0.0);
    for end in [300.0, BOTTOM - END - 1.0, BOTTOM - END] {
        assert!(page.frame(&frame(Some(end), true, 0.0)).is_some(), "the end is at {end}");
        assert!(page.holds(), "the end is at {end}");
    }
    assert_eq!(page.frame(&frame(Some(BOTTOM - END + 1.0), true, 0.0)), None);
    assert_eq!(page.why(), Some(Why::Followed));
    assert!(page.take_hand_over());
    assert_eq!(page.take_hand_over_stood(), Some(-1.0), "the end was 1 point past the place of the follow, which is the foot less END");
}

#[test]
fn a_turn_that_is_over_has_no_line_to_keep_the_end_from_the_strip() {
    // The line is gone with the turn: the room that the answer did not use is kept for an end that is over the strip, whatever the frame still says of the line.
    let mut page = holding(LINE);
    assert!(page.frame(&frame(Some(500.0), true, LINE)).is_some());
    let end = BOTTOM - END - 10.0;
    assert!(page.frame(&frame(Some(end), false, LINE)).is_some(), "the end is 10 points over the strip when the turn is over");
    assert!(page.kept(), "the room is kept");
    assert_eq!(page.why(), None, "and nothing was let go of");
}

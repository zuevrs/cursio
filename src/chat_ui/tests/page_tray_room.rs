//! The page (`chat_ui/page.rs`) and the tray of to-dos at the top of the list: the tray pushes the rows down by its room as it opens and takes it back as it shuts, and that is
//! not the reader moving the list; any other move of the message from its line is. No window here: the frames are told by hand, as `rest::State` tells them in a window.

use super::page::{Frame, Page, Why};
use super::*;

/// The measures of a list whose box is 800 points tall from 100 on, 900 at its bottom.
const TOP: f32 = 100.0;
const BOTTOM: f32 = 900.0;

/// A frame in which the row of the message was drawn `shift` points under its line, in a turn at work.
fn frame(shift: f32) -> Frame {
    Frame {
        top: TOP,
        bottom: BOTTOM,
        owner: Some((TOP + S4 + shift, TOP + S4 + shift + 40.0)),
        end: Some(300.0),
        items: 6,
        last: None,
        working: true,
        folds: false,
        low: None,
        now: Instant::now(),
        moves: false,
        following: false,
        rest_room: 0.0,
        keeps: 0.0,
    }
}

/// A page that holds for the item 5 of six, whose row has been drawn at its line.
fn holding() -> Page {
    let mut page = Page::default();
    page.begin(5, "the message", S4);
    assert!(page.frame(&frame(0.0)).is_some());
    page
}

#[test]
fn a_reader_who_moves_the_list_a_few_lines_takes_the_page_back_where_there_is_no_tray() {
    for shift in [14.0, 40.0, 60.0, 120.0, 400.0] {
        let mut page = holding();
        page.tray_is(0.0);
        assert_eq!(page.frame(&frame(shift)), None, "the message is {shift} points under its line and no tray pushed it there");
        assert!(!page.holds());
        assert_eq!(page.why(), Some(Why::Scrolled));
    }
}

#[test]
fn a_tray_that_is_there_lets_the_message_stand_lower_by_its_room_and_no_more() {
    let tray = 240.0;
    let mut page = holding();
    page.tray_is(tray);
    assert!(page.frame(&frame(tray)).is_some(), "the room of the tray is not the reader's move");
    page.tray_is(tray);
    assert!(page.frame(&frame(tray + 5.0)).is_some(), "and the few points that the message is still coming in by are not either");
    page.tray_is(tray);
    assert_eq!(page.frame(&frame(tray + 60.0)), None, "a message that stands 60 points lower than the tray puts it is where the reader left it");
    assert_eq!(page.why(), Some(Why::Scrolled));
}

#[test]
fn a_tray_that_shuts_goes_out_over_frames_and_the_rows_measured_before_stand_as_low_as_they_did() {
    let mut page = holding();
    // The tray is open, 240 points of room, and shuts: each frame has less room, and its rows are those of the frame before it.
    page.tray_is(240.0);
    assert!(page.frame(&frame(240.0)).is_some());
    page.tray_is(200.0);
    assert!(page.frame(&frame(240.0)).is_some(), "the rows were measured with the room of the frame before");
    page.tray_is(160.0);
    assert!(page.frame(&frame(200.0)).is_some());
    page.tray_is(0.0);
    assert!(page.frame(&frame(160.0)).is_some(), "the tray is gone in this frame, and the rows are those of the frame in which it was there");
    // Two frames after the tray went the rows have no room of it to stand on: a message that is still lower is the reader's move.
    page.tray_is(0.0);
    assert_eq!(page.frame(&frame(160.0)), None);
    assert_eq!(page.why(), Some(Why::Scrolled));
}

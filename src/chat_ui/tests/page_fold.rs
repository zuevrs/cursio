//! The page (`chat_ui/page.rs`) at the end of a turn whose work folds into one line (`fix4_page_fold`). The rows after the message give up their
//! height, at once or over `Tempo::OPEN`, and the answer comes up under the message: a list whose content is shorter than its box slides its top
//! up until the content fills it, so the room that was worked out from where the end was before the fold is not enough, and the page leaves
//! the whole box as room until the rows stand still. No window here: the frames are told by hand, as in `new_page`.

use super::page::{Frame, Page, RESERVE, Why, fold_time, room_for};
use super::*;

/// The measures of a list whose box is 800 points tall from 100 on, 900 at its bottom.
const TOP: f32 = 100.0;
const BOTTOM: f32 = 900.0;
const BOX: f32 = BOTTOM - TOP;

/// The clock of the first frame, and a moment `ms` after it.
fn at(ms: u64) -> Instant {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    *START.get_or_init(Instant::now) + Duration::from_millis(ms)
}

/// The clock of the frame from which the rows that a frame is told of stand for the whole of the move of the fold. The fold begins in the frame at 32 ms, which sees the turn over,
/// and the page waits for the time of the move (`Tempo::OPEN`), the moment that its last frame is drawn in and a frame more (`fold_time`): rows that were drawn at this clock or after it
/// have had all of that, and rows that were drawn before it have not. It follows the move, whatever the time of it is.
fn moved_by() -> u64 {
    32 + u64::try_from(fold_time().as_millis()).expect("a wait of a few hundred milliseconds")
}

/// A frame of the conversation of six items, whose message (the item 5) is at its line, `ms` after the first: `end` is where the last row ends when
/// it was drawn, `low` where the lowest row that was drawn ends (the 5 is its number), and `folds` whether the work of the turn folds.
fn frame(ms: u64, end: Option<f32>, low: f32, working: bool, folds: bool) -> Frame {
    Frame { top: TOP, bottom: BOTTOM, owner: Some((TOP + S4, TOP + S4 + 40.0)), end, items: 6, last: None, working, folds, low: Some((5, low)), now: at(ms), moves: true, following: false, rest_room: 0.0, keeps: 0.0 }
}

/// A page that holds for the item 5 of six, whose row was drawn at its line, in a turn that is at work with the lowest row at the foot and the end of
/// the last row in sight.
fn working() -> Page {
    let mut page = Page::default();
    page.begin(5, "the message", S4);
    page.frame(&frame(0, None, 880.0, true, false)).expect("the first frame has room for the whole box");
    // Mended to the new fact (fix208_thread_send_to_top, the owner's A579): the second frame of the work had the end of the last row below the box (none:
    // not drawn), and the page lets go of the message for the follow of the end in a frame like that once the message has landed (`Held::outgrown`). What
    // the fold is about is the work of a turn whose rows from the message on still come to no more than the room: the last row ends in sight.
    assert!(page.frame(&frame(16, Some(BOTTOM - END - 50.0), 880.0, true, false)).is_some());
    page
}

/// The frame that sees the turn over, with the work folding, and the frames of the fold after it: the lowest row goes up as the rows give up their
/// height, one frame after the other, and the room is the whole box in every one.
fn fold(page: &mut Page) {
    for (ms, low) in [(32, 880.0), (48, 760.0), (64, 640.0), (80, 560.0), (96, 520.0)] {
        assert_eq!(page.frame(&frame(ms, None, low, false, true)), Some(BOX), "{ms} ms: the rows move, the room is the box");
    }
}

#[test]
fn a_turn_that_ends_with_its_work_folding_keeps_the_whole_box_as_room_while_the_rows_move() {
    let mut page = working();
    assert_eq!(page.frame(&frame(32, None, 880.0, false, true)), Some(BOX), "the end is below the box: nothing is let go of, the work is about to fold");
    assert!(page.holds() && !page.kept(), "the page holds, and the turn is not decided yet");
    fold(&mut page);
    assert!(page.holds(), "{:?}", page.why());
}

#[test]
fn the_rows_that_stand_still_for_two_frames_settle_the_room_but_not_before_the_move_has_run_its_time() {
    let mut page = working();
    fold(&mut page);
    // The lowest row stands where it stood for three frames in a row, and the clock has not gone far: the move may not be over.
    for ms in [112, 128, 144] {
        assert_eq!(page.frame(&frame(ms, None, 520.0, false, true)), Some(BOX), "{ms} ms: the rows stand still, and the clock says the move may run");
    }
    // The clock has gone by the time of the move (and the moment that its last frame is drawn in) and the rows stand, but the rows that this frame is told of
    // were drawn in the frame before it, at 144 ms, when the move had not run its time (mended to the new fact, b953: it settled here, on the clock of the frame that asks).
    assert_eq!(page.frame(&frame(moved_by(), Some(540.0), 520.0, false, true)), Some(BOX), "the rows are those of the frame at 144 ms");
    // The next frame has the rows of the one before it: the room is worked out from the end again, and what the end is is looked at in the frame after.
    let settled = page.frame(&frame(moved_by() + 16, Some(540.0), 520.0, false, true)).expect("the page is still held in the frame that settles");
    assert_eq!(settled, room_for(BOTTOM, 540.0));
    assert!(!page.kept(), "the end is decided in the next frame");
    assert_eq!(page.frame(&frame(moved_by() + 32, Some(540.0), 520.0, false, true)), Some(room_for(BOTTOM, 540.0)));
    assert!(page.holds() && page.kept(), "the answer is in sight under the message: the room that it did not use is kept, as it is for any turn");
}

#[test]
fn a_frame_that_moves_the_rows_starts_the_count_of_the_frames_that_stand_still_again() {
    let mut page = working();
    fold(&mut page);
    page.frame(&frame(112, None, 520.0, false, true));
    page.frame(&frame(128, None, 520.0, false, true));
    // The clock has run by: one more frame and it would be settled, but the lowest row moved.
    assert_eq!(page.frame(&frame(moved_by(), None, 490.0, false, true)), Some(BOX), "a row that moved is not standing");
    assert_eq!(page.frame(&frame(moved_by() + 16, None, 490.0, false, true)), Some(BOX), "and one frame of standing is not two");
    assert!(page.frame(&frame(moved_by() + 32, Some(500.0), 490.0, false, true)).is_some_and(|room| room < BOX), "the second frame of standing settles it");
}

/// `b953`: the rows that a frame is told of were drawn in the frame before it (`Frame::low`), so the time of the move has gone by for them only when it had gone by on
/// the clock of THAT frame. A frame that came late (a stall, a clock stepped by hand) has a clock that is far past the time of the move and rows that were drawn at the
/// beginning of it, standing still for two frames because the move had not begun to show: they say nothing of the move after that.
#[test]
fn the_time_of_the_move_is_counted_on_the_clock_of_the_frame_that_drew_the_rows_and_not_of_the_one_that_asks() {
    let mut page = working();
    fold(&mut page);
    for ms in [112, 128] {
        assert_eq!(page.frame(&frame(ms, None, 520.0, false, true)), Some(BOX));
    }
    assert_eq!(page.frame(&frame(400, None, 520.0, false, true)), Some(BOX), "the clock is far past the move, but the rows are those of the frame at 128 ms");
    assert!(page.folding(), "one more frame, and it is the rows of the one at 400 ms that are looked at");
    let settled = page.frame(&frame(416, Some(540.0), 520.0, false, true)).expect("the page is still held in the frame that settles");
    assert_eq!(settled, room_for(BOTTOM, 540.0));
    assert!(!page.folding(), "settled");
}

#[test]
fn a_fold_that_is_a_step_is_settled_by_two_frames_that_stand_still_where_motion_is_not_wanted() {
    let mut page = working();
    let frame = |ms: u64, end: Option<f32>, low: f32| Frame { moves: false, ..frame(ms, end, low, false, true) };
    // The step happens in the frame that sees the turn over: the lowest row of the frame after it is where the answer is, and it stands there.
    assert_eq!(page.frame(&frame(32, None, 880.0)), Some(BOX));
    assert_eq!(page.frame(&frame(48, None, 420.0)), Some(BOX), "the rows are where they went: one frame of it");
    assert_eq!(page.frame(&frame(64, Some(430.0), 420.0)), Some(BOX), "two frames: the first that stood still");
    assert_eq!(page.frame(&frame(80, Some(430.0), 420.0)).map(f32::round), Some(room_for(BOTTOM, 430.0).round()), "and the second settles it: no clock is waited for");
}

/// What opens is the table's slow move (`Dur::SLOW`), and the page waits for all of it: rows that were drawn a moment short of that time and the moment of its last frame are
/// not rows that stand still after the move, however still they stand, and those drawn after the time of the move (`moved_by`) are.
#[test]
fn the_wait_for_a_fold_covers_the_whole_of_a_slow_move_and_the_moment_of_its_last_frame() {
    let mut page = working();
    fold(&mut page);
    for ms in [112, 128] {
        assert_eq!(page.frame(&frame(ms, None, 520.0, false, true)), Some(BOX));
    }
    let short = 32 + u64::try_from((widgets::Dur::SLOW + widgets::Dur::INSTANT).as_millis()).expect("a few hundred milliseconds") - 1;
    assert_eq!(page.frame(&frame(short, Some(540.0), 520.0, false, true)), Some(BOX), "the rows are those of the frame at 128 ms");
    assert_eq!(
        page.frame(&frame(short + 16, Some(540.0), 520.0, false, true)),
        Some(BOX),
        "the rows were drawn at {short} ms, a moment short of the slow move and the moment of its last frame: the page still waits"
    );
    page.frame(&frame(moved_by() + 16, Some(540.0), 520.0, false, true));
    let settled = page.frame(&frame(moved_by() + 32, Some(540.0), 520.0, false, true)).expect("the page is still held in the frame that settles");
    assert_eq!(settled, room_for(BOTTOM, 540.0), "rows that were drawn after the whole wait have had the move");
}

#[test]
fn a_wait_for_the_clock_is_not_ended_by_frames_that_are_drawn_at_the_same_instant() {
    // A clock that is stepped by hand does not move between the frames that a script draws while it waits: the rows stand still at the
    // beginning of the move, and the room must not be taken for settled there.
    let mut page = working();
    for _ in 0..8 {
        assert_eq!(page.frame(&frame(32, None, 880.0, false, true)), Some(BOX));
    }
    // The clock goes by in the next frame, but the rows that this frame is told of were drawn in the frame before it, at the same instant as the first (mended to the new
    // fact, b953: it settled here, on the clock of the frame that asks).
    assert_eq!(page.frame(&frame(32 + 400, Some(540.0), 880.0, false, true)), Some(BOX), "the clock went by in this frame, and its rows were drawn before it");
    assert!(page.frame(&frame(32 + 416, Some(540.0), 880.0, false, true)).is_some_and(|room| room < BOX), "the rows of the frame after were drawn at the clock that went by: it is settled");
}

#[test]
fn an_answer_that_is_longer_than_the_box_is_let_go_of_after_the_fold_with_what_the_reserve_leaves_as_the_room() {
    let mut page = working();
    fold(&mut page);
    for ms in [112, 128] {
        page.frame(&frame(ms, None, 520.0, false, true));
    }
    // The rows of the frame after the time of the move are those of the one at 128 (mended to the new fact, b953: the clock of the frame that asks is no longer the one that counts).
    assert_eq!(page.frame(&frame(moved_by(), None, 520.0, false, true)), Some(BOX));
    // The end is below the box: the room that the page leaves is the reserve, and not the whole box (that room would stay under the end of a
    // long answer for as long as the reader is up in it).
    assert_eq!(page.frame(&frame(moved_by() + 16, None, 520.0, false, true)), Some(RESERVE));
    assert_eq!(page.frame(&frame(moved_by() + 32, None, 520.0, false, true)), None, "and the page is let go of in the frame after");
    assert_eq!(page.why(), Some(Why::Over));
}

#[test]
fn a_reader_who_moves_the_list_while_the_work_folds_takes_the_page_back() {
    let mut page = working();
    fold(&mut page);
    let moved = Frame { owner: Some((TOP + S4 + 80.0, TOP + S4 + 120.0)), ..frame(112, None, 600.0, false, true) };
    assert_eq!(page.frame(&moved), None, "the message is 80 points from its line: the page is his");
    assert_eq!(page.why(), Some(Why::Scrolled));
    assert!(!page.holds());
}

#[test]
fn a_message_sent_while_the_work_folds_lets_go_of_the_page_and_a_new_one_waits_for_nothing() {
    let mut page = working();
    fold(&mut page);
    assert!(page.folding(), "the page waits for the rows to stand still");
    page.sent(true, false, 6);
    assert!(!page.holds() && !page.folding(), "the message that is sent takes the page, and there is nothing left to wait for");
    assert_eq!(page.why(), Some(Why::Sent));
    // The new message has a page of its own, whose turn begins at work: the fold of the one before is not remembered, and its row is not
    // drawn yet in the first frame, which has the whole box for the room as any new page does.
    page.begin(7, "and one more thing", S4);
    assert_eq!(page.frame(&Frame { owner: None, items: 8, ..frame(200, None, 880.0, true, false) }), Some(BOX), "the first frame of the new page has the whole box");
    assert!(page.holds() && !page.folding());
}

#[test]
fn a_turn_whose_work_does_not_fold_is_decided_in_the_frame_that_sees_it_end_as_it_was() {
    let mut page = working();
    assert_eq!(page.frame(&frame(32, None, 880.0, false, false)), None, "nothing folds and the end is below the box: it is let go of at once");
    assert_eq!(page.why(), Some(Why::Over));
    let mut inside = working();
    assert!(inside.frame(&frame(32, Some(420.0), 420.0, false, false)).is_some() && inside.kept(), "nothing folds and the end is in sight: the room is kept at once");
    assert!(!inside.folding());
}

#[test]
fn a_page_that_waits_for_a_fold_says_so_until_it_is_settled() {
    let mut page = working();
    assert!(!page.folding(), "the turn is at work");
    page.frame(&frame(32, None, 880.0, false, true));
    assert!(page.folding(), "frames are asked for until the rows have stood still");
    fold(&mut page);
    page.frame(&frame(112, None, 520.0, false, true));
    page.frame(&frame(128, None, 520.0, false, true));
    page.frame(&frame(moved_by(), Some(540.0), 520.0, false, true));
    assert!(page.folding(), "the rows of this frame were drawn at 128 ms (mended to the new fact, b953)");
    page.frame(&frame(moved_by() + 16, Some(540.0), 520.0, false, true));
    assert!(!page.folding(), "settled");
}

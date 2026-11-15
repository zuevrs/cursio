//! The way back to the latest waits for the end to be out of sight for `SETTLE`, where no page owns the end (`fix399_latest_pill_settles`, the owner's A817, the second
//! time after A794: the blue pill over the field came in for a moment when a row of commands came and went and the box of the list changed for a few frames) and
//! where a page owns it (`fix413_latest_pill_dock_frame`, the third time: the pill came in for ONE frame when the ask dock went, for the box of the list grew and the end
//! was below the foot in exactly two frames, which was all that the wait under a page asked for).
//! No window here: the frames and the clock are told by hand, as `ChatView::pill_in_this_frame` asks `Page::pill` in a window. A window of the tests orders its
//! frames so that a pill that is offered for a moment is not seen drawn, so this pins the rule, and `pill-flips.jsonl` says what a real window does.

use crate::chat_ui::page::{Look, Page, Pill, SETTLE};
use std::time::{Duration, Instant};

/// Where a list stands that a page took from its end: it stays there while the box of the list gets shorter or taller.
const PLACE: (usize, f32) = (40, 12.0);

/// The end of what was said last is in plain view, and the list does not follow it (a page left it where it stands).
fn at_the_end() -> Look {
    Look { in_sight: true, following: false, top: PLACE }
}

/// The same list, and the end is below the foot: the box is shorter, and nothing moved the list.
fn below_the_foot() -> Look {
    Look { in_sight: false, following: false, top: PLACE }
}

/// A page that holds, as in the turn in which the agent's ask is answered and its dock goes.
fn holding() -> Page {
    let mut page = Page::default();
    page.begin(5, "the message", 0.0);
    page
}

/// The room that a page gave, left as it was while the reader is up in the Thread: the page let go, and the end is still its own.
fn room_left() -> Page {
    let mut page = Page::default();
    page.leaves_room(true);
    page
}

#[test]
fn the_end_out_of_sight_for_a_blink_is_never_offered_and_for_300_ms_is_and_after_a_reader_scrolled_it_is_at_once() {
    let t0 = Instant::now();
    let at = |ms: u64| t0 + Duration::from_millis(ms);

    // A list that follows its end, and a row of commands that comes for three frames inside 100 ms: the end is below the foot in them, and it is never offered.
    let page = Page::default();
    let following = |in_sight| Look { in_sight, following: true, top: (80, 0.0) };
    assert_eq!(page.pill(false, following(true), at(0)), Pill::Held, "the reader is at the end of the list that follows it");
    for ms in [16, 33, 50] {
        assert_ne!(page.pill(false, following(false), at(ms)), Pill::Offered, "{ms} ms: a list that follows its end, with a box that is shorter for a blink");
    }
    assert_eq!(page.pill(false, following(true), at(66)), Pill::Held, "the row is gone: the end is in plain view again");

    // The same where the list does not follow (a page left it where it stands): three frames inside 100 ms, then the box is as it was.
    let page = Page::default();
    assert_eq!(page.pill(false, at_the_end(), at(0)), Pill::Held);
    for ms in [16, 33, 50] {
        assert_eq!(page.pill(false, below_the_foot(), at(ms)), Pill::Waits, "{ms} ms: the end is below the foot for a moment, and one more frame is asked for");
    }
    assert_eq!(page.pill(false, at_the_end(), at(66)), Pill::Held, "the end is back: it was a blink, and the way back was never offered");
    // And the wait begins again for the next one, from its own first frame.
    assert_eq!(page.pill(false, below_the_foot(), at(1000)), Pill::Waits);
    assert_eq!(page.pill(false, at_the_end(), at(1100)), Pill::Held, "a second blink, 100 ms long, is not offered either");

    // Out of sight for 300 ms IS offered: from SETTLE after the end went out of sight, in the first frame that comes then, and in every one after it.
    assert_eq!(page.pill(false, below_the_foot(), at(2000)), Pill::Waits, "the end went out of sight");
    assert_eq!(page.pill(false, below_the_foot(), at(2000) + SETTLE - Duration::from_millis(1)), Pill::Waits, "one millisecond short of SETTLE");
    assert_eq!(page.pill(false, below_the_foot(), at(2000) + SETTLE), Pill::Offered, "SETTLE after: the reader is away from the end");
    assert_eq!(page.pill(false, below_the_foot(), at(2300)), Pill::Offered, "at 300 ms it is offered");
    assert_eq!(page.pill(false, below_the_foot(), at(9000)), Pill::Offered, "and it stays offered while the end is out of sight");
    assert_eq!(page.pill(false, Look { in_sight: true, following: true, top: (80, 0.0) }, at(9016)), Pill::Held, "the reader is back at the end: the way back goes");

    // A reader who scrolls: the list is not where it was and does not follow, and the way back is offered in that very frame, not SETTLE after it.
    let page = Page::default();
    assert_eq!(page.pill(false, following(true), at(0)), Pill::Held, "at the end of a list that follows it");
    let scrolled = Look { in_sight: false, following: false, top: (30, 4.0) };
    assert_eq!(page.pill(false, scrolled, at(20)), Pill::Offered, "right after the wheel: at once");
    assert_eq!(page.pill(false, scrolled, at(36)), Pill::Offered, "and the pill stays up while the hand is still");
    assert_eq!(page.pill(false, Look { top: (30, 400.0), ..scrolled }, at(52)), Pill::Offered, "and when it goes on");
}

// The dock that goes (fix413, the owner's A817, the third time): the agent's ask is answered, the dock leaves, the box of the list grows and the end of what was
// said last is below the foot in two frames, 16 ms apart, until it is drawn again. Under a page that was enough for the way back to be offered from the second
// frame, and the kit began to bring the pill in for the one frame that was left. It is offered now when the end has been out of sight for `SETTLE` since the first
// of the frames, as where no page owns the end, unless a hand moved the list.
#[test]
fn where_a_page_owns_the_end_the_pill_waits_for_two_frames_and_for_settle_and_a_hand_has_it_at_once() {
    let t0 = Instant::now();
    let at = |ms: u64| t0 + Duration::from_millis(ms);
    type Owner = (&'static str, fn() -> Page);
    let owners: [Owner; 2] = [("a page that holds", holding), ("the room that a page left", room_left)];

    for (owner, page_of) in owners {
        // The dock goes: the end is below the foot in two frames, and in plain view in the third. It is never offered, and the frames are asked for.
        let page = page_of();
        assert_eq!(page.pill(true, at_the_end(), at(0)), Pill::Held, "{owner}: the reader is at the end, under the dock");
        assert_eq!(page.pill(false, below_the_foot(), at(16)), Pill::Waits, "{owner}: the dock went and the end is below the foot: the first frame");
        assert_eq!(page.pill(false, below_the_foot(), at(32)), Pill::Waits, "{owner}: 16 ms later, the second frame: two in a row are not the reader going away");
        assert_eq!(page.pill(true, at_the_end(), at(48)), Pill::Held, "{owner}: the end is drawn again: it was a blink, and the way back was never offered");

        // The end that stays out of sight for SETTLE since the first of the frames IS the reader going away: offered from then, and it stays up.
        assert_eq!(page.pill(false, below_the_foot(), at(1000)), Pill::Waits, "{owner}: the end went out of sight");
        assert_eq!(page.pill(false, below_the_foot(), at(1016)), Pill::Waits, "{owner}: the second frame");
        assert_eq!(page.pill(false, below_the_foot(), at(1000) + SETTLE - Duration::from_millis(1)), Pill::Waits, "{owner}: one millisecond short of SETTLE");
        assert_eq!(page.pill(false, below_the_foot(), at(1000) + SETTLE), Pill::Offered, "{owner}: SETTLE after the first frame");
        assert_eq!(page.pill(false, below_the_foot(), at(9000)), Pill::Offered, "{owner}: and it stays up while the end is out of sight");
        assert_eq!(page.pill(true, at_the_end(), at(9016)), Pill::Held, "{owner}: the end is in plain view again: the way back goes");
        assert_eq!(page.pill(false, below_the_foot(), at(9032)), Pill::Waits, "{owner}: and the next stretch waits from its own first frame");
        assert_eq!(page.pill(false, below_the_foot(), at(9048)), Pill::Waits, "{owner}: its second frame too");

        // A hand that moved the list (it does not follow its end and stands elsewhere than in the frame before) has the way back in that frame, and keeps it while
        // it is still: a reader who turns the wheel up under a page does not wait.
        let page = page_of();
        assert_eq!(page.pill(true, at_the_end(), at(0)), Pill::Held, "{owner}: at the end");
        let scrolled = Look { in_sight: false, following: false, top: (30, 4.0) };
        assert_eq!(page.pill(false, scrolled, at(16)), Pill::Offered, "{owner}: right after the wheel: at once");
        assert_eq!(page.pill(false, scrolled, at(32)), Pill::Offered, "{owner}: and it stays up while the hand is still");
        assert_eq!(page.pill(true, Look { in_sight: true, ..scrolled }, at(48)), Pill::Held, "{owner}: back at the end it goes");

        // A list that moved while it follows its end was moved by the page (the message going to its line), not by a hand: that frame waits.
        let page = page_of();
        assert_eq!(page.pill(true, at_the_end(), at(0)), Pill::Held, "{owner}: at the end");
        let carried = Look { in_sight: false, following: true, top: (30, 4.0) };
        assert_eq!(page.pill(false, carried, at(16)), Pill::Waits, "{owner}: a list that follows its end and moved is not a hand's");
    }
}

// The wheel turned up from the end (fix424, after fix413: the pill was no more drawn after a reader turned the wheel up in the scripted look at it). The frame that shows
// the list moved still reads the end of the place that the list has just left (the frames of a window are built before their rows are laid out), so it sees the end in plain
// view and uses the move up there; the frame after it knows the end is out of sight and finds the list where it stood in the frame before, so no hand is to be blamed, and
// under a page the way back waited `SETTLE` for a frame that a script never gets. The frame that shows the move asks for the next, and the way back is offered from the second
// frame that knows the end is out of sight, as it was before fix413, for a hand only: a blink that has no hand in it is still waited for, and so is a list that the page moved.
#[test]
fn a_wheel_turned_up_from_the_end_has_the_way_back_two_frames_after_it_and_not_settle_after_and_a_move_of_the_page_is_no_hand() {
    let t0 = Instant::now();
    let at = |ms: u64| t0 + Duration::from_millis(ms);
    type Owner = (&'static str, fn() -> Page);
    let owners: [Owner; 2] = [("a page that holds", holding), ("the room that a page left", room_left)];
    // The frame that shows the move reads the end of the place before it (in plain view), and the frames after it know that it is out of sight.
    let shown = Look { in_sight: true, following: false, top: (30, 4.0) };
    let away = Look { in_sight: false, ..shown };

    for (owner, page_of) in owners {
        let page = page_of();
        assert_eq!(page.pill(true, at_the_end(), at(0)), Pill::Held, "{owner}: the reader is at the end");
        assert_eq!(page.pill(true, shown, at(16)), Pill::Waits, "{owner}: the frame that shows the move cannot say where the end stands: the next frame is asked for");
        assert_eq!(page.pill(false, away, at(32)), Pill::Waits, "{owner}: the first frame that knows the end is out of sight asks for the next");
        assert_eq!(page.pill(false, away, at(48)), Pill::Offered, "{owner}: the second: 32 ms after the move was shown, not SETTLE (250 ms) after");
        assert_eq!(page.pill(false, away, at(64)), Pill::Offered, "{owner}: and it stays up while the reader is still");
        assert_eq!(page.pill(true, Look { in_sight: true, ..shown }, at(80)), Pill::Held, "{owner}: back at the end it goes");
        // The next blink has no hand in it: the move was acted on, and it is waited for as it always is.
        assert_eq!(page.pill(false, away, at(96)), Pill::Waits, "{owner}: a blink after the wheel: the first frame");
        assert_eq!(page.pill(false, away, at(112)), Pill::Waits, "{owner}: and two frames in a row are not the reader going away");

        // A small turn that leaves the end in plain view offers nothing, and what comes after it is not the wheel's either.
        let page = page_of();
        assert_eq!(page.pill(true, at_the_end(), at(0)), Pill::Held, "{owner}: at the end");
        assert_eq!(page.pill(true, shown, at(16)), Pill::Waits, "{owner}: the move is shown, and the next frame is asked for");
        assert_eq!(page.pill(true, shown, at(32)), Pill::Held, "{owner}: the end is in plain view still: a small turn, and there is nothing to go back to the latest for");
        assert_eq!(page.pill(false, away, at(48)), Pill::Waits, "{owner}: a blink after it, the first frame");
        assert_eq!(page.pill(false, away, at(64)), Pill::Waits, "{owner}: and the second: it is not the move of a hand that is acted on any more");

        // The page that moves the list (the message put on its line) is no hand: nothing is asked for, and the end that is out of sight afterwards is waited for.
        let mut page = page_of();
        assert_eq!(page.pill(true, at_the_end(), at(0)), Pill::Held, "{owner}: at the end");
        page.begin(7, "the next message", 0.0);
        assert_eq!(page.pill(true, shown, at(16)), Pill::Held, "{owner}: the page moved the list and no hand did");
        assert_eq!(page.pill(false, away, at(32)), Pill::Waits, "{owner}: the end of the answer is not drawn yet: the first frame");
        assert_eq!(page.pill(false, away, at(48)), Pill::Waits, "{owner}: and the second: the way back does not come in for every message that gets its page");

        // A list that follows its end, and moves, is the page's too: the wheel takes the list from the end first.
        let page = page_of();
        assert_eq!(page.pill(true, at_the_end(), at(0)), Pill::Held, "{owner}: at the end");
        assert_eq!(page.pill(true, Look { following: true, ..shown }, at(16)), Pill::Held, "{owner}: a list that follows its end and moved is not a hand's");
    }
}

#[test]
fn a_thread_that_opens_away_from_its_end_has_the_way_back_at_once_and_a_reader_who_stays_up_keeps_it_while_the_content_grows() {
    let t0 = Instant::now();
    let at = |ms: u64| t0 + Duration::from_millis(ms);

    // Nothing took the list from the end: it opened up in the conversation, so there is no blink to wait for.
    let page = Page::default();
    assert_eq!(page.pill(false, below_the_foot(), at(0)), Pill::Offered, "the first frame of a Thread that opens up in the conversation");

    // A reader who scrolled up and is still: the end is in plain view for a moment at the foot of the room (the list does not follow), and then out of sight again as
    // the content grows. The way back that was up is not taken away for a wait that nothing asks for.
    let page = Page::default();
    assert_eq!(page.pill(false, Look { in_sight: false, following: false, top: (10, 0.0) }, at(0)), Pill::Offered, "opened up");
    assert_eq!(page.pill(false, Look { in_sight: false, following: false, top: (10, 30.0) }, at(16)), Pill::Offered, "a turn of the wheel");
    assert_eq!(page.pill(false, Look { in_sight: true, following: false, top: (10, 30.0) }, at(32)), Pill::Offered, "the end is in view, over the room under it, and the list does not follow it");
    assert_eq!(page.pill(false, Look { in_sight: false, following: false, top: (10, 30.0) }, at(48)), Pill::Offered, "the content grows: still up, and nothing is waited for");

    // He goes back to the end and the list follows it again: the wait is there again for the next blink.
    assert_eq!(page.pill(false, Look { in_sight: true, following: true, top: (90, 0.0) }, at(64)), Pill::Held);
    assert_eq!(page.pill(false, Look { in_sight: false, following: true, top: (90, 0.0) }, at(80)), Pill::Waits);
}

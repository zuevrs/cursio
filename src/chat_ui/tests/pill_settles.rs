//! The way back to the latest, where no page owns the end, waits for the end to be out of sight for `SETTLE` (`fix399_latest_pill_settles`, the owner's A817, the second
//! time after A794: the blue pill over the field came in for a moment when a row of commands came and went and the box of the list changed for a few frames).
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

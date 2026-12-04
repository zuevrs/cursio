//! The room under a message that was sent, and the frame in which the page hands the end of an answer to the follow (`chat_ui/page.rs`,
//! `fix208_thread_send_to_top`, the owner's A579: «когда пишешь сообщение - надо чтобы сдвигалось все как в курсоре. т.е. оно вверх уходит»). No window
//! here: the frames are told by hand, as in `new_page`; what the window does with them is `window_tests/send_top.rs`.

use super::page::{Frame, NARROW, Page, RESERVE, Why, margin_for, room_for};
use super::*;

/// The measures of a list whose box is 800 points tall from 100 on, 900 at its bottom.
const TOP: f32 = 100.0;
const BOTTOM: f32 = 900.0;

/// A frame in which the message (the item 5) is at its line and 40 points tall, the last row ends at `end` when it was drawn, and the conversation has
/// `items` items.
fn frame(end: Option<f32>, working: bool, items: usize) -> Frame {
    Frame { top: TOP, bottom: BOTTOM, owner: Some((TOP + S4, TOP + S4 + 40.0)), end, items, last: None, working, folds: false, low: None, now: Instant::now(), moves: false, following: false, rest_room: 0.0, keeps: 0.0 }
}

/// A page that holds for the item 5 of six, whose row has been drawn at its line, in a turn at work.
fn holding() -> Page {
    let mut page = Page::default();
    page.begin(5, "the message", S4);
    assert!(page.frame(&frame(Some(TOP + S4 + 40.0), true, 6)).is_some());
    page
}

#[test]
fn the_room_is_what_the_box_has_left_under_the_end_and_the_reserve_and_never_less_than_nothing() {
    assert_eq!(room_for(BOTTOM, 300.0), BOTTOM - END - 300.0 + RESERVE);
    assert_eq!(room_for(BOTTOM, BOTTOM - END), RESERVE, "an answer that ends where the list keeps its END leaves only the reserve");
    assert_eq!(room_for(BOTTOM, BOTTOM + RESERVE), 0.0, "an answer that is past the foot by more than the reserve has no room to give");
    assert_eq!(room_for(BOTTOM, BOTTOM + 2000.0), 0.0, "and it is never less than nothing");
    let mut last = f32::MAX;
    for step in 0..40 {
        let room = room_for(BOTTOM, 150.0 + step as f32 * 30.0);
        assert!((0.0..=last).contains(&room), "the room is less as the answer grows: {room} after {last}");
        last = room;
    }
}

#[test]
fn a_pane_of_300_points_or_less_stands_the_message_a_small_gap_under_the_top() {
    assert_eq!(NARROW, 300.0);
    for width in [160.0, 200.0, 300.0] {
        assert_eq!(margin_for(width), S1, "a pane {width} points wide");
    }
    for width in [300.5, 410.0, 860.0, 1600.0] {
        assert_eq!(margin_for(width), S4, "a pane {width} points wide");
    }
    const { assert!(S1 < S4) };
}

#[test]
fn the_page_lets_go_for_the_follow_in_the_frame_in_which_the_end_comes_to_the_foot() {
    let mut page = holding();
    // The answer grows into the room: the end goes down, and up to the line that the list keeps its last row from the foot by the page is the page's.
    for end in [300.0, 500.0, 700.0, BOTTOM - END - 1.0, BOTTOM - END] {
        assert_eq!(page.frame(&frame(Some(end), true, 6)), Some(room_for(BOTTOM, end)), "the end is at {end}");
        assert!(page.holds() && !page.follows_the_end(true), "the end is at {end}");
    }
    // The next frame draws the end past that line: the room is used up. The page lets go, the follow has the end, and there is no room under it.
    assert_eq!(page.frame(&frame(Some(BOTTOM - END + 1.0), true, 6)), None);
    assert_eq!(page.why(), Some(Why::Followed));
    assert!(!page.holds());
    assert!(page.follows_the_end(true), "the room under the end is none from here, whatever the rest would give");
    assert!(page.take_hand_over(), "the list is told to go to the end");
    assert!(!page.take_hand_over(), "and it is told once");
}

#[test]
fn a_row_that_comes_is_not_the_room_used_up_and_a_row_that_stays_below_the_box_is() {
    let mut page = holding();
    page.frame(&frame(Some(500.0), true, 6)).unwrap();
    // A row came: it is the last, its end is not drawn yet in the frame that lays it out, and the room that there was stays.
    assert!(page.frame(&frame(None, true, 7)).is_some());
    assert!(page.holds() && !page.follows_the_end(true), "a row that is new is not a row that is below the box");
    // The next frame has no end for the last row again, and the row is not new: it is below the box.
    assert_eq!(page.frame(&frame(None, true, 7)), None);
    assert_eq!(page.why(), Some(Why::Followed));
}

#[test]
fn a_message_whose_row_has_not_been_drawn_is_not_handed_over() {
    let mut page = Page::default();
    page.begin(5, "the message", S4);
    // The list is being put to stand on the message: its row is not drawn in the first frames, and the last row of a long Thread is below the box.
    let blind = Frame { owner: None, ..frame(Some(BOTTOM + 400.0), true, 6) };
    assert_eq!(page.frame(&blind), Some(BOTTOM - TOP), "the whole box is the room until the row has been drawn");
    assert!(page.holds() && !page.follows_the_end(true));
}

#[test]
fn a_turn_that_is_over_is_not_handed_over_and_the_end_of_a_turn_gives_the_end_back() {
    let mut over = holding();
    assert_eq!(over.frame(&frame(Some(BOTTOM + 200.0), false, 6)), None, "an end below the foot when the turn is over is the old rule");
    assert_eq!(over.why(), Some(Why::Over));
    assert!(!over.follows_the_end(false));
    let mut page = holding();
    assert_eq!(page.frame(&frame(Some(BOTTOM + 200.0), true, 6)), None);
    assert!(page.follows_the_end(true));
    assert!(!page.follows_the_end(false), "the turn is over: the rest has the end again");
    assert!(!page.follows_the_end(true), "and a turn that goes on does not take it back");
}

#[test]
fn a_message_that_is_sent_forgets_the_follow_and_one_that_waits_for_the_turn_does_not() {
    let mut page = holding();
    page.frame(&frame(Some(BOTTOM + 200.0), true, 6));
    page.sent(false, true, 7);
    assert!(page.follows_the_end(true), "a message that waits for the turn that is at work changes nothing in the list");
    page.sent(true, false, 7);
    assert!(!page.follows_the_end(true), "a message that is sent begins a turn of its own");
    assert!(!page.take_hand_over());
    let mut again = holding();
    again.frame(&frame(Some(BOTTOM + 200.0), true, 6));
    again.switched();
    assert!(!again.follows_the_end(true), "a Thread that began again has no turn that was followed");
}

/// A turn that was heard whole between two frames (the agent answered at once): no frame saw it at work, and what stands after the message says that it ran. A tall answer
/// is handed to the follow, as it is for one that outgrew the room while the turn worked; one that fits keeps its room, as a turn that ended after it was seen does; and a
/// message with nothing after it is a turn that has not begun.
#[test]
fn a_turn_that_was_heard_whole_between_two_frames_is_judged_as_one_that_ended() {
    let mut tall = Page::default();
    tall.begin(5, "the message", S4);
    // The first frame that draws the message: the answer and the end of the turn are in the conversation (eight items), the last row is not drawn, and it is new.
    assert!(tall.frame(&frame(None, false, 8)).is_some() && tall.holds(), "a row that came is not yet a row that stays below the box");
    // The next frame has no end for it again, and it is not new: the answer is taller than the box and goes to the follow.
    assert_eq!(tall.frame(&frame(None, false, 8)), Some(0.0), "no room under the end");
    assert_eq!(tall.why(), Some(Why::Over));
    assert!(!tall.holds() && tall.take_hand_over(), "the page let go and the list is told to go to the end");
    let mut short = Page::default();
    short.begin(5, "the message", S4);
    assert!(short.frame(&frame(Some(TOP + S4 + 40.0 + 60.0), false, 8)).is_some());
    assert!(short.holds() && short.kept(), "an answer that fits keeps the room that it did not use");
    assert!(!short.take_hand_over());
    let mut waiting = Page::default();
    waiting.begin(5, "the message", S4);
    for _ in 0..3 {
        assert!(waiting.frame(&frame(Some(TOP + S4 + 40.0), false, 6)).is_some());
    }
    assert!(waiting.holds() && !waiting.kept() && !waiting.take_hand_over(), "a message with nothing after it is a turn that has not begun");
}

/// `fix219_send_to_top_regressions`: the turn is over before the message has risen to its line (the agent answered at once, or a script's clock does not go by while the
/// turn is heard). The room is for an answer that grows, and this one is whole: the move had put the list to stand on the message at the end of its time, with a room worked
/// out from rows that were about to change (the work of the turn folds into one line, the long answer's rows were measured as stubs), and the list slid its top up, took the
/// follow of the end back under the room and left the content above the viewport (`golden_chat_undo_chip`, `golden_chat_long_line`, `golden_chat_asleep`).
#[test]
fn a_turn_that_is_over_before_the_message_has_risen_needs_no_page() {
    let at = Instant::now();
    let mut page = Page::default();
    page.begin_gliding(5, "the message", S4);
    // Nine items: the message, its work and the answer came in one breath. The work ends at 600 now and at 300 when it has folded.
    let seen = |working: bool, ms: u64| Frame {
        folds: !working,
        following: true,
        moves: true,
        now: at + Duration::from_millis(ms),
        low: Some((8, 600.0)),
        ..frame(Some(600.0), working, 9)
    };
    let on_its_way = page.frame(&seen(true, 0)).expect("the move begins with the turn at work");
    assert!(page.gliding() && on_its_way < BOTTOM - TOP, "the room that puts the message on its way ({on_its_way})");
    // The turn is over and the time of the move has not gone by: there is nothing to rise into and nothing to keep a room for.
    assert_eq!(page.frame(&seen(false, 0)), None, "no room");
    assert_eq!(page.why(), Some(Why::Over));
    assert!(!page.holds() && !page.gliding(), "the page let go");
    assert_eq!(page.take_settle(), None, "the list is not put anywhere: it goes on following the end");
    assert!(!page.take_hand_over() && !page.follows_the_end(false));
    // A turn that goes on is still given its move, and a turn that was never seen at work is not taken for one that is over.
    let mut going = Page::default();
    going.begin_gliding(5, "the message", S4);
    for ms in [0, 16, 32] {
        assert!(going.frame(&seen(true, ms)).is_some() && going.gliding(), "a turn at work keeps its move ({ms} ms)");
    }
    let mut unseen = Page::default();
    unseen.begin_gliding(5, "the message", S4);
    assert!(unseen.frame(&seen(false, 0)).is_some() && unseen.gliding(), "a turn that was not seen at work is not over");
    // The answer came in one breath with the message and the follow pushed the message out of sight under the room that the first frame worked out for it alone
    // (`golden_chat_asleep` under a load: the move waited for a row that was never drawn, and the list showed the answer with no message above it).
    let mut asleep = Page::default();
    asleep.begin_gliding(5, "the message", S4);
    let alone = Frame { low: Some((5, TOP + S4 + 40.0)), ..frame(Some(TOP + S4 + 40.0), true, 6) };
    assert!(asleep.frame(&Frame { following: true, moves: true, ..alone }).is_some() && asleep.gliding());
    let pushed = Frame { owner: None, following: true, moves: true, ..frame(Some(TOP + S4 + 40.0 + 62.0), true, 8) };
    assert!(asleep.frame(&pushed).is_some() && asleep.gliding(), "while the turn is at work the move waits for the rows, as it did");
    assert_eq!(asleep.frame(&Frame { working: false, ..pushed }), None, "and when the turn is over it does not wait for a row that is out of sight");
    assert_eq!(asleep.why(), Some(Why::Over));
}

/// `b952`: the message is pushed out of sight while the turn is still at work (the first chunk of the answer is longer than the box, and the follow put its end at the
/// foot with the message above the top). The move kept the room that its last frame had under that end until the turn was over, a blank of that height under a text that
/// streams (`fix219` let the page go only for a turn that was over). A row that stays out of sight is not coming: the page lets go as it does where there is no move
/// (`Page::frame`), after the same `BLIND` frames, and a frame in which the row is drawn again starts the count anew.
#[test]
fn a_move_whose_message_is_pushed_out_of_sight_while_the_turn_works_lets_go_and_takes_its_room_with_it() {
    let at = Instant::now();
    // The message is the last row, 140 points above the foot, and the answer has not begun.
    let seen = |ms: u64, owner: Option<(f32, f32)>, end: f32| Frame {
        owner,
        following: true,
        moves: true,
        now: at + Duration::from_millis(ms),
        ..frame(Some(end), true, 6)
    };
    let drawn = Some((BOTTOM - 140.0, BOTTOM - 100.0));
    let mut page = Page::default();
    page.begin_gliding(5, "the message", S4);
    assert!(page.frame(&seen(0, drawn, BOTTOM - 100.0)).is_some() && page.gliding());
    let room = page.frame(&seen(100, drawn, BOTTOM - 100.0)).expect("the move is on its way");
    assert!(room > 0.0 && page.gliding(), "the move has worked out a room under the message ({room})");
    // The chunk comes: the end of the last row is at the foot and the row of the message is not drawn. The page waits for the row as long as it does for a first one.
    for ms in [116, 132] {
        assert_eq!(page.frame(&seen(ms, None, BOTTOM - END)), Some(room), "{ms} ms: the room of the frame before, as the move had it");
        assert!(page.gliding());
    }
    assert_eq!(page.frame(&seen(148, None, BOTTOM - END)), None, "the row is out of sight for good: no room is held for it");
    assert_eq!(page.why(), Some(Why::OutOfSight));
    assert!(!page.holds() && !page.gliding(), "the page let go, and the move with it");
    assert_eq!(page.take_settle(), None, "the list is not put anywhere");
    assert!(!page.take_hand_over() && !page.follows_the_end(true), "the rest has the end, as it has it where a message has no page");
    // A frame in which the row is drawn again is not a row that is out of sight: the count begins again.
    let mut again = Page::default();
    again.begin_gliding(5, "the message", S4);
    assert!(again.frame(&seen(0, drawn, BOTTOM - 100.0)).is_some());
    for (ms, owner) in [(16, None), (32, None), (48, drawn), (64, None), (80, None)] {
        assert!(again.frame(&seen(ms, owner, BOTTOM - 100.0)).is_some() && again.gliding(), "{ms} ms: the row was seen a moment ago");
    }
    assert_eq!(again.frame(&seen(96, None, BOTTOM - 100.0)), None);
    assert_eq!(again.why(), Some(Why::OutOfSight));
}

/// `fix324`: the time of the move is counted from the frame in which the row of the message was DRAWN. A frame is told of the rows of the frame before it, so the first frame
/// that knows the row may come a whole move after the one that drew it (a script steps its clock by hand with `tick`, a window can stall): the move began at that late frame,
/// the message stood at the foot with the clock gone by, and `chat_rest_gui.sh` found the question at the foot one run in two on the kit 0.8.1. It is the way `Folding::drawn`
/// counts the fold of the work.
#[test]
fn a_frame_that_comes_late_finds_the_move_of_a_message_drawn_at_its_start_over() {
    let at = Instant::now();
    let seen = |ms: u64, owner: Option<(f32, f32)>| Frame {
        owner,
        following: true,
        moves: true,
        now: at + Duration::from_millis(ms),
        ..frame(Some(BOTTOM - 100.0), true, 6)
    };
    let foot = Some((BOTTOM - 140.0, BOTTOM - 100.0));
    let mut page = Page::default();
    page.begin_gliding(5, "the message", S4);
    // The frame that lays the row out: it is not measured yet. The next frame is told of it, and comes 600 ms after, past the whole move.
    assert!(page.frame(&seen(0, None)).is_some() && page.gliding());
    assert!(page.frame(&seen(600, foot)).is_some());
    assert!(!page.gliding(), "the row was drawn at 0 and the move takes 200 ms: it is over in the frame that comes at 600");
    assert_eq!(page.take_settle(), Some((5, S4)), "the list is put to stand on the message in that frame");
    // A frame that comes at the usual time finds the move at its start, as it did: 16 ms of 200 are gone and the message is nearly where it was.
    let mut usual = Page::default();
    usual.begin_gliding(5, "the message", S4);
    assert!(usual.frame(&seen(0, None)).is_some());
    let room = usual.frame(&seen(16, foot)).expect("the move is on its way");
    assert!(usual.gliding() && room > 0.0, "16 ms into the move: room {room}");
    assert_eq!(usual.take_settle(), None);
}

#[test]
fn a_click_that_selects_words_ends_a_page_and_a_follow() {
    let mut held = holding();
    assert!(held.selected(), "a page that holds is let go of: the list is to stop following");
    assert_eq!(held.why(), Some(Why::Selected));
    let mut followed = holding();
    followed.frame(&frame(Some(BOTTOM + 200.0), true, 6));
    assert!(followed.selected(), "the follow of an answer that outgrew the room is ended too");
    assert!(!Page::default().selected(), "there is nothing to end where there was neither");
}

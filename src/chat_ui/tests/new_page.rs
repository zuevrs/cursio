//! The page (`chat_ui/page.rs`): the rule that says which message rises to the top of the list, the room under the end, and what a page
//! keeps between frames. No window here: the frames are told by hand, as `rest::State` tells them in a window.

use super::page::{Frame, Look, Page, Pill, RESERVE, SETTLE, Sent, Why, gives_a_page, margin_for, room_for};
use super::*;

/// The measures of a list whose box is 800 points tall from 100 on, 900 at its bottom.
const TOP: f32 = 100.0;
const BOTTOM: f32 = 900.0;

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn said(text: &str) -> Item {
    Item::Said(text.into())
}

/// A frame in which the message is at its line (`S4` under the top of the box) and is `height` tall, the answer under it ends at
/// `end`, and the conversation has six items.
fn frame(owner: Option<(f32, f32)>, end: Option<f32>, working: bool) -> Frame {
    Frame { top: TOP, bottom: BOTTOM, owner, end, items: 6, last: None, working, folds: false, low: None, now: Instant::now(), moves: false, following: false, rest_room: 0.0 }
}

fn at_line(height: f32) -> Option<(f32, f32)> {
    Some((TOP + S4, TOP + S4 + height))
}

/// A page that holds for the item 5 of six, whose row has been drawn once, at its line.
fn holding() -> Page {
    let mut page = Page::default();
    page.begin(5, "the message", S4);
    assert_eq!(page.frame(&frame(at_line(40.0), at_line(40.0).map(|(_, bottom)| bottom), true)).map(|room| room.round()), Some(room_for(BOTTOM, TOP + S4 + 40.0).round()));
    page
}

#[test]
fn a_message_sent_from_the_end_of_a_thread_gets_a_page() {
    assert!(gives_a_page(&Sent { allowed: true, from_bottom: true }));
}

#[test]
fn a_message_sent_from_scrolled_up_gets_no_page() {
    assert!(!gives_a_page(&Sent { allowed: true, from_bottom: false }), "the reader scrolled up: the list does what it did");
}

// Mended to the new fact (fix208_thread_send_to_top, the owner's A579): this pin said that a Thread that is no taller than the box gets NO page, since
// the message is where it would be and there is no room to give. It is a page now: the message goes to the top as Cursor's does, and the room under the
// end is what the box has left (`page::room_for`), so a short Thread rises too.
#[test]
fn a_thread_that_is_no_taller_than_the_box_gets_a_page_too() {
    assert!(gives_a_page(&Sent { allowed: true, from_bottom: true }), "the message goes to the top, and what is under it is the room");
}

// Mended to the new fact (fix208_thread_send_to_top): this pin said that a pane under 700 points (`rest::TALL`) gets no page and one of 700 or more gets
// it. `Sent` has no `pane` now: the rule is the same in every pane, and what a low or a narrow pane differs in is where the message stands under the top.
#[test]
fn no_pane_is_too_low_for_a_page_and_a_narrow_one_stands_the_message_closer_to_the_top() {
    for pane in [200.0, 300.0, 600.0, 699.0, rest::TALL, 1200.0] {
        assert!(gives_a_page(&Sent { allowed: true, from_bottom: true }), "a pane of {pane} points");
    }
    for (width, margin) in [(200.0, S1), (300.0, S1), (300.5, S4), (860.0, S4), (1200.0, S4)] {
        assert_eq!(margin_for(width), margin, "a pane of {width} points wide");
    }
}

#[test]
fn a_reader_who_turned_the_page_off_gets_none_in_any_state_of_the_thread() {
    for from_bottom in [true, false] {
        assert!(!gives_a_page(&Sent { allowed: false, from_bottom }), "the switch is off (from the bottom: {from_bottom})");
    }
}

#[test]
fn the_room_under_the_end_keeps_the_content_from_the_message_on_a_reserve_taller_than_the_box() {
    for end in [140.0, 300.0, 520.0, 700.0, BOTTOM - END] {
        let room = room_for(BOTTOM, end);
        // The list keeps END under its last row anyway: what is under the end is the room and that.
        assert!((end + END + room - BOTTOM - RESERVE).abs() < 0.01, "the end at {end}: the room is {room}");
    }
}

#[test]
fn an_end_that_is_below_the_box_has_the_reserve_less_the_overflow_and_never_less_than_none() {
    assert_eq!(room_for(BOTTOM, BOTTOM - END + RESERVE / 2.0), RESERVE / 2.0);
    assert_eq!(room_for(BOTTOM, BOTTOM - END + RESERVE), 0.0);
    assert_eq!(room_for(BOTTOM, BOTTOM + 5000.0), 0.0, "an answer far below the box has no room to give: it is already past the end");
}

#[test]
fn a_message_that_gets_a_page_is_waited_for_and_found_once_among_the_items() {
    let mut page = Page::default();
    page.sent(true, false, 3);
    let items = [user("a"), said("b"), said("c")];
    assert_eq!(page.arrived(&items), None, "nothing came yet");
    let items = [user("a"), said("b"), said("c"), said("late word of the last turn"), user("the new one"), said("and its answer")];
    assert_eq!(page.arrived(&items), Some((4, "the new one".to_string())), "the message is the user's item that came after the three that there were");
    assert_eq!(page.arrived(&items), None, "and it is found once");
}

#[test]
fn a_message_that_gets_no_page_is_not_waited_for() {
    let mut page = Page::default();
    page.sent(false, false, 1);
    assert_eq!(page.arrived(&[user("a"), user("b")]), None);
}

#[test]
fn a_message_that_waits_for_the_turn_at_work_changes_nothing() {
    let mut page = holding();
    page.sent(true, true, 6);
    assert!(page.holds(), "a page that holds goes on holding when a message is queued behind its turn");
    assert_eq!(page.arrived(&[]), None, "and the queued message is not waited for");
}

#[test]
fn another_message_lets_go_of_the_page() {
    let mut page = holding();
    assert_eq!(page.owner(), Some(5));
    page.sent(false, false, 6);
    assert!(!page.holds());
    assert_eq!(page.why(), Some(Why::Sent));
}

#[test]
fn a_conversation_with_an_item_of_the_number_of_the_message_that_is_not_the_message_is_another_conversation() {
    let mut items: Vec<Item> = (0..8).map(|n| user(&format!("question {n}"))).collect();
    let mut page = holding();
    assert_eq!(page.arrived(&items), None);
    assert!(!page.holds(), "the item 5 of this conversation is not what the page holds for, though the number is there");
    assert_eq!(page.why(), Some(Why::Switched));
    items[5] = user("the message");
    let mut page = holding();
    assert_eq!(page.arrived(&items), None);
    assert!(page.holds(), "the same message in the same place is the page's");
}

#[test]
fn a_thread_that_was_cut_or_switched_lets_go_and_forgets_the_message_it_waited_for() {
    let mut page = holding();
    page.sent(true, true, 6);
    page.switched();
    assert!(!page.holds());
    assert_eq!(page.why(), Some(Why::Switched));
    let mut waiting = Page::default();
    waiting.sent(true, false, 2);
    waiting.switched();
    assert_eq!(waiting.arrived(&[user("a"), said("b"), user("c")]), None, "the message that was waited for belonged to the Thread that was left");
    let mut shorter = holding();
    assert_eq!(shorter.frame(&Frame { items: 5, ..frame(at_line(40.0), None, true) }), None, "a Thread that lost its message has no page");
    assert!(!shorter.holds());
}

#[test]
fn the_first_frame_has_room_for_the_whole_box_and_the_room_follows_the_end_from_the_second() {
    let mut page = Page::default();
    page.begin(5, "the message", S4);
    assert_eq!(page.frame(&frame(None, None, true)), Some(BOTTOM - TOP), "the row is not drawn yet: the room is the box, so that the list cannot slide");
    let room = page.frame(&frame(at_line(40.0), Some(TOP + S4 + 40.0), true)).unwrap();
    assert_eq!(room, room_for(BOTTOM, TOP + S4 + 40.0));
    assert!(room > 600.0, "a short message has most of the box under it: {room}");
}

#[test]
fn the_message_stays_at_its_line_while_the_answer_grows_and_the_room_gives_way_to_it() {
    let mut page = holding();
    let mut last = f32::MAX;
    for end in [200.0, 260.0, 340.0, 480.0, 640.0, 790.0] {
        let room = page.frame(&frame(at_line(40.0), Some(end), true)).unwrap_or_else(|| panic!("the page lets go at {end}: {:?}", page.why()));
        assert!(room < last, "the room is less as the answer grows: {room} after {last}");
        last = room;
        // What the list would have to take away from under the message to reach the end of the content: the reserve, at every step.
        let beyond = end + END + room - BOTTOM;
        assert!((beyond - RESERVE).abs() < 0.01, "the content is {beyond} taller than the box at {end}");
    }
    assert!(page.holds() && page.owner() == Some(5));
}

#[test]
fn a_row_that_comes_keeps_the_room_that_there_was_until_its_end_is_drawn() {
    let mut page = holding();
    let room = page.frame(&frame(at_line(40.0), Some(300.0), true)).unwrap();
    // A row came: it is the last one and has not been drawn, so the room is not worked out from it. The room that there was is more than
    // it needs: the content from the message on is taller than the box by the reserve and the height of the new row.
    let came = Frame { items: 7, ..frame(at_line(40.0), None, true) };
    assert_eq!(page.frame(&came), Some(room), "a room worked out from a row that is not drawn would let the list slide");
    // Its end is drawn in the next frame: the room is worked out from it.
    let drawn = Frame { items: 7, ..frame(at_line(40.0), Some(380.0), true) };
    assert_eq!(page.frame(&drawn), Some(room_for(BOTTOM, 380.0)));
    // Mended to the new fact (fix208_thread_send_to_top, the owner's A579): a last row that is not drawn and is not new is below the box, and this pin said
    // that the page went on holding with the reserve as all that was left to give. The answer is longer than the room then: the page lets go of the message
    // for the follow of the end (`Held::outgrown`), and the list is told to go there.
    let below = Frame { items: 7, ..frame(at_line(40.0), None, true) };
    assert_eq!(page.frame(&below), None);
    assert_eq!(page.why(), Some(Why::Followed));
    assert!(page.follows_the_end(true) && page.take_hand_over(), "the end of the answer is the list's to follow from here");
}

#[test]
fn a_reader_who_moves_the_list_takes_the_page_back_and_it_does_not_take_him_back() {
    for shift in [-120.0, -20.0, 60.0, 120.0] {
        let mut page = holding();
        let owner = Some((TOP + S4 + shift, TOP + S4 + shift + 40.0));
        assert_eq!(page.frame(&frame(owner, Some(300.0), true)), None, "the message is {shift} points from its line");
        assert!(!page.holds());
        assert_eq!(page.why(), Some(Why::Scrolled));
        assert_eq!(page.frame(&frame(at_line(40.0), Some(300.0), true)), None, "and once it is let go of it is not taken again");
    }
}

#[test]
fn a_message_that_is_moved_by_less_than_a_few_points_is_still_at_its_line() {
    let mut page = holding();
    for shift in [-2.5, -1.0, 0.0, 1.0, 2.5, 8.0] {
        let owner = Some((TOP + S4 + shift, TOP + S4 + shift + 40.0));
        assert!(page.frame(&frame(owner, Some(300.0), true)).is_some(), "{shift} points is not a move of the reader's");
    }
}

#[test]
fn the_row_of_the_message_is_waited_for_a_few_frames_and_then_it_is_gone() {
    let mut page = Page::default();
    page.begin(5, "the message", S4);
    for tries in 0..3 {
        assert!(page.frame(&frame(None, None, true)).is_some(), "frame {tries}: the row may not be drawn yet");
    }
    assert_eq!(page.frame(&frame(None, None, true)), None);
    assert_eq!(page.why(), Some(Why::OutOfSight));
    let mut drawn = holding();
    assert_eq!(drawn.frame(&frame(None, Some(300.0), true)), None, "a row that was drawn and is not is out of sight at once");
}

#[test]
fn the_end_of_a_turn_that_stays_in_the_box_keeps_the_room_it_has_and_no_message_owns_it() {
    let mut page = holding();
    let working = page.frame(&frame(at_line(40.0), Some(420.0), true)).unwrap();
    let over = page.frame(&frame(at_line(40.0), Some(420.0), false)).expect("the end is in sight: its room is kept");
    assert_eq!(over, working, "the room does not change when the turn ends: nothing jumps");
    assert!(page.holds() && page.kept() && page.owner().is_none());
    assert_eq!(page.frame(&frame(at_line(40.0), Some(420.0), false)), Some(working), "and it is kept for as long as the reader leaves the list alone");
    // A reader who scrolls takes it back.
    assert_eq!(page.frame(&frame(Some((TOP + S4 - 60.0, TOP + S4 - 20.0)), Some(360.0), false)), None);
    assert_eq!(page.why(), Some(Why::Scrolled));
}

#[test]
fn a_turn_that_ends_with_its_end_below_the_box_lets_go_of_the_page() {
    // Mended to the new fact (fix208_thread_send_to_top, the owner's A579): the first frame of the turn at work with the end 300 points below the box was a
    // room of the page's (the message stayed while the answer ran past the foot). The page lets go for the follow in that frame, and the turn's end
    // finds a list that follows: what is let go of for `Over` is a page that held up to the end of the turn, so that is asked of a page that did.
    let mut page = holding();
    page.frame(&frame(at_line(40.0), Some(BOTTOM - END - 50.0), true)).unwrap();
    assert_eq!(page.frame(&frame(at_line(40.0), Some(BOTTOM + 300.0), false)), None, "an answer longer than the box has no room under it to keep");
    assert_eq!(page.why(), Some(Why::Over));
    let mut followed = holding();
    assert_eq!(followed.frame(&frame(at_line(40.0), Some(BOTTOM + 300.0), true)), None, "the same answer, while the agent works, is the follow's");
    assert_eq!(followed.why(), Some(Why::Followed));
    let mut unknown = holding();
    unknown.frame(&frame(at_line(40.0), Some(300.0), true)).unwrap();
    assert_eq!(unknown.frame(&frame(at_line(40.0), None, false)), None, "and an end that was not drawn is not in sight");
}

#[test]
fn the_row_that_ends_the_turn_is_looked_at_in_the_frame_after_it_came() {
    let mut page = holding();
    page.frame(&frame(at_line(40.0), Some(420.0), true)).unwrap();
    // The turn is over and its footer is the last row, not drawn yet: nothing is decided from an end that is not known.
    let came = Frame { items: 7, ..frame(at_line(40.0), None, false) };
    assert!(page.frame(&came).is_some() && !page.kept(), "the end of the turn is not judged by a row that was not drawn");
    let drawn = Frame { items: 7, ..frame(at_line(40.0), Some(450.0), false) };
    assert!(page.frame(&drawn).is_some() && page.kept(), "the next frame sees the end in the box, and keeps the room");
}

#[test]
fn a_page_whose_turn_was_not_seen_at_work_is_held_like_one_that_ended() {
    // The agent answered between two frames: the turn was never drawn at work, so it is never seen to end, and the room is kept.
    let mut page = holding();
    let mut idle = Page::default();
    idle.begin(5, "the message", S4);
    idle.frame(&frame(at_line(40.0), Some(300.0), false)).unwrap();
    assert!(idle.holds() && !idle.kept() && page.holds());
    page.frame(&frame(at_line(40.0), Some(300.0), false)).unwrap();
}

#[test]
fn the_reader_is_at_the_end_under_a_page_while_the_end_of_what_was_said_is_in_the_box() {
    let mut page = Page::default();
    assert!(!page.reads_end(Some((0.0, 24.0))), "no page: the kit's own word is the list's");
    page.begin(5, "the message", S4);
    assert!(page.reads_end(Some((0.0, 24.0))), "the end is in the box");
    assert!(page.reads_end(Some((0.4, 24.0))));
    assert!(!page.reads_end(Some((30.0, 24.0))), "the end is below the box: he is further up than the end, and may be offered the way back");
    assert!(!page.reads_end(None), "an end that was not drawn is not in sight");
}

#[test]
fn the_reader_is_still_at_the_end_after_a_small_scroll_let_go_of_the_page_and_left_its_room_where_it_was() {
    let mut page = Page::default();
    page.begin(5, "the message", S4);
    // The reader moved the list: the page is his, and the room that it gave stays under the end while he is up in the Thread.
    page.frame(&frame(at_line(40.0), Some(300.0), false)).unwrap();
    let moved = Some((TOP + S4 + 80.0, TOP + S4 + 120.0));
    assert!(page.frame(&frame(moved, Some(380.0), false)).is_none() && !page.holds());
    assert_eq!(page.why(), Some(Why::Scrolled));
    assert!(!page.reads_end(Some((0.0, 24.0))), "the room is not said to be left: the reader is up in the Thread");
    page.leaves_room(true);
    assert!(page.reads_end(Some((0.0, 24.0))), "the room is left and the end of the answer is in plain view: he is at the end");
    assert!(!page.reads_end(Some((30.0, 24.0))), "the end is below the box: he is further up, and may be offered the way back");
    assert!(!page.reads_end(None), "an end that was not drawn is not in sight");
    page.leaves_room(false);
    assert!(!page.reads_end(Some((0.0, 24.0))), "back at the end the room is the rest's own again");
    // A message that gets a page, and a Thread that is cut, forget what the one before left.
    page.leaves_room(true);
    page.begin(7, "another message", S4);
    page.switched();
    assert!(!page.reads_end(Some((0.0, 24.0))));
}

// THE MOVE TO THE LINE (fix208_thread_send_to_top, `Page::glide_frame`): where motion is wanted a message sent from the end rises to its line over
// `Tempo::LEAVE` while the list follows the end, and from the frame in which the time is gone the page holds as it does where the list is put there at once.

/// A frame `ms` after the first of a list that follows its end: the message (40 tall) stands at `top` and the rows end at `end`.
fn gliding(started: Instant, ms: u64, top: f32, end: f32, rest_room: f32) -> Frame {
    Frame {
        top: TOP,
        bottom: BOTTOM,
        owner: Some((top, top + 40.0)),
        end: Some(end),
        items: 6,
        last: None,
        working: true,
        folds: false,
        low: None,
        now: started + Duration::from_millis(ms),
        moves: true,
        following: true,
        rest_room,
    }
}

/// Mended to the new fact by `b1005`: this also asked `page.settled()` ("the reader is no more at the end", `fix222`), which the pace of the answer asked in place of the
/// reader being away (`ChatView::reader_is_away`, b977, is the one question again), so nothing asks it and it is gone. `gliding()` says the same of the move: on its way, or over.
#[test]
fn a_message_that_glides_has_the_room_come_up_from_the_one_there_was_to_the_one_that_puts_it_at_its_line() {
    let started = Instant::now();
    let mut page = Page::default();
    assert!(!page.holds() && !page.gliding(), "a page that holds nothing is on its way to no line");
    page.begin_gliding(5, "the message", S4);
    assert!(page.holds() && page.gliding(), "the page holds from the first frame, and the message is on its way to its line");
    // The message is the last row and stands low in the box with the room of 30 that the rest had under it: it is 40 tall, and the rows end where it ends.
    let (top, end) = (BOTTOM - END - 30.0 - 40.0, BOTTOM - END - 30.0);
    let to = (BOTTOM - END) - (TOP + S4 + 40.0);
    let mut rooms = Vec::new();
    for ms in [0, 16, 48, 100, 150, 199] {
        rooms.push(page.frame(&gliding(started, ms, top, end, 30.0)).expect("the page has a room in every frame of the move"));
        assert!(page.holds() && page.gliding(), "{ms} ms: still on its way");
        assert_eq!(page.take_settle(), None, "{ms} ms: the list is not put anywhere before the move is over");
    }
    assert_eq!(rooms[0].round(), 30.0, "the first frame has the room that holds the message where it stands: {rooms:?}");
    assert!(rooms.windows(2).all(|pair| pair[1] >= pair[0]), "the room only comes up: {rooms:?}");
    assert!(rooms[3] - 30.0 > (to - 30.0) * 0.5, "at half of the time it is more than half of the way, as outStrong goes: {rooms:?} of {to}");
    assert!(rooms[5] <= to && rooms[5] > to - 2.0, "a hair before the end of the time it is all but there: {rooms:?} of {to}");
    let landed = page.frame(&gliding(started, 200, top, end, 30.0)).expect("a room");
    assert_eq!(landed.round(), (to + RESERVE).round(), "when the time is gone the room is the one that a page that holds has");
    assert!(page.holds() && !page.gliding(), "it holds, and it is no more on its way: in the very frame that the list is put on the message in (`fix222`)");
    assert_eq!(page.take_settle(), Some((5, S4)), "the list is to be put on the message, once");
    assert_eq!(page.take_settle(), None);
    assert!(page.holds() && !page.gliding(), "and it stays so while the page holds");
    // From the next frame it is a page that holds as any other: the message is at its line and the room is what the box has left.
    let next = page.frame(&frame(at_line(40.0), at_line(40.0).map(|(_, bottom)| bottom), true));
    assert_eq!(next.map(f32::round), Some(room_for(BOTTOM, TOP + S4 + 40.0).round()));
}

#[test]
fn a_reader_who_takes_the_list_from_the_end_in_the_middle_of_the_move_ends_it() {
    let started = Instant::now();
    let mut page = Page::default();
    page.begin_gliding(5, "the message", S4);
    let (top, end) = (BOTTOM - END - 40.0, BOTTOM - END);
    page.frame(&gliding(started, 0, top, end, 0.0));
    assert!(page.frame(&gliding(started, 48, top, end, 0.0)).is_some_and(|room| room > 0.0));
    let mut taken = gliding(started, 64, top - 20.0, end - 20.0, 0.0);
    taken.following = false;
    assert_eq!(page.frame(&taken), None, "the page lets go: the list is his, and the room stays where it was (the rest keeps what the page gave)");
    assert!(!page.holds() && !page.gliding(), "a page that let go holds nothing, and is on its way to no line");
    assert_eq!(page.why(), Some(Why::Scrolled));
    assert_eq!(page.take_settle(), None, "and the list is put nowhere after it");
}

#[test]
fn a_frame_of_the_move_with_no_rows_drawn_keeps_the_room_of_the_frame_before() {
    let started = Instant::now();
    let mut page = Page::default();
    page.begin_gliding(5, "the message", S4);
    let (top, end) = (BOTTOM - END - 30.0 - 40.0, BOTTOM - END - 30.0);
    let mut blind = gliding(started, 0, top, end, 30.0);
    blind.owner = None;
    assert_eq!(page.frame(&blind), Some(30.0), "no rows yet: the room that the rest had");
    // Mended to the new fact by `fix324`: the first frame with the rows is told of rows that the frame before it drew (the one at 0), so the move began there and is 48 ms
    // on its way in this frame (it began in this very frame, and the room held the message where it stood, when the time was counted from the frame that was told).
    // Mended again to the new fact by b2254: the list keeps `END` (27) under its end where it kept 24, so the room 48 ms into the move is 500 where it was 502.
    assert_eq!(page.frame(&gliding(started, 48, top, end, 30.0)).map(f32::round), Some(500.0), "the move began in the frame that drew the rows, 48 ms ago");
    let before = page.frame(&gliding(started, 80, top, end, 30.0)).unwrap();
    assert!(before > 500.0, "the move is on its way: {before}");
    let mut blind = gliding(started, 96, top, end, 30.0);
    blind.end = None;
    assert_eq!(page.frame(&blind), Some(before), "a frame in the middle of the move in which the end was not drawn does not let the room fall back");
    assert!(page.gliding());
}

/// Mended to the new fact by `fix219_send_to_top_regressions`: this pinned that a turn that ends in the middle of the move leaves the move to go on and be over at its end,
/// the list put on the message and the room of the turn kept as that of a turn that ended after it. Where a script's clock does not go by while a turn that answers at once
/// is heard, that end came on rows that were about to change (the work folding into one line, a long answer's rows measured as stubs) and left a blank list, a message out of
/// sight and a first block of one line (`send_room`: `a_turn_that_is_over_before_the_message_has_risen_needs_no_page`), so the page lets go the moment the turn is over.
#[test]
fn a_turn_that_ends_in_the_middle_of_the_move_lets_the_page_go_at_once() {
    let started = Instant::now();
    let mut page = Page::default();
    page.begin_gliding(5, "the message", S4);
    let (top, end) = (BOTTOM - END - 40.0, BOTTOM - END);
    page.frame(&gliding(started, 0, top, end, 0.0));
    let mut over = gliding(started, 200, top, end, 0.0);
    over.working = false;
    assert_eq!(page.frame(&over), None, "no room: the list goes on following the end, as it does for a message that has no page");
    assert_eq!(page.why(), Some(Why::Over));
    assert!(!page.holds() && !page.gliding());
    assert_eq!(page.take_settle(), None, "and the list is put nowhere");
}

#[test]
fn a_row_that_comes_after_the_message_in_the_move_ends_it_at_once_with_the_message_at_its_line() {
    let started = Instant::now();
    let mut page = Page::default();
    page.begin_gliding(5, "the message", S4);
    let (top, end) = (BOTTOM - END - 40.0, BOTTOM - END);
    page.frame(&gliding(started, 0, top, end, 0.0));
    assert!(page.frame(&gliding(started, 48, top, end, 0.0)).is_some() && page.gliding());
    // The answer begins: the conversation has a seventh item, and the rows end 60 points lower.
    let mut answer = gliding(started, 64, top, end + 60.0, 0.0);
    answer.items = 7;
    let room = page.frame(&answer).expect("a room");
    assert!(!page.gliding() && page.holds(), "the move is over, and the page holds");
    assert_eq!(page.take_settle(), Some((5, S4)), "the list is to be put on the message at once");
    assert_eq!(room.round(), ((BOTTOM - END) - (TOP + S4 + 100.0) + RESERVE).round(), "with the room of a page at its line");
}

// The way back to the latest under a page (fix392, the owner's A794: "when the agent works, a blue Latest button flickers over the field"): a frame in which the
// end is not known is not the reader going away, so the pill waits. This pins the rule of the wait, and no more: whether the blink is gone in a real window is what
// `pill_flips` records. Mended to the new fact (fix413_latest_pill_dock_frame, the owner's A817, the third time): these pins said that the end out of sight in two
// frames in a row was enough and the second offered the way back, and it was that second frame, after the ask dock went, that blinked the pill. The wait under a
// page is `SETTLE` since the first frame now, as where no page owns the end; `pill_settles.rs` pins it for a page that holds, for the room that a page left and for
// a hand that moved the list.
/// `Page::pill` at `now`, in a frame in which the list follows its end and stands where it stood, with the end out of sight: what a page that owns the end is asked in
/// the frames of these three tests (the wait of a list that no page owns is `pill_settles.rs`).
fn quiet(page: &Page, reads: bool, now: Instant) -> Pill {
    page.pill(reads, Look { in_sight: false, following: true, top: (0, 0.0) }, now)
}

#[test]
fn the_pill_waits_for_the_end_to_be_out_of_sight_for_settle_while_a_page_owns_the_end() {
    let page = holding();
    let t0 = Instant::now();
    let at = |ms: u64| t0 + Duration::from_millis(ms);
    assert_eq!(quiet(&page, true, at(0)), Pill::Held, "the end is in plain view: the reader is at it");
    assert_eq!(quiet(&page, false, at(16)), Pill::Waits, "a row that came has no end drawn yet: one frame of that is not the reader going away");
    assert_eq!(quiet(&page, true, at(32)), Pill::Held, "and the next frame has the end in view again");
    assert_eq!(quiet(&page, false, at(48)), Pill::Waits, "a reader who went up: the first frame waits");
    assert_eq!(quiet(&page, false, at(64)), Pill::Waits, "the second waits too: two frames in a row are not enough");
    assert_eq!(quiet(&page, false, at(48) + SETTLE), Pill::Offered, "SETTLE after the first frame the end is still out of sight: the way back is offered");
    assert_eq!(quiet(&page, false, at(64) + SETTLE), Pill::Offered, "and so is every one after it");
    assert_eq!(quiet(&page, true, at(80) + SETTLE), Pill::Held, "back at the end the wait begins again");
    assert_eq!(quiet(&page, false, at(96) + SETTLE), Pill::Waits);
}

// Mended to the new fact (`fix399_latest_pill_settles`, the owner's A817): this pin said that where no page owns the end the pill is the kit's alone and no frame is
// waited for. A Thread that OPENS away from its end still has the way back at once (nothing took it from there, so there is no blink to wait for); a list whose end was
// in plain view and goes out of it waits for `SETTLE` unless a hand moved the list, which `pill_settles.rs` pins.
#[test]
fn where_no_page_owns_the_end_a_thread_that_opens_away_from_its_end_has_the_way_back_at_once() {
    let page = Page::default();
    let t0 = Instant::now();
    assert_eq!(quiet(&page, false, t0), Pill::Offered, "the first frame of a Thread has its end out of sight: it opened up in the conversation, and no frame is waited for");
    assert_eq!(quiet(&page, true, t0 + Duration::from_millis(16)), Pill::Held);
}

// Mended to the new fact (fix413_latest_pill_dock_frame): the second frame no longer offers the way back, SETTLE after the first does.
#[test]
fn the_room_that_a_page_left_is_the_pages_end_still_and_the_pill_waits_there_too() {
    let mut page = Page::default();
    let t0 = Instant::now();
    let at = |ms: u64| t0 + Duration::from_millis(ms);
    page.leaves_room(true);
    assert_eq!(quiet(&page, false, at(0)), Pill::Waits, "the page let go and left its room while the reader is up: the end is still the page's");
    assert_eq!(quiet(&page, false, at(0) + SETTLE), Pill::Offered);
    page.leaves_room(false);
    assert_eq!(quiet(&page, false, at(300)), Pill::Offered, "the room is the rest's own again: the way back that was up stays up, with no wait kept from before");
    page.leaves_room(true);
    assert_eq!(quiet(&page, false, at(316)), Pill::Waits, "and a room that is left again begins the wait again");
}

// The page that puts the list on its message (`take_settle`) moves the list and no hand did (fix424): the frame that shows it there reads the end of the place before, and
// the frames after it, with an answer that has no end drawn yet, must not take that move for the reader's, or the way back would come in for every message that gets its page.
#[test]
fn the_list_that_the_page_puts_on_its_message_is_no_hand_for_the_way_back() {
    let started = Instant::now();
    let at = |ms: u64| started + Duration::from_millis(ms);
    let mut page = Page::default();
    page.begin_gliding(5, "the message", S4);
    let (top, end) = (BOTTOM - END - 30.0 - 40.0, BOTTOM - END - 30.0);
    // The list follows the end for the whole of the move, and stands where the frames of the pill saw it until the move is over.
    let following = Look { in_sight: true, following: true, top: (4, 0.0) };
    for ms in [0, 16, 48, 100, 150, 199] {
        page.frame(&gliding(started, ms, top, end, 30.0));
        assert_eq!(page.pill(true, following, at(ms)), Pill::Held, "{ms} ms: the reader is at the end, and the list follows it");
    }
    page.frame(&gliding(started, 200, top, end, 30.0));
    assert_eq!(page.take_settle(), Some((5, S4)), "the list is to be put on the message, by the page");
    // In that frame the list stands on the message and does not follow the end: the place is not the one of the frame before, and the end it reads is the old one.
    let put = Look { in_sight: true, following: false, top: (5, S4) };
    assert_eq!(page.pill(true, put, at(200)), Pill::Held, "the page moved the list and no hand did: nothing is asked for");
    // The answer begins and the end of what was said last is not drawn yet, in two frames in a row: not the reader going away, as ever.
    let away = Look { in_sight: false, ..put };
    assert_eq!(page.pill(false, away, at(216)), Pill::Waits, "the first frame with no end drawn waits");
    assert_eq!(page.pill(false, away, at(232)), Pill::Waits, "and so does the second: the move of the page was never a hand's");
}

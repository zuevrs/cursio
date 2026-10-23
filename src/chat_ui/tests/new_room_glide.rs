//! The glide of the field (`newroom::slide`): the move of the card from where it was drawn to where it is laid out, and the rule that
//! begins, turns and ends one. A window draws the same (`window_tests/new_room_glide.rs`); here there is no window, and the time is given.

use super::*;
use crate::chat_ui::newroom::slide::{Glide, State, TEMPO};
use crate::chat_ui::newroom::Stand;

/// The window is this tall (real points): a way of more than that is no way of the card's.
const REACH: f32 = 900.0;

fn after(start: Instant, ms: u64) -> Instant {
    start + Duration::from_millis(ms)
}

/// The glide goes on the shared tempo of what comes and goes over the conversation, 200 ms, on its curve: all of the way at the start,
/// and none of it, to the last bit, when the time is gone; it goes one way and does not pass its place.
#[test]
fn the_glide_goes_on_the_shared_tempo_from_where_the_card_was_to_its_place_and_ends_there_to_the_last_bit() {
    assert_eq!(TEMPO, widgets::Tempo::LEAVE, "the field takes the tempo of what comes and goes over the conversation");
    assert_eq!(TEMPO.time, Duration::from_millis(200));
    let start = Instant::now();
    // A card that comes down (it was drawn above its place) and one that comes up (it was drawn under it).
    for from in [-176.0f32, 90.0] {
        let glide = Glide::new(from, start);
        assert_eq!(glide.at(start), from, "it begins where the card was drawn");
        let mut last = from;
        for ms in 1..=200u64 {
            let offset = glide.at(after(start, ms));
            let expected = from * (1.0 - TEMPO.curve.at(ms as f32 / 200.0));
            assert!((offset - expected).abs() < 0.001, "{from}: at {ms} ms it is {offset} and the curve says {expected}");
            assert!(offset.abs() <= last.abs() + 0.0001, "{from}: it only goes towards its place: {last} then {offset} at {ms} ms");
            assert!(offset * from >= 0.0, "{from}: and does not pass it: {offset} at {ms} ms");
            last = offset;
        }
        assert_eq!(glide.at(after(start, 200)), 0.0, "{from}: in its place, to the last bit, when the time is gone");
        assert_eq!(glide.at(after(start, 60_000)), 0.0);
        assert!(!glide.is_over(after(start, 199)) && glide.is_over(after(start, 200)));
        // A clock that reads before the move began (a window's clock is not asked to be monotone) is the start.
        assert_eq!(glide.at(start - Duration::from_millis(5)), from);
    }
}

/// The curve is an ease-out: quick at first, and settling. More than half of the way is done in the first quarter of the time.
#[test]
fn the_glide_is_quick_at_first_and_settles() {
    let start = Instant::now();
    let glide = Glide::new(100.0, start);
    assert!(glide.at(after(start, 50)) < 50.0, "more than half of the way in a quarter of the time: {}", glide.at(after(start, 50)));
    assert!(glide.at(after(start, 150)) < 5.0, "and nearly there at three quarters: {}", glide.at(after(start, 150)));
}

/// The first frame has no stand to come from, and a frame in the same stand moves nothing: a layout that changes by itself (the window
/// dragged, a line added to what is typed) is passed on at once, as it always was.
#[test]
fn the_first_frame_and_a_frame_in_the_same_stand_draw_the_card_in_its_place() {
    let (mut state, start) = (State::default(), Instant::now());
    assert_eq!(state.place(Stand::Middle, 224.0, None, REACH, start), 0.0);
    assert!(!state.moving());
    assert_eq!(state.place(Stand::Middle, 274.0, None, REACH, after(start, 16)), 0.0, "the window is made taller: the card is where the layout puts it");
    assert!(!state.moving());
    assert_eq!(state.shown(), Some(274.0));
    assert_eq!(state.placed(), 2);
}

/// A change of stand begins a move from where the card was drawn: the first frame of the new stand draws it where it was, and when the time
/// of the move is gone it is where it is laid out.
#[test]
fn a_change_of_stand_begins_a_move_from_where_the_card_was_drawn_and_it_is_in_its_place_when_the_time_is_gone() {
    let (mut state, start) = (State::default(), Instant::now());
    state.place(Stand::Middle, 224.0, None, REACH, start);
    // The first message: the card is laid out at the foot, 176 points lower, and drawn where it was.
    let began = after(start, 100);
    assert_eq!(state.place(Stand::Foot, 400.0, None, REACH, began), -176.0);
    assert!(state.moving());
    assert_eq!(state.shown(), Some(224.0), "drawn where it stood");
    let halfway = state.place(Stand::Foot, 400.0, None, REACH, after(start, 150));
    assert!((halfway - Glide::new(-176.0, began).at(after(start, 150))).abs() < 0.001, "{halfway}");
    assert!(halfway < 0.0 && halfway > -176.0 && state.moving());
    assert_eq!(state.place(Stand::Foot, 400.0, None, REACH, after(start, 300)), 0.0, "the frame that draws the end has the card in its place");
    assert!(!state.moving(), "and asks for no more frames");
    assert_eq!(state.shown(), Some(400.0));
}

/// A second change of stand on the way goes on from where the card is: it is neither started again from where the first began, nor
/// taken to where the first was going.
#[test]
fn a_second_change_on_the_way_goes_on_from_where_the_card_is_and_not_from_an_end() {
    let (mut state, start) = (State::default(), Instant::now());
    state.place(Stand::Middle, 224.0, None, REACH, start);
    state.place(Stand::Foot, 400.0, None, REACH, start);
    let on_the_way = state.place(Stand::Foot, 400.0, None, REACH, after(start, 40));
    let drawn = 400.0 + on_the_way;
    assert!(drawn > 224.0 && drawn < 400.0, "on its way down: {drawn}");
    // The list is shut: the field goes back to the middle, laid out at 224 again.
    let back = state.place(Stand::Middle, 224.0, None, REACH, after(start, 40));
    assert!((224.0 + back - drawn).abs() < 0.001, "the card is drawn where it was in the last frame: {} and {drawn}", 224.0 + back);
    assert!(back > 0.0 && state.moving(), "and goes up to the middle from there");
    // It comes to rest in the middle over a whole tempo from there, and never beyond the place where it began to turn.
    for ms in [60, 100, 140, 200, 239] {
        let offset = state.place(Stand::Middle, 224.0, None, REACH, after(start, ms));
        assert!(offset >= 0.0 && offset <= back + 0.0001, "{offset} at {ms} ms");
    }
    assert_eq!(state.place(Stand::Middle, 224.0, None, REACH, after(start, 240)), 0.0);
    assert!(!state.moving());
}

/// A layout change that is no change of stand (the window is made taller in the middle of the move) is passed on at once, and the way that
/// is left goes on: the move is not begun again, and it is not over.
#[test]
fn a_resize_on_the_way_moves_the_place_and_the_way_that_is_left_goes_on() {
    let (mut state, start) = (State::default(), Instant::now());
    state.place(Stand::Middle, 224.0, None, REACH, start);
    state.place(Stand::Foot, 400.0, None, REACH, start);
    let alone = Glide::new(-176.0, start);
    let before = state.place(Stand::Foot, 400.0, None, REACH, after(start, 50));
    assert!((before - alone.at(after(start, 50))).abs() < 0.001);
    // The window grows by 100 points: the foot is 100 lower. The card is drawn from there by the way that was left.
    let resized = state.place(Stand::Foot, 500.0, None, REACH, after(start, 100));
    assert!((resized - alone.at(after(start, 100))).abs() < 0.001, "the same move, not begun again: {resized}");
    assert!(resized < 0.0 && state.moving());
    assert_eq!(state.shown(), Some(500.0 + resized));
    assert_eq!(state.place(Stand::Foot, 500.0, None, REACH, after(start, 200)), 0.0, "and it ends at the new foot, on time");
}

/// What is not a way: a change of stand that leaves the card where it was (to within half a point), and one from further than the window
/// is tall (a stand that was left long ago, in a window that has been made smaller since).
#[test]
fn a_way_of_less_than_half_a_point_or_of_more_than_the_window_is_no_way() {
    let (mut state, start) = (State::default(), Instant::now());
    state.place(Stand::Middle, 400.0, None, REACH, start);
    assert_eq!(state.place(Stand::Foot, 400.3, None, REACH, after(start, 16)), 0.0);
    assert!(!state.moving());
    state.place(Stand::Middle, 400.0, None, REACH, after(start, 32));
    assert_eq!(state.place(Stand::Foot, 400.0 + REACH + 1.0, None, REACH, after(start, 48)), 0.0);
    assert!(!state.moving());
    assert_eq!(state.place(Stand::Middle, 400.0, None, REACH, after(start, 64)), 0.0, "nor is the way back");
}

/// A list of offers stands over the card and must not reach over the head, in the middle of a move as it must at rest: the card that comes
/// down is not drawn higher than the list over it allows, and goes from there.
#[test]
fn a_card_that_comes_down_is_held_where_the_list_over_it_is_under_the_head() {
    let (start, floor) = (Instant::now(), Some(270.0));
    // The list of seven rows is 262 points and ends 8 over the card: the card is 270 under the top of the pane at the least. It stood at 216
    // and is laid out at 395.
    let mut held = State::default();
    held.place(Stand::Middle, 216.0, None, REACH, start);
    assert_eq!(held.place(Stand::Foot, 395.0, floor, REACH, start), -125.0, "drawn at 270, where the list is under the head, and not at 216");
    assert_eq!(held.shown(), Some(270.0));
    let mut free = State::default();
    free.place(Stand::Middle, 216.0, None, REACH, start);
    assert_eq!(free.place(Stand::Foot, 395.0, None, REACH, start), -179.0, "with no list open it is where it stood");
    for ms in (0..=200).step_by(8) {
        let now = after(start, ms);
        let shown = 395.0 + held.place(Stand::Foot, 395.0, floor, REACH, now);
        assert!(shown >= 270.0 - 0.001, "the list is under the head at {ms} ms: the card is at {shown}");
        assert!(shown <= 395.0 + 0.001, "and the card does not pass its place");
    }
    assert_eq!(held.place(Stand::Foot, 395.0, floor, REACH, after(start, 200)), 0.0);
    // Where the card is laid out that high, the list does not fit there either: the card is not pushed anywhere, it is where it is laid out.
    let mut short = State::default();
    short.place(Stand::Middle, 216.0, None, REACH, start);
    assert_eq!(short.place(Stand::Foot, 260.0, floor, REACH, start), 0.0);
    // A card that comes up (the list is gone) is not held by anything.
    let mut up = State::default();
    up.place(Stand::Foot, 395.0, None, REACH, start);
    assert_eq!(up.place(Stand::Middle, 216.0, floor, REACH, start), 179.0);
}

/// Where motion is not wanted the window forgets the card in each of its frames, and when motion is wanted again the stand that the card is
/// in is no change from the one of long ago: a move is not begun from a frame that was drawn while it was off.
#[test]
fn where_motion_is_not_wanted_nothing_is_kept_and_a_move_is_not_begun_from_what_was_forgotten() {
    let (mut state, start) = (State::default(), Instant::now());
    state.place(Stand::Middle, 224.0, None, REACH, start);
    state.place(Stand::Foot, 400.0, None, REACH, start);
    assert!(state.moving());
    state.forget();
    assert!(!state.moving() && state.shown().is_none());
    assert_eq!(state.place(Stand::Foot, 400.0, None, REACH, after(start, 5_000)), 0.0, "the card is where it is laid out");
    assert!(!state.moving());
    // And from there a change of stand is a move again.
    assert_eq!(state.place(Stand::Middle, 224.0, None, REACH, after(start, 5_016)), 176.0);
    assert!(state.moving());
}

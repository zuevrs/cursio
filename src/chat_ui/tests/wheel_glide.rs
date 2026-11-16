//! The glide of a mouse wheel as arithmetic (`scroller/wheel.rs`): what a notch, a second notch while the move runs, a notch the other way and a list
//! with little room do to the move, with the time given by hand. A window draws the same (`window_tests/wheel_glide.rs`); here there is no window.

use crate::chat_ui::scroller::wheel::{Room, Wheel, spring};
use crate::design::springs::Glide;
use std::time::{Duration, Instant};

/// What a notch counts: a line of the window of the tests.
const NOTCH: f32 = 26.0;

/// A list with room to go either way for a long time.
const OPEN: Room = Room { up: 100_000.0, down: 100_000.0 };

fn at(start: Instant, ms: u64) -> Instant {
    start + Duration::from_millis(ms)
}

/// Frames of the list every millisecond from `from` to `to`: what the list has been given by each of them, counted from `*given` (the first is at index 0),
/// and the millisecond at which the move said it was over, if it did.
fn frames(wheel: &mut Wheel, start: Instant, from: u64, to: u64, given: &mut f32) -> (Vec<f32>, Option<u64>) {
    let mut places = Vec::new();
    let mut over = None;
    for ms in from..=to {
        let step = wheel.step(at(start, ms));
        *given += step.by;
        places.push(*given);
        if !step.more && over.is_none() {
            over = Some(ms);
        }
    }
    (places, over)
}

/// A notch is a move of its distance that is over in a tenth of a second and a half: quick at first (the first frame already shows a fifth of it), settling
/// without a swing, and it ends on its distance to the last bit.
#[test]
fn a_notch_is_a_move_of_its_distance_over_a_tenth_of_a_second_and_a_half_that_is_quick_at_first_and_does_not_pass_it() {
    let (mut wheel, start, mut given) = (Wheel::default(), Instant::now(), 0.0);
    assert!(wheel.tick(NOTCH, OPEN, start), "the move takes the notch");
    assert!(wheel.is_going());
    let (places, over) = frames(&mut wheel, start, 0, 400, &mut given);
    assert_eq!(places[0], 0.0, "the notch moves nothing by itself: the frames do");
    assert!((3.0..8.0).contains(&places[16]), "the first frame answers the hand with about a fifth of the move: {}", places[16]);
    assert!((16.0..22.0).contains(&places[50]), "and it is most of the way at 50 ms: {}", places[50]);
    assert!(places[100] > 24.0, "and nearly there at 100 ms: {}", places[100]);
    assert!(places.iter().all(|place| *place <= NOTCH + 0.001), "it does not swing past its distance: {places:?}");
    assert!(places.windows(2).all(|pair| pair[1] >= pair[0] - 0.0001), "and never turns back");
    let over = over.expect("the move ends");
    assert!((100..=200).contains(&over), "it is over in a tenth of a second and a half, not at {over} ms");
    assert!((given - NOTCH).abs() < 0.001, "all of the notch, to the last bit: {given}");
    assert!(!wheel.is_going(), "and the move is gone");
}

/// A hand that spins the wheel gives one move that keeps up with it and ends a move's time after the last notch: not a string of moves that take their
/// time one after the other (ten of them would take a second and a half).
#[test]
fn a_spin_of_notches_is_one_move_that_keeps_up_with_the_hand_and_not_a_string_of_moves() {
    let (mut wheel, start, mut given) = (Wheel::default(), Instant::now(), 0.0);
    let mut over = None;
    for ms in 0..=800u64 {
        if ms < 200 && ms % 20 == 0 {
            assert!(wheel.tick(NOTCH, OPEN, at(start, ms)), "the move takes the notch at {ms} ms");
        }
        let step = wheel.step(at(start, ms));
        given += step.by;
        if !step.more && over.is_none() {
            over = Some(ms);
        }
        assert!(given <= (10.0 * NOTCH) + 0.001, "the rows are never taken past where the hand meant them: {given} at {ms} ms");
    }
    assert!((given - 10.0 * NOTCH).abs() < 0.001, "ten notches, all of them: {given}");
    let over = over.expect("the move ends");
    assert!(over < 400, "ten notches 20 ms apart are over in under 400 ms, and not in 1,470: {over} ms");
    assert!(over > 180 && over <= 180 + 200, "a move's time after the last notch at 180 ms: {over} ms");
}

/// A second notch that comes while the move runs the same way is added to where the move goes: the move goes on from where it is at the speed it has, and
/// the rows do not jump or stop at the notch. It is not a second move that begins when the first is over.
#[test]
fn a_second_notch_while_the_move_runs_goes_on_from_where_it_is_at_the_speed_it_has_and_is_not_queued_after_it() {
    let (mut wheel, start, mut given) = (Wheel::default(), Instant::now(), 0.0);
    assert!(wheel.tick(NOTCH, OPEN, start));
    frames(&mut wheel, start, 0, 40, &mut given);
    let on_the_way = given;
    assert!(on_the_way > 5.0 && on_the_way < NOTCH, "at 40 ms the move is on its way: {on_the_way}");

    assert!(wheel.tick(NOTCH, OPEN, at(start, 40)), "the same move takes the second notch");
    let same = wheel.step(at(start, 40));
    assert!(same.by.abs() < 0.01 && same.more, "the notch moves nothing by itself and the move goes on: {same:?}");

    // The move that has the first notch only, for the speed that the second one must keep.
    let alone = Glide::between(spring(), [0.0], [NOTCH], start);
    let first_alone = alone.at(at(start, 56))[0] - alone.at(at(start, 40))[0];
    let step = wheel.step(at(start, 56));
    given += step.by;
    assert!(step.by > first_alone, "a frame later the rows have gone on at the speed they had, and quicker: {} against {first_alone}", step.by);

    let (places, over) = frames(&mut wheel, start, 57, 600, &mut given);
    assert!(places[100 - 57] > 43.0, "100 ms after the first notch the rows are most of the way to both (46 of 52): {}", places[100 - 57]);
    assert!(places.iter().all(|place| *place <= 2.0 * NOTCH + 0.001), "and do not swing past them");
    let over = over.expect("the move ends");
    assert!(over < 250, "it is over about 150 ms after the second notch (190 ms), and a queue would end it near 300: {over} ms");
    assert!((given - 2.0 * NOTCH).abs() < 0.001, "both notches, to the last bit: {given}");
}

/// A notch the other way lets go of what was left and turns from where the rows are, at rest: the speed of the move it turns is not carried on, which
/// would first take the rows on, past the place the reader was looking at.
#[test]
fn a_notch_the_other_way_turns_the_move_from_where_the_rows_are_and_does_not_take_them_on_first() {
    let (mut wheel, start, mut given) = (Wheel::default(), Instant::now(), 0.0);
    assert!(wheel.tick(NOTCH, OPEN, start));
    frames(&mut wheel, start, 0, 40, &mut given);
    let turning = given;
    assert!(wheel.tick(-NOTCH, OPEN, at(start, 40)), "the move takes the notch the other way");
    let (places, over) = frames(&mut wheel, start, 41, 600, &mut given);
    assert!(places.iter().all(|place| *place <= turning + 0.001), "the rows are never taken on past where they were at the notch ({turning}): {places:?}");
    assert!(places.windows(2).all(|pair| pair[1] <= pair[0] + 0.0001), "they go back and keep going");
    assert!(over.is_some());
    assert!((given - (turning - NOTCH)).abs() < 0.001, "and they end one notch back from where they were turned: {given} for {}", turning - NOTCH);
}

/// The move is held within the room that the list has when the notch is turned; a notch that lands within a few points of the end is at the end (the list
/// takes it and follows it again), and a notch up is as far as it says.
#[test]
fn the_move_is_held_within_the_room_the_list_has_and_takes_the_end_when_a_notch_lands_a_few_points_from_it() {
    for (down, wants) in [(10.0, 10.0), (3.0, 3.0), (28.0, 28.0), (30.0, 30.0), (31.0, NOTCH), (500.0, NOTCH)] {
        let (mut wheel, start, mut given) = (Wheel::default(), Instant::now(), 0.0);
        assert!(wheel.tick(NOTCH, Room { up: 50.0, down }, start), "{down} points of room down: the move takes the notch");
        frames(&mut wheel, start, 0, 600, &mut given);
        assert!((given - wants).abs() < 0.001, "{down} points of room down: the rows go {given}, and the end is {wants}");
    }
    for (up, wants) in [(12.0, -12.0), (27.0, -NOTCH), (100.0, -NOTCH)] {
        let (mut wheel, start, mut given) = (Wheel::default(), Instant::now(), 0.0);
        assert!(wheel.tick(-NOTCH, Room { up, down: 50.0 }, start), "{up} points of room up: the move takes the notch");
        frames(&mut wheel, start, 0, 600, &mut given);
        assert!((given - wants).abs() < 0.001, "{up} points of room up: the rows go {given} and the start is {wants}: a hand that goes up lands where it says");
    }
}

/// Notches that come before the move is over are each held to what is left of the room, counted from where the move already goes: two notches in a list
/// that has 40 points of room go 26 and 14, a third has nowhere to go and is taken in by the move (the handler under the glide would move the rows by it at once, on top of the
/// move).
#[test]
fn notches_that_come_while_the_move_runs_are_held_to_the_room_that_is_left_of_where_it_goes() {
    let (mut wheel, start, mut given) = (Wheel::default(), Instant::now(), 0.0);
    let room = Room { up: 100.0, down: 40.0 };
    assert!(wheel.tick(NOTCH, room, start));
    assert!(wheel.tick(NOTCH, room, start), "the second notch has 14 points of the room");
    assert!(wheel.tick(NOTCH, room, start), "the third has none and is taken in by the move that goes there");
    frames(&mut wheel, start, 0, 600, &mut given);
    assert!((given - 40.0).abs() < 0.001, "the rows go to the end and no further: {given}");
}

/// Where the list has no room that way a notch is left to the handler under the glide, which has nowhere to take it either (the kit's handler takes a wheel in at an edge
/// and moves nothing); a notch the other way, with no room that way, lets go of the move that was left and is left to the handler too (a list at its end).
#[test]
fn a_notch_where_the_list_has_no_room_is_left_to_the_handler_and_lets_go_of_a_move_the_other_way() {
    let (mut wheel, start, mut given) = (Wheel::default(), Instant::now(), 0.0);
    assert!(!wheel.tick(NOTCH, Room::default(), start), "a list that has all its rows in view: the handler");
    assert!(!wheel.tick(-NOTCH, Room::default(), start));
    assert!(!wheel.is_going());

    let at_the_end = Room { up: 300.0, down: 0.0 };
    assert!(!wheel.tick(NOTCH, at_the_end, start), "a list at its end: a notch towards the end is the handler's");
    assert!(!wheel.is_going());
    assert!(wheel.tick(-NOTCH, at_the_end, start), "and a notch up is a move");
    assert!(wheel.is_going());
    // The move goes up, and the hand turns down in the same instant: there is no room that way, so the move is let go of and the rows stay where they are.
    assert!(!wheel.tick(NOTCH, at_the_end, start), "a notch the other way, with no room that way, is the handler's");
    assert!(!wheel.is_going(), "and what was left of the move is let go of");
    frames(&mut wheel, start, 0, 600, &mut given);
    assert_eq!(given, 0.0, "the rows did not move");
}

/// A hand that turns down a moment after the list left its end goes back to the end by the way it came, at rest, and no further: the room is what the
/// list has then, which is what it has gone up.
#[test]
fn a_notch_down_a_moment_after_the_list_left_its_end_goes_back_to_the_end_and_no_further() {
    let (mut wheel, start, mut given) = (Wheel::default(), Instant::now(), 0.0);
    assert!(wheel.tick(-NOTCH, Room { up: 300.0, down: 0.0 }, start));
    frames(&mut wheel, start, 0, 16, &mut given);
    assert!(given < -3.0, "the rows have gone up a little: {given}");
    let gone = -given;
    assert!(wheel.tick(NOTCH, Room { up: 300.0 - gone, down: gone }, at(start, 16)), "the notch down is the move's");
    let (places, over) = frames(&mut wheel, start, 17, 600, &mut given);
    assert!(over.is_some());
    assert!(places.iter().all(|place| *place >= -gone - 0.001 && *place <= 0.001), "between where it left and the end, and past neither: {places:?}");
    assert!(given.abs() < 0.001, "back at the end, to the last bit: {given}");
}

/// A hand that lets go of the move (a finger of a pad, a jump to a row) gives the rows nothing more, and the next move begins from the rows and does not
/// owe the one that was let go of.
#[test]
fn a_move_that_is_let_go_of_gives_nothing_more_and_the_next_one_begins_from_the_rows() {
    let (mut wheel, start, mut given) = (Wheel::default(), Instant::now(), 0.0);
    assert!(wheel.tick(NOTCH, OPEN, start));
    frames(&mut wheel, start, 0, 40, &mut given);
    assert!(given > 5.0);
    wheel.cancel();
    assert!(!wheel.is_going());
    let mut after = 0.0;
    let (places, over) = frames(&mut wheel, start, 41, 300, &mut after);
    assert!(places.iter().all(|place| *place == 0.0), "nothing more is given");
    assert_eq!(over, Some(41), "and no frame is asked for");

    assert!(wheel.tick(NOTCH, OPEN, at(start, 300)));
    let (_, over) = frames(&mut wheel, start, 300, 700, &mut after);
    assert!(over.is_some());
    assert!((after - NOTCH).abs() < 0.001, "the next move is one notch, whole: {after}");
}

/// A window that wants no motion (Reduce motion turned on while a move runs) is given what is left of the move in its first frame, and the move ends: the
/// rows come to where they were going at once.
#[test]
fn where_motion_is_not_wanted_what_is_left_of_the_move_is_given_at_once_and_it_ends() {
    let (mut wheel, start) = (Wheel::default(), Instant::now());
    assert!(wheel.tick(NOTCH, OPEN, start));
    let step = crate::widgets::still(|| wheel.step(at(start, 1)));
    assert!((step.by - NOTCH).abs() < 0.001, "all of the notch in the first frame: {step:?}");
    assert!(!step.more && !wheel.is_going(), "and the move is over");
}

/// A frame that comes late gives the rows what is due at that moment, whatever came between: the move is a function of the time and no frame owes another.
#[test]
fn a_late_frame_gives_what_is_due_at_its_moment_and_ends_the_move_when_the_time_is_gone() {
    let (mut wheel, start) = (Wheel::default(), Instant::now());
    assert!(wheel.tick(NOTCH, OPEN, start));
    let alone = Glide::between(spring(), [0.0], [NOTCH], start);
    let step = wheel.step(at(start, 60));
    assert!((step.by - alone.at(at(start, 60))[0]).abs() < 0.001, "the whole of what is due at 60 ms in one frame: {step:?}");
    assert!(step.more);
    let step = wheel.step(at(start, 900));
    assert!((step.by - (NOTCH - alone.at(at(start, 60))[0])).abs() < 0.001, "and the rest at 900 ms: {step:?}");
    assert!(!step.more && !wheel.is_going());
}

/// A turn that is not a number, or is none, is not taken: the handler has it.
#[test]
fn a_turn_that_is_not_a_number_or_is_nothing_is_not_taken() {
    let (mut wheel, start) = (Wheel::default(), Instant::now());
    for by in [0.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(!wheel.tick(by, OPEN, start), "{by} is not a notch");
    }
    assert!(!wheel.is_going());
}

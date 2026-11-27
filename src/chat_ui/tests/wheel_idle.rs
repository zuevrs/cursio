//! When the move of a wheel has nothing left to let go of (`scroller/wheel.rs`, `Wheel::is_idle`). The handler of a finger of a pad asks before it lets go of a glide, and
//! leaves the state of the list alone when the answer is yes (`window_tests/wheel_pad_at_rest.rs`), so the answer must be the one that `cancel` makes true: a move that
//! is not idle is changed by `cancel`, and one that is idle is not. The time is given by hand, as in `wheel_glide`.

use crate::chat_ui::scroller::wheel::{Landing, Room, Wheel};
use std::time::{Duration, Instant};

/// What a notch counts: a line of the window of the tests.
const NOTCH: f32 = 26.0;

/// A list with room to go either way for a long time.
const OPEN: Room = Room { up: 100_000.0, down: 100_000.0 };

fn at(start: Instant, ms: u64) -> Instant {
    start + Duration::from_millis(ms)
}

/// What `is_idle` says of the move, and whether `cancel` then left it as it was (its `Debug` form names every field): the two must be the same fact. The move is let go of.
fn idle_and_unchanged_by_cancel(wheel: &mut Wheel) -> (bool, bool) {
    let said = wheel.is_idle();
    let before = format!("{wheel:?}");
    wheel.cancel();
    (said, format!("{wheel:?}") == before)
}

/// A move that was never begun has nothing to let go of, and neither has one that has been let go of.
#[test]
fn a_wheel_at_rest_is_idle_and_stays_so_after_it_is_let_go_of() {
    let mut wheel = Wheel::default();
    assert_eq!(idle_and_unchanged_by_cancel(&mut wheel), (true, true), "a wheel that was never turned");
    assert_eq!(idle_and_unchanged_by_cancel(&mut wheel), (true, true), "and one that was let go of");
}

/// A notch begins a move: not idle from the moment it is taken, before a frame has given the list anything and after some of it has been given.
#[test]
fn a_glide_is_not_idle_before_it_has_given_the_list_anything_and_after_it_has_given_some() {
    let start = Instant::now();

    let mut wheel = Wheel::default();
    assert!(wheel.tick(NOTCH, OPEN, start), "the move takes the notch");
    assert_eq!(idle_and_unchanged_by_cancel(&mut wheel), (false, false), "a notch that no frame has seen yet");

    let mut wheel = Wheel::default();
    assert!(wheel.tick(NOTCH, OPEN, start));
    let step = wheel.step(at(start, 40));
    assert!(step.more && step.by > 1.0, "40 ms into the move the list has been given part of it: {step:?}");
    assert_eq!(idle_and_unchanged_by_cancel(&mut wheel), (false, false), "a move that has given the list some of itself");

    let mut wheel = Wheel::default();
    assert!(wheel.tick(NOTCH, OPEN, start));
    assert!(wheel.tick(NOTCH, OPEN, at(start, 20)), "a second notch goes on from where the move is");
    assert_eq!(idle_and_unchanged_by_cancel(&mut wheel), (false, false), "a move that was carried on by a second notch");
}

/// A move that has gone its whole way lets go of itself in its last frame, so the next finger finds nothing to let go of.
#[test]
fn a_glide_that_is_over_is_idle_again() {
    let (mut wheel, start) = (Wheel::default(), Instant::now());
    assert!(wheel.tick(NOTCH, OPEN, start));
    let mut over = false;
    for ms in 0..=400u64 {
        let step = wheel.step(at(start, ms));
        assert_eq!(wheel.is_idle(), !step.more, "at {ms} ms the move is idle exactly when its last frame has been given");
        over |= !step.more;
    }
    assert!(over, "the move ends within 400 ms");
    assert_eq!(idle_and_unchanged_by_cancel(&mut wheel), (true, true), "and what is left of it is nothing");
}

/// A jump is a move that has a place to end on: it is not idle while it runs, whichever place it ends on, and the place alone does not outlast the move.
#[test]
fn a_jump_is_not_idle_while_it_runs_whichever_place_it_ends_on() {
    let start = Instant::now();
    for (what, land) in [("the end of the Thread", Landing::End), ("a row of it", Landing::Row { item: 7, inset: 12.0 })] {
        let mut wheel = Wheel::default();
        wheel.go(600.0, land, start);
        assert_eq!(idle_and_unchanged_by_cancel(&mut wheel), (false, false), "a jump to {what}, not yet seen by a frame");

        let mut wheel = Wheel::default();
        wheel.go(600.0, land, start);
        let step = wheel.step(at(start, 60));
        assert!(step.more, "60 ms into the jump it still runs");
        assert_eq!(idle_and_unchanged_by_cancel(&mut wheel), (false, false), "a jump to {what}, on its way");

        let mut wheel = Wheel::default();
        wheel.go(600.0, land, start);
        let last = wheel.step(at(start, 1_000));
        assert!(!last.more && last.land == Some(land), "the jump is over by a second and puts the list on its place: {last:?}");
        assert!(wheel.is_idle(), "and a jump that is over is idle");
    }
    // A row that was to be landed on goes when rows are put in before it; the move itself goes on, and is not idle.
    let mut wheel = Wheel::default();
    wheel.go(600.0, Landing::Row { item: 7, inset: 0.0 }, start);
    wheel.rows_moved_from(3);
    assert_eq!(idle_and_unchanged_by_cancel(&mut wheel), (false, false), "a jump that has lost its row still has its move");
}

/// A notch that has no room to go that way is not a move, and one that finds a move going the other way lets go of it: the wheel is idle after either.
#[test]
fn a_notch_with_no_room_leaves_the_wheel_idle_and_lets_go_of_a_move_the_other_way() {
    let start = Instant::now();
    let mut wheel = Wheel::default();
    assert!(!wheel.tick(NOTCH, Room::default(), start), "a list that has all its rows in view: the handler under the glide has the notch");
    assert_eq!(idle_and_unchanged_by_cancel(&mut wheel), (true, true), "and nothing is begun");

    let at_the_end = Room { up: 300.0, down: 0.0 };
    assert!(wheel.tick(-NOTCH, at_the_end, start), "a notch up from the end of the list is a move");
    assert!(!wheel.is_idle());
    assert!(!wheel.tick(NOTCH, at_the_end, start), "a notch down, with no room that way, is the handler's");
    assert!(wheel.is_idle(), "and the move that was going up is let go of");
}

//! A jump to the end of the Thread while the agent writes, as arithmetic (`scroller/wheel.rs`, `Wheel::chase_end`): the end that the move goes to is where the end is in each frame,
//! so the list is not left short of it by all that was written while the move ran and put on it by the rest in the one frame in which the move is over. The list here is a number
//! that the move gives, and the end a number that grows; the time is given by hand, a frame of a screen of 60 Hz apart. A window draws the same (`window_tests/arrow_stream.rs`).

use super::jump_glide::at;
use crate::chat_ui::scroller::wheel::{CATCH, Landing, Room, Wheel};
use std::time::Instant;

/// How the end of the list grows: it is `way` points from where the list stands when the jump is made, and `line` points are added to it every `every` milliseconds from `first`
/// on (never, where `every` is nought).
struct Stream {
    way: f32,
    line: f32,
    every: u64,
    first: u64,
}

impl Stream {
    /// How far from where the list stood when the jump was made the end is at `ms`.
    fn end(&self, ms: u64) -> f32 {
        let added = if self.every == 0 || ms < self.first { 0.0 } else { self.line * (1 + (ms - self.first) / self.every) as f32 };
        self.way + added
    }
}

/// What a jump to the end did over a stream.
struct Run {
    /// The millisecond at which the move was over and the list was put on the end, and how far it was from the end then: what that put took in one frame.
    landed: Option<(u64, f32)>,
    /// How far the move had taken the list in each frame.
    places: Vec<f32>,
    /// How far past the end the move ever took the list.
    past: f32,
}

/// The jump that the list makes to the end of `stream`, in frames 16.7 ms apart: it asks the end's place in each frame when `chase`, as the list does (`MessageScrollerState::wheel_frame`),
/// and goes to the end that it had when it began when it does not.
fn run(stream: &Stream, chase: bool, land: Landing) -> Run {
    let (mut wheel, start, mut given) = (Wheel::default(), Instant::now(), 0.0_f32);
    wheel.go(stream.way, land, start);
    let (mut places, mut landed, mut past) = (Vec::new(), None, f32::MIN);
    for frame in 0..180_u32 {
        let ms = (f64::from(frame) * 16.7) as u64;
        let now = at(start, ms);
        if chase {
            wheel.chase_end(stream.end(ms) - given, now);
        }
        let step = wheel.step(now);
        given += step.by;
        places.push(given);
        past = past.max(given - stream.end(ms));
        if step.land.is_some() {
            landed = Some((ms, stream.end(ms) - given));
        }
        if !step.more {
            break;
        }
    }
    Run { landed, places, past }
}

/// What the agent does while the way back to the latest glides: it writes a line a moment, or a card of tool output comes in whole.
const STREAMS: [(&str, Stream); 6] = [
    ("a line every 200 ms", Stream { way: 400.0, line: 22.0, every: 200, first: 30 }),
    ("a line every 100 ms", Stream { way: 400.0, line: 22.0, every: 100, first: 30 }),
    ("a line every 50 ms", Stream { way: 400.0, line: 22.0, every: 50, first: 30 }),
    ("a card of 150 points in the middle of the move", Stream { way: 400.0, line: 150.0, every: 100_000, first: 60 }),
    ("a block of 3,000 points at the first frame", Stream { way: 400.0, line: 3000.0, every: 100_000, first: 0 }),
    ("lines every 100 ms over a way of 40 points", Stream { way: 40.0, line: 22.0, every: 100, first: 30 }),
];

/// A jump to the end of a list that grows goes to the end where it is and is over within half a line of it, where the end that it had when it began would have left the list short of it by
/// what was written meanwhile. The move never turns back and never goes past the end.
#[test]
fn a_jump_to_the_end_goes_to_the_end_where_it_is_and_is_put_on_it_within_half_a_line() {
    for (what, stream) in &STREAMS {
        let stale = run(stream, false, Landing::End);
        let (stale_at, stale_left) = stale.landed.expect("a move that does not chase ends");
        assert!(stale_left > CATCH, "{what}: the end that the move began with leaves the list {stale_left} points short of it at {stale_at} ms, which is the fault");
        let chased = run(stream, true, Landing::End);
        let (at_ms, left) = chased.landed.unwrap_or_else(|| panic!("{what}: the move that follows the end is over"));
        assert!(left <= CATCH + 0.01, "{what}: the list is put on the end from {left} points short of it, at {at_ms} ms, and half a line is {CATCH}");
        assert!(at_ms <= 400, "{what}: the move is over in {at_ms} ms");
        assert!(chased.past <= 0.5, "{what}: the move went {} points past the end", chased.past);
        assert!(chased.places.windows(2).all(|pair| pair[1] >= pair[0] - 0.001), "{what}: the move never turns back: {:?}", chased.places);
    }
}

/// A jump to an end that stands still is the move that it always was: the same number in every frame, whether or not the end is asked for, and over when its spring is.
#[test]
fn a_jump_to_an_end_that_stands_still_is_the_move_it_always_was() {
    for way in [40.0, 400.0, 1500.0] {
        let still = Stream { way, line: 0.0, every: 0, first: 0 };
        let (asked, not_asked) = (run(&still, true, Landing::End), run(&still, false, Landing::End));
        assert_eq!(asked.places, not_asked.places, "a way of {way}: asking for the end changes nothing where it did not move");
        let (at_ms, left) = asked.landed.expect("the move ends");
        assert!((100..=300).contains(&at_ms) && left.abs() < 0.2, "a way of {way}: over in {at_ms} ms, {left} points from the end");
    }
}

/// An answer that is written so fast that no spring comes within half a line of it does not keep the list on its way: the jump is over after 600 ms and the list is put on the end.
#[test]
fn a_jump_to_an_end_that_runs_away_is_over_after_six_hundred_milliseconds() {
    let runaway = Stream { way: 400.0, line: 50.0, every: 20, first: 0 };
    let (at_ms, _) = run(&runaway, true, Landing::End).landed.expect("the move ends");
    assert!((600..=650).contains(&at_ms), "the move is over at {at_ms} ms");
}

/// A jump that is made while a notch of the wheel is on its way the same way goes on from that move (`Wheel::go`), and is held to the same 600 milliseconds of an end that runs away as one that
/// begins at rest: the time is counted from the jump, whichever way it began.
#[test]
fn a_jump_made_on_a_notch_of_the_wheel_is_over_after_six_hundred_milliseconds_of_an_end_that_runs_away() {
    let runaway = Stream { way: 400.0, line: 50.0, every: 20, first: 0 };
    let (mut wheel, start) = (Wheel::default(), Instant::now());
    assert!(wheel.tick(120.0, Room { up: 0.0, down: 1.0e6 }, start), "the notch is the move's");
    // The notch has been going for 50 ms when the jump is made. What the list was given by then is where the end is counted from, as the list's own place is in a window.
    let jumped = 50;
    let _ = wheel.step(at(start, jumped));
    wheel.go(runaway.way, Landing::End, at(start, jumped));
    let (mut since, mut over) = (0.0_f32, None);
    for frame in 1..180_u32 {
        let ms = (f64::from(frame) * 16.7) as u64;
        let now = at(start, jumped + ms);
        wheel.chase_end(runaway.end(ms) - since, now);
        let step = wheel.step(now);
        since += step.by;
        if step.land.is_some() {
            over = Some(ms);
        }
        if !step.more {
            break;
        }
    }
    let at_ms = over.expect("the move is over: a jump that went on from a notch is held to its time too");
    assert!((600..=650).contains(&at_ms), "the move is over at {at_ms} ms after the jump was made");
}

/// A jump that is not to the end is not moved by the end: it goes to the row that it was told, over the way that it had.
#[test]
fn a_jump_to_a_row_does_not_chase_the_end() {
    let stream = Stream { way: 1200.0, line: 150.0, every: 100_000, first: 60 };
    let row = Landing::Row { item: 7, inset: 4.0 };
    let (asked, not_asked) = (run(&stream, true, row), run(&stream, false, row));
    assert_eq!(asked.places, not_asked.places, "a row is not where the end is");
    assert_eq!(asked.landed.map(|(at_ms, _)| at_ms), not_asked.landed.map(|(at_ms, _)| at_ms));
}

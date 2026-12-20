//! The meter of the microphone as a recognizer reads it: a level, an endpoint that Windows says is gone, and a look that gives nothing, which is no loss. What the capture and the port make of a
//! loss is read in their own tests; what is read here is what a recognizer tells of its meter at one look.

use super::super::{Event, Gauge, Reading, Trouble, look};
use std::cell::RefCell;
use std::collections::VecDeque;

/// A meter that gives what a test says, one at each look, and then no reading.
struct Scripted(RefCell<VecDeque<Reading>>);

fn meter(readings: &[Reading]) -> Option<Scripted> {
    Some(Scripted(RefCell::new(readings.iter().copied().collect())))
}

impl Gauge for Scripted {
    fn read(&self) -> Reading {
        self.0.borrow_mut().pop_front().unwrap_or(Reading::Unread)
    }
}

#[test]
fn what_windows_answers_to_a_look_at_the_meter_is_a_level_a_loss_or_nothing() {
    let code = |value: u32| value as i32;
    assert_eq!(Reading::of(Ok(0.25)), Reading::Level(0.25));
    assert_eq!(Reading::of(Ok(1.7)), Reading::Level(1.0), "a level is from 0 to 1");
    assert_eq!(Reading::of(Ok(-0.1)), Reading::Level(0.0));
    assert_eq!(Reading::of(Err(code(0x8889_0004))), Reading::Lost, "the endpoint was invalidated: unplugged, turned off, or no longer the one that is listened to");
    // Any other failure is a look that gave nothing: it says nothing of the microphone, and is never worded as its loss.
    for failed in [0x8007_0490, 0x8007_0005, 0x8889_000A, 0x8000_4005, 0x8007_000E] {
        assert_eq!(Reading::of(Err(code(failed))), Reading::Unread, "{failed:#x} is no word that the microphone is gone");
    }
}

#[test]
fn a_level_is_told_as_the_level_that_the_capture_reads_and_a_look_that_gives_nothing_tells_nothing() {
    let mut gauge = meter(&[Reading::Level(0.25), Reading::Unread, Reading::Level(0.0)]);
    assert_eq!(look(&mut gauge), Some(Event::Level(0.5)), "the level that is told is the square root of the peak, as it always was");
    assert_eq!(look(&mut gauge), None, "a look that gives nothing tells nothing");
    assert_eq!(look(&mut gauge), Some(Event::Level(0.0)), "and the meter is still the meter at the next look");
    assert_eq!(look(&mut gauge), None);
}

#[test]
fn a_meter_that_is_not_there_tells_nothing_and_is_never_a_loss() {
    let mut none: Option<Scripted> = None;
    for _ in 0..100 {
        assert_eq!(look(&mut none), None);
    }
}

#[test]
fn a_meter_that_cannot_be_read_again_and_again_is_no_loss_either_and_is_not_given_up() {
    let mut gauge = meter(&[]);
    for _ in 0..100 {
        assert_eq!(look(&mut gauge), None);
    }
    assert!(gauge.is_some(), "it may be read at the next look");
}

#[test]
fn a_meter_that_says_its_endpoint_is_gone_tells_the_loss_once_and_is_let_go_of() {
    let mut gauge = meter(&[Reading::Level(0.5), Reading::Lost, Reading::Lost, Reading::Level(0.5)]);
    assert!(matches!(look(&mut gauge), Some(Event::Level(_))));
    assert_eq!(look(&mut gauge), Some(Event::Trouble(Trouble::DeviceLost)), "Windows confirmed it: it is the microphone lost, in the words that the stream of a recognizer would use");
    assert!(gauge.is_none(), "the meter of an endpoint that is gone is let go of with the telling");
    assert_eq!(look(&mut gauge), None, "and it is not told a second time, nor read again");
}

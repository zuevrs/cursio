//! What a failed talk's sound is kept by: synthetic samples and clocks that the test sets, so that nothing is heard and nothing waits.

use super::*;

const SECOND: Duration = Duration::from_secs(1);

fn sound(samples: &[i16]) -> Sound {
    Sound(samples.to_vec())
}

fn failed_at(now: Moment) -> Failed {
    Failed::new(sound(&[1, 2, 3]), "en-US".to_string(), "Speech recognition was interrupted: try again", now, Ok(()))
}

/// A sine of `hertz` at `rate`, `seconds` long, with the peak `peak`.
fn tone(rate: f64, hertz: f64, seconds: f64, peak: f32) -> Vec<f32> {
    (0..(rate * seconds) as usize).map(|n| peak * (2.0 * std::f64::consts::PI * hertz * n as f64 / rate).sin() as f32).collect()
}

#[test]
fn sound_of_any_rate_comes_down_to_sixteen_thousand_a_second_and_keeps_its_level() {
    let level = (0.5 * f64::from(i16::MAX)).round() as i16;
    for rate in [48_000.0, 44_100.0, 32_000.0, 16_000.0, 8_000.0] {
        let tap = Tap::default();
        tap.push(rate, &vec![0.5; rate as usize]);
        let kept = tap.take();
        assert!(kept.len().abs_diff(RATE as usize) <= 1, "a second at {rate} is a second at {RATE}: {} samples", kept.len());
        assert!(kept.samples().iter().all(|sample| (sample - level).abs() <= 1), "{rate}: a steady level stays where it is");
    }
}

#[test]
fn a_tone_keeps_its_height_when_the_rate_comes_down() {
    for rate in [48_000.0, 44_100.0] {
        let tap = Tap::default();
        tap.push(rate, &tone(rate, 440.0, 1.0, 0.8));
        let kept = tap.take();
        let peak = kept.samples().iter().map(|sample| i32::from(*sample).abs()).max().unwrap_or(0);
        let wanted = 0.8 * f64::from(i16::MAX);
        assert!((f64::from(peak) - wanted).abs() < 0.03 * wanted, "{rate}: the peak is {peak} and a voice's pitch is not dulled by the squeeze");
    }
}

#[test]
fn blocks_that_come_in_pieces_make_the_same_sound_as_the_whole() {
    let whole = tone(48_000.0, 300.0, 0.5, 0.6);
    let one = Tap::default();
    one.push(48_000.0, &whole);
    let pieces = Tap::default();
    for piece in whole.chunks(1000) {
        pieces.push(48_000.0, piece);
    }
    assert_eq!(one.take().samples(), pieces.take().samples(), "where a block ends is no place in the sound");
}

#[test]
fn a_tap_holds_a_minute_of_sound_and_no_more() {
    let tap = Tap::default();
    let second = vec![0.25; RATE as usize];
    for _ in 0..90 {
        tap.push(f64::from(RATE), &second);
    }
    let kept = tap.take();
    assert_eq!(kept.len(), MOST, "what came after the minute was not kept");
    assert_eq!(MOST, 60 * RATE as usize);
}

#[test]
fn a_rate_that_is_no_rate_keeps_nothing_and_taking_leaves_the_tap_empty() {
    let tap = Tap::default();
    for rate in [f64::NAN, f64::INFINITY, 0.0, -48_000.0, 0.5] {
        tap.push(rate, &[0.5; 100]);
    }
    assert!(tap.take().is_empty());
    tap.push(16_000.0, &[0.5; 10]);
    assert_eq!(tap.take().len(), 10);
    assert!(tap.take().is_empty(), "what was taken is the tap's no more");
}

#[test]
fn the_time_is_up_a_hundred_and_twenty_seconds_after_the_first_failure_whatever_clock_says_so() {
    let t0 = Moment::now();
    let held = failed_at(t0);
    assert!(!held.expired(t0), "it is held when it fails");
    assert!(!held.expired(t0.later(KEPT_FOR - SECOND)));
    assert!(held.expired(t0.later(KEPT_FOR)), "and it is let go of when the time is up");
    assert_eq!(KEPT_FOR, Duration::from_secs(120));
    // The computer slept: the clock that does not count it stood still, and the one that does counted it.
    assert!(!held.expired(t0.slept(SECOND)));
    assert!(held.expired(t0.slept(KEPT_FOR)), "a sleep is part of the two minutes");
    assert!(held.expired(t0.slept(KEPT_FOR * 30)), "and a long one all the more");
    // A clock that was set back is not believed, and what is held by it is let go of.
    assert!(held.expired(t0.set_back(SECOND)));
}

#[test]
fn a_retry_that_fails_does_not_move_the_time() {
    let t0 = Moment::now();
    let mut held = failed_at(t0);
    let run = held.begin(t0.later(10 * SECOND), Ok(())).expect("a sound that is heard again is given to a run");
    assert_eq!(held.finish(run.id, Err("the program did not answer".to_string()), t0.later(20 * SECOND)), Finish::Again);
    assert_eq!(held.face(), (Stage::Retry, "Could not hear it again: the program did not answer"), "it can be tried again, and the strip says what came of the try");
    assert!(!held.expired(t0.later(119 * SECOND)), "the time is the one that began at the first failure");
    assert!(held.expired(t0.later(120 * SECOND)), "and not two minutes after the try");
    let second = held.begin(t0.later(30 * SECOND), Ok(())).expect("another try within the time");
    assert_eq!(second.id, 2);
    assert_eq!(held.finish(second.id, Ok("too late".to_string()), t0.later(125 * SECOND)), Finish::Stale, "an answer that comes after the time is up is dropped");
}

#[test]
fn no_sound_is_kept_for_a_recognizer_that_is_not_there_and_nothing_is_run() {
    let t0 = Moment::now();
    let mut none = Failed::new(sound(&[1, 2, 3]), "en-US".to_string(), "it failed", t0, Err("No recognizer here".to_string()));
    assert_eq!(none.face(), (Stage::NoRetry, "It cannot be heard again here: No recognizer here"));
    assert!(none.sound.is_empty(), "there is nothing to keep it for");
    assert!(none.begin(t0, Ok(())).is_none(), "there is no way back from it");
    // A recognizer that was there when the talk failed and is gone when `Retry` is pressed.
    let mut gone = failed_at(t0);
    assert!(gone.begin(t0.later(SECOND), Err("The program is not there".to_string())).is_none());
    assert_eq!(gone.face(), (Stage::NoRetry, "It cannot be heard again here: The program is not there"));
    assert!(gone.sound.is_empty(), "the sound is let go of at once");
}

#[test]
fn one_run_at_a_time_and_an_answer_only_for_the_run_it_belongs_to() {
    let t0 = Moment::now();
    let mut held = failed_at(t0);
    let run = held.begin(t0, Ok(())).expect("a run");
    assert_eq!((run.id, run.sound.samples(), run.language.as_str()), (1, &[1, 2, 3][..], "en-US"));
    assert_eq!(held.face(), (Stage::Retrying, ""));
    assert!(held.running());
    assert!(held.begin(t0, Ok(())).is_none(), "a second press while it is heard is nothing");
    assert_eq!(held.finish(run.id + 1, Ok("another".to_string()), t0), Finish::Stale, "the answer of a run that is not this one is dropped");
    assert!(held.running(), "and the run that is going on is not disturbed by it");
    assert_eq!(held.finish(run.id, Ok("  fix   the\nlogin ".to_string()), t0), Finish::Words("fix the login".to_string()));
}

#[test]
fn the_tries_of_a_later_sound_are_numbered_after_those_of_an_earlier_one_so_a_late_answer_is_nobodys() {
    let t0 = Moment::now();
    let mut earlier = failed_at(t0);
    let old = earlier.begin(t0, Ok(())).expect("a try of the first sound");
    // The first sound is let go of while it is heard, and a later talk fails: its tries go on from the last number that was given.
    let mut later = failed_at(t0.later(5 * SECOND)).numbered_after(old.id);
    let new = later.begin(t0.later(6 * SECOND), Ok(())).expect("a try of the second sound");
    assert_ne!(new.id, old.id, "a number is never given twice");
    assert_eq!(later.finish(old.id, Ok("the words of the first sound".to_string()), t0.later(7 * SECOND)), Finish::Stale, "the answer that comes late for the first sound is not for the second");
    assert!(later.running(), "and the try that is going on is not disturbed by it");
    assert_eq!(later.finish(new.id, Ok("fix the login".to_string()), t0.later(8 * SECOND)), Finish::Words("fix the login".to_string()));
    // A sound whose tries are not numbered on starts from the beginning, as before.
    assert_eq!(failed_at(t0).begin(t0, Ok(())).map(|run| run.id), Some(1));
}

#[test]
fn an_answer_with_no_words_is_a_failure_that_can_be_tried_again() {
    let t0 = Moment::now();
    let mut held = failed_at(t0);
    let run = held.begin(t0, Ok(())).expect("a run");
    assert_eq!(held.finish(run.id, Ok("  \n ".to_string()), t0), Finish::Again);
    assert_eq!(held.face(), (Stage::Retry, "Nothing was heard"));
    assert!(!held.running());
    // An answer that comes when no run is going on is for nobody.
    assert_eq!(held.finish(run.id, Ok("late".to_string()), t0), Finish::Stale);
}

#[test]
fn what_is_printed_of_a_sound_says_how_many_samples_and_never_which() {
    let tap = Tap::default();
    tap.push(16_000.0, &[0.123_45; 4]);
    let held = Failed::new(sound(&[12_345, 23_456]), "en-US".to_string(), "it failed", Moment::now(), Ok(()));
    for printed in [format!("{held:?}"), format!("{tap:?}"), format!("{:?}", sound(&[12_345, 23_456]))] {
        assert!(!printed.contains("12345") && !printed.contains("23456") && !printed.contains("12_345"), "{printed}");
    }
    assert_eq!(format!("{held:?}"), "Failed { state: ready, samples: 2 }");
    assert_eq!(format!("{tap:?}"), "Tap { samples: 4 }");
}

#[test]
fn a_sound_that_is_wiped_has_no_sample_left() {
    let mut heard = sound(&[5, -6, 7, i16::MAX]);
    heard.wipe();
    assert_eq!(heard.samples(), [0, 0, 0, 0]);
}

#[test]
fn only_a_failure_that_hearing_it_again_could_mend_is_worth_keeping_the_sound_for() {
    let nothing = crate::speech::Trouble::NoSpeech.words().expect("the words of it");
    assert!(!retryable(&nothing), "that nothing was said is no fault of the recognizer");
    assert!(retryable(&crate::speech::Trouble::Interrupted.words().expect("the words of it")));
    assert!(retryable("The operation couldn\u{2019}t be completed"));
}

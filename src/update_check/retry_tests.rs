//! When a request is made again and when a file is gone on with: closures stand in for the request and for the clock, so that nothing waits and nothing is asked.

use super::retry::*;
use std::cell::{Cell, RefCell};
use std::time::Duration;

#[test]
fn only_the_failures_of_the_road_are_worth_asking_again() {
    for code in [6, 7, 16, 18, 28, 35, 52, 55, 56, 92] {
        assert!(worth_asking_again(Some(code)), "{code}");
    }
    // What the host answered (22), what is wrong with its certificate (60), a file that is too big (63), one that cannot be written (23), a signal and a success are the same the next time.
    for code in [Some(0), Some(1), Some(2), Some(3), Some(5), Some(22), Some(23), Some(47), Some(60), Some(63), None] {
        assert!(!worth_asking_again(code), "{code:?}");
    }
    assert_eq!(PAUSES, [Duration::from_secs(2), Duration::from_secs(6)]);
}

/// Runs `asked` with a request that fails with each of `codes` in turn and then succeeds, and tells how many times it was made, which pauses were taken and what came of it.
fn asked_with(codes: &[i32]) -> (Result<&'static str, i32>, usize, Vec<Duration>) {
    let calls = Cell::new(0);
    let slept = RefCell::new(Vec::new());
    let result = asked(
        &PAUSES,
        &mut |pause: Duration| slept.borrow_mut().push(pause),
        &|code: &i32| worth_asking_again(Some(*code)),
        &mut || {
            let at = calls.get();
            calls.set(at + 1);
            match codes.get(at) {
                Some(code) => Err(*code),
                None => Ok("answer"),
            }
        },
    );
    (result, calls.get(), slept.into_inner())
}

#[test]
fn a_request_that_fails_on_the_road_is_asked_again_after_two_seconds_and_after_six_and_then_it_succeeds() {
    assert_eq!(asked_with(&[]), (Ok("answer"), 1, vec![]));
    assert_eq!(asked_with(&[28]), (Ok("answer"), 2, vec![Duration::from_secs(2)]));
    assert_eq!(asked_with(&[28, 7]), (Ok("answer"), 3, vec![Duration::from_secs(2), Duration::from_secs(6)]));
}

#[test]
fn a_request_that_keeps_failing_is_asked_three_times_in_all_and_says_what_the_last_try_said() {
    assert_eq!(asked_with(&[28, 28, 28, 28]), (Err(28), 3, vec![Duration::from_secs(2), Duration::from_secs(6)]));
    assert_eq!(asked_with(&[6, 7, 56, 56]), (Err(56), 3, vec![Duration::from_secs(2), Duration::from_secs(6)]));
}

#[test]
fn what_the_host_answered_and_a_bad_certificate_are_not_asked_again() {
    for code in [22, 60, 63, 23, 3] {
        assert_eq!(asked_with(&[code, 28]), (Err(code), 1, vec![]), "{code}");
    }
    // A failure of the road that is followed by one that is not ends at the second.
    assert_eq!(asked_with(&[28, 22]), (Err(22), 2, vec![Duration::from_secs(2)]));
}

/// A file whose `.part` holds the sizes in `sizes` one after the other (the first is what an earlier run left, and each after it is how much there is when a try has ended), and whose tries
/// fail with `codes` and then succeed. It tells what came, how the tries were told to go on, and the pauses.
fn taken_up_with(sizes: &[u64], codes: &[i32]) -> (Result<&'static str, i32>, Vec<bool>, Vec<Duration>) {
    let looked = Cell::new(0);
    let tries = RefCell::new(Vec::new());
    let slept = RefCell::new(Vec::new());
    let result = taken_up(
        &PAUSES,
        &mut |pause: Duration| slept.borrow_mut().push(pause),
        &mut || {
            let at = looked.get();
            looked.set(at + 1);
            *sizes.get(at).or(sizes.last()).unwrap_or(&0)
        },
        &|code: &i32| worth_asking_again(Some(*code)),
        &mut |resume: bool| {
            let at = tries.borrow().len();
            tries.borrow_mut().push(resume);
            match codes.get(at) {
                Some(code) => Err(*code),
                None => Ok("whole"),
            }
        },
    );
    (result, tries.into_inner(), slept.into_inner())
}

#[test]
fn a_file_that_stopped_after_it_grew_is_gone_on_with_at_most_three_times() {
    // A part that an earlier run left is gone on from at once; a new file starts new.
    assert_eq!(taken_up_with(&[0], &[]), (Ok("whole"), vec![false], vec![]));
    assert_eq!(taken_up_with(&[500], &[]), (Ok("whole"), vec![true], vec![]));
    // Each try that stopped after bringing some of it is followed at once by one that goes on from there.
    assert_eq!(taken_up_with(&[0, 100], &[28]), (Ok("whole"), vec![false, true], vec![]));
    assert_eq!(taken_up_with(&[0, 100, 200, 300], &[28, 56, 28]), (Ok("whole"), vec![false, true, true, true], vec![]));
    // The fourth try that stops is the end: three resumes, however much each brought.
    assert_eq!(taken_up_with(&[0, 100, 200, 300, 400], &[28, 28, 28, 28]), (Err(28), vec![false, true, true, true], vec![]));
}

#[test]
fn a_file_that_the_other_end_cut_off_is_gone_on_with_like_one_that_stalled() {
    // Exit 18 is a connection that ended with bytes still owed, and 16 and 92 an HTTP/2 stream that was ended badly: what came is kept and the rest is asked for.
    for code in [16, 18, 92] {
        assert_eq!(taken_up_with(&[0, 100], &[code]), (Ok("whole"), vec![false, true], vec![]), "{code}");
        assert_eq!(asked_with(&[code]), (Ok("answer"), 2, vec![Duration::from_secs(2)]), "{code}");
    }
}

#[test]
fn a_file_that_stopped_without_bringing_a_byte_is_not_resumed_and_gets_only_the_two_pauses() {
    // The first try brought nothing, and so did each after it: no resume, the two pauses, and the last try's word.
    assert_eq!(taken_up_with(&[0, 0, 0, 0], &[28, 28, 28]), (Err(28), vec![false, false, false], vec![Duration::from_secs(2), Duration::from_secs(6)]));
    // A try that grew it, and the next that brought nothing: the resume stops there, and only the pauses are left.
    assert_eq!(
        taken_up_with(&[0, 100, 100, 100, 100], &[28, 28, 28, 28]),
        (Err(28), vec![false, true, true, true], vec![Duration::from_secs(2), Duration::from_secs(6)])
    );
    // A part left by an earlier run that does not grow either is tried once more in its place and pauses as any other.
    assert_eq!(taken_up_with(&[500, 500, 500], &[7, 7, 7]), (Err(7), vec![true, true, true], vec![Duration::from_secs(2), Duration::from_secs(6)]));
}

#[test]
fn a_file_is_not_gone_on_with_after_what_the_host_answered_or_a_bad_certificate() {
    for code in [22, 60, 63] {
        assert_eq!(taken_up_with(&[0, 100], &[code]), (Err(code), vec![false], vec![]), "{code}");
    }
}

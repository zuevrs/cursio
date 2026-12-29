//! The end of the wait for a shell (`wait_for_prompt`): the echo turned off is a shell that is up, the limit with the echo still on is a shell that is slow to
//! start, and a terminal whose settings cannot be read says nothing. The reading of the flag is told what to say, so no terminal is opened here.

use super::*;
use std::time::{Duration, Instant};

#[test]
fn a_shell_that_turns_the_echo_off_before_the_limit_is_ready() {
    let mut looks = 0;
    let ended = waited_for_echo_off(Duration::from_secs(5), Duration::from_millis(1), || {
        looks += 1;
        Some(looks >= 3)
    });
    assert_eq!((ended, looks), (ShellWait::Ready, 3));
}

#[test]
fn a_shell_whose_echo_is_still_on_at_the_limit_is_slow_and_the_wait_took_the_whole_limit() {
    let started = Instant::now();
    let ended = waited_for_echo_off(Duration::from_millis(60), Duration::from_millis(5), || Some(false));
    assert_eq!(ended, ShellWait::Slow);
    assert!(started.elapsed() >= Duration::from_millis(60), "the wait ended before its limit: {:?}", started.elapsed());
}

#[test]
fn an_unreadable_terminal_says_nothing_and_a_wait_of_no_time_still_looks_once() {
    assert_eq!(waited_for_echo_off(Duration::from_secs(5), Duration::from_millis(1), || None), ShellWait::Unknown);
    let mut looks = 0;
    let ready = waited_for_echo_off(Duration::ZERO, Duration::from_millis(1), || {
        looks += 1;
        Some(true)
    });
    assert_eq!((ready, looks), (ShellWait::Ready, 1));
    assert_eq!(waited_for_echo_off(Duration::ZERO, Duration::from_millis(1), || Some(false)), ShellWait::Slow);
}

#[test]
fn the_wait_for_the_program_of_a_line_ends_when_one_has_the_terminal_and_at_the_limit_when_none_has() {
    let mut looks = 0;
    let came = waited_for_front(Duration::from_secs(5), Duration::from_millis(1), || {
        looks += 1;
        Some(looks >= 3)
    });
    assert_eq!((came, looks), (true, 3));
    let started = Instant::now();
    assert!(!waited_for_front(Duration::from_millis(60), Duration::from_millis(5), || Some(false)), "a line that starts no program lets the keys go at the limit");
    assert!(started.elapsed() >= Duration::from_millis(60), "the wait ended before its limit: {:?}", started.elapsed());
    assert!(!waited_for_front(Duration::from_secs(5), Duration::from_millis(1), || None), "a terminal that cannot be read is not waited for");
    let mut once = 0;
    assert!(waited_for_front(Duration::ZERO, Duration::from_millis(1), || {
        once += 1;
        Some(true)
    }));
    assert_eq!(once, 1, "a wait of no time still looks once");
}

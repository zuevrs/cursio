//! A `--timeout` that no clock can count (`1e30`, and `1e19`, which a `Duration` holds but an `Instant` cannot be moved by) is refused in
//! words, as `inf` and a minus sign already are, and is not the panic that `Duration::from_secs_f64` and `Instant::now() + limit` make: a
//! person or an agent that typed it had the command die with a backtrace and no hint of the option.

use super::*;
use std::time::{Instant, SystemTime};

fn said(words: &str) -> Vec<String> {
    words.split_whitespace().map(str::to_string).collect()
}

fn seconds_of(words: &str) -> Result<Option<Duration>, String> {
    Args::read(&said(words), &[], &["--timeout"])?.seconds(&["--timeout"])
}

#[test]
fn a_timeout_is_the_time_it_says_or_a_refusal_and_never_a_panic() {
    assert_eq!(seconds_of("").unwrap(), None);
    assert_eq!(seconds_of("--timeout 0").unwrap(), Some(Duration::ZERO));
    assert_eq!(seconds_of("--timeout 2.5").unwrap(), Some(Duration::from_millis(2500)));
    assert_eq!(seconds_of("--timeout=90").unwrap(), Some(Duration::from_secs(90)));
    assert_eq!(seconds_of("--timeout 4294967295").unwrap(), Some(Duration::from_secs(u64::from(u32::MAX))));
    let hundreds_of_digits = "9".repeat(400);
    for text in [
        "4294967296", "1e19", "9.3e18", "1e20", "1e30", "1.8446744073709552e19", "340282366920938463463374607431768211456",
        hundreds_of_digits.as_str(), "inf", "nan", "-1", "soon",
    ] {
        let error = seconds_of(&format!("--timeout {text}")).unwrap_err();
        assert_eq!(error, format!("--timeout wants a number, not {text}"));
    }
}

/// What the commands do with it is add it to a clock (`Instant::now() + limit` is the deadline of `agent stop`): every time that is let
/// through has to be one that the clock can be moved by.
#[test]
fn every_timeout_that_is_let_through_can_be_added_to_a_clock() {
    for text in ["0", "0.000001", "2.5", "3600", "86400", "31536000", "4294967295"] {
        let limit = seconds_of(&format!("--timeout {text}")).unwrap().expect("a time");
        assert!(Instant::now().checked_add(limit).is_some(), "{text} s on the monotonic clock");
        assert!(SystemTime::now().checked_add(limit).is_some(), "{text} s on the wall clock");
    }
}

/// Each of these reads its `--timeout` before it reaches for a server, so the refusal is what a person sees whatever is running.
#[test]
fn the_commands_that_take_a_timeout_refuse_one_that_cannot_be_counted() {
    for text in ["1e30", "1e19"] {
        let said_no = format!("--timeout wants a number, not {text}");
        assert_eq!(wait(&said(&format!("7 --timeout {text}"))).unwrap_err(), said_no);
        assert_eq!(agent_stop(&said(&format!("7 --timeout {text}"))).unwrap_err(), said_no);
        assert_eq!(agent_prompt(&said(&format!("7 hello --timeout {text}"))).unwrap_err(), said_no);
    }
}

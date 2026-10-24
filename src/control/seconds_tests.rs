//! A `--timeout` that no clock can count (`1e30`) is refused in words, as `inf` and a minus sign already are, and is not the panic that
//! `Duration::from_secs_f64` makes: a person or an agent that typed it had the command die with a backtrace and no hint of the option.

use super::*;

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
    let hundreds_of_digits = "9".repeat(400);
    for text in ["1e30", "1e20", "1.8446744073709552e19", "340282366920938463463374607431768211456", hundreds_of_digits.as_str(), "inf", "nan", "-1", "soon"] {
        let error = seconds_of(&format!("--timeout {text}")).unwrap_err();
        assert_eq!(error, format!("--timeout wants a number, not {text}"));
    }
}

/// Each of these reads its `--timeout` before it reaches for a server, so the refusal is what a person sees whatever is running.
#[test]
fn the_commands_that_take_a_timeout_refuse_one_that_cannot_be_counted() {
    let said_no = "--timeout wants a number, not 1e30";
    assert_eq!(wait(&said("7 --timeout 1e30")).unwrap_err(), said_no);
    assert_eq!(agent_stop(&said("7 --timeout 1e30")).unwrap_err(), said_no);
    assert_eq!(agent_prompt(&said("7 hello --timeout 1e30")).unwrap_err(), said_no);
}

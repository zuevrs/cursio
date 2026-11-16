//! Tests only: a connect that finds the ports of the machine used up.
//!
//! The ports are one pool for every test and every program of the machine. A connection that is closed leaves its port in TIME_WAIT for a minute, and
//! Windows has 16,384 ports to make a connection from (49152 to 65535). A batch of tests that connect a good deal uses them up: 24 copies of
//! `server::hook_order_tests` at once (600 connections each) left 12,672 ports in TIME_WAIT a moment after, and all 24 said `os error 10060`
//! (`TimedOut`) in the same second, while one copy alone is ok. A connect that finds no port does not fail at once, it times out; and a port is free
//! again within the minute. What a test of a socket checks is not how soon a port is free, so a call of it that ended so is made again until a
//! deadline (`through_the_pool`): the ports free themselves. Any other error is the answer of the call, and is given back at once.

use std::io;
use std::time::{Duration, Instant};

/// Whether the error is what a connect says when no port is free to make it from: it timed out, or the address is in use or cannot be had
/// (`AddrInUse`, `AddrNotAvailable`), or the system has no buffer for it (10055 on Windows).
fn no_port(error: &io::Error) -> bool {
    matches!(error.kind(), io::ErrorKind::TimedOut | io::ErrorKind::AddrInUse | io::ErrorKind::AddrNotAvailable) || error.raw_os_error() == Some(10055)
}

/// `attempt` again while it ends for want of a port, until `for_how_long` is out: the last answer, and how many attempts were made.
pub fn through_the_pool_for<T>(for_how_long: Duration, mut attempt: impl FnMut() -> io::Result<T>) -> (io::Result<T>, usize) {
    let until = Instant::now() + for_how_long;
    let mut tries = 0;
    loop {
        tries += 1;
        let answer = attempt();
        if answer.as_ref().is_err_and(no_port) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(250));
            continue;
        }
        return (answer, tries);
    }
}

/// `through_the_pool_for` two and a half minutes (the ports of a minute ago are free by then), at the slack of the machine.
pub fn through_the_pool<T>(attempt: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let (answer, tries) = through_the_pool_for(crate::testkit::slack_for(Duration::from_secs(150)), attempt);
    if tries > 1 {
        println!("NOTE: a connection was answered at its try {tries} and not before: the ports of this machine were used up for a while");
    }
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_that_ends_for_want_of_a_port_is_made_again_and_the_try_that_comes_to_an_answer_is_given() {
        let mut said = vec![Err(io::ErrorKind::TimedOut.into()), Err(io::ErrorKind::AddrInUse.into()), Ok(7)].into_iter();
        let (answer, tries) = through_the_pool_for(Duration::from_secs(30), || said.next().expect("no try after the one that came to an answer"));
        assert_eq!((answer.ok(), tries), (Some(7), 3));
    }

    #[test]
    fn an_error_that_is_not_for_want_of_a_port_is_the_answer_at_once() {
        let mut made = 0;
        let (answer, tries) = through_the_pool_for(Duration::from_secs(30), || {
            made += 1;
            Err::<(), _>(io::ErrorKind::ConnectionRefused.into())
        });
        assert_eq!((answer.unwrap_err().kind(), tries, made), (io::ErrorKind::ConnectionRefused, 1, 1));
        assert!(no_port(&io::Error::from_raw_os_error(10055)) && !no_port(&io::ErrorKind::NotFound.into()));
    }

    #[test]
    fn ports_that_stay_used_up_are_waited_for_until_the_time_is_out_and_the_last_error_is_what_is_given() {
        let began = Instant::now();
        let (answer, tries) = through_the_pool_for(Duration::from_millis(600), || Err::<(), _>(io::ErrorKind::TimedOut.into()));
        assert_eq!(answer.unwrap_err().kind(), io::ErrorKind::TimedOut);
        assert!(tries >= 2 && began.elapsed() >= Duration::from_millis(600), "{tries} tries, ended after {:?}", began.elapsed());
    }
}
//! When a request of the updater is made again, and when a file that stopped half way is taken up again (pure; `transport` and `download` run them).
//!
//! A request that failed on the road (no answer, a link that dropped, a host that did not resolve for a moment) is made twice more, after two seconds and after six, and that
//! is all: what the host ANSWERED (an error status, `curl` exit 22) or what is wrong with the host's certificate (exit 60) is the same the next time and is never asked again.
//! A big file that stopped is taken up from where its `.part` ends, at most three times in all, and only while each try brought some of it: a try that brought nothing is not followed
//! by another at once, and gets only the two pauses of any other request.

use std::time::Duration;

/// The exit codes of `curl` that say the road failed and not the host: 6 (the host's name was not found), 7 (no connection), 16 and 92 (the other end ended an HTTP/2 stream badly), 18 (the
/// connection ended with bytes still owed: a file that was cut), 28 (too slow, or no answer in time), 35 (the secure connection could not begin), 52 (an empty answer), 55 (sending
/// failed) and 56 (receiving failed).
pub const ROAD: [i32; 10] = [6, 7, 16, 18, 28, 35, 52, 55, 56, 92];

/// The exit code of `curl` for a time that ran out: its `--max-time`, or a stall of a file. A run that ends this way has used all the time it was given.
pub const TIMED_OUT: i32 = 28;

/// The pauses before the first and the second new try of a request.
pub const PAUSES: [Duration; 2] = [Duration::from_secs(2), Duration::from_secs(6)];

/// How many times a file that stopped is taken up again.
pub const RESUMES: usize = 3;

/// Whether a failure that ended with this exit code is one that a new try may mend.
pub fn worth_asking_again(code: Option<i32>) -> bool {
    code.is_some_and(|code| ROAD.contains(&code))
}

/// Asks with `once` and, for each failure that `again` says is worth it, asks again after the next of `pauses` (`sleep` waits). What the last try says is what comes back.
pub fn asked<T, E>(pauses: &[Duration], sleep: &mut dyn FnMut(Duration), again: &dyn Fn(&E) -> bool, once: &mut dyn FnMut() -> Result<T, E>) -> Result<T, E> {
    let mut pauses = pauses.iter();
    loop {
        match once() {
            Err(failure) if again(&failure) => match pauses.next() {
                Some(pause) => sleep(*pause),
                None => return Err(failure),
            },
            other => return other,
        }
    }
}

/// Fetches a file that may be taken up where it stopped. `once(resume)` is one try (`resume` says that the `.part` is to be gone on from) and `size` is how many bytes the `.part` holds now.
/// The first try goes on from what an earlier run left. A failure that `again` allows is followed at once by a try that goes on from what the failed one brought, up to `RESUMES`
/// times, as long as the failed one brought some; one that brought not a byte is followed only by the next of `pauses`, as in `asked`. What the last try says comes back.
pub fn taken_up<T, E>(
    pauses: &[Duration],
    sleep: &mut dyn FnMut(Duration),
    size: &mut dyn FnMut() -> u64,
    again: &dyn Fn(&E) -> bool,
    once: &mut dyn FnMut(bool) -> Result<T, E>,
) -> Result<T, E> {
    let mut pauses = pauses.iter();
    let mut before = size();
    let mut resumed = 0;
    loop {
        match once(before > 0) {
            Err(failure) if again(&failure) => {
                let now = size();
                if now > before {
                    if resumed == RESUMES {
                        return Err(failure);
                    }
                    resumed += 1;
                    before = now;
                } else {
                    match pauses.next() {
                        Some(pause) => sleep(*pause),
                        None => return Err(failure),
                    }
                }
            }
            other => return other,
        }
    }
}

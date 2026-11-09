//! What `cursio schedule run` tells a person when the session server cannot be reached to run a schedule, or was reached and did not answer
//! (b407, i8 a): the cause in the words of `io_words`, never the system's own `No such file or directory (os error 2)`.
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use std::io::{Error, ErrorKind};

#[cfg(unix)]
#[test]
fn a_schedule_that_cannot_reach_the_session_server_says_why_in_plain_words() {
    let said = no_server_words(&Error::from_raw_os_error(libc::ENOENT));
    assert_eq!(said, "no session server to run it (it is not there)");
    let said = no_server_words(&Error::from_raw_os_error(libc::ECONNREFUSED));
    assert_eq!(said, "no session server to run it (the connection was refused)");
    let said = no_server_words(&Error::from_raw_os_error(libc::EACCES));
    assert_eq!(said, "no session server to run it (permission was denied)");
}

#[cfg(unix)]
#[test]
fn a_schedule_that_the_session_server_did_not_answer_says_so_in_plain_words() {
    let said = no_answer_words(&Error::from_raw_os_error(libc::EPIPE));
    assert_eq!(said, "the session server did not answer: the connection was lost");
    let said = no_answer_words(&Error::from(ErrorKind::TimedOut));
    assert_eq!(said, "the session server did not answer: it took too long");
    // What a program made for itself is kept as it was said (the server's own refusal of a build that is not its own).
    let said = no_answer_words(&Error::other("this is another build of Cursio"));
    assert_eq!(said, "the session server did not answer: this is another build of Cursio");
}

#[cfg(unix)]
#[test]
fn no_cause_that_either_line_gives_carries_the_number_of_the_system() {
    for code in [libc::ENOENT, libc::EACCES, libc::EPIPE, libc::ECONNRESET, libc::EMFILE, libc::ENOSPC] {
        let error = Error::from_raw_os_error(code);
        for said in [no_server_words(&error), no_answer_words(&error)] {
            assert!(!said.contains("os error") && !said.contains(char::is_uppercase), "{said}");
        }
    }
}

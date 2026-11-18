//! A port that cannot be listened on, for a reason that is not that another program listens on it: the line says why in the words of the window,
//! with no sentence of the system's own language and no number, and says what to do.

use super::*;
use std::io::{Error, ErrorKind};

#[test]
fn a_port_that_cannot_be_listened_on_says_why_in_the_words_of_the_window_and_what_to_do() {
    assert_eq!(
        cannot_listen(8080, &Error::from(ErrorKind::PermissionDenied)),
        "Port 8080 cannot be listened on here: permission was denied. Choose another."
    );
    assert_eq!(
        cannot_listen(5173, &Error::from(ErrorKind::TimedOut)),
        "Port 5173 cannot be listened on here: it took too long. Choose another."
    );
}

#[cfg(windows)]
#[test]
fn a_port_that_windows_keeps_for_itself_is_told_as_a_refusal_and_without_its_number() {
    // 10013 is what a socket answers for a port in a range that the system keeps (it is why a port that nothing listens on can be refused).
    let words = cannot_listen(5173, &Error::from_raw_os_error(10013));
    assert_eq!(words, "Port 5173 cannot be listened on here: permission was denied. Choose another.");
    assert!(!words.contains("os error"), "{words}");
}

#[cfg(unix)]
#[test]
fn a_port_that_a_unix_refuses_to_listen_on_is_told_without_its_number() {
    // 13 is `EACCES`: a port below 1024 for a program that is not the administrator's.
    let words = cannot_listen(80, &Error::from_raw_os_error(13));
    assert_eq!(words, "Port 80 cannot be listened on here: permission was denied. Choose another.");
}

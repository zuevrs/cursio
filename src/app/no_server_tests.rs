//! A window that cannot reach its session server falls back to a server of its own and tells the person (`build288_restart_tells_the_truth`): what runs in
//! it ends with it and nothing is brought back, which the command line said and no one reads when Cursio is opened from the Dock. No real server is asked for.

use super::*;
use std::cell::RefCell;
use std::io::{Error, ErrorKind};

#[test]
fn a_server_that_cannot_be_reached_is_one_inside_the_window_and_comes_with_why() {
    let asked = RefCell::new(Vec::new());
    let (session, said) = connect_or_inside(true, |persistent| {
        asked.borrow_mut().push(persistent);
        if persistent { Err(Error::new(ErrorKind::ConnectionRefused, "the socket is not there")) } else { Session::connect(false) }
    });
    assert!(!session.persistent(), "what is left is the window's own server, which ends with it");
    assert_eq!(said.as_deref(), Some("the socket is not there"), "the window is told why, in the words of the error");
    assert_eq!(*asked.borrow(), vec![true, false], "the server that keeps the programs is asked for first, and the window's own made when it cannot be had");
}

#[test]
fn a_window_that_asked_for_no_server_is_not_told_that_it_has_none() {
    // A scripted run (`CURSIO_SCRIPT`) and `CURSIO_PERSIST=0` ask for the window's own server on purpose: nothing failed, so nothing is said.
    let (session, said) = connect_or_inside(false, Session::connect);
    assert!(!session.persistent());
    assert_eq!(said, None);
}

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
fn a_settings_file_that_was_not_read_whole_is_told_in_words_that_say_what_is_in_use() {
    let place = "/Users/someone/Library/Application Support/Cursio/config.toml";
    // Values left out: the line of the config already says that the rest is used, and is not given a second ending.
    let left_out = format!("{place}: line 3, column 5: window.width is left out, invalid type; {}", crate::config::REST_IS_USED);
    let said = config_words_for(&left_out, place);
    assert!(said.contains("line 3, column 5: window.width is left out") && said.contains(crate::config::REST_IS_USED), "{said}");
    assert!(!said.contains("its own settings"), "the settings of the file are used, and the line does not say they are not: {said}");
    // A file that is no TOML is not used at all.
    let broken = format!("{place}: line 8, column 12: unclosed array table");
    let said = config_words_for(&broken, place);
    assert!(said.contains("line 8, column 12: unclosed array table") && said.contains("its own settings") && said.contains("left the file as it is"), "{said}");
}

#[test]
fn a_settings_file_that_was_not_read_whole_is_told_with_what_is_wrong_first_and_where_the_file_is_last() {
    let place = "/Users/someone/Library/Application Support/Cursio/config.toml";
    for cause in ["line 8, column 12: unclosed array table", "line 3, column 5: window.width is left out; the rest of the file is used"] {
        let said = config_words_for(&format!("{place}: {cause}"), place);
        assert!(said.contains(cause), "all of what is wrong is there: {said}");
        assert_eq!(said.matches(place).count(), 1, "the path is said once: {said}");
        assert!(said.find(cause).unwrap() < said.find(place).unwrap(), "what is wrong comes before the path, which would fill the part of the line that is shown: {said}");
    }
    // A file that could not be read at all is told the same way, why first and the path last: its line (`cannot read PATH: WHY`) begins with the path, and the old words kept that order
    // (this pin said that such a line is told as it was said, whole, and the pill showed a path and none of the cause).
    let unread = "cannot read /h/config.toml: permission was denied";
    let said = config_words_for(unread, "/h/config.toml");
    assert!(said.starts_with("Settings file, permission was denied") && said.contains("its own settings") && said.ends_with("(/h/config.toml)"), "{said}");
    // A line that has not the place in it at all is told as it was said, whole.
    let odd = "the settings could not be read";
    assert!(config_words_for(odd, "/h/config.toml").starts_with(odd));
}

#[test]
fn a_window_that_asked_for_no_server_is_not_told_that_it_has_none() {
    // A scripted run (`CURSIO_SCRIPT`) and `CURSIO_PERSIST=0` ask for the window's own server on purpose: nothing failed, so nothing is said.
    let (session, said) = connect_or_inside(false, Session::connect);
    assert!(!session.persistent());
    assert_eq!(said, None);
}

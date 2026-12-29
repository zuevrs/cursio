//! A server whose program file is gone ends once no pane runs, as one that has nothing left to keep does. A person who took Cursio away (the app in the Trash, a folder deleted) was left with a server that
//! held the sockets, and with the schedules of a program that was no longer there. A pane that runs is the person's work and keeps the server whatever else is true.

use super::*;

#[test]
fn a_server_with_no_pane_that_runs_and_no_program_ends_whoever_is_connected_and_whatever_is_scheduled() {
    for (window, schedule) in [(false, false), (true, false), (false, true), (true, true)] {
        assert!(nothing_to_keep(false, window, schedule, true), "window {window}, schedule {schedule}");
    }
}

#[test]
fn a_pane_that_runs_keeps_the_server_with_its_program_or_without_it() {
    for (window, schedule, gone) in [(false, false, false), (false, false, true), (true, true, true), (true, false, false)] {
        assert!(!nothing_to_keep(true, window, schedule, gone), "window {window}, schedule {schedule}, gone {gone}");
    }
}

#[test]
fn with_its_program_there_the_server_ends_as_it_did_before_when_nothing_else_keeps_it() {
    assert!(nothing_to_keep(false, false, false, false), "nothing is left to keep");
    assert!(!nothing_to_keep(false, true, false, false), "a window that is connected keeps it");
    assert!(!nothing_to_keep(false, false, true, false), "a schedule that is on keeps it");
}

#[test]
fn a_program_is_gone_when_its_file_is_not_there_and_not_when_it_is_or_when_nothing_is_known_of_it() {
    let dir = crate::testkit::scratch::fresh("server-program-gone");
    let program = dir.join("cursio");
    std::fs::write(&program, b"#!/bin/sh\n").unwrap();
    assert!(!program_is_gone(Some(&program)), "the file is there");
    std::fs::remove_file(&program).unwrap();
    assert!(program_is_gone(Some(&program)), "the file was taken away");
    assert!(!program_is_gone(None), "a server that does not know its program does not end for it");
}

#[test]
fn a_folder_taken_away_with_the_program_in_it_is_a_program_that_is_gone() {
    let dir = crate::testkit::scratch::fresh("server-program-gone-app");
    let app = dir.join("Cursio.app").join("Contents").join("MacOS");
    std::fs::create_dir_all(&app).unwrap();
    let program = app.join("cursio");
    std::fs::write(&program, b"#!/bin/sh\n").unwrap();
    assert!(!program_is_gone(Some(&program)));
    std::fs::remove_dir_all(dir.join("Cursio.app")).unwrap();
    assert!(program_is_gone(Some(&program)), "the whole app was put in the Trash");
}

//! `server_events` over a REAL start: a stand-in program in a real shell that sets a title, rings the bell and ends with a code, and a listener that is told, in the order that it came, that the pane appeared, what the
//! program printed, that it ended and, once the pane is closed, that it is gone. The tests of `server_events_tests.rs` give a test pane what a program prints; this one lets a program print it, through a pseudo-terminal,
//! so it is not run by the unit tests of every Mac (a Mac that cannot open one in a test skips it).

#[cfg(unix)]
use super::pane_events_tests::{heard, kinds, listener};
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::wire::{EventKind, PaneEvent};

/// The stand-in program, typed into the pane's shell as an agent's start line is: the first `\007` ends the title (it is not a bell), the second is the bell, and the shell ends with 3.
#[cfg(unix)]
const STAND_IN: &str = concat!(r"printf '\033]0;stand-in\007\007'; exit 3", "\r");

#[cfg(unix)]
#[test]
fn a_stand_in_that_sets_a_title_rings_the_bell_and_ends_is_told_to_a_listener_from_its_start_to_its_close() {
    let server = Server::new_test_server();
    let (_line, queue) = listener(&server, 11, &[], &[]);
    let launch = Launch { cwd: None, name: Some("stand-in".into()), input: Some(STAND_IN.into()), parent_pane: None, idem: None };
    let pane = match server.launch(launch) {
        Ok(pane) => pane,
        Err(why) => {
            println!("SKIPPED: a pane could not be started here: {why}");
            return;
        }
    };
    // The start is told before it is answered, and before the program can print a word.
    let mut told: Vec<PaneEvent> = heard(&queue);
    assert_eq!(kinds(&told).first(), Some(&EventKind::Appeared), "the pane is the first thing that a listener hears of it: {told:?}");
    assert_eq!((told[0].pane, told[0].name.as_deref()), (pane, Some("stand-in")));

    // The program prints and ends: the end is told once the output is read (a wait of a few seconds at most for a shell that is slow to start).
    let began = Instant::now();
    while began.elapsed() < crate::testkit::slack_for(Duration::from_secs(30)) && !told.iter().any(|event| event.kind == EventKind::Exited) {
        std::thread::sleep(Duration::from_millis(50));
        told.extend(heard(&queue));
    }
    let at = |wanted: &dyn Fn(&PaneEvent) -> bool| told.iter().position(|event| wanted(event));
    let title = at(&|event| event.kind == EventKind::Title && event.title.as_deref() == Some("stand-in"));
    let bell = at(&|event| event.kind == EventKind::Bell);
    let ended = at(&|event| event.kind == EventKind::Exited);
    assert!(title.is_some() && bell.is_some() && ended.is_some(), "the title, the bell and the end were all told: {told:?}");
    assert!(title < bell && bell < ended, "in the order that the program did them: {told:?}");
    assert_eq!(told[ended.unwrap()].exited, Some(3), "the end has the code that the program ended with");
    assert!(told.iter().all(|event| event.pane == pane), "and everything is about the one pane");

    // The pane stays until it is closed, and the close is told once.
    server.close_subtree(pane);
    let after = heard(&queue);
    assert_eq!(after.iter().filter(|event| event.kind == EventKind::Gone).count(), 1, "{after:?}");
    assert!(after.iter().all(|event| event.kind != EventKind::Exited), "a pane that was closed is not told as ended too: {after:?}");
}

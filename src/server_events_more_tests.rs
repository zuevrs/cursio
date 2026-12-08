//! The kinds of event that came after the first seven, as the server tells them (`server_events.rs`): a name, a parent, the Manager mark and a tab that opened are told to a listener that names them and to no other, and the
//! gap mark: a listener that asked for it is kept while its line is full and told, before the next event, how many it missed, and is closed once it has stayed behind for half a minute; one that did not ask is closed at
//! once, as it was. The panes are the server's test panes; the clock is given to the server by the test.

use super::pane_events_tests::{heard, kinds, listener, pane_of, seat, told};
use super::*;
use crate::wire::EventKind;

/// The numbers of the panes of these tests: a pane's number is the key of stores that every test of the binary shares, so they are not the small ones that other tests use.
const MANAGER: u32 = 7210;
const A: u32 = 7211;

/// The pane rang the bell, as the reader of the pane tells the server.
fn ring(server: &Server, pane: &Arc<Pane>) {
    let inner = lock(&pane.inner);
    server.tell_event(EventKind::Bell, pane, &inner);
}

/// What `adopt` tells once a pane has a new parent: the pane as it stands now.
fn parent_told(server: &Server, id: u32) {
    let pane = server.pane(id).expect("the pane is there");
    server.pane_news(EventKind::Parent, &pane);
}

#[test]
fn a_name_a_parent_the_manager_mark_and_a_new_tab_are_told_to_a_listener_that_names_them_with_the_pane_as_it_stands() {
    let server = Server::new_test_server();
    let (_manager, _manager_typed) = pane_of(&server, MANAGER, None, "claude");
    let (_pane, _typed) = pane_of(&server, A, Some(MANAGER), "claude");
    let (_line, queue) = listener(&server, 11, &[], &EventKind::MORE);
    server.rename(A, Some("builder".into())).expect("named");
    parent_told(&server, A);
    server.set_manager(A, true).expect("marked");
    server.set_manager(A, true).expect("marked again, which is no news");
    server.set_manager(A, false).expect("unmarked");
    server.tab_opened(4, A);
    let events = heard(&queue);
    assert_eq!(
        kinds(&events),
        [EventKind::Named, EventKind::Parent, EventKind::Manager, EventKind::Manager, EventKind::Tab],
        "in the order they happened; a mark that was there already is no news"
    );
    assert_eq!(events[0].name.as_deref(), Some("builder"));
    assert_eq!(events[1].parent, Some(MANAGER));
    assert_eq!((events[2].manager, events[3].manager), (true, false));
    assert_eq!((events[4].tab, events[4].pane), (Some(4), A));
    assert!(events[..4].iter().all(|event| event.tab.is_none()), "only a tab that opened says its number");
}

#[test]
fn a_listener_that_names_no_kind_is_told_the_first_seven_and_never_the_news_and_the_gap_mark_is_for_the_one_that_asked() {
    let server = Server::new_test_server();
    let (pane, _typed) = pane_of(&server, A, None, "sh");
    let (_everything, everything) = listener(&server, 21, &[], &[]);
    let (_news, news) = listener(&server, 22, &[], &[EventKind::Named, EventKind::Tab]);
    let (_marks, marks) = listener(&server, 23, &[], &[EventKind::Gap]);
    server.rename(A, Some("builder".into())).expect("named");
    parent_told(&server, A);
    server.tab_opened(2, A);
    ring(&server, &pane);
    assert_eq!(kinds(&heard(&everything)), [EventKind::Bell], "the first seven, and none of the news");
    assert_eq!(kinds(&heard(&news)), [EventKind::Named, EventKind::Tab], "what it named, and not the bell");
    assert!(heard(&marks).is_empty(), "the gap mark is told of a line that was full, and no pane has one to tell");
}

#[test]
fn a_listener_that_asked_for_the_gap_mark_is_kept_while_its_line_is_full_and_told_how_many_it_missed_once() {
    let server = Server::new_test_server();
    let (pane, _typed) = pane_of(&server, A, None, "sh");
    // A line that holds two frames, of which the answer to `Events` is one.
    let (slow, queue) = seat(&server, 21, 2);
    server.handle(&slow, Request::Events { panes: Vec::new(), kinds: vec![EventKind::Bell, EventKind::Gap] });
    for _ in 0..4 {
        ring(&server, &pane);
    }
    assert_eq!(server.held_for_listeners().0, 1, "kept: it asked to be told what it missed");
    assert!(slow.alive.load(Ordering::Acquire), "and not closed");
    assert_eq!(told(&queue).len(), 2, "the answer, and the one bell that fitted");
    ring(&server, &pane);
    let events = heard(&queue);
    assert_eq!(kinds(&events), [EventKind::Gap, EventKind::Bell], "the mark comes before the event that the line could take again");
    assert_eq!((events[0].lost, events[0].pane), (Some(3), 0), "three bells did not fit, and the mark is about no pane");
    ring(&server, &pane);
    assert_eq!(kinds(&heard(&queue)), [EventKind::Bell], "the mark is told once");
}

#[test]
fn a_listener_that_stays_behind_for_more_than_half_a_minute_is_closed_and_one_that_did_not_ask_is_closed_at_once() {
    let server = Server::new_test_server();
    let (pane, _typed) = pane_of(&server, A, None, "sh");
    // Each line holds the answer to `Events` and nothing more, so every event after it is missed.
    let (patient, _patient_queue) = seat(&server, 21, 1);
    server.handle(&patient, Request::Events { panes: Vec::new(), kinds: vec![EventKind::Bell, EventKind::Gap] });
    let (hasty, _hasty_queue) = seat(&server, 22, 1);
    server.handle(&hasty, Request::Events { panes: Vec::new(), kinds: vec![EventKind::Bell] });
    let bell = {
        let inner = lock(&pane.inner);
        pane_events::event_of(EventKind::Bell, &pane, &inner)
    };
    let start = Instant::now();
    server.tell_listeners_at(bell.clone(), start);
    assert!(!hasty.alive.load(Ordering::Acquire), "one that did not ask is closed at the first line that is full, as it always was");
    assert_eq!(server.held_for_listeners().0, 1);
    server.tell_listeners_at(bell.clone(), start + pane_events::BEHIND_FOR);
    assert!(patient.alive.load(Ordering::Acquire), "half a minute behind is not more than half a minute");
    server.tell_listeners_at(bell, start + pane_events::BEHIND_FOR + Duration::from_millis(1));
    assert!(!patient.alive.load(Ordering::Acquire), "more than that is closed, as one that did not ask is");
    assert_eq!(server.held_for_listeners().0, 0);
}

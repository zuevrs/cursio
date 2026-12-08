//! What a script that listens is sent and told (`Request::Events`, `Reply::Event`): the request is written and read back as it was said, with the panes and kinds that it asks for or none, and waits at the
//! word `events` of the welcome and at no flag; an event is read back as it was told; the words of the kinds are the ones that the command takes; and a peer that leaves out what has a default is still read.
//! The gate is pinned with the others in `gate_tests.rs`.

use super::*;

fn event(kind: EventKind) -> PaneEvent {
    PaneEvent {
        kind,
        pane: 7,
        name: Some("builder".into()),
        program: "claude".into(),
        folder: Some("/srv/app".into()),
        title: Some("tests".into()),
        state: Some(AgentState::Waiting),
        message: Some("needs a file".into()),
        exited: Some(2),
        parent: Some(1),
        manager: false,
        tab: None,
        lost: None,
    }
}

fn bare(kind: EventKind) -> PaneEvent {
    PaneEvent { kind, pane: 1, name: None, program: String::new(), folder: None, title: None, state: None, message: None, exited: None, parent: None, manager: false, tab: None, lost: None }
}

#[test]
fn the_request_is_read_back_as_it_was_said_with_what_it_asks_for_or_none_and_waits_at_the_word_of_its_own() {
    for (panes, kinds) in [(vec![], vec![]), (vec![3], vec![]), (vec![], vec![EventKind::Bell]), (vec![3, 5], vec![EventKind::State, EventKind::Gone])] {
        let request = Request::Events { panes, kinds };
        let bytes = control(&request);
        let Incoming::Request(read) = read_raw(&mut &bytes[..]).unwrap().into_incoming().unwrap() else { panic!("not a request") };
        assert_eq!(read, request);
        assert_eq!(request.needs_read(), Some(READS_EVENTS), "{request:?}");
        assert!(!request.is_plugin() && !request.needs_manager() && !request.needs_park(), "{request:?}: a word of the welcome and no flag");
    }
    // A server that is out says the word as it is spelled here, so it is not taken from the constant.
    assert_eq!(READS_EVENTS, "events");
    assert!(reads().iter().any(|word| word == "events"));
}

#[test]
fn a_request_is_written_with_nothing_where_nothing_is_asked_and_is_read_so() {
    let all = serde_json::to_string(&Request::Events { panes: Vec::new(), kinds: Vec::new() }).unwrap();
    assert_eq!(all, r#"{"Events":{}}"#, "no filter is said where there is none");
    let some = serde_json::to_string(&Request::Events { panes: vec![3], kinds: vec![EventKind::Bell, EventKind::Cwd] }).unwrap();
    assert_eq!(some, r#"{"Events":{"panes":[3],"kinds":["bell","cwd"]}}"#, "the kinds go as their words");
    let bare: Request = serde_json::from_str(r#"{"Events":{}}"#).unwrap();
    assert_eq!(bare, Request::Events { panes: Vec::new(), kinds: Vec::new() });
}

#[test]
fn an_event_is_read_back_as_it_was_told() {
    for kind in EventKind::ALL {
        for told in [event(kind), bare(kind)] {
            let reply = Reply::Event(told);
            let bytes = control(&reply);
            let Outgoing::Reply(read) = read_raw(&mut &bytes[..]).unwrap().into_outgoing().unwrap() else { panic!("not a reply") };
            assert_eq!(read, reply);
        }
    }
}

#[test]
fn the_kinds_have_the_words_that_the_command_takes_and_are_found_by_them() {
    let words: Vec<&str> = EventKind::ALL.iter().map(|kind| kind.word()).collect();
    assert_eq!(words, ["appeared", "gone", "state", "bell", "title", "cwd", "exited"], "the kinds, in the order that a person is told them");
    for kind in EventKind::ALL {
        assert_eq!(EventKind::parse(kind.word()), Some(kind));
        assert_eq!(serde_json::to_value(kind).unwrap(), serde_json::Value::String(kind.word().into()), "a kind goes over the wire as its word");
    }
    assert_eq!(EventKind::parse(" Bell "), Some(EventKind::Bell), "in any case, and with spaces round it");
    assert_eq!(EventKind::parse("STATE"), Some(EventKind::State));
    for word in ["", "bel", "bells", "state,bell", "exit", "folder"] {
        assert_eq!(EventKind::parse(word), None, "{word:?} is no kind");
    }
}

#[test]
fn a_peer_that_leaves_out_what_has_a_default_is_read_with_the_default() {
    let older: Reply = serde_json::from_str(r#"{"Event":{"kind":"gone","pane":4}}"#).unwrap();
    let Reply::Event(told) = older else { panic!("not an event") };
    assert_eq!(told, PaneEvent { pane: 4, ..bare(EventKind::Gone) });
}

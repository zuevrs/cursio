//! The kinds of event that came after the first seven (`named`, `parent`, `manager`, `tab`, `gap`) as the command line holds them: the words and the JSON that each is printed as, what a line asks of a server that tells
//! them and of one that does not, and the words that refuse a kind to a server that cannot tell it. The server's side of them is `server_events_more_tests.rs`.

use super::tests::{Then, bare, event, line_to_a_server, shape};
use super::*;
use crate::testkit::shapes::conforms;

/// All twelve kinds, in the order that the command asks for them.
fn every_kind() -> Vec<EventKind> {
    EventKind::ALL.iter().chain(EventKind::MORE.iter()).copied().collect()
}

#[test]
fn each_kind_of_news_is_one_line_of_words_that_says_who_it_is_and_what_happened_and_stays_one_line_whatever_the_names_hold() {
    let said = |told: PaneEvent| words_line(&told);
    // A name given, and a name taken away.
    assert_eq!(said(event(EventKind::Named)), "pane 3 is now called worker");
    assert_eq!(said(bare(EventKind::Named)), "pane 9 has no name now");
    // A pane put under another, and one that left its parent.
    assert_eq!(said(event(EventKind::Parent)), "pane 3 (worker) now belongs to pane 1");
    assert_eq!(said(bare(EventKind::Parent)), "pane 9 has no parent now");
    // The Manager mark, on and off.
    assert_eq!(said(PaneEvent { manager: true, ..event(EventKind::Manager) }), "pane 3 (worker) is a Manager now");
    assert_eq!(said(event(EventKind::Manager)), "pane 3 (worker) is no Manager now");
    // A tab that opened, with its number where the window gave one.
    assert_eq!(said(PaneEvent { tab: Some(4), ..event(EventKind::Tab) }), "tab 4 opened with pane 3 (worker) in front");
    assert_eq!(said(bare(EventKind::Tab)), "a tab opened with pane 9 in front");
    // The gap mark: how many were lost, one, and none known.
    assert_eq!(said(PaneEvent { lost: Some(12), ..bare(EventKind::Gap) }), "12 events were lost: this listener did not keep up");
    assert_eq!(said(PaneEvent { lost: Some(1), ..bare(EventKind::Gap) }), "1 event was lost: this listener did not keep up");
    assert_eq!(said(bare(EventKind::Gap)), "events were lost: this listener did not keep up");
    // A name with a line break in it is one line still, as for every other kind.
    let hostile = PaneEvent { name: Some("a\nb\tc".into()), ..event(EventKind::Parent) };
    for kind in EventKind::MORE {
        let line = words_line(&PaneEvent { kind, ..hostile.clone() });
        assert!(!line.contains(['\n', '\r', '\t']), "{kind:?}: {line:?}");
    }
}

#[test]
fn the_json_of_the_news_has_the_keys_of_every_kind_and_says_the_new_ones_as_they_are_and_holds_its_shape_file() {
    let shape = shape();
    let order = ["kind", "pane", "name", "program", "folder", "title", "state", "message", "exited", "parent", "manager", "tab", "lost"];
    for kind in EventKind::MORE {
        for told in [event(kind), bare(kind), PaneEvent { manager: true, tab: Some(4), lost: Some(12), ..event(kind) }] {
            let line = json_line(&told);
            assert!(!line.contains('\n'), "one line for one event: {line}");
            let value: Value = serde_json::from_str(&line).expect("a line of JSON");
            let keys: Vec<&str> = value.as_object().expect("an object").keys().map(String::as_str).collect();
            assert_eq!(keys, order, "{line}");
            let faults = conforms(&shape, &value);
            assert!(faults.is_empty(), "{kind:?}: {faults:?}\n{line}");
            assert_eq!(value["kind"], kind.word());
        }
    }
    // What the three new keys say, and what they say when there is nothing to say: the mark is false, the others are null.
    let full: Value = serde_json::from_str(&json_line(&PaneEvent { manager: true, tab: Some(4), lost: Some(12), ..bare(EventKind::Tab) })).unwrap();
    assert_eq!((&full["manager"], &full["tab"], &full["lost"]), (&json!(true), &json!(4), &json!(12)));
    let none: Value = serde_json::from_str(&json_line(&bare(EventKind::Gap))).unwrap();
    assert_eq!((&none["manager"], &none["tab"], &none["lost"]), (&json!(false), &Value::Null, &Value::Null));
}

#[test]
fn a_line_that_names_no_kind_asks_a_newer_server_for_all_twelve_and_one_that_names_some_gets_the_gap_mark_once() {
    assert_eq!(every_kind().len(), 12);
    assert_eq!(kinds_to_ask(true, &[]), Ok(every_kind()));
    assert_eq!(kinds_to_ask(true, &[EventKind::Bell]), Ok(vec![EventKind::Bell, EventKind::Gap]));
    assert_eq!(kinds_to_ask(true, &[EventKind::Named]), Ok(vec![EventKind::Named, EventKind::Gap]));
    assert_eq!(kinds_to_ask(true, &[EventKind::Gap, EventKind::Bell]), Ok(vec![EventKind::Gap, EventKind::Bell]), "the gap mark is not asked for twice");
    // An older server tells the first seven when none is named and cannot be asked for the news, which it would not know.
    assert_eq!(kinds_to_ask(false, &[]), Ok(Vec::new()));
    assert_eq!(kinds_to_ask(false, &[EventKind::Bell, EventKind::Exited]), Ok(vec![EventKind::Bell, EventKind::Exited]));
    for news in EventKind::MORE {
        let words = kinds_to_ask(false, &[EventKind::Bell, news]).expect_err("an older server cannot tell the news");
        assert!(words.contains(&format!("`{}`", news.word())) && words.contains("Quit and End All Panes"), "{words}");
        assert!(!words.contains('{'), "no hole is left in the words: {words}");
    }
    // The words of the kinds that `--kind` takes are the twelve, and one that is none is refused with all of them.
    let refused = read(&["--kind".to_string(), "nope".to_string()]).expect_err("a word that is no kind");
    for kind in every_kind() {
        assert!(refused.contains(kind.word()), "the refusal does not list `{}`: {refused}", kind.word());
    }
}

#[test]
fn over_a_line_a_server_that_tells_the_news_is_asked_for_them_and_one_that_does_not_is_told_so_and_sent_nothing() {
    // A server of this build: no kind named is all twelve, and a kind named is asked with the gap mark.
    let news = vec![Reply::Event(PaneEvent { tab: Some(4), ..event(EventKind::Tab) }), Reply::Event(PaneEvent { lost: Some(3), ..bare(EventKind::Gap) })];
    for (named, sent) in [(Vec::new(), every_kind()), (vec![EventKind::Tab], vec![EventKind::Tab, EventKind::Gap])] {
        let (mut line, server) = line_to_a_server(&["float", "events", "events_more"], Then::Tell(news.clone()));
        let mut printed_lines = Vec::new();
        let ended = listen_on(&mut line, &Asked { json: false, panes: Vec::new(), kinds: named }, |text| {
            printed_lines.push(text);
            true
        });
        assert_eq!(ended, Ok(1), "the server hung up, which ends the stream: code 1");
        assert_eq!(printed_lines, ["tab 4 opened with pane 3 (worker) in front", "3 events were lost: this listener did not keep up"]);
        assert_eq!(server.join().unwrap(), Some(Request::Events { panes: Vec::new(), kinds: sent }));
    }
    // A server of an older build is refused the news in words, before anything is sent.
    let (mut line, server) = line_to_a_server(&["float", "events"], Then::Tell(Vec::new()));
    let words = listen_on(&mut line, &Asked { json: false, panes: Vec::new(), kinds: vec![EventKind::Named] }, |_| panic!("nothing is printed")).expect_err("an older server is refused");
    assert!(words.contains("`named`") && words.contains("Quit and End All Panes"), "the kind and the way out: {words}");
    // The hand-made server waits for a request and gets none: the line hangs up, and the server ends with nothing read.
    drop(line);
    assert_eq!(server.join().unwrap(), None, "a server that cannot read the kind is not sent it");
}

//! A start that a window's server holds in a thread of its own (`Request::QueuesApart`, `Reply::Start`): each is written and read back as it was said, the request waits at the word `queued_apart`, the
//! word is the last of the welcome and is spelled as it is here, and a peer that leaves out what has a default, or says more than is known, is still read. The gate of `Request::QueuesApart` is listed with
//! the others in `gate_tests.rs`.

use super::*;

fn request_read_back(request: &Request) -> Request {
    let bytes = control(request);
    let Incoming::Request(read) = read_raw(&mut &bytes[..]).unwrap().into_incoming().unwrap() else { panic!("not a request") };
    read
}

fn reply_read_back(reply: &Reply) -> Reply {
    let bytes = control(reply);
    let Outgoing::Reply(read) = read_raw(&mut &bytes[..]).unwrap().into_outgoing().unwrap() else { panic!("not a reply") };
    read
}

#[test]
fn the_ask_to_hold_a_window_start_apart_is_read_back_as_said_and_waits_at_the_word_queued_apart_and_at_no_flag() {
    for patience_secs in [1, 10, 1200, u32::MAX] {
        let request = Request::QueuesApart { patience_secs };
        assert_eq!(request_read_back(&request), request);
        assert_eq!(request.needs_read(), Some(READS_QUEUED_APART), "a server from before it never hears it: it would hang up on a word it cannot read");
        assert!(!request.is_plugin() && !request.needs_manager() && !request.needs_park(), "a word of the welcome and no flag");
    }
    assert_eq!(serde_json::to_string(&Request::QueuesApart { patience_secs: 30 }).unwrap(), r#"{"QueuesApart":{"patience_secs":30}}"#);
    // It is not the ask of the command line: that one waits at its own word, so a server that holds only the one is not asked the other.
    assert_ne!(Request::QueuesApart { patience_secs: 30 }.needs_read(), Request::Queues { patience_secs: 30 }.needs_read());
}

#[test]
fn the_news_of_a_start_that_waits_is_made_or_refused_is_read_back_as_said_by_its_key() {
    for what in [
        StartNews::Waits { ahead: 0, working: 6 },
        StartNews::Waits { ahead: 3, working: 0 },
        StartNews::Waits { ahead: u32::MAX, working: u32::MAX },
        StartNews::Made { pane: 41 },
        StartNews::Refused { message: "refused: pane 7 already started 6 agents; raise `orchestration.max_children`".to_string() },
        StartNews::Refused { message: String::new() },
    ] {
        for key in ["bring-back-9", "", "a key with spaces and \u{1f600}"] {
            let reply = Reply::Start { key: key.to_string(), parent: 7, what: what.clone() };
            assert_eq!(reply_read_back(&reply), reply, "{key:?}");
        }
    }
    assert_eq!(
        serde_json::to_string(&Reply::Start { key: "k".to_string(), parent: 9, what: StartNews::Made { pane: 41 } }).unwrap(),
        r#"{"Start":{"key":"k","parent":9,"what":{"Made":{"pane":41}}}}"#
    );
}

#[test]
fn a_peer_that_leaves_out_the_counts_of_a_wait_is_read_and_one_that_says_more_than_is_known_is_read_too() {
    // A server that tells only that a start waits is read: the counts are zero then, which says "none before it" and "no count".
    let bare = br#"{"Start":{"key":"k","parent":9,"what":{"Waits":{}}}}"#;
    let Reply::Start { key, parent, what } = serde_json::from_slice(bare).unwrap() else { panic!("not the news") };
    assert_eq!((key.as_str(), parent, what), ("k", 9, StartNews::Waits { ahead: 0, working: 0 }));
    // A later server that says more of a wait than this build knows is read for what it knows.
    let more = br#"{"Start":{"key":"k","parent":9,"what":{"Waits":{"ahead":2,"working":6,"since":12}},"later":true}}"#;
    let Reply::Start { what, .. } = serde_json::from_slice(more).unwrap() else { panic!("not the news") };
    assert_eq!(what, StartNews::Waits { ahead: 2, working: 6 });
    // The ask is read with its patience and nothing else.
    let ask: Request = serde_json::from_slice(br#"{"QueuesApart":{"patience_secs":45,"later":1}}"#).unwrap();
    assert_eq!(ask, Request::QueuesApart { patience_secs: 45 });
}

#[test]
fn the_word_queued_apart_stands_before_the_one_that_came_after_it_and_is_spelled_as_a_server_that_is_out_says_it() {
    // A server that is out says the word as it is spelled here, so it is not taken from the constant; a new word goes at the end of the list.
    assert_eq!(READS_QUEUED_APART, "queued_apart");
    let words = reads();
    // Mended to the NEW fact: `upgrade` came after it for a server of unix (`READS_UPGRADE`), then `input_if` and `input_once`, so `queued_apart` is last but two, or last but three.
    let after = usize::from(cfg!(unix)) + 2;
    assert_eq!(words[words.len() - 1 - after], "queued_apart");
    assert_eq!(words.iter().filter(|word| word.as_str() == "queued_apart").count(), 1, "each word is said once");
    // What stood last before it stays where it was: a word is put at the end and never moves.
    assert_eq!(words[words.len() - 2 - after], "queued");
    assert_ne!(READS_QUEUED, READS_QUEUED_APART, "a server that holds a start for the command line does not by that hold one for a window");
}

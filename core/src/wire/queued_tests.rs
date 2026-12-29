//! A start that waits for a place in the server (`Request::Queues`, `Reply::Queued`): each is written and read back as it was said, the request waits at the word `queued`, the word stands at the end of
//! the welcome and is spelled as it is here, and a peer that leaves out what has a default is still read. The gate of `Request::Queues` is listed with the others in `gate_tests.rs`.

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
fn the_ask_to_be_held_is_read_back_as_said_and_waits_at_the_word_queued_and_at_no_flag() {
    for patience_secs in [1, 10, 1200, u32::MAX] {
        let request = Request::Queues { patience_secs };
        assert_eq!(request_read_back(&request), request);
        assert_eq!(request.needs_read(), Some(READS_QUEUED), "a server from before it never hears it: it would hang up on a word it cannot read");
        assert!(!request.is_plugin() && !request.needs_manager() && !request.needs_park(), "a word of the welcome and no flag");
    }
    assert_eq!(serde_json::to_string(&Request::Queues { patience_secs: 30 }).unwrap(), r#"{"Queues":{"patience_secs":30}}"#);
}

#[test]
fn the_news_that_a_start_waits_is_read_back_as_said_and_a_peer_that_leaves_out_the_counts_still_reads() {
    for reply in [Reply::Queued { parent: 7, ahead: 0, working: 6 }, Reply::Queued { parent: 7, ahead: 3, working: 0 }, Reply::Queued { parent: u32::MAX, ahead: u32::MAX, working: u32::MAX }] {
        assert_eq!(reply_read_back(&reply), reply);
    }
    // A server that tells no more than the Manager is read: the counts are zero then, which says "none before it" and "no count".
    let bare = br#"{"Queued":{"parent":9}}"#;
    let Reply::Queued { parent, ahead, working } = serde_json::from_slice(bare).unwrap() else { panic!("not the news") };
    assert_eq!((parent, ahead, working), (9, 0, 0));
}

#[test]
fn the_word_queued_stands_before_the_one_that_came_after_it_and_is_spelled_as_a_server_that_is_out_says_it() {
    // A server that is out says the word as it is spelled here, so it is not taken from the constant; a new word goes at the end of the list.
    assert_eq!(READS_QUEUED, "queued");
    let words = reads();
    // Mended to the NEW fact: `queued_apart` came after it (`queued_apart_tests.rs` pins that word on its own) and, for a server of unix, `upgrade` after that (`READS_UPGRADE`), then `input_if`, and `input_once` last.
    let after = usize::from(cfg!(unix)) + 2;
    assert_eq!(words[words.len() - 2 - after], "queued");
    assert_eq!(words.iter().filter(|word| word.as_str() == "queued").count(), 1, "each word is said once");
    // What stood last before it stays where it was: a word is put at the end and never moves.
    assert_eq!(words[words.len() - 3 - after], "events_more");
}

//! The words that say who else is attached (`Request::Away`, `Reply::Attached`; b3716): written and read back as they were said, put on the wire as no more than they are,
//! and read cleanly from a server that says less. The gate of the request is pinned with the others in `gate_tests.rs`.

use super::*;

fn read_reply(bytes: &[u8]) -> Reply {
    let Outgoing::Reply(read) = read_raw(&mut &bytes[..]).unwrap().into_outgoing().unwrap() else { panic!("not a reply") };
    read
}

#[test]
fn away_and_attached_are_read_back_as_they_were_said() {
    for away in [true, false] {
        let request = Request::Away { away };
        let bytes = control(&request);
        let Incoming::Request(read) = read_raw(&mut &bytes[..]).unwrap().into_incoming().unwrap() else { panic!("not a request") };
        assert_eq!(read, request);
    }
    for reply in [
        Reply::Attached { others: 0, away: 0, away_for_ms: None },
        Reply::Attached { others: 3, away: 2, away_for_ms: Some(125_000) },
        Reply::Attached { others: 1, away: 1, away_for_ms: Some(0) },
    ] {
        assert_eq!(read_reply(&control(&reply)), reply);
    }
}

#[test]
fn a_count_says_no_time_where_nobody_is_away_and_a_word_with_fewer_fields_reads_cleanly() {
    let plain = String::from_utf8_lossy(&control(&Reply::Attached { others: 2, away: 0, away_for_ms: None })).into_owned();
    assert!(!plain.contains("away_for_ms"), "no length of time is said where nobody is away: {plain}");
    let bare: Reply = serde_json::from_str(r#"{"Attached":{}}"#).unwrap();
    assert_eq!(bare, Reply::Attached { others: 0, away: 0, away_for_ms: None }, "a count that says nothing is nobody else");
}

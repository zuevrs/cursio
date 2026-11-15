//! The words of a hold that a plugin put on the end of a turn (`Reply::TurnHold`, and `Request::TurnRelease`, the person's `Done anyway`; b1508): written and read
//! back as they were said, and put on the wire as no more than they are.

use super::*;

fn read_reply(bytes: &[u8]) -> Reply {
    let Outgoing::Reply(read) = read_raw(&mut &bytes[..]).unwrap().into_outgoing().unwrap() else { panic!("not a reply") };
    read
}

#[test]
fn a_hold_and_its_release_are_read_back_as_they_were_said() {
    let hold = TurnHold { plugin: "Tests".into(), reason: "the suite is red".into(), ask: true };
    for reply in [Reply::TurnHold { pane: 7, hold: Some(hold.clone()) }, Reply::TurnHold { pane: 7, hold: None }, Reply::TurnHold { pane: 7, hold: Some(TurnHold::default()) }] {
        assert_eq!(read_reply(&control(&reply)), reply);
    }
    let release = Request::TurnRelease { pane: 7 };
    let bytes = control(&release);
    let Incoming::Request(read) = read_raw(&mut &bytes[..]).unwrap().into_incoming().unwrap() else { panic!("not a request") };
    assert_eq!(read, release);
    assert!(!release.is_plugin() && release.needs_read().is_none(), "the window sends it only after the server told it a hold, so the server reads it");
}

#[test]
fn a_hold_says_no_more_than_it_is_and_an_older_payload_that_says_less_reads_cleanly() {
    let plain = String::from_utf8_lossy(&control(&Reply::TurnHold { pane: 7, hold: Some(TurnHold { plugin: "Tests".into(), reason: "red".into(), ask: false }) })).into_owned();
    assert!(!plain.contains("ask"), "a plain hold does not say `ask`: {plain}");
    let gone = String::from_utf8_lossy(&control(&Reply::TurnHold { pane: 7, hold: None })).into_owned();
    assert!(gone.contains(r#"{"TurnHold":{"pane":7}}"#), "a hold that is gone says only the pane: {gone}");
    // The words of a hold that were said with less (no reason, no plugin) read as empty ones, and the pane alone is a hold that is gone.
    let bare: Reply = serde_json::from_str(r#"{"TurnHold":{"pane":7,"hold":{}}}"#).unwrap();
    assert_eq!(bare, Reply::TurnHold { pane: 7, hold: Some(TurnHold::default()) });
    let lifted: Reply = serde_json::from_str(r#"{"TurnHold":{"pane":7}}"#).unwrap();
    assert_eq!(lifted, Reply::TurnHold { pane: 7, hold: None });
}

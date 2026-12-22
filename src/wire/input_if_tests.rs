//! Input that is held to what the agent has said (`Request::SayIf`, `Request::KeysIf`): each is written and read back as it was said, it waits at the word `input_if` of the welcome and at no
//! flag (a server from before it hangs up on it, so a command asks the welcome first), and a peer that leaves out what has a default is still read.

use super::*;

fn request_read_back(request: &Request) -> Request {
    let bytes = control(request);
    let Incoming::Request(read) = read_raw(&mut &bytes[..]).unwrap().into_incoming().unwrap() else { panic!("not a request") };
    read
}

#[test]
fn held_input_is_read_back_as_said_and_waits_at_the_word_input_if_and_at_no_flag() {
    let say = Request::SayIf { pane: 7, text: "use the second".into(), enter: true, said: 41, from: Some(3), force: true };
    let keys = Request::KeysIf { pane: 7, keys: vec!["1".into(), "enter".into()], said: 41, from: None, force: false };
    for request in [say, keys] {
        assert_eq!(request_read_back(&request), request);
        assert_eq!(request.needs_read(), Some(READS_INPUT_IF), "a server from before it never hears it: it would hang up on a word it cannot read");
        assert!(!request.is_plugin() && !request.needs_manager() && !request.needs_park(), "a word of the welcome and no flag");
    }
    // A server that is out says the word as it is spelled here, so it is not taken from the constant; a new word goes at the end of the list.
    assert_eq!(READS_INPUT_IF, "input_if");
    let words = reads();
    assert_eq!(words.last().map(String::as_str), Some("input_if"));
    assert_eq!(words.iter().filter(|word| word.as_str() == "input_if").count(), 1, "each word is said once");
}

#[test]
fn a_peer_that_leaves_out_the_sender_and_the_force_still_reads_and_the_plain_requests_are_as_they_were() {
    let said = r#"{"SayIf":{"pane":7,"text":"hi","enter":false,"said":0}}"#;
    assert_eq!(serde_json::from_str::<Request>(said).unwrap(), Request::SayIf { pane: 7, text: "hi".into(), enter: false, said: 0, from: None, force: false });
    let keys = r#"{"KeysIf":{"pane":7,"keys":["enter"],"said":9}}"#;
    assert_eq!(serde_json::from_str::<Request>(keys).unwrap(), Request::KeysIf { pane: 7, keys: vec!["enter".into()], said: 9, from: None, force: false });
    let written = serde_json::to_string(&Request::SayIf { pane: 7, text: "hi".into(), enter: false, said: 3, from: None, force: false }).unwrap();
    assert_eq!(written, r#"{"SayIf":{"pane":7,"text":"hi","enter":false,"said":3}}"#);
    // The plain requests are as they were: no count to hold to, and no word of the welcome to wait at.
    let plain = Request::Say { pane: 7, text: "hi".into(), enter: false, from: None, when_idle: false, force: false };
    assert_eq!(request_read_back(&plain), plain);
    assert_eq!(plain.needs_read(), None);
}

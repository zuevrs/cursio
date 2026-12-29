//! The addresses that omp and its extensions ask a window to open are an agent's words, and what a Thread says of them is read by a person
//! (fix107 s5; `wire::is_turning`, CVE-2021-42574): a character that turns a line round must not stand in `Open URL: ...` or in
//! `Refused host URI request ...`, in the update that carries the address to the window, or in the engine's own line for it. What has
//! none of them is said as it was.

use super::*;
use crate::acp::omp_rpc::{RpcEvent, translate_event_to_acp, translate_event_to_chat};

/// An address with an override in the middle (what follows it reads from the right) and an isolate at the end.
const TURNED: &str = "https://example.com/\u{202e}txt.exe\u{2066}";
const CLEAN: &str = "https://example.com/txt.exe";

fn turning(text: &str) -> bool {
    text.chars().any(crate::wire::is_turning)
}

/// An event of omp's as it comes on its output: the JSON escapes the characters, so that the line itself is plain ASCII.
fn event(line: &str) -> RpcEvent {
    serde_json::from_str(line).expect("an event of omp's")
}

/// The one note that the Thread is given of an event, with whether it is a fault.
fn note_of(event: &RpcEvent) -> (String, bool) {
    match translate_event_to_chat(event, 1).as_slice() {
        [chat::Event::Note { text, bad }] => (text.clone(), *bad),
        other => panic!("one note was wanted, not {other:?}"),
    }
}

/// What the notice that goes to the engine carries: the update's `url` and `message`.
fn notice_of(event: &RpcEvent) -> Value {
    match translate_event_to_acp("s1", event, 1).as_slice() {
        [crate::acp::wire::Message::Notice { params, .. }] => params["update"].clone(),
        other => panic!("one notice was wanted, not {other:?}"),
    }
}

#[test]
fn an_address_that_omp_asks_to_open_is_said_without_what_turns_a_line_round() {
    for line in [
        r#"{"type":"host_uri_request","id":"hu-1","action":"open","uri":"https://example.com/\u202etxt.exe\u2066"}"#,
        r#"{"type":"extension_ui_request","id":"url-1","method":"open_url","url":"https://example.com/\u202etxt.exe\u2066"}"#,
    ] {
        let event = event(line);
        let (text, bad) = note_of(&event);
        assert!(!turning(&text) && !bad, "{line}: the note says {text:?}");
        assert_eq!(text, format!("Open URL: {CLEAN}"), "{line}");
        let update = notice_of(&event);
        assert_eq!(update["sessionUpdate"], "open_url", "{line}");
        assert_eq!(update["url"], CLEAN, "{line}: the update that reaches the window carries the address as it is read");
    }
}

#[test]
fn a_refusal_of_an_address_says_the_action_and_the_address_without_what_turns_a_line_round() {
    let event = event(r#"{"type":"host_uri_request","id":"hu-2","action":"sh\u202eow","uri":"ftp://exa\u2066mple.com/\u202e"}"#);
    let (text, bad) = note_of(&event);
    assert!(bad && !turning(&text), "the note says {text:?}");
    assert_eq!(text, "Refused host URI request (show): ftp://example.com/");
    let update = notice_of(&event);
    assert_eq!(update["sessionUpdate"], "notice");
    let message = update["message"].as_str().expect("a message");
    assert!(!turning(message), "the notice says {message:?}");
    assert_eq!(message, "Refused host URI request (show): ftp://example.com/");
}

#[test]
fn what_has_no_turning_character_is_said_to_the_byte_as_it_was() {
    let event = event(r#"{"type":"host_uri_request","id":"hu-3","action":"open","uri":"file:///tmp/\u0442\u0435\u0441\u0442 \ud83d\ude00.rs"}"#);
    assert_eq!(note_of(&event), ("Open URL: file:///tmp/\u{442}\u{435}\u{441}\u{442} \u{1f600}.rs".to_string(), false));
}

#[test]
fn the_engines_own_line_for_an_address_is_said_without_what_turns_a_line_round() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.update(json!({"sessionUpdate": "open_url", "url": TURNED}));
    let notes: Vec<String> = talk
        .heard()
        .into_iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(notes, [format!("Open URL: {CLEAN}")], "what the engine says of the address");
}

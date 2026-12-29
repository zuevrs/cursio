//! A line that a program written in JavaScript wrote with half of a letter in a string (`"\ud83d"`) is a message all the same, read with the replacement character where the half
//! was (`lone_halves`). `JSON.stringify` writes one when a text is cut through an emoji (`text.slice(0, n)` over a tool's output, a title cut at a number of characters), `serde_json`
//! refuses it, and a line that is refused is no message at all: the answer to a prompt that held one was never heard and the Thread stayed at work.

use super::*;
use crate::lone_halves::{mended, value_of};
use crate::acp::pi_rpc::PiRpcBridge;
use crate::acp::{omp_rpc, wire};

#[test]
fn a_half_that_has_no_other_beside_it_is_the_replacement_character_and_a_whole_pair_stays_a_letter() {
    // (what the program wrote, what is read of it: none where there is nothing to mend)
    let table: [(&str, Option<&str>); 12] = [
        (r#""\ud83d""#, Some(r#""\ufffd""#)),
        (r#""a\ude00b""#, Some(r#""a\ufffdb""#)),
        (r#""\ud83d\ude00""#, None),
        (r#""\uD83D\uDE00""#, None),
        (r#""\ud83d\ud83d\ude00""#, Some(r#""\ufffd\ud83d\ude00""#)),
        (r#""\ude00\ud83d""#, Some(r#""\ufffd\ufffd""#)),
        (r#""\ud83dx""#, Some(r#""\ufffdx""#)),
        (r#""\ud83d\u0041""#, Some(r#""\ufffd\u0041""#)),
        (r#""\\ud83d""#, None),
        (r#""\\\ud83d""#, Some(r#""\\\ufffd""#)),
        (r#""\uD83D""#, Some(r#""\ufffd""#)),
        (r#"{"plain":"text \u00e9 \n done"}"#, None),
    ];
    for (line, want) in table {
        assert_eq!(mended(line).as_deref(), want, "{line}");
    }
}

#[test]
fn a_line_is_mended_only_after_it_failed_and_what_is_no_json_stays_none() {
    assert_eq!(value_of(r#"{"text":"cut \ud83d"}"#).expect("a message")["text"], "cut \u{fffd}");
    assert_eq!(value_of(r#"{"text":"whole \ud83d\ude00"}"#).expect("a message")["text"], "whole \u{1F600}");
    assert_eq!(value_of(r#"{"text":"two\ud83d\ud83d"}"#).expect("a message")["text"], "two\u{fffd}\u{fffd}");
    assert!(value_of("Debugger attached.").is_none(), "words that are no JSON are no message");
    assert!(value_of(r#"{"text":"cut \ud83d""#).is_none(), "a line that is cut is not made whole");
    assert!(value_of(r#"{"a":"\ud83"}"#).is_none(), "a half that is itself cut is no escape to mend");
    assert!(value_of("").is_none());
}

#[test]
fn an_answer_to_a_prompt_that_holds_half_of_a_letter_is_still_the_answer() {
    let line = r#"{"jsonrpc":"2.0","id":3,"result":{"stopReason":"end_turn","_meta":{"last":"cut \ud83d"}}}"#;
    match wire::parse(line) {
        Some(Message::Response { id, result: Ok(result) }) => {
            assert_eq!(id, json!(3));
            assert_eq!(result["stopReason"], "end_turn");
            assert_eq!(result["_meta"]["last"], "cut \u{fffd}");
        }
        other => panic!("the answer is heard with the half read as the replacement character: {other:?}"),
    }
}

#[test]
fn a_piece_of_the_agents_words_that_ends_in_half_of_an_emoji_is_shown_with_the_replacement_character() {
    let line = r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"done \ud83d"}}}}"#;
    match wire::parse(line) {
        Some(Message::Notice { method, params }) => {
            assert_eq!(method, "session/update");
            assert_eq!(params["update"]["content"]["text"], "done \u{fffd}");
        }
        other => panic!("the chunk is a notice with its words: {other:?}"),
    }
}

#[test]
fn a_frame_of_omp_or_pi_that_holds_half_of_a_letter_is_read_like_any_other() {
    let frame = r#"{"type":"response","id":"c1","command":"prompt","success":false,"error":"cut \ud83d"}"#;
    match omp_rpc::parse_stdout_frame(frame) {
        Some(omp_rpc::RpcStdoutFrame::Response(response)) => assert_eq!(response.error.as_deref(), Some("cut \u{fffd}")),
        other => panic!("omp's answer is read: {other:?}"),
    }
    let mut bridge = PiRpcBridge::new();
    let record = r#"{"type":"message_update","message":{"role":"assistant"},"assistantMessageEvent":{"type":"text_delta","contentIndex":0,"delta":"cut \ud83d"}}"#;
    assert!(bridge.from_pi(record).is_some(), "a record of pi with half of a letter in it is a record, not talk");
}

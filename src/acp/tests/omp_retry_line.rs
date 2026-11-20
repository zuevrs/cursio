//! The notice of omp that the provider made a request fail and that it waits to ask again (`auto_retry_start`), as the bridge words it and as
//! a Thread reads it: the exact chunk of the real wait of 2026-10-23 (omp 18.12.2 behind the local router: `429 Rate limit reached for
//! requests`, 30 s, ten tries), what is read as a notice and what is not, and the words of the line. What the log does with it is in
//! `chat/retry_tests.rs`, and what the window draws is in `chat_ui/window_tests/retry_line.rs`.

use super::*;
use crate::acp::omp_rpc::{RetryNotice, RpcStdoutFrame, parse_stdout_frame, retry_notice, retry_words, translate_event_to_acp, translate_event_to_chat};
use crate::acp::wire::Message;

/// The frame that omp wrote for the first of the ten tries of the real wait.
const FRAME: &str = r#"{"type":"auto_retry_start","attempt":1,"maxAttempts":10,"delayMs":30000,"errorMessage":"429 Rate limit reached for requests\nRate limit reached for requests (type=1302)"}"#;

/// What the bridge made of it, and what the engine hears: the one thought of the Thread that waited two minutes for a word.
const CHUNK: &str = "\n[Retrying (1/10) in 30000ms: 429 Rate limit reached for requests\nRate limit reached for requests (type=1302)]\n";

const REASON: &str = "429 Rate limit reached for requests\nRate limit reached for requests (type=1302)";

fn notice(attempt: u64, of: u64, delay_ms: u64, reason: &str) -> RetryNotice {
    RetryNotice { attempt, of, delay_ms, reason: reason.to_string() }
}

#[test]
fn the_bracketed_text_enters_as_a_thought_in_translate_event_to_acp_and_reaches_a_window_as_one_chunk() {
    let Some(RpcStdoutFrame::Event(event)) = parse_stdout_frame(FRAME) else { panic!("{FRAME}") };
    // The path: `translate_event_to_chat` makes the note, and `translate_event_to_acp` wraps every note of the bridge in brackets as a thought.
    let note = translate_event_to_chat(&event, 1);
    assert_eq!(note, vec![chat::Event::Note { text: format!("Retrying (1/10) in 30000ms: {REASON}"), bad: false }]);
    let sent = translate_event_to_acp("s1", &event, 1);
    let [Message::Notice { method, params }] = sent.as_slice() else { panic!("one update: {sent:?}") };
    assert_eq!(method, "session/update");
    assert_eq!(params["update"]["sessionUpdate"], "agent_thought_chunk");
    assert_eq!(params["update"]["content"]["text"], CHUNK);

    // The engine tells a window that chunk as one thought, whole.
    let mut talk = Talk::new(Options { chat: true, ..options(false) });
    talk.up();
    talk.says(chat::Input::Say { text: "one word".into(), files: vec![] });
    talk.heard();
    talk.update(params["update"].clone());
    let told = talk.heard();
    assert!(told.contains(&chat::Event::Thought { text: CHUNK.into() }), "{told:?}");

    // A window that hears it has the wait to say, and no thought of the agent.
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    assert_eq!(log.retry, Some(notice(1, 10, 30000, REASON)));
    assert!(!log.items.iter().any(|item| matches!(item, chat::Item::Thought(_))), "{:?}", log.items);
}

#[test]
fn the_exact_chunk_and_the_note_of_the_same_frame_are_one_notice() {
    let from_chunk = retry_notice(CHUNK).expect("the chunk is the notice");
    assert_eq!(from_chunk, notice(1, 10, 30000, REASON));
    assert_eq!(retry_words(&format!("Retrying (1/10) in 30000ms: {REASON}")), Some(from_chunk.clone()), "the note reads as the thought does");
    // The brackets and the newlines round it are not part of the notice, and a window may have its chunk with none of them.
    assert_eq!(retry_notice(&format!("[Retrying (1/10) in 30000ms: {REASON}]")), Some(from_chunk.clone()));
    assert_eq!(retry_notice(&format!("\r\n  [Retrying (1/10) in 30000ms: {REASON}]  \n\n")), Some(from_chunk));
}

#[test]
fn a_429_says_the_provider_is_limiting_and_another_reason_says_it_did_not_answer() {
    let line = |reason: &str| notice(1, 10, 30000, reason).line();
    assert_eq!(line(REASON), "The provider is limiting requests. Trying again in 30 s (1 of 10).");
    for limited in ["429", "HTTP 429 Too Many Requests", "rate_limit_error: This request would exceed the rate limit", "Rate limit reached for requests", "usage limit reached"] {
        assert_eq!(line(limited), "The provider is limiting requests. Trying again in 30 s (1 of 10).", "{limited}");
    }
    for failed in ["529 overloaded_error: Overloaded", "500 Internal Server Error", "503 Service Unavailable", "502 Bad Gateway", "Request timed out", "fetch failed", "ECONNRESET", "terminated", ""] {
        assert_eq!(line(failed), "The provider did not answer. Trying again in 30 s (1 of 10).", "{failed:?}");
    }
}

#[test]
fn the_last_try_says_ten_of_ten_and_the_seconds_are_the_delay_rounded() {
    assert_eq!(notice(10, 10, 30000, REASON).line(), "The provider is limiting requests. Trying again in 30 s (10 of 10).");
    assert_eq!(notice(2, 3, 500, "overloaded").line(), "The provider did not answer. Trying again in 1 s (2 of 3).");
    for (delay_ms, said) in [(0, "1 s"), (1, "1 s"), (499, "1 s"), (999, "1 s"), (1499, "1 s"), (1500, "2 s"), (29_499, "29 s"), (29_500, "30 s"), (30_000, "30 s"), (120_000, "120 s")] {
        let line = notice(1, 10, delay_ms, "x").line();
        assert!(line.contains(&format!("in {said} (")), "{delay_ms} ms: {line}");
    }
    // A delay that is far too long to be true still says something, and does not overflow.
    assert!(notice(1, 10, u64::MAX, "x").line().contains("Trying again in 18446744073709552 s"), "{}", notice(1, 10, u64::MAX, "x").line());
}

#[test]
fn a_thought_that_only_speaks_of_a_retry_is_a_thought_and_so_is_one_that_goes_on_after_the_notice() {
    for thought in [
        "I should retry the request. Retrying (1/3) in 5ms: is what the log said.",
        "Retrying (1/3) in 5ms: rate limit",
        "[Retrying soon]",
        "[Retrying (1/3) in 5ms]",
        "[Retrying (one/3) in 5ms: rate limit]",
        "[Retrying (1/3) in soonms: rate limit]",
        "[Retrying (1/3) in -5ms: rate limit]",
        "[Retrying (1/3) in 5 ms: rate limit]",
        "The log said [Retrying (1/3) in 5ms: rate limit] and I waited.",
        "[Retrying (1/3) in 5ms: rate limit] and then it went on.",
        "**Retrying**\n\nThe request failed, so [Retrying (1/3) in 5ms: rate limit]",
        "[Retry #1 succeeded]",
        "\n[Retry #3 failed: overloaded]\n",
        "[foo]\n\n[Retrying (1/3) in 5ms: rate limit]",
        "",
        "[]",
        "[",
    ] {
        assert_eq!(retry_notice(thought), None, "{thought:?} is a thought");
    }
    // A notice of more than a few thousand bytes is not one: it was never so long.
    let long = format!("[Retrying (1/3) in 5ms: {}]", "x".repeat(5000));
    assert_eq!(retry_notice(&long), None);
    assert_eq!(retry_words(&long[1..long.len() - 1]), None);
}

#[test]
fn notices_that_were_kept_as_one_chunk_for_a_window_that_comes_late_are_the_last_of_them() {
    let chunk = "\n[Retrying (1/10) in 30000ms: 429 Rate limit]\n\n[Retrying (2/10) in 30000ms: 429 Rate limit]\n";
    assert_eq!(retry_notice(chunk), Some(notice(2, 10, 30000, "429 Rate limit")));
    // One that is not a notice among them makes it a thought: nothing of what the agent thought is taken away.
    let mixed = "\n[Retrying (1/10) in 30000ms: 429 Rate limit]\n\n[a plan of mine]\n";
    assert_eq!(retry_notice(mixed), None);
}

#[test]
fn the_tooltip_is_the_first_line_of_the_reason_cut_where_it_is_long() {
    assert_eq!(notice(1, 10, 30000, REASON).why().as_deref(), Some("429 Rate limit reached for requests"));
    assert_eq!(notice(1, 10, 30000, "\n  \n  overloaded_error \nsecond line").why().as_deref(), Some("overloaded_error"), "the first line that says something");
    assert_eq!(notice(1, 10, 30000, "").why(), None, "no words, no tooltip");
    assert_eq!(notice(1, 10, 30000, " \n \n").why(), None);
    let long = "e".repeat(300);
    let why = notice(1, 10, 30000, &long).why().expect("a reason");
    assert_eq!(why.chars().count(), 161, "160 characters and an ellipsis: {why}");
    assert!(why.ends_with('\u{2026}'));
    // Characters, not bytes: a cut never falls inside one.
    let wide = "\u{e9}".repeat(200);
    assert_eq!(notice(1, 10, 30000, &wide).why().expect("a reason").chars().count(), 161);
    assert_eq!(notice(1, 10, 30000, &"x".repeat(160)).why().as_deref(), Some("x".repeat(160).as_str()), "a line of exactly 160 is not cut");
}

#[test]
fn the_tooltip_never_ends_inside_a_flag_a_family_an_accent_or_a_key_cap() {
    // The provider's words are cut by the count of letters at the 160th: a cluster that stands over it is kept whole where it fits and left out where it does not.
    crate::testkit::hostile::each_cluster_at_the_cut(160, " and then some", |what, line, kept| {
        let why = notice(1, 10, 30000, line).why().expect("a reason");
        assert_eq!(why, format!("{kept}\u{2026}"), "{what}");
    });
}

#[test]
fn what_omp_says_when_the_retries_end_is_no_notice_and_stays_a_note() {
    for (line, expected) in [
        (r#"{"type":"auto_retry_end","success":true,"attempt":2}"#, "Retry #2 succeeded"),
        (r#"{"type":"auto_retry_end","success":false,"attempt":10,"finalError":"429 Rate limit"}"#, "Retry #10 failed: 429 Rate limit"),
    ] {
        let Some(RpcStdoutFrame::Event(event)) = parse_stdout_frame(line) else { panic!("{line}") };
        let chat = translate_event_to_chat(&event, 1);
        assert!(matches!(&chat[..], [chat::Event::Note { text, .. }] if text == expected), "{chat:?}");
        let [chat::Event::Note { text, .. }] = &chat[..] else { unreachable!() };
        assert_eq!(retry_words(text), None, "{text}");
        assert_eq!(retry_notice(&format!("\n[{text}]\n")), None, "{text}");
    }
}

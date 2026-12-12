//! Devin's reconnect in a Thread. A real Devin whose road to its server was cut after the start sent `_cognition.ai/connection_retry` for each try (`attempt` 1, 2, 3 of `maxAttempts` 5, and again in
//! later rounds), then `_cognition.ai/agent_stopped` with the cause `error`, and answered the prompt with the error `-32010` (`Connection error, send a message to continue retrying`). The Thread said only
//! `Working` for all of it; it now says that the agent reconnects, once for each try, and takes the words back at the agent's next word. No agent runs here: a stand-in sends the notices with those shapes.

use super::dialect_helpers::{ends_turn, thread_of};
use super::*;
use crate::vendors::VendorId;

/// What the agent says of its failure, in the notice of its stop and in the error that answers the prompt.
const LOST: &str = "Connection error, send a message to continue retrying";

/// One try, as the agent says it: where `most` is none the notice has no `maxAttempts`, and where `session` is none it has no `sessionId`.
fn retry(attempt: u64, most: Option<u64>, session: Option<&str>) -> Value {
    let mut params = json!({"attempt": attempt, "isStreamRetry": false});
    if let Some(most) = most {
        params["maxAttempts"] = json!(most);
    }
    if let Some(session) = session {
        params["sessionId"] = json!(session);
    }
    json!({"jsonrpc": "2.0", "method": "_cognition.ai/connection_retry", "params": params})
}

/// A Thread of `vendor` whose first turn is at work, with what it was told so far taken.
fn begun(vendor: VendorId) -> Talk {
    let mut talk = Talk::new(Options { prompt: Some("fix the build".into()), ..thread_of(vendor) });
    talk.up();
    talk.heard();
    talk
}

/// What the live line was told in `told`, in order: the words of each `Working` (none where the engine said nothing of its own).
fn lines(told: &[chat::Event]) -> Vec<Option<String>> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Working { doing, .. } => Some(doing.clone()),
            _ => None,
        })
        .collect()
}

/// The words that the live line was told since it was last looked at (a line that was put back to nothing is left out).
fn words_told(talk: &mut Talk) -> Vec<String> {
    lines(&talk.heard()).into_iter().flatten().collect()
}

/// How the turns that `told` ended, with the words of each end.
fn ends_of(told: &[chat::Event]) -> Vec<(chat::How, String)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Done { how, words, .. } => Some((*how, words.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn each_try_is_said_once_with_which_try_of_how_many() {
    let mut talk = begun(VendorId::Devin);
    talk.hears(retry(1, Some(5), Some("s1")));
    let first = words_told(&mut talk);
    assert!(first.len() == 1 && first[0].contains("attempt 1 of 5"), "{first:?}");
    talk.hears(retry(2, Some(5), Some("s1")));
    let second = words_told(&mut talk);
    assert!(second.len() == 1 && second[0].contains("attempt 2 of 5"), "{second:?}");
    // The same try told again is the same words: the line is not told twice.
    talk.hears(retry(2, Some(5), Some("s1")));
    assert!(words_told(&mut talk).is_empty());
    // The tries of the stream that was cut say the same to a person.
    let mut stream = retry(3, Some(5), Some("s1"));
    stream["params"]["isStreamRetry"] = json!(true);
    talk.hears(stream);
    let third = words_told(&mut talk);
    assert!(third.len() == 1 && third[0].contains("attempt 3 of 5"), "{third:?}");
}

#[test]
fn a_notice_with_no_count_says_that_the_agent_reconnects_and_no_number() {
    for most in [None, Some(0)] {
        let mut talk = begun(VendorId::Devin);
        talk.hears(retry(2, most, Some("s1")));
        let told = words_told(&mut talk);
        assert_eq!(told.len(), 1, "{most:?}: {told:?}");
        assert!(told[0].starts_with("Reconnecting") && !told[0].contains(char::is_numeric), "{most:?}: {:?}", told[0]);
    }
    // A count that makes no sense is no count either.
    let mut talk = begun(VendorId::Devin);
    let mut wrong = retry(2, Some(5), Some("s1"));
    wrong["params"]["maxAttempts"] = json!("five");
    talk.hears(wrong);
    let told = words_told(&mut talk);
    assert!(told.len() == 1 && !told[0].contains(char::is_numeric), "{told:?}");
}

#[test]
fn the_next_word_of_the_agent_puts_the_line_back_to_what_it_said_before() {
    // Before it, the line said nothing of its own.
    let mut talk = begun(VendorId::Devin);
    talk.hears(retry(1, Some(5), Some("s1")));
    talk.hears(retry(2, Some(5), Some("s1")));
    talk.heard();
    talk.update(said("Let me look."));
    let told = talk.heard();
    assert_eq!(lines(&told), [None], "back to nothing, once: {told:?}");
    let working = told.iter().position(|event| matches!(event, chat::Event::Working { .. })).expect("the line was put back");
    let text = told.iter().position(|event| matches!(event, chat::Event::Said { .. })).expect("the agent's word was told");
    assert!(working < text, "the line is back before the word is shown: {told:?}");
    // And it is not put back a second time by the word after it.
    talk.update(said(" More."));
    assert!(lines(&talk.heard()).is_empty());

    // Before it, the line said what the agent did: that is what it goes back to, after more than one try.
    let mut talk = begun(VendorId::Devin);
    talk.update(call("t1", "cargo test", "execute", "in_progress"));
    let before = lines(&talk.heard()).into_iter().last().expect("the engine told what the call is");
    talk.hears(retry(1, Some(5), Some("s1")));
    talk.hears(retry(2, Some(5), Some("s1")));
    talk.heard();
    talk.update(said("It failed."));
    assert_eq!(lines(&talk.heard()), [before], "the line goes back to what it said before the first try");
}

#[test]
fn a_thought_or_a_call_or_the_end_of_the_turn_takes_the_words_away_as_a_word_does() {
    for what in ["thought", "call", "end"] {
        let mut talk = begun(VendorId::Devin);
        talk.hears(retry(1, Some(5), Some("s1")));
        talk.heard();
        match what {
            "thought" => talk.update(json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "Hm."}})),
            "call" => talk.update(call("t1", "cargo test", "execute", "in_progress")),
            _ => ends_turn(&mut talk, "end_turn"),
        }
        let told = lines(&talk.heard());
        assert!(told.iter().flatten().all(|words| !words.starts_with("Reconnecting")), "{what}: the words of the reconnect are not told again: {told:?}");
        if what != "end" {
            assert_eq!(told.first(), Some(&None), "{what}: the line was put back before what the agent did: {told:?}");
        }
    }
}

/// The turn of Devin that began with a message, in which the agent said the tries in `tries`, said that it stopped for an error, and answered the prompt with the error of a lost connection, and the minutes after it.
fn lost_road(tries: &[(u64, Option<u64>)]) -> Vec<chat::Event> {
    let mut talk = begun(VendorId::Devin);
    for (attempt, most) in tries {
        talk.hears(retry(*attempt, *most, Some("s1")));
    }
    let stopped = json!({"cause": "error", "errorMessage": LOST, "stats": {"toolCalls": 0, "filesChanged": 0, "commandsRun": 0}, "sessionId": "s1"});
    talk.hears(json!({"jsonrpc": "2.0", "method": "_cognition.ai/agent_stopped", "params": stopped}));
    let id = last_prompt(&talk);
    let error = json!({"code": -32010, "message": LOST, "data": {"cognition.ai/errorKind": "unavailable", "cognition.ai/retryable": true}});
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": error}));
    for _ in 0..36 {
        talk.later(std::time::Duration::from_secs(5));
        talk.ev(Ev::Tick);
    }
    talk.heard()
}

#[test]
fn the_end_after_the_last_try_is_told_as_it_was_and_the_words_of_the_reconnect_do_not_outlast_it() {
    let tries: Vec<(u64, Option<u64>)> = (1..=5).map(|attempt| (attempt, Some(5))).collect();
    let (without, with) = (lost_road(&[]), lost_road(&tries));
    let ends = ends_of(&with);
    assert!(ends.first().is_some_and(|(how, _)| *how == chat::How::Failed), "the turn failed: {ends:?}");
    assert_eq!(ends, ends_of(&without), "the failure is told as it is told when the agent said nothing of its tries");
    assert!(lines(&with).iter().flatten().any(|words| words.contains("attempt 5 of 5")), "the last try was said: {:?}", lines(&with));
    let over = with.iter().position(|event| matches!(event, chat::Event::Done { .. })).expect("the turn ended");
    assert!(lines(&with[over..]).iter().flatten().all(|words| !words.starts_with("Reconnecting")), "nothing of the reconnect is told after the end: {:?}", &with[over..]);
}

#[test]
fn a_notice_of_a_session_that_is_not_the_open_one_says_nothing() {
    let mut talk = begun(VendorId::Devin);
    talk.hears(retry(1, Some(5), Some("a-helper")));
    talk.hears(retry(2, Some(5), None));
    assert!(lines(&talk.heard()).is_empty(), "no words for another session's tries, nor for tries of no session");
    // The open one is still told.
    talk.hears(retry(3, Some(5), Some("s1")));
    assert_eq!(words_told(&mut talk).len(), 1);
}

#[test]
fn it_says_nothing_where_no_turn_is_open_or_a_stop_is_on_its_way_or_the_agent_is_another() {
    // No turn is open.
    let mut talk = begun(VendorId::Devin);
    ends_turn(&mut talk, "end_turn");
    talk.heard();
    talk.hears(retry(1, Some(5), Some("s1")));
    assert!(lines(&talk.heard()).is_empty(), "a turn that is over has no line to put words in");

    // A Stop is on its way: the line says so, and the tries do not take its place.
    let mut talk = begun(VendorId::Devin);
    talk.says(chat::Input::Cancel);
    talk.heard();
    talk.hears(retry(1, Some(5), Some("s1")));
    assert!(lines(&talk.heard()).is_empty(), "the words of the Stop stand");

    // The agents that do not send this notice are not read for it.
    for vendor in [VendorId::Claude, VendorId::Gemini, VendorId::Grok] {
        let mut talk = begun(vendor);
        talk.hears(retry(1, Some(5), Some("s1")));
        assert!(lines(&talk.heard()).is_empty(), "{vendor:?}");
    }
}

#[test]
fn a_stop_that_came_after_the_words_keeps_its_own_and_the_agents_word_does_not_take_them_back() {
    let mut talk = begun(VendorId::Devin);
    talk.hears(retry(1, Some(5), Some("s1")));
    talk.heard();
    talk.says(chat::Input::Cancel);
    let stopping = words_told(&mut talk);
    assert_eq!(stopping.last().map(String::as_str), Some(chat::CANCELLING), "{stopping:?}");
    talk.update(said("Wait."));
    let later = lines(&talk.heard());
    assert!(later.is_empty(), "the Stop's words are not put back to what the line said before the tries: {later:?}");
}

//! What a failed turn says of itself when the agent's own words are what it failed with (b781, `fix185`'s "Seen, not mended": the footer of a failed
//! turn kept the agent's line break and a mark that turns the line round). An agent's error is its own text: it may break lines, carry tabs, start
//! with U+200F, end with U+202E, hold zero-width characters that nobody sees, or be as long as a log. The footer of the Thread, the line of the
//! terminal's screen and the message that the rail, the card of a pane that needs the person and the tooltip of its chip are given all say ONE plain
//! line (`error_line::plain`), made where the engine takes the failure in.

use super::*;
use crate::acp::omp_rpc::{RpcEvent, translate_event_to_chat};

/// What a provider's adapter may write: a mark that turns the line round at its start and an override before the colon, a break with a carriage
/// return, a tab, a zero-width space inside a word, and a break at the end. (A `\r` that stands alone is taken out at the door, `wire::inert`.)
const BROKEN: &str = "\u{200f}Request failed\u{202e}:\r\n\tthe model is\u{200b} overloaded\n\n";
/// What a person reads of it.
const PLAIN: &str = "Request failed: the model is overloaded";

/// A Thread of an agent that is up, ready and at work on one message; the agent does not send a failed turn again.
fn working() -> Talk {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "go on".into(), files: vec![] });
    talk.heard();
    talk
}

/// The agent fails the request that is at work, with these words.
fn fail(talk: &mut Talk, message: &str) -> Vec<chat::Event> {
    let id = last_id(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": message}}));
    talk.heard()
}

fn dones(told: &[chat::Event]) -> Vec<(chat::How, String)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Done { how, words, .. } => Some((*how, words.clone())),
            _ => None,
        })
        .collect()
}

/// What the pane's status was last given for a failure: the message of the last status that says `Error`.
fn failure_message(talk: &Talk) -> Option<String> {
    talk.told.iter().rev().find(|told| told.state == Some(crate::wire::AgentState::Error)).and_then(|told| told.message.clone())
}

#[test]
fn the_footer_of_a_turn_that_failed_says_the_agent_s_words_as_one_plain_line() {
    let mut talk = working();
    let told = fail(&mut talk, BROKEN);
    assert_eq!(dones(&told), [(chat::How::Failed, format!("it failed: {PLAIN}"))], "the footer of the Thread: {told:?}");
    // The terminal's own screen is one line too: the break of the agent's would have split the line that has the time in it.
    let screen = talk.plain();
    let line = screen.lines().find(|line| line.contains("it failed")).unwrap_or_else(|| panic!("no footer on the screen: {screen}"));
    assert!(line.contains(&format!("it failed: {PLAIN} \u{b7} ")), "the footer line of the screen: {line:?}");
    assert!(!screen.contains('\u{200f}') && !screen.contains('\u{202e}') && !screen.contains('\u{200b}'), "no mark is left on the screen: {screen:?}");
}

#[test]
fn the_message_that_the_rail_and_the_cards_keep_of_a_failed_turn_is_the_same_plain_line() {
    let mut talk = working();
    fail(&mut talk, BROKEN);
    assert_eq!(failure_message(&talk).as_deref(), Some(PLAIN), "what the pane's status is given: {:?}", talk.told);
}

#[test]
fn a_failure_that_says_only_marks_is_what_a_failure_that_says_nothing_is() {
    let mut talk = working();
    let told = fail(&mut talk, "\u{200f}\u{200b}\n\t\u{feff}");
    assert_eq!(dones(&told), [(chat::How::Failed, "it failed: it failed".to_string())], "{told:?}");
    assert_eq!(failure_message(&talk).as_deref(), Some("it failed"));
}

#[test]
fn the_failure_that_omp_s_own_mode_tells_is_one_plain_line_too() {
    let line = json!({"type": "prompt_result", "status": "error", "error": BROKEN}).to_string();
    let event: RpcEvent = serde_json::from_str(&line).expect("an event of omp's");
    let told = translate_event_to_chat(&event, 1);
    assert_eq!(dones(&told), [(chat::How::Failed, PLAIN.to_string())], "{told:?}");
}

#[test]
fn a_failure_with_nothing_to_mend_is_told_as_it_was_written() {
    let mut talk = working();
    let told = fail(&mut talk, "Connection reset by peer (ECONNRESET)");
    assert_eq!(dones(&told), [(chat::How::Failed, "it failed: Connection reset by peer (ECONNRESET)".to_string())]);
    assert_eq!(failure_message(&talk).as_deref(), Some("Connection reset by peer (ECONNRESET)"));
}

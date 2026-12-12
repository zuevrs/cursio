//! The refusal of its service that Antigravity says as its whole answer, and then ends the turn well with. A Thread of the program showed
//! `⚠ FAILED_PRECONDITION (code 400): User location is not supported for the API use.` as a message under a turn that ended green, so the person read the
//! service's own words and nothing said that the turn had failed or what to do. The card of the agent reads the line (`VendorAcpQuirks::failure_in_answer`) and
//! the engine takes the turn for a failure by the same path as Cursor Agent's `Please sign in to continue`; the window then words the cause as it words every
//! refusal of a service (`errors_form`). The line is the one of the picture: what a real `agy` sends on its wire was not seen for this.

use super::antigravity::{ends_with, says, signed_in};
use super::*;
use crate::thread_states::errors_form::{Cause, cause_of, parts_of};
use crate::vendors::{SaidFailure, VendorId};

/// The words of the refusal, without the agent's sign.
const LINE: &str = "FAILED_PRECONDITION (code 400): User location is not supported for the API use.";

/// What the card of Antigravity says of an answer.
fn card(answer: &str) -> Option<SaidFailure> {
    VendorId::Antigravity.spec().acp_quirks.failure_in_answer(answer)
}

#[test]
fn the_line_of_the_picture_is_a_failure_that_is_told_whole_and_without_its_sign() {
    for answer in [
        format!("\u{26a0} {LINE}"),
        format!("\u{26a0}\u{fe0f} {LINE}"),
        format!("  \u{26a0}  {LINE}\n"),
        LINE.to_string(),
    ] {
        assert_eq!(card(&answer), Some(SaidFailure { cause: None, said: LINE.to_string() }), "{answer:?}");
    }
    // The other statuses of a service read the same way: the card names no cause, and the window reads the cause from the words.
    for line in [
        "UNAVAILABLE (code 503): The model is overloaded. Please try again later.",
        "RESOURCE_EXHAUSTED (code 429): You exceeded your current quota.",
        "UNAUTHENTICATED (code 401): Request had invalid authentication credentials.",
    ] {
        assert_eq!(card(&format!("\u{26a0} {line}")).map(|said| said.said), Some(line.to_string()), "{line}");
    }
}

#[test]
fn what_is_not_the_line_whole_is_an_answer() {
    for answer in [
        String::new(),
        "The build passes.".to_string(),
        "Something went wrong (code 400): try again".to_string(),
        // The same words among others, before or after, are the agent's answer.
        format!("I got: {LINE}"),
        format!("{LINE}\n\nI will try again later."),
        format!("\u{26a0} {LINE}\nand a second line"),
        // A status name is capitals and underscores, a code is a 4xx or a 5xx, and there are words after the colon.
        "failed_precondition (code 400): User location is not supported.".to_string(),
        "OK (code 400): User location is not supported.".to_string(),
        "FAILED_PRECONDITION (code 200): User location is not supported.".to_string(),
        "FAILED_PRECONDITION (code 4000): User location is not supported.".to_string(),
        "FAILED_PRECONDITION (code 400): ".to_string(),
        "FAILED_PRECONDITION (code 400)".to_string(),
    ] {
        assert_eq!(card(&answer), None, "{answer:?}");
    }
}

#[test]
fn no_other_card_reads_the_line() {
    for id in VendorId::ALL {
        let said = id.spec().acp_quirks.failure_in_answer(&format!("\u{26a0} {LINE}"));
        assert_eq!(said.is_some(), id == VendorId::Antigravity, "{id:?}");
    }
}

#[test]
fn the_window_reads_the_line_as_a_service_that_does_not_serve_this_place() {
    assert_eq!(cause_of(&parts_of(LINE)), Cause::Region);
}

// ---- through the engine, as a window hears it ----------------------------------------------------------------------------------------------

/// Antigravity's engine, up and ready, that says `answer` to a message and ends the turn well; what the window is told of the end. A turn that fails is not sent again by itself,
/// so that the failure is what a test reads.
fn ends_after(answer: &str) -> (Talk, chat::How, String) {
    let mut talk = signed_in();
    talk.engine.tries_again_by(|| false, None);
    talk.heard();
    says(&mut talk, "say hello");
    talk.update(said(answer));
    ends_with(&mut talk, "end_turn");
    let told = talk.heard();
    let ends: Vec<(chat::How, String)> = told
        .iter()
        .filter_map(|event| match event {
            chat::Event::Done { how, words, .. } => Some((*how, words.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(ends.len(), 1, "the turn had one end: {told:?}");
    let (how, words) = ends[0].clone();
    (talk, how, words)
}

#[test]
fn a_turn_that_antigravity_ends_well_after_the_refusal_of_its_service_is_a_failed_turn() {
    let (talk, how, words) = ends_after(&format!("\u{26a0} {LINE}"));
    assert_eq!(how, chat::How::Failed, "a green end under a refusal is a lie: {words:?}");
    // The turn's own line is `it failed:` and then the failure's words, as it is for every failed turn (`turns.rs`).
    assert_eq!(words, format!("it failed: {LINE}"));
    assert_eq!(talk.told.last().and_then(|rail| rail.state), Some(AgentState::Error));
}

#[test]
fn the_same_words_inside_an_answer_leave_the_turn_done() {
    for answer in [format!("I got: {LINE}"), format!("\u{26a0} {LINE}\n\nI will try again later."), "The build passes.".to_string()] {
        let (talk, how, words) = ends_after(&answer);
        assert_eq!(how, chat::How::Fine, "{answer:?} is an answer: {words:?}");
        assert_eq!(talk.told.last().and_then(|rail| rail.state), Some(AgentState::Done), "{answer:?}");
    }
}

#[test]
fn the_window_tells_the_failed_turn_with_a_way_back_and_keeps_the_service_s_words_behind_more() {
    use crate::thread_states::{Action, plain_error};
    let (_, how, words) = ends_after(&format!("\u{26a0} {LINE}"));
    assert_eq!(how, chat::How::Failed);
    let plain = plain_error(&words);
    assert_eq!(plain.action, Some(Action::TryAgain), "{words:?}");
    assert!(!plain.line.contains("FAILED_PRECONDITION") && !plain.line.contains("code 400"), "the service's code is never the line: {}", plain.line);
    assert!(plain.details.contains(LINE), "what the service said is whole behind more: {plain:?}");
}

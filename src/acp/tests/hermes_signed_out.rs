//! A Hermes Agent that is up and has no provider: its first message is answered with its own line about it, and the prompt then fails as `Internal error (admitted_turn_failed)`, which says nothing of why
//! (a real run of 2026-12-11, an empty home). The Thread reads the line as what it is, a sign-in that was never made, and keeps it behind the card, as it does for dsh with no key. No real Hermes runs: the
//! agent's side is a stand-in that says the start of the line that the real one said (the rest of it was not kept).

use super::helper_card_support::at_work;
use super::*;
use crate::thread_states::{Action, plain_error, words};
use crate::vendors::VendorId;

/// The start of the line that Hermes Agent said as its answer.
const NO_PROVIDER: &str = "\u{26a0}\u{fe0f} Hermes is not connected to any AI provider yet. Run `hermes model` to pick one, type `/login` in chat";

/// What the agent says as its answer.
fn says(talk: &mut Talk, text: &str) {
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}}));
}

/// The prompt fails in the words that the agent used: `Internal error`, with `details`.
fn fails(talk: &mut Talk, details: &str) {
    let id = last_prompt(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "Internal error", "data": {"details": details}}}));
}

/// How the turn ended and in which words, when it ended once.
fn end_of(told: &[chat::Event]) -> (chat::How, String) {
    let mut ends = dones(told);
    assert_eq!(ends.len(), 1, "the turn had one end: {told:?}");
    ends.remove(0)
}

#[test]
fn a_hermes_with_no_provider_ends_its_first_message_as_a_sign_in_with_its_own_line_behind_it() {
    let mut talk = at_work(VendorId::Hermes);
    says(&mut talk, NO_PROVIDER);
    let mut told = talk.heard();
    fails(&mut talk, "admitted_turn_failed");
    told.extend(talk.heard());
    let (how, said) = end_of(&told);
    assert_eq!(how, chat::How::Failed, "{said:?}");
    assert_eq!(said, format!("Hermes Agent is not signed in: {NO_PROVIDER}"), "the cause leads, and the agent's own line is what follows it");
    let screen = talk.plain();
    assert!(screen.contains("Hermes Agent is not signed in:") && !screen.contains("it failed:"), "the terminal's screen says the cause and not a bare failure: {screen}");
    // The line that the agent said stays in the Thread as it said it.
    assert!(told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text.contains("not connected to any AI provider"))), "{told:?}");
    // The same empty home would answer the same, so the message is not sent again.
    assert_eq!(talk.sent_methods().iter().filter(|method| *method == "session/prompt").count(), 1, "{:?}", talk.sent_methods());
    // The window reads the sign-in from those words, and the line is behind the card.
    let plain = plain_error(&said);
    assert_eq!(plain.line, words::NOT_SIGNED_IN, "{plain:?}");
    assert_eq!(plain.action, Some(Action::SignIn), "{plain:?}");
    assert!(plain.details.contains("Hermes is not connected to any AI provider yet"), "{plain:?}");
}

#[test]
fn only_that_failure_after_that_line_is_read_so_and_every_other_pair_stays_a_failure_as_it_was() {
    // The failure that names nothing, after words that are another answer.
    let mut talk = at_work(VendorId::Hermes);
    says(&mut talk, "Here is what I found in the folder.");
    let mut told = talk.heard();
    fails(&mut talk, "admitted_turn_failed");
    told.extend(talk.heard());
    assert_eq!(end_of(&told), (chat::How::Failed, "it failed: Internal error (admitted_turn_failed)".to_string()));
    // The line, and then a failure that says something else.
    let mut talk = at_work(VendorId::Hermes);
    says(&mut talk, NO_PROVIDER);
    let mut told = talk.heard();
    fails(&mut talk, "something_else");
    told.extend(talk.heard());
    assert_eq!(end_of(&told), (chat::How::Failed, "it failed: Internal error (something_else)".to_string()));
    // The line that is only a part of a longer answer is an answer.
    let mut talk = at_work(VendorId::Hermes);
    says(&mut talk, &format!("The error that you would get is: {NO_PROVIDER}"));
    let mut told = talk.heard();
    fails(&mut talk, "admitted_turn_failed");
    told.extend(talk.heard());
    assert_eq!(end_of(&told), (chat::How::Failed, "it failed: Internal error (admitted_turn_failed)".to_string()));
    // The same two said by a program that no card knows are the words of its own.
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "hello".into(), files: vec![] });
    talk.heard();
    says(&mut talk, NO_PROVIDER);
    let mut told = talk.heard();
    fails(&mut talk, "admitted_turn_failed");
    told.extend(talk.heard());
    assert_eq!(end_of(&told), (chat::How::Failed, "it failed: Internal error (admitted_turn_failed)".to_string()));
}

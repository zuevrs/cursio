//! A dsh with no key for its provider, in a home that has none: it comes up at once, and its first message ends with the server's own words about a key that is not there. The Thread reads them as what they are, a
//! sign-in that was never made, and not as a bare failure with Try again; the words keep the name of the variable, so the person is told which one. No real dsh runs: the agent's side is the line that a real run
//! of 2026-12-08 ended with (`dsh --profile acp`, an empty home).

use super::*;
use crate::thread_states::{Action, plain_error, words};

/// What the first message of a signed-out dsh was answered with, as the engine heard it.
const NO_KEY: &str = "Internal error: turn failed: llm-deepseek: no API key for provider route \"deepseek-official\"; store DEEPSEEK_API_KEY through the credentials service (the web Models page writes it), or export DEEPSEEK_API_KEY in the launching environment";

fn dsh() -> Talk {
    let mut talk = Talk::new(Options { command: vec!["dsh".into(), "--profile".into(), "acp".into()], ..chatty() });
    talk.up();
    talk.heard();
    talk
}

#[test]
fn a_dsh_that_has_no_key_for_its_provider_ends_its_first_message_as_a_sign_in_that_names_the_variable() {
    let mut talk = dsh();
    talk.says(chat::Input::Say { text: "hello".into(), files: vec![] });
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": NO_KEY}}));
    let told = talk.heard();
    let ends: Vec<(chat::How, String)> = told
        .iter()
        .filter_map(|event| match event {
            chat::Event::Done { how, words, .. } => Some((*how, words.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(ends.len(), 1, "the turn had one end and was not sent again: {told:?}");
    let (how, said) = &ends[0];
    assert_eq!(*how, chat::How::Failed, "{said:?}");
    assert_eq!(said, &format!("it failed: {NO_KEY}"), "what dsh said reaches the window whole");
    assert_eq!(talk.sent_methods().iter().filter(|method| *method == "session/prompt").count(), 1, "the same empty home would answer the same: {:?}", talk.sent_methods());
    let plain = plain_error(said);
    assert_eq!(plain.line, words::NOT_SIGNED_IN, "a key that is not there is a sign-in that was not made: {plain:?}");
    assert_eq!(plain.action, Some(Action::SignIn), "{plain:?}");
    assert!(plain.details.contains("DEEPSEEK_API_KEY"), "the words behind the line say which variable: {plain:?}");
}

//! A dsh with no key for its provider, in a home that has none: it comes up at once, and its first message ends with the server's own words about a key that is not there. The Thread reads them as what they are, a
//! sign-in that was never made, and not as a bare failure with Try again; the words keep the name of the variable, so the person is told which one. The terminal's screen and the rail say the same (the card of dsh
//! reads its own sentence, `says_signed_out`), and no other agent's few words about a key are read so. No real dsh runs: the agent's side is the line that a real run of 2026-12-08 ended with (`dsh --profile acp`, an
//! empty home).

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
    // Mended to the new fact: the words lead with the cause that the card of dsh reads out of its sentence (`says_signed_out`), as those of every agent whose cause is known do, so that the terminal's screen and the rail say
    // `dsh is not signed in` as the Thread's card does. They were `it failed: ...` before, and the Thread's card read the same sign-in from them.
    assert_eq!(said, &format!("dsh is not signed in: {NO_KEY}"), "what dsh said reaches the window whole, with its cause in front");
    let screen = talk.plain();
    assert!(screen.contains("dsh is not signed in: Internal error: turn failed: llm-deepseek: no API key for provider route"), "the terminal's screen says it: {screen}");
    assert!(!screen.contains("it failed:"), "and not as a bare failure: {screen}");
    assert_eq!(talk.sent_methods().iter().filter(|method| *method == "session/prompt").count(), 1, "the same empty home would answer the same: {:?}", talk.sent_methods());
    let plain = plain_error(said);
    assert_eq!(plain.line, words::NOT_SIGNED_IN, "a key that is not there is a sign-in that was not made: {plain:?}");
    assert_eq!(plain.action, Some(Action::SignIn), "{plain:?}");
    assert!(plain.details.contains("DEEPSEEK_API_KEY"), "the words behind the line say which variable: {plain:?}");
}

#[test]
fn the_same_words_from_an_agent_that_has_no_such_card_stay_a_bare_failure_on_the_screen() {
    // A program that no card knows words a failure so: the sentence is dsh's, and nothing but dsh's card reads it out as a sign-in (the window's table reads the whole sentence of dsh by its own words).
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "hello".into(), files: vec![] });
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": NO_KEY}}));
    let told = talk.heard();
    let ends = dones(&told);
    assert_eq!(ends.len(), 1, "{told:?}");
    assert_eq!(ends[0].1, format!("it failed: {NO_KEY}"), "{told:?}");
    assert!(talk.plain().contains("it failed:"), "{}", talk.plain());
}

#[test]
fn a_bare_no_api_key_is_no_sign_in_in_the_table_but_the_whole_sentences_of_dsh_and_gemini_are() {
    // The few words alone are another problem (a tool that wants a key, an agent that words a different fault so): the line says that the agent stopped with an error, and offers no sign-in.
    for said in ["Error: no API key", "it failed: the search tool has no API key set", "missing API key for the weather tool"] {
        let plain = plain_error(said);
        assert_ne!(plain.line, words::NOT_SIGNED_IN, "{said}: {plain:?}");
        assert_ne!(plain.action, Some(Action::SignIn), "{said}: {plain:?}");
    }
    // The sentences of the agents that say a missing key so, whole (dsh's real one above; Gemini CLI's from its real signed-out run), are the sign-in that was not made.
    for said in [NO_KEY, "Gemini API key is missing or not configured."] {
        let plain = plain_error(said);
        assert_eq!(plain.line, words::NOT_SIGNED_IN, "{said}: {plain:?}");
        assert_eq!(plain.action, Some(Action::SignIn), "{said}: {plain:?}");
    }
    // omp and pi say theirs beside `/login`, which the table reads on its own.
    let omp = plain_error("No API key found for anthropic.\n\nUse /login or set ANTHROPIC_API_KEY.");
    assert_eq!(omp.line, words::NOT_SIGNED_IN, "{omp:?}");
}

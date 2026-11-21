//! A Devin CLI that is signed out refuses `session/new`. The real program was asked on 2026-11-21 (3000.14.30821, no account of anybody's) and answered with the error code `-32000` and a message
//! that begins `Authentication failed:`; when the server it asked for the team's settings answered 404 the whole message was `Authentication failed: Failed to fetch team settings`, and that is
//! the message below (what it says to a person with no credentials at all was not kept, the head only). The engine reads such a refusal by its CODE (`Failure::wants_signing_in`),
//! so the words may change and the Thread does not: it says that Devin is not signed in, offers the one way that `initialize` listed, and shows the program's own words under it. The same
//! refusal, with nobody there to ask, ends the Thread in a line of its own that tells what to do and no bare error. The tests before these that use `Authentication required` (the words of the
//! protocol's own error, `devin_terminals`) are the same path with the words the engine knows best.

use super::*;

/// What `devin acp` answered to `initialize`: protocol 1, `loadSession`, prompts with images and embedded context and no audio, a key of its own,
/// `cognition.ai/untrustedPageContent` with the value `true`, under `_meta` among the capabilities of a prompt, and MCP over http and sse. The record of 2026-11-21 keeps 300 characters of the
/// frame and ends where the session capabilities begin; those (`additionalDirectories`, `close`, `delete` and `list`), the agent's name and title (`affogato` and `Devin Agent`) and the ONE way
/// to sign in (`devin-browser`) are as a real run of 2026-11-18 noted them in words, the frame itself not being kept.
fn devin_initialize() -> Value {
    json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "affogato", "title": "Devin Agent"},
        "agentCapabilities": {
            "loadSession": true,
            "promptCapabilities": {"image": true, "audio": false, "embeddedContext": true, "_meta": {"cognition.ai/untrustedPageContent": true}},
            "mcpCapabilities": {"http": true, "sse": true},
            "sessionCapabilities": {"additionalDirectories": {}, "close": {}, "delete": {}, "list": {}},
        },
        "authMethods": [{"id": "devin-browser", "name": "Log in with browser"}],
    }})
}

/// The refusal of a Devin that could not get the team's settings, as the real program worded it (SEEN: the code and the whole message, with a server that answered 404 to that one call).
fn refused(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": "Authentication failed: Failed to fetch team settings"}})
}

fn devin_command() -> Vec<String> {
    crate::vendors::VendorId::Devin.spec().default_acp_command.expect("a card with a command to start it").split_whitespace().map(str::to_string).collect()
}

#[test]
fn the_refusal_that_the_real_devin_made_is_read_by_its_code_and_the_thread_asks_to_sign_in_with_the_programs_words_under_it() {
    let mut talk = Talk::new(Options { command: devin_command(), ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(devin_initialize());
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Takes { image: true })), "a key of its own among the capabilities of a prompt does not take the images away: {told:?}");
    talk.hears(refused(2));
    assert_eq!(talk.exit, None, "a person is there and Devin offers a way: the Thread asks and does not end");
    let told = talk.heard();
    let (_, what, title, offers) = ask_of(&told);
    assert_eq!((what, title.as_str()), (chat::AskKind::Question, "Devin is not signed in"));
    assert_eq!(offers, ["Log in with browser"]);
    let details = told
        .iter()
        .rev()
        .find_map(|event| match event {
            chat::Event::Ask { details, .. } => Some(details.clone()),
            _ => None,
        })
        .expect("the card has what the program said under its title");
    assert!(
        details.iter().any(|detail| matches!(detail, chat::Detail::Output(words) if words.starts_with("Authentication failed:"))),
        "the program's own words are shown: {details:?}"
    );
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. })), "and no bare error stands beside the card: {told:?}");
}

/// The one line that a Thread with nobody to ask ends in after the refusal.
fn the_line_it_ends_in() -> String {
    let mut talk = Talk::new(Options { command: devin_command(), interactive: false, ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(devin_initialize());
    talk.hears(refused(2));
    assert!(talk.exit.is_some(), "nobody can answer: it ends");
    let told = talk.heard();
    told.iter()
        .find_map(|event| match event {
            chat::Event::Note { text, bad: true } => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the Thread says why it ended: {told:?}"))
}

#[test]
fn the_same_refusal_with_nobody_to_ask_ends_the_thread_in_one_line_that_names_the_way_to_sign_in() {
    let said = the_line_it_ends_in();
    assert!(said.starts_with("no session: Authentication failed:"), "{said}");
    assert!(said.contains("sign in with --auth: devin-browser (Log in with browser)"), "it says the one way that `initialize` listed, in its own name: {said}");
}

// What the window makes of those words is the window's (`chat_states`), which the headless build has not.
#[cfg(feature = "gui")]
#[test]
fn the_window_shows_that_line_with_no_prefix_of_the_engines_and_nothing_of_the_codes_name() {
    let said = the_line_it_ends_in();
    let shown = crate::chat_states::failure_words(&said, None);
    assert!(shown.starts_with("Authentication failed:") && !shown.contains("no session"), "{shown}");
}

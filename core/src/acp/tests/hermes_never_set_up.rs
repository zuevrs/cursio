//! A Hermes Agent that was installed and never set up. Its home has run once and its `config.yaml` has no model section (what `hermes acp` finds before `hermes setup`): `initialize` lists ONE way to sign in,
//! its terminal setup, and `session/new` is refused as a fault of its own, with the code -32603, `Internal error` and the details `storage_unavailable` (SEEN on 0.23.2, three runs of three, after 8 to
//! 10 seconds; its log says that a receipt was refused, so the storage is not at fault and the words mislead). The same home with the model section kept lists TWO ways and starts.
//!
//! The Thread reads the refusal by the three together (`HermesQuirks::start_means_setup`): it asks to set the agent up, with the agent's own words under the card, and runs the setup line at the terminal
//! of the pane. The same words beside another way, at a prompt, for a session that is gone back to, under another code or from another agent are a failure like any other. No Hermes runs: the lines
//! are those that the real program was seen to say.

use super::dialect_helpers::thread_of;
use super::*;
use crate::vendors::VendorId;

/// The terminal way that Hermes lists with no provider set up, as its handshake words it (`vendors/traces/hermes/hermes_read.jsonl`).
fn setup_way() -> Value {
    json!({"id": "hermes-setup", "name": "Configure Hermes provider", "description": "Run `hermes acp --setup` in a terminal", "type": "terminal", "args": ["--setup"]})
}

/// The way that Hermes lists beside it once a provider is configured.
fn credentials_way() -> Value {
    json!({"id": "custom", "name": "custom runtime credentials", "description": "Use the credentials of the provider that is configured"})
}

/// What a program that lists `ways` answers to the `initialize` that was sent last.
fn lists(talk: &Talk, ways: Vec<Value>) -> Value {
    json!({"jsonrpc": "2.0", "id": last_id(talk), "result": {
        "protocolVersion": 1, "agentInfo": {"name": "hermes-agent", "version": "0.23.2"}, "agentCapabilities": {"loadSession": true}, "authMethods": ways,
    }})
}

/// A refusal of the request that was sent last, as Hermes words it: the code, `Internal error` and the details.
fn refusal(id: u64, code: i64, details: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": "Internal error", "data": {"details": details}}})
}

/// A Thread that was started, has heard `initialize` list `ways`, and has asked for its session.
fn asking(options: Options, ways: Vec<Value>) -> Talk {
    let mut talk = Talk::new(options);
    talk.ev(Ev::Start);
    let hello = lists(&talk, ways);
    talk.hears(hello);
    talk.heard();
    talk
}

/// The same, with the request for the session refused as a Hermes with no provider refuses it.
fn refused(options: Options, ways: Vec<Value>) -> Talk {
    let mut talk = asking(options, ways);
    let id = last_id(&talk);
    talk.hears(refusal(id, -32603, "storage_unavailable"));
    talk
}

/// The words of every failure that a window is told.
fn failures(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad: true } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn has_a_card(told: &[chat::Event]) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::Ask { .. }))
}

/// The failure of a start that is said as it is for any agent.
const LIKE_ANY: &str = "no session: Internal error (storage_unavailable)";

#[test]
fn a_hermes_with_no_provider_asks_to_set_it_up_and_does_not_try_again_without_its_tools() {
    // A tool server of the person's own: a start that failed for an unknown reason is asked again without it, which cost this agent another 8 to 10 seconds for nothing.
    let tools = vec![McpServerSpec { name: "files".into(), command: "/usr/local/bin/files-server".into(), args: vec![], env: vec![] }];
    let mut talk = refused(Options { mcp_servers: tools, ..thread_of(VendorId::Hermes) }, vec![setup_way()]);
    let told = talk.heard();
    let (_, what, title, offers) = ask_of(&told);
    assert_eq!((what, title.as_str()), (chat::AskKind::Question, "Hermes Agent is not signed in"));
    assert_eq!(offers, ["Configure Hermes provider"]);
    assert_eq!(talk.exit, None, "a person is there and Hermes offers a way: the Thread asks and does not end");
    assert!(failures(&told).is_empty(), "no bare failure stands beside the card: {told:?}");
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "the session is not asked for again, with or without its tools");
    // What the agent said is what the card shows under its title, as for every agent.
    let details = told
        .iter()
        .find_map(|event| match event {
            chat::Event::Ask { details, .. } => Some(details.clone()),
            _ => None,
        })
        .expect("the card has what the program said under its title");
    assert_eq!(details, [chat::Detail::Output("Internal error (storage_unavailable)".to_string())]);
}

#[test]
fn choosing_its_one_way_runs_the_setup_line_at_the_terminal_of_the_pane_and_never_asks_the_agent_to_authenticate() {
    let mut talk = refused(thread_of(VendorId::Hermes), vec![setup_way()]);
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!(talk.logins, [(vec!["--setup".to_string()], Vec::new())], "{:?}", talk.sent_methods());
    assert_eq!(talk.login_programs, [None], "the program that the Thread was started with is the one that runs its setup");
    assert!(!talk.sent_methods().iter().any(|method| method == "authenticate"), "{:?}", talk.sent_methods());
}

#[test]
fn with_nobody_to_ask_the_thread_ends_in_one_line_that_says_the_setup_line() {
    let mut talk = refused(Options { interactive: false, ..thread_of(VendorId::Hermes) }, vec![setup_way()]);
    assert!(talk.exit.is_some(), "nobody can answer: it ends");
    let told = talk.heard();
    let said = failures(&told).pop().unwrap_or_else(|| panic!("the Thread says why it ended: {told:?}"));
    assert!(said.starts_with("no session: Internal error (storage_unavailable); sign in with --auth: hermes-setup (Configure Hermes provider)"), "{said}");
    assert!(said.ends_with("or by hand: `hermes acp --setup`"), "the line that a person types is the last of it: {said}");
}

#[test]
fn the_same_words_beside_another_way_are_a_failure_of_the_start_like_any_other() {
    // The same home with its model section kept lists two ways, and a refusal that comes then is something else: nothing says that it was never set up.
    let mut talk = refused(thread_of(VendorId::Hermes), vec![credentials_way(), setup_way()]);
    let told = talk.heard();
    assert!(!has_a_card(&told), "{told:?}");
    assert_eq!(failures(&told), [LIKE_ANY], "{told:?}");
    assert_eq!(talk.exit, Some(1));
    // And a way that has the right id and is no terminal one is no setup either.
    let mut talk = refused(thread_of(VendorId::Hermes), vec![json!({"id": "hermes-setup", "name": "Configure Hermes provider"})]);
    let told = talk.heard();
    assert!(!has_a_card(&told), "{told:?}");
    assert_eq!(failures(&told), [LIKE_ANY], "{told:?}");
}

#[test]
fn the_same_words_at_a_prompt_are_a_failure_of_the_turn_and_no_card_of_a_sign_in() {
    // The session was made, so the agent is set up whatever its handshake listed: a turn that fails with these words is a failure of the turn.
    let mut talk = asking(thread_of(VendorId::Hermes), vec![setup_way()]);
    let made = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": made, "result": {"sessionId": "local-1"}}));
    talk.heard();
    talk.says(chat::Input::Say { text: "hello".into(), files: vec![] });
    let prompt = last_prompt(&talk);
    talk.hears(refusal(prompt, -32603, "storage_unavailable"));
    let told = talk.heard();
    assert!(!has_a_card(&told), "{told:?}");
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Failed, words, .. } if words.contains("Internal error (storage_unavailable)"))),
        "the turn ends as failed, in the agent's words: {told:?}"
    );
    assert_eq!(talk.exit, None, "the Thread stays");
}

#[test]
fn another_agent_another_code_other_details_or_a_session_that_is_gone_back_to_are_no_sign_in() {
    // Another agent's card does not read it: a Gemini CLI that listed the same way and said the same words has a failure of its start.
    let mut talk = refused(thread_of(VendorId::Gemini), vec![setup_way()]);
    let told = talk.heard();
    assert!(!has_a_card(&told), "{told:?}");
    assert_eq!(failures(&told), [LIKE_ANY], "{told:?}");
    // Hermes under another code, and with details that only begin like the real ones.
    for (code, details, words) in [
        (-32602, "storage_unavailable", "no session: Internal error (storage_unavailable)"),
        (-32603, "storage_unavailable: no space left", "no session: Internal error (storage_unavailable: no space left)"),
        (-32603, "storage", "no session: Internal error (storage)"),
    ] {
        let mut talk = asking(thread_of(VendorId::Hermes), vec![setup_way()]);
        let id = last_id(&talk);
        talk.hears(refusal(id, code, details));
        let told = talk.heard();
        assert!(!has_a_card(&told), "{code} {details}: {told:?}");
        assert_eq!(failures(&told), [words], "{code} {details}: {told:?}");
    }
    // A session that is gone back to was set up when it began: the words are the failure of going back to it.
    let resume = Options { resume: Some("local-0123456789abcdef".into()), ..thread_of(VendorId::Hermes) };
    let mut talk = asking(resume, vec![setup_way()]);
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"]);
    let id = last_id(&talk);
    talk.hears(refusal(id, -32603, "storage_unavailable"));
    let told = talk.heard();
    assert!(!has_a_card(&told), "{told:?}");
    assert_eq!(failures(&told), [LIKE_ANY], "{told:?}");
}

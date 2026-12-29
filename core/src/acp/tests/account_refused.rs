//! Google's refusal of a personal account on Gemini CLI, as 0.73.0 said it to a real start: `session/new` and `authenticate oauth-personal` are both answered with `-32000`, the code of
//! "authentication is required", and with Google's own words (`This client is no longer supported for Gemini Code Assist for individuals ...`). The person is signed in: the browser said so, and
//! the terminal sign-in works. So a card that asks them to sign in again is no help (it sent them round the same way three times since the 6th), and neither is giving up the tools or asking again:
//! the Thread ends once, with Google's words as they were said and with what still works.

use super::*;

/// What the program said to a real start (Gemini CLI 0.73.0): Google's two sentences, under the code of a want of sign-in.
const WIRE: &str = "This client is no longer supported for Gemini Code Assist for individuals. To continue using Gemini, please migrate to the Antigravity suite of products: https://antigravity.google\nIf you are using a Google Cloud or Enterprise account, ensure the GOOGLE_CLOUD_PROJECT or GOOGLE_CLOUD_PROJECT_ID environment variable is set";

/// What Gemini CLI answers to `initialize`: the four ways that it lists, none of them a command to run at a terminal.
fn hello() -> Value {
    json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "gemini-cli", "title": "Gemini CLI", "version": "0.73.0"},
        "agentCapabilities": {"loadSession": true},
        "authMethods": [
            {"id": "oauth-personal", "name": "Log in with Google"},
            {"id": "gemini-api-key", "name": "Use Gemini API key"},
            {"id": "vertex-ai", "name": "Vertex AI"},
            {"id": "gateway", "name": "AI API Gateway"},
        ],
    }})
}

/// The refusal, as the answer to the request `id`.
fn refused(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": WIRE}})
}

/// What the Thread was told as a failure, the words of each.
fn failures(told: &[chat::Event]) -> Vec<String> {
    notes(told).into_iter().filter(|(_, bad)| *bad).map(|(text, _)| text).collect()
}

/// Whether the Thread was asked to show a card that asks the person to sign in.
fn asks_to_sign_in(told: &[chat::Event]) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::Ask { .. }))
}

/// What a Thread of Gemini CLI says after the refusal: the engine's `no session: ` as for any request for a session that is answered with an error, then Google's sentence as Google's, and under it what still works.
fn said_by_the_thread() -> String {
    let ways = crate::firstrun::refused_ways(crate::vendors::VendorId::Gemini.spec()).expect("Gemini CLI has words for what still works");
    let google = WIRE.split_whitespace().collect::<Vec<_>>().join(" ");
    format!("no session: Google says: \u{201c}{google}\u{201d}\n{ways}")
}

#[test]
fn googles_refusal_of_a_personal_account_is_no_want_of_a_sign_in_whatever_code_it_comes_under() {
    let failure = |code: i64, message: &str, data: Option<Value>| Failure { code, message: message.to_string(), data };
    // Under the code that says a sign-in is wanted, in the message or in its details, and with the line breaks and spaces that a screen puts in it: the sign-in is not what is missing.
    let refusals = [
        failure(-32000, WIRE, None),
        failure(-32000, "Authentication required", Some(json!({"details": WIRE}))),
        failure(-32603, &format!("authenticate: {WIRE}"), None),
        failure(-32000, &WIRE.replace(' ', "  ").replace('\n', "\r\n"), None),
    ];
    for refusal in &refusals {
        assert!(refusal.refuses_the_account(), "{refusal:?}");
        assert!(!refusal.wants_signing_in(), "{refusal:?}");
    }
    // What does want a sign-in still does, under the same code and in words.
    for wants in [failure(-32000, "Authentication required", None), failure(-32000, "API key is missing", None), failure(-32603, "401 Unauthorized", None), failure(-32603, "please authenticate", None)] {
        assert!(!wants.refuses_the_account(), "{wants:?}");
        assert!(wants.wants_signing_in(), "{wants:?}");
    }
    // Another agent's refusal of an account is not Google's.
    assert!(!failure(-32603, "This account is not allowed to use this model", None).refuses_the_account());
}

#[test]
fn a_start_that_google_refuses_ends_once_with_googles_words_and_asks_nobody_to_sign_in() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(hello());
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    talk.hears(refused(2));
    let told = talk.heard();
    // No card: the person is signed in, and the ways below it would meet the same words. Nothing was run at a terminal and nothing was sent again.
    assert!(!asks_to_sign_in(&told), "{told:?}");
    assert!(talk.logins.is_empty());
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "not asked for again");
    // The Thread ends, and says it once: Google's sentence whole, with its address, and then what still works.
    assert_eq!(talk.exit, Some(1));
    assert_eq!(failures(&told), [said_by_the_thread()], "{told:?}");
    assert!(failures(&told)[0].contains("https://antigravity.google"));
    assert!(talk.told.iter().any(|told| told.message.as_deref() == Some(said_by_the_thread().as_str())), "the state of the Thread has the words: {:?}", talk.told);
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Error));
    // The screen of a Terminal form says it too, and no way of signing in is offered on it.
    let screen = talk.plain();
    assert!(screen.contains("Google says:") && screen.contains("Antigravity"), "{screen}");
    assert!(!screen.contains("--auth"), "{screen}");
}

#[test]
fn the_tools_are_not_given_up_for_googles_refusal_which_they_did_not_cause() {
    // A person's own tool server beside the window's: a failure that is not about a sign-in is asked for again without the one that was named, or without the door, and the words
    // of Google name neither. The refusal is read before both ways.
    let options = Options {
        tools: crate::config::ChatTools::Panes,
        mcp_servers: vec![cursio_server(&["mcp"]), McpServerSpec { name: "docs".into(), command: "/opt/docs/docs-mcp".into(), args: Vec::new(), env: Vec::new() }],
        ..chatty()
    };
    let mut talk = Talk::new(options);
    talk.ev(Ev::Start);
    talk.hears(hello());
    talk.hears(refused(2));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "the same words would come back after the same wait, with the person's server given up for nothing");
    let told = talk.heard();
    assert_eq!(failures(&told), [said_by_the_thread()], "{told:?}");
    assert!(!notes(&told).iter().any(|(text, _)| text.contains("left out") || text.contains("could not reach")), "{told:?}");
    assert_eq!(talk.exit, Some(1));
}

#[test]
fn a_sign_in_at_the_terminal_that_ends_in_the_refusal_is_the_end_and_not_another_card() {
    // The agent really wanted a sign-in first, and the person did it at the terminal: that part works, as it does for every agent. What comes after is Google's refusal of the account.
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(pi_hello(1));
    talk.hears(wants_signing_in(2));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!(talk.logins.len(), 1);
    talk.ev(Ev::LoginDone(Ok(())));
    // The agent is begun again, finds the account signed in, and is refused.
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "initialize"]);
    talk.hears(pi_hello(last_id(&talk)));
    assert_eq!(talk.sent.last().unwrap()["method"], "session/new");
    talk.hears(refused(last_id(&talk)));
    let told = talk.heard();
    assert!(!asks_to_sign_in(&told), "the sign-in was done once and is not asked for again: {told:?}");
    assert_eq!(talk.logins.len(), 1, "the way is not run a second time");
    assert_eq!(talk.exit, Some(1));
    let said = failures(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert!(said[0].starts_with("no session: Google says: \u{201c}This client is no longer supported for Gemini Code Assist for individuals."), "{}", said[0]);
}

#[test]
fn a_way_that_the_agent_signs_in_by_and_that_google_refuses_is_the_end_too() {
    let wants = json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32000, "message": "Authentication required"}});
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(hello());
    talk.hears(wants);
    let (ask, _, title, offers) = ask_of(&talk.heard());
    assert_eq!(title, "Gemini CLI is not signed in");
    // The person picks the key, and the agent answers `authenticate` with Google's words: another way from the same list would meet them again.
    let key = offers.iter().position(|offer| offer == "Use Gemini API key").unwrap_or_else(|| panic!("the key is one of the ways: {offers:?}"));
    talk.says(chat::Input::Answer { ask, choice: Some(key) });
    let sent = talk.sent.last().unwrap();
    assert_eq!((&sent["method"], &sent["params"]["methodId"]), (&json!("authenticate"), &json!("gemini-api-key")));
    talk.hears(refused(last_id(&talk)));
    let told = talk.heard();
    assert!(!asks_to_sign_in(&told), "{told:?}");
    assert_eq!(talk.exit, Some(1));
    assert_eq!(failures(&told), [said_by_the_thread()], "{told:?}");
    let begun = talk.sent_methods().iter().filter(|method| *method == "session/new").count();
    assert_eq!(begun, 1, "no session was asked for again: {:?}", talk.sent_methods());
}

#[test]
fn a_thread_that_goes_back_to_a_session_and_is_refused_ends_with_the_same_words_and_stays_for_its_ways_out() {
    let mut talk = Talk::new(Options { resume: Some("s1".into()), ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(hello());
    let asked: Vec<String> = talk.sent_methods().into_iter().filter(|method| method.starts_with("session/")).collect();
    assert_eq!(asked.len(), 1, "{asked:?}");
    talk.hears(refused(last_id(&talk)));
    let told = talk.heard();
    assert!(!asks_to_sign_in(&told), "{told:?}");
    assert_eq!(failures(&told), [said_by_the_thread()], "{told:?}");
    // The window is told that the program is over, and keeps the words for the card of a Thread that did not open.
    assert!(told.iter().any(|event| matches!(event, chat::Event::Over)), "{told:?}");
    assert!(!talk.sent_methods().contains(&"authenticate".to_string()));
}

#[test]
fn the_words_of_the_thread_are_the_words_of_the_agents_page_when_google_says_the_same_sentence() {
    // Settings and the card of a sign-in tell Google's refusal as `firstrun::refused_words` has it, so a Thread that ends in the same sentence says exactly that: no place words it twice.
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(hello());
    let said = crate::vendors::gemini::INDIVIDUALS_REFUSED_SAYS;
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32000, "message": said}}));
    let told = talk.heard();
    let page = crate::firstrun::refused_words(crate::vendors::VendorId::Gemini.spec()).join("\n");
    assert_eq!(failures(&told), [format!("no session: {page}")], "{told:?}");
}

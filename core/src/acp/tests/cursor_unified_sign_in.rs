//! The Thread of Cursor Agent when the program behind that name is the unified Grok CLI and is not signed in (`vendors::cursor::kind`). The program was asked over ACP with no sign-in: it answers
//! `initialize` with the ways it has and refuses `session/new` with `Authentication required`, and what it asks for is the sign-in of Grok (`login`), not Cursor's. The Thread shows its card of
//! the sign-in; `Sign in` on the way whose page ends in a code runs the program's own `login` at the terminal of the pane (the same line as before for the program: `cursor-agent login`), a
//! key of the person's own is the agent's, and the way of Cursor's own program is the agent's as it was.
//!
//! The agent is a stand-in that says the lines (`hears`), and a sign-in that runs at the terminal is only asked for (`Out::Login`) and answered (`Ev::LoginDone`): no real program, login or
//! browser is started. The ids of the ways that the real 2.0.9 lists were not read (it is not on a computer that runs it here): the ids are those of Grok 1.0.89's real `initialize`
//! (`grok_real_wire.rs`), which the unified program carries on, and what 2.0.9 says is owed to a real sign-in.

use super::dialect_helpers::thread_of;
use super::*;
use crate::vendors::VendorId;

/// The ways that the unified program lists, in its order: the key of the person's own and the page that ends in a code.
const WAYS: &[(&str, &str)] = &[("xai.api_key", "xai.api_key"), ("grok.com", "Grok")];

/// What a program that lists `ways` answers to the `initialize` that was sent last.
fn lists(talk: &Talk, ways: &[(&str, &str)]) -> Value {
    let methods: Vec<Value> = ways.iter().map(|(id, name)| json!({"id": id, "name": name})).collect();
    json!({"jsonrpc": "2.0", "id": last_id(talk), "result": {"protocolVersion": 1, "agentCapabilities": {}, "authMethods": methods}})
}

/// A Thread of Cursor Agent whose program is signed out: it listed `ways` and `session/new` was refused with `Authentication required`.
fn signed_out(ways: &[(&str, &str)]) -> Talk {
    let mut talk = Talk::new(thread_of(VendorId::Cursor));
    talk.ev(Ev::Start);
    let hello = lists(&talk, ways);
    talk.hears(hello);
    let session = last_id(&talk);
    talk.hears(wants_signing_in(session));
    talk
}

/// The way at `way` is chosen on the card, and what the window was told for it is given back.
fn picks(talk: &mut Talk, way: usize) -> Vec<chat::Event> {
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(way) });
    talk.heard()
}

fn line_of(program: &Option<String>, args: &[String]) -> String {
    program.iter().map(String::as_str).chain(args.iter().map(String::as_str)).collect::<Vec<_>>().join(" ")
}

#[test]
fn a_cursor_agent_that_wants_the_sign_in_of_grok_shows_one_card_with_the_ways_it_offered() {
    let mut talk = signed_out(WAYS);
    let told = talk.heard();
    let (_, what, title, offers) = ask_of(&told);
    assert_eq!(what, chat::AskKind::Question);
    assert_eq!(title, "Cursor Agent is not signed in", "the agent that the person knows it by, not the program's own name");
    assert_eq!(offers, ["xai.api_key", "Grok"], "in the order the program lists them, by the names it gives");
    // The card says which of its ways goes to the terminal, in step with the offers: the page that ends in a code, and not the key.
    assert_eq!(ways_said(&told), [chat::WAY_AUTHENTICATE, chat::WAY_AT_TERMINAL]);
    // The program is asked nothing more until a way is chosen, and the Thread is not over.
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    assert_eq!(talk.exit, None);
    assert_eq!(talk.sent[0]["params"]["clientInfo"]["name"], "cursio", "it names itself truthfully to the program");
}

/// What a card of the sign-in says of each way (`Shape::ways`).
fn ways_said(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .find_map(|event| match event {
            chat::Event::Ask { shape, .. } => Some(shape.ways.clone()),
            _ => None,
        })
        .expect("the card of the sign-in was told")
}

#[test]
fn sign_in_on_the_page_that_ends_in_a_code_types_the_programs_own_login_at_the_terminal_and_never_asks_it_to_authenticate() {
    let mut talk = signed_out(WAYS);
    let told = picks(&mut talk, 1);
    assert_eq!(talk.logins.len(), 1, "{:?}", talk.logins);
    assert_eq!(line_of(&talk.login_programs[0], &talk.logins[0].0), "cursor-agent login", "the card's one line, the program that the Thread was started with");
    assert!(talk.logins[0].1.is_empty(), "it adds no variable");
    assert!(!talk.sent_methods().iter().any(|method| method == "authenticate"), "{:?}", talk.sent_methods());
    // The window shows the pane's screen for it and says that the agent is not the one that signs in.
    assert!(told.iter().any(|event| matches!(event, chat::Event::Login { on: true })), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::SignInByAgent { on: true, .. })), "{told:?}");
    assert!(talk.plain().contains("Signing in at the terminal of this pane"), "{}", talk.plain());
}

#[test]
fn the_login_is_run_by_the_program_that_the_person_set_up_and_not_by_a_name_that_an_agent_said() {
    // The Thread was started by the person's own path to the program: it is the file that is run for `login`.
    let mut options = thread_of(VendorId::Cursor);
    options.command = ["/Users/me/.local/bin/cursor-agent", "acp"].iter().map(|word| word.to_string()).collect();
    let mut talk = Talk::new(options);
    talk.ev(Ev::Start);
    let hello = lists(&talk, WAYS);
    talk.hears(hello);
    let session = last_id(&talk);
    talk.hears(wants_signing_in(session));
    picks(&mut talk, 1);
    assert_eq!(line_of(&talk.login_programs[0], &talk.logins[0].0), "/Users/me/.local/bin/cursor-agent login");
    // A way whose id is a path or a command is no route to anything: the program that is run is the card's, whatever a way says.
    let mut talk = signed_out(&[("grok.com/../../bin/sh -c x", "Grok")]);
    let told = picks(&mut talk, 0);
    assert!(talk.logins.is_empty(), "{:?}", talk.logins);
    assert!(told.iter().any(|event| matches!(event, chat::Event::SignInByAgent { on: true, .. })), "{told:?}");
}

#[test]
fn the_key_of_the_persons_own_is_the_agents_and_is_sent_as_the_program_listed_it() {
    let mut talk = signed_out(WAYS);
    let told = picks(&mut talk, 0);
    let sent = talk.sent.last().unwrap();
    assert_eq!((sent["method"].as_str(), &sent["params"]), (Some("authenticate"), &json!({"methodId": "xai.api_key"})));
    assert!(talk.logins.is_empty(), "a key has no page: {:?}", talk.logins);
    // The Thread says that the agent signs in and offers the terminal as the way out, where the program's own `login` can be run.
    assert!(told.iter().any(|event| matches!(event, chat::Event::SignInByAgent { on: true, escape: true })), "{told:?}");
    talk.says(chat::Input::SignInAtTerminal);
    assert_eq!(line_of(&talk.login_programs[0], &talk.logins[0].0), "cursor-agent login");
}

#[test]
fn the_way_of_cursors_own_program_stays_the_agents_as_it_was() {
    let mut talk = signed_out(&[("cursor_login", "Cursor Login")]);
    let told = picks(&mut talk, 0);
    let sent = talk.sent.last().unwrap();
    assert_eq!((sent["method"].as_str(), &sent["params"]["methodId"]), (Some("authenticate"), &json!("cursor_login")));
    assert!(talk.logins.is_empty(), "{:?}", talk.logins);
    assert!(told.iter().any(|event| matches!(event, chat::Event::SignInByAgent { on: true, .. })), "{told:?}");
    // And the card of that program says nothing of the terminal, as before.
    let mut talk = signed_out(&[("cursor_login", "Cursor Login")]);
    assert!(ways_said(&talk.heard()).is_empty());
}

#[test]
fn a_login_that_ends_well_begins_the_program_again_and_the_thread_goes_on_with_its_session() {
    let mut talk = signed_out(WAYS);
    picks(&mut talk, 1);
    talk.ev(Ev::LoginDone(Ok(())));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Login { on: false })), "{told:?}");
    assert_eq!(talk.sent_methods().last().map(String::as_str), Some("initialize"), "the program reads what the sign-in left, so it is greeted again");
    assert!(talk.plain().contains("signed in: Cursor Agent"), "{}", talk.plain());
    // Signed in, it takes the session this time.
    let hello = lists(&talk, WAYS);
    talk.hears(hello);
    assert_eq!(talk.sent_methods().last().map(String::as_str), Some("session/new"));
    let session = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": session, "result": {"sessionId": "ses_unified_1"}}));
    assert_eq!(talk.exit, None);
    assert!(!talk.plain().contains("signing in failed"), "{}", talk.plain());
}

#[test]
fn a_login_that_fails_asks_again_with_the_reason_and_is_never_a_dead_end() {
    let missing = std::io::Error::from(std::io::ErrorKind::NotFound);
    for failed in [how_it_ended(Some(1), None), cli::cannot_run("cursor-agent", &missing)] {
        let mut talk = signed_out(WAYS);
        picks(&mut talk, 1);
        talk.ev(Ev::LoginDone(Err(failed.clone())));
        let told = talk.heard();
        // The card is asked again, over the reason, and the Thread is not over: `Sign in` is there to press again.
        assert!(told.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "{failed}: {told:?}");
        assert!(talk.plain().contains(&format!("signing in failed: {failed}")), "{failed}: {}", talk.plain());
        assert_eq!((talk.exit, talk.restarts), (None, 0), "{failed}");
        // Pressing it again runs the line again.
        let (ask, ..) = ask_of(&told);
        talk.says(chat::Input::Answer { ask, choice: Some(1) });
        assert_eq!(talk.logins.len(), 2, "{failed}");
    }
}

#[test]
fn a_program_that_wants_the_sign_in_and_lists_no_way_ends_in_words_that_say_what_to_do_and_a_card_that_can_be_tried_again() {
    let mut talk = Talk::new(thread_of(VendorId::Cursor));
    talk.ev(Ev::Start);
    let hello = lists(&talk, &[]);
    talk.hears(hello);
    let session = last_id(&talk);
    talk.hears(wants_signing_in(session));
    // There is no way to offer, so the Thread ends with the words of why, and the window's card for a Thread that did not open carries the buttons (`chat_states`).
    assert!(talk.exit.is_some(), "the start ended");
    let screen = talk.plain();
    assert!(screen.contains("Authentication required") && screen.contains("start it by hand"), "{screen}");
    assert!(talk.logins.is_empty());
}

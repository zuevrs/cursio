//! Where `Sign in` of a Thread goes when the page that the agent opens ends in a code to paste. A Thread has no place for a code, so a card whose route is the terminal
//! (`SignInRoute::AtTerminal`: Grok, Antigravity, Gemini CLI, Devin) runs its own `sign_in` line at the terminal of the pane for the way that it names, where the code goes in, and never
//! asks the agent to `authenticate` for it; every other way of those cards (a key of the person's own, which has no page) and every other agent keeps `authenticate`, and while it waits the
//! Thread offers the same line as a way out (`Input::SignInAtTerminal`). A line that ends by itself brings the Thread back at exit 0; a line that is the agent's own first screen does not
//! end when the person is signed in, so leaving it begins the agent again and the card comes back if they are still signed out.
//!
//! The agents are the lines of a stand-in (`hears`), and a sign-in that is run at the terminal is only asked for (`Out::Login`) and answered (`Ev::LoginDone`): no real agent, login or
//! browser is started. What the real programs show there is owed to a real sign-in.

use super::dialect_helpers::thread_of;
use super::*;
use crate::vendors::VendorId;

/// What an agent that lists `ways` (each an id and a name, with no `type`: the agent drives it) answers to the `initialize` that was sent last.
fn lists(talk: &Talk, ways: &[(&str, &str)]) -> Value {
    let methods: Vec<Value> = ways.iter().map(|(id, name)| json!({"id": id, "name": name})).collect();
    json!({"jsonrpc": "2.0", "id": last_id(talk), "result": {"protocolVersion": 1, "agentCapabilities": {}, "authMethods": methods}})
}

/// A Thread whose agent is signed out: it listed `ways`, and `session/new` was refused with `Authentication required`. The card of the sign-in was told.
fn signed_out(options: Options, ways: &[(&str, &str)]) -> Talk {
    let mut talk = Talk::new(options);
    talk.ev(Ev::Start);
    let hello = lists(&talk, ways);
    talk.hears(hello);
    let session = last_id(&talk);
    talk.hears(wants_signing_in(session));
    talk
}

/// The way at `way` in the card's list is chosen, and what the window was told for it is given back.
fn picks(talk: &mut Talk, way: usize) -> Vec<chat::Event> {
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(way) });
    talk.heard()
}

/// The first way of the card is chosen, and what the window was told for it is given back.
fn picks_the_first_way(talk: &mut Talk) -> Vec<chat::Event> {
    picks(talk, 0)
}

/// What the card of the sign-in said of each way (`Shape::ways`), in step with its offers: empty where no way goes to the terminal.
fn ways_said(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .find_map(|event| match event {
            chat::Event::Ask { shape, .. } => Some(shape.ways.clone()),
            _ => None,
        })
        .expect("the card of the sign-in was told")
}

/// The words of a program and its arguments, as a line.
fn line_of(program: &Option<String>, args: &[String]) -> String {
    program.iter().map(String::as_str).chain(args.iter().map(String::as_str)).collect::<Vec<_>>().join(" ")
}

/// A card whose route is the terminal, with the ways that its real handshake lists (`page` is the one whose page ends in a code, and the others are keys or ways with no page that
/// was seen to), and whether its line is the agent's own first screen.
struct AtTerminal {
    card: VendorId,
    ways: &'static [(&'static str, &'static str)],
    page: usize,
    line: &'static str,
    first_screen: bool,
}

const AT_TERMINAL: [AtTerminal; 4] = [
    // The real `initialize` of Grok 1.0.89 (`grok_real_wire.rs`): the key first, then the page.
    AtTerminal { card: VendorId::Grok, ways: &[("xai.api_key", "xai.api_key"), ("grok.com", "Grok")], page: 1, line: "grok login", first_screen: false },
    AtTerminal { card: VendorId::Devin, ways: &[("devin-browser", "Log in with browser")], page: 0, line: "devin auth login", first_screen: false },
    // The real `initialize` of `agy` 1.5.11 (`antigravity.rs`).
    AtTerminal {
        card: VendorId::Antigravity,
        ways: &[
            ("oauth-personal", "Log in with Google"),
            ("oauth-business", "Log in with Gemini Enterprise"),
            ("gemini-api-key", "gemini-api-key"),
            ("agent-platform", "Gemini Enterprise Agent Platform"),
        ],
        page: 0,
        line: "agy",
        first_screen: true,
    },
    // The real `initialize` of Gemini CLI 0.68.0 (`gemini_dialect.rs`).
    AtTerminal {
        card: VendorId::Gemini,
        ways: &[("oauth-personal", "Log in with Google"), ("gemini-api-key", "Gemini API key"), ("vertex-ai", "Vertex AI"), ("gateway", "AI API Gateway")],
        page: 0,
        line: "gemini",
        first_screen: true,
    },
];

/// A card whose route is the agent's own, with the way it lists, for the tests that say that nothing changed for it.
const IN_THREAD: [(VendorId, &str, &str); 2] = [(VendorId::Codex, "chat-gpt", "Log in with ChatGPT"), (VendorId::Droid, "device-pairing", "Login")];

#[test]
fn a_card_that_signs_in_at_the_terminal_runs_its_own_line_there_and_never_asks_the_agent_to_authenticate() {
    for at in &AT_TERMINAL {
        let name = at.card.spec().display_name;
        let mut talk = signed_out(thread_of(at.card), at.ways);
        let told = picks(&mut talk, at.page);
        assert!(!talk.sent_methods().iter().any(|method| method == "authenticate"), "{name}: {:?}", talk.sent_methods());
        // The program that the Thread was started with is the program that is run (`own_program`'s rule), with what the card's line adds to it: never one that an agent names.
        assert_eq!(talk.logins.len(), 1, "{name}");
        assert_eq!(line_of(&talk.login_programs[0], &talk.logins[0].0), at.line, "{name}: the card's one line");
        assert!(talk.logins[0].1.is_empty(), "{name}: it adds no variable");
        // The window shows the pane's screen for it, and says that the agent is not the one that signs in.
        assert!(told.iter().any(|event| matches!(event, chat::Event::Login { on: true })), "{name}: {told:?}");
        assert!(!told.iter().any(|event| matches!(event, chat::Event::SignInByAgent { on: true, .. })), "{name}: {told:?}");
        // What to do there stands on the screen, over what the program prints: a first screen is left, a command ends.
        let screen = talk.plain();
        // Mended to the new fact: `grok login` of 1.0.106 is a device flow (a real run of 2026-12-08), so Grok's line says to confirm the code that is printed; the others' still say to paste one.
        let words = if at.card == VendorId::Grok {
            "Signing in at the terminal of this pane: open the page it shows and confirm the code it prints"
        } else {
            "Signing in at the terminal of this pane: paste the code from the browser if it asks"
        };
        assert!(screen.contains(words), "{name}: {screen}");
        assert_eq!(screen.contains("then quit it to come back"), at.first_screen, "{name}: {screen}");
    }
}

#[test]
fn the_line_that_the_thread_runs_is_the_one_that_welcome_types_and_settings_shows() {
    for at in &AT_TERMINAL {
        let card = at.card.spec();
        let mut talk = signed_out(thread_of(at.card), at.ways);
        picks(&mut talk, at.page);
        let run = line_of(&talk.login_programs[0], &talk.logins[0].0);
        assert_eq!(run, card.sign_in, "{}: the Thread runs the card's `sign_in`", card.display_name);
        assert_eq!(crate::firstrun::sign_in_line(crate::welcome::Agent::from(at.card)), card.sign_in, "{}: Welcome types it", card.display_name);
        let settings = crate::firstrun::settings_sign_in_words(card).expect("Settings says what Sign in does");
        assert!(settings.contains(&format!("({})", card.sign_in)), "{}: Settings shows it: {settings}", card.display_name);
    }
}

#[test]
fn a_line_that_ends_by_itself_brings_the_agent_back_at_exit_0_and_asks_again_with_the_reason_at_any_other() {
    for at in AT_TERMINAL.iter().filter(|at| !at.first_screen) {
        let name = at.card.spec().display_name;
        // The code is typed at the stand-in, which exits 0: the agent is begun again, and it is told that the sign-in is over.
        let mut talk = signed_out(thread_of(at.card), at.ways);
        picks(&mut talk, at.page);
        talk.ev(Ev::LoginDone(Ok(())));
        let told = talk.heard();
        assert!(told.iter().any(|event| matches!(event, chat::Event::Login { on: false })), "{name}: {told:?}");
        assert_eq!(talk.sent_methods().last().map(String::as_str), Some("initialize"), "{name}: the agent is begun again, for it reads what the sign-in left");
        assert_eq!(talk.restarts, 0, "{name}");
        assert!(talk.plain().contains(&format!("signed in: {name}")), "{name}: {}", talk.plain());
        // Exit 1: the card is asked again, and the reason stands over it.
        let mut talk = signed_out(thread_of(at.card), at.ways);
        picks(&mut talk, at.page);
        talk.ev(Ev::LoginDone(Err(how_it_ended(Some(1), None))));
        let told = talk.heard();
        assert!(told.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "{name}: the card comes back: {told:?}");
        assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text.starts_with("signing in failed: it ended with exit code 1"))), "{name}: {told:?}");
        assert!(talk.plain().contains("signing in failed: it ended with exit code 1"), "{name}: {}", talk.plain());
        assert_eq!((talk.exit, talk.restarts), (None, 0), "{name}");
    }
}

#[test]
fn a_first_screen_is_left_by_quitting_it_and_the_agent_is_begun_again_whatever_status_it_ended_with() {
    for at in AT_TERMINAL.iter().filter(|at| at.first_screen) {
        let name = at.card.spec().display_name;
        // The loop began the agent again after a status 0 (`Ev::LoginDone(Ok)`): the engine only greets it, and does not take the person for signed in.
        let mut talk = signed_out(thread_of(at.card), at.ways);
        picks(&mut talk, at.page);
        talk.ev(Ev::LoginDone(Ok(())));
        assert_eq!(talk.sent_methods().last().map(String::as_str), Some("initialize"), "{name}");
        assert!(talk.plain().contains(&format!("back from {name}: connecting again")), "{name}: {}", talk.plain());
        assert!(!talk.plain().contains("signing in failed") && !talk.plain().contains("signed in:"), "{name}: {}", talk.plain());
        // And the session is asked for: the agent that is still signed out says so, and the card comes back (it is not told that the person is signed in).
        let hello = lists(&talk, at.ways);
        talk.hears(hello);
        assert_eq!(talk.sent_methods().last().map(String::as_str), Some("session/new"), "{name}");
        talk.heard();
        let session = last_id(&talk);
        talk.hears(wants_signing_in(session));
        let told = talk.heard();
        assert!(told.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "{name}: the card comes back: {told:?}");
        assert_eq!((talk.exit, talk.restarts), (None, 0), "{name}");

        // Any status that ends it is a way to leave it, not `signed in` and not a failure: a quit key that it answers with 130, Ctrl-C, a signal. The loop did not begin the agent
        // again for these, so the engine asks for it (`Out::Restart`).
        for ended in [how_it_ended(Some(130), None), how_it_ended(Some(1), None), how_it_ended(None, Some(2))] {
            let mut talk = signed_out(thread_of(at.card), at.ways);
            picks(&mut talk, at.page);
            talk.ev(Ev::LoginDone(Err(ended.clone())));
            assert_eq!(talk.restarts, 1, "{name}: {ended}: the agent is asked to begin again");
            assert!(!talk.plain().contains("signing in failed"), "{name}: {ended}: {}", talk.plain());
            assert_eq!(talk.exit, None, "{name}: {ended}");
            talk.ev(Ev::Restarted(Ok(None)));
            assert_eq!(talk.sent_methods().last().map(String::as_str), Some("initialize"), "{name}: {ended}");
        }

        // A program that could not be run, and a sign-in that was given up on for want of the person, are failures as ever: the card comes back with the reason.
        let missing = std::io::Error::from(std::io::ErrorKind::NotFound);
        for failed in [cli::cannot_run(at.line, &missing), no_sign_of_it(Duration::from_secs(900))] {
            let mut talk = signed_out(thread_of(at.card), at.ways);
            picks(&mut talk, at.page);
            talk.ev(Ev::LoginDone(Err(failed.clone())));
            assert_eq!(talk.restarts, 0, "{name}: {failed}");
            assert!(talk.plain().contains(&format!("signing in failed: {failed}")), "{name}: {}", talk.plain());
            assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Ask { .. })), "{name}: {failed}");
        }
    }
}

#[test]
fn a_first_screen_that_is_left_with_the_agent_still_signed_out_says_so_over_the_card_that_comes_back() {
    for at in AT_TERMINAL.iter().filter(|at| at.first_screen) {
        let name = at.card.spec().display_name;
        let words = format!("{name} is still not signed in after you came back from its own screen");
        let said_in = |told: &[chat::Event]| told.iter().position(|event| matches!(event, chat::Event::Note { text, bad: true } if *text == words));
        // The first card, before anybody went to the screen, is as it was: nothing is said of a return.
        let mut talk = signed_out(thread_of(at.card), at.ways);
        let first = talk.heard();
        assert!(said_in(&first).is_none() && first.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "{name}: {first:?}");
        // The person quits the screen and the agent still wants signing in: the card comes back under the words that say why it is the same card.
        let (ask, ..) = ask_of(&first);
        talk.says(chat::Input::Answer { ask, choice: Some(at.page) });
        talk.ev(Ev::LoginDone(Ok(())));
        let hello = lists(&talk, at.ways);
        talk.hears(hello);
        talk.heard();
        let session = last_id(&talk);
        talk.hears(wants_signing_in(session));
        let told = talk.heard();
        let (said, card) = (said_in(&told), told.iter().position(|event| matches!(event, chat::Event::Ask { .. })));
        assert!(said.is_some() && card.is_some() && said < card, "{name}: {told:?}");
        assert!(talk.plain().contains(&words), "{name}: {}", talk.plain());
        assert_eq!((talk.exit, talk.restarts), (None, 0), "{name}");

        // An agent that is signed in when the person is back says nothing of it, and what was kept does not wait for a later card.
        let mut talk = signed_out(thread_of(at.card), at.ways);
        picks(&mut talk, at.page);
        talk.ev(Ev::LoginDone(Ok(())));
        let hello = lists(&talk, at.ways);
        talk.hears(hello);
        let session = last_id(&talk);
        talk.hears(json!({"jsonrpc": "2.0", "id": session, "result": {"sessionId": "s1"}}));
        let told = talk.heard();
        assert!(said_in(&told).is_none(), "{name}: {told:?}");
        assert!(!talk.plain().contains("still not signed in"), "{name}: {}", talk.plain());
    }
}

#[test]
fn an_agent_that_signs_itself_in_is_sent_authenticate_as_it_was_and_the_thread_is_told_with_the_way_out() {
    for (card, id, name) in IN_THREAD {
        let shown = card.spec().display_name;
        let mut talk = signed_out(thread_of(card), &[(id, name)]);
        let told = picks_the_first_way(&mut talk);
        let sent = talk.sent.last().unwrap().clone();
        assert_eq!((sent["method"].as_str(), &sent["params"]["methodId"]), (Some("authenticate"), &json!(id)), "{shown}");
        assert!(talk.logins.is_empty(), "{shown}: nothing is run at the terminal");
        // The card has a line for a page that asks for a code, so the Thread offers it.
        assert!(told.iter().any(|event| matches!(event, chat::Event::SignInByAgent { on: true, escape: true })), "{shown}: {told:?}");
        // It goes on as it did: the agent says it is signed in, and the session is asked for; the Thread is told that the agent is done.
        talk.hears(json!({"jsonrpc": "2.0", "id": sent["id"].clone(), "result": {}}));
        assert_eq!(talk.sent.last().unwrap()["method"], "session/new", "{shown}");
        let told = talk.heard();
        assert!(told.iter().any(|event| matches!(event, chat::Event::SignInByAgent { on: false, .. })), "{shown}: {told:?}");
    }
}

#[test]
fn an_agent_with_no_card_has_no_way_out_and_is_told_so() {
    // A program that no card names: nothing says what line it signs in by at a terminal.
    let mut talk = signed_out(chatty(), &[("oauth", "Sign in with Google")]);
    let told = picks_the_first_way(&mut talk);
    assert_eq!(talk.sent.last().unwrap()["method"], "authenticate");
    assert!(told.iter().any(|event| matches!(event, chat::Event::SignInByAgent { on: true, escape: false })), "{told:?}");
    let before = talk.sent_methods();
    talk.says(chat::Input::SignInAtTerminal);
    assert!(talk.logins.is_empty() && talk.sent_methods() == before, "the press is ignored: {:?}", talk.logins);
}

/// The pill that says that an agent signs itself in has the way out of the wait itself (`wait_ladder::Wait::SigningIn`): its `Stop waiting` is the stop of a start (`Input::Cancel`), which the engine takes for
/// one while it waits in the sign-in. The wait for a page that nobody goes through ends at the press and not a quarter of an hour on, in the person's words, with the Thread over for the card with its ways on.
#[test]
fn a_stop_while_the_agent_signs_itself_in_ends_the_start_in_the_persons_words_and_leaves_the_thread_over() {
    let mut talk = signed_out(thread_of(VendorId::Codex), &[("chat-gpt", "Log in with ChatGPT")]);
    talk.engine.watches_waits();
    picks_the_first_way(&mut talk);
    assert_eq!(talk.sent.last().unwrap()["method"], "authenticate");
    talk.later(crate::wait_ladder::WAYS_AT);
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, None, "the agent's own sign-in is waited for far longer than the door's second");
    talk.says(chat::Input::Cancel);
    assert_eq!(talk.exit, Some(1), "the start is given up at the press");
    let said: Vec<&str> = talk.chat.iter().filter_map(|event| if let chat::Event::Note { text, bad: true } = event { Some(text.as_str()) } else { None }).collect();
    assert!(said.iter().any(|words| words.ends_with("you stopped it")), "the Thread says that it was the person's doing: {said:?}");
    assert!(talk.chat.iter().any(|event| matches!(event, chat::Event::Over)), "{:?}", talk.chat);
}

#[test]
fn the_way_out_gives_up_the_agents_attempt_and_takes_the_terminal_route_of_its_card() {
    let mut talk = signed_out(thread_of(VendorId::Codex), &[("chat-gpt", "Log in with ChatGPT")]);
    picks_the_first_way(&mut talk);
    let authenticate = last_id(&talk);
    assert_eq!(talk.sent.last().unwrap()["method"], "authenticate");
    assert!(talk.logins.is_empty());
    talk.says(chat::Input::SignInAtTerminal);
    let told = talk.heard();
    // The Thread is told that the agent does not sign in any more, and then that the pane's screen is the person's.
    let off = told.iter().position(|event| matches!(event, chat::Event::SignInByAgent { on: false, .. }));
    let login = told.iter().position(|event| matches!(event, chat::Event::Login { on: true }));
    assert!(off.is_some() && login.is_some() && off < login, "{told:?}");
    // Codex was started as `npx ... codex-acp`, so the program is the one that its card names, with the words after it: `codex login`, the person's own program and never an agent's.
    assert_eq!(talk.logins.len(), 1);
    assert_eq!(line_of(&talk.login_programs[0], &talk.logins[0].0), "codex login");
    // What the agent says to the request that was left is not heard from now on: the session is not asked for on the strength of it.
    let before = talk.sent_methods();
    talk.hears(json!({"jsonrpc": "2.0", "id": authenticate, "result": {}}));
    assert_eq!(talk.sent_methods(), before);
    // A second press while the line runs does nothing.
    talk.says(chat::Input::SignInAtTerminal);
    assert_eq!(talk.logins.len(), 1);
    // `codex login` ends by itself: at exit 0 the agent is begun again, as for a sign-in that began at the terminal.
    talk.ev(Ev::LoginDone(Ok(())));
    assert_eq!(talk.sent_methods().last().map(String::as_str), Some("initialize"));
    assert_eq!(talk.restarts, 0);
}

#[test]
fn a_line_that_fails_after_the_way_out_begins_the_agent_again_and_the_card_comes_back_when_it_wants_signing_in() {
    let missing = std::io::Error::from(std::io::ErrorKind::NotFound);
    // It ended badly, or it could not be run at all: the same, for the attempt of the agent that was given up still waits in it, and a second `Sign in` would be a second request to an agent that is busy
    // with the first.
    for failed in [how_it_ended(Some(1), None), cli::cannot_run("codex", &missing)] {
        let mut talk = signed_out(thread_of(VendorId::Codex), &[("chat-gpt", "Log in with ChatGPT")]);
        picks_the_first_way(&mut talk);
        talk.says(chat::Input::SignInAtTerminal);
        talk.heard();
        talk.ev(Ev::LoginDone(Err(failed.clone())));
        let told = talk.heard();
        assert!(talk.plain().contains(&format!("signing in failed: {failed}")), "{failed}: {}", talk.plain());
        assert_eq!((talk.restarts, talk.exit), (1, None), "{failed}: the agent is asked to begin again");
        assert!(!told.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "{failed}: the card waits for the new agent: {told:?}");
        // The agent that is begun again is greeted, and when it wants signing in the card is asked again, as the first time.
        talk.ev(Ev::Restarted(Ok(None)));
        assert_eq!(talk.sent_methods().last().map(String::as_str), Some("initialize"), "{failed}");
        let hello = lists(&talk, &[("chat-gpt", "Log in with ChatGPT")]);
        talk.hears(hello);
        let session = last_id(&talk);
        talk.hears(wants_signing_in(session));
        assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Ask { .. })), "{failed}: the card comes back");
    }
    // A line that a card's own route ran (no attempt of the agent was given up) asks the card again at once, as it did.
    let mut talk = signed_out(thread_of(VendorId::Grok), &[("grok.com", "Grok")]);
    picks_the_first_way(&mut talk);
    talk.ev(Ev::LoginDone(Err(how_it_ended(Some(1), None))));
    assert_eq!(talk.restarts, 0);
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Ask { .. })));
}

#[test]
fn the_way_out_of_an_agent_that_has_a_first_screen_says_that_it_is_quit_to_come_back() {
    let mut talk = signed_out(thread_of(VendorId::Droid), &[("device-pairing", "Login")]);
    picks_the_first_way(&mut talk);
    talk.says(chat::Input::SignInAtTerminal);
    assert_eq!(line_of(&talk.login_programs[0], &talk.logins[0].0), "droid");
    assert!(talk.plain().contains("then quit it to come back"), "{}", talk.plain());
    // Leaving it is not `signed in`: the agent is begun again.
    talk.ev(Ev::LoginDone(Err(how_it_ended(None, Some(2)))));
    assert_eq!(talk.restarts, 1);
}

#[test]
fn the_way_out_is_ignored_where_no_attempt_stands_and_where_nobody_is_at_a_terminal() {
    // No sign-in goes on: the press does nothing.
    let mut talk = Talk::new(thread_of(VendorId::Codex));
    talk.up();
    let before = talk.sent_methods();
    talk.says(chat::Input::SignInAtTerminal);
    assert!(talk.logins.is_empty() && talk.sent_methods() == before);
    // Not at a terminal: the engine cannot lend one, so the agent signs itself in as it did and the Thread is told that there is no way out.
    let quiet = Options { auth: Some("chat-gpt".into()), interactive: false, chat: false, ..thread_of(VendorId::Codex) };
    let mut talk = Talk::new(quiet);
    talk.ev(Ev::Start);
    let hello = lists(&talk, &[("chat-gpt", "Log in with ChatGPT")]);
    talk.hears(hello);
    assert_eq!(talk.sent.last().unwrap()["method"], "authenticate");
    talk.says(chat::Input::SignInAtTerminal);
    assert!(talk.logins.is_empty());
}

#[test]
fn where_nobody_is_at_a_terminal_a_card_that_signs_in_at_the_terminal_is_as_it_was() {
    let grok = || Options { interactive: false, chat: false, ..thread_of(VendorId::Grok) };
    // Asked for with `--auth`: the agent signs itself in, as it did.
    let mut talk = Talk::new(Options { auth: Some("grok.com".into()), ..grok() });
    talk.ev(Ev::Start);
    let hello = lists(&talk, &[("grok.com", "Grok")]);
    talk.hears(hello);
    let sent = talk.sent.last().unwrap();
    assert_eq!((sent["method"].as_str(), &sent["params"]["methodId"]), (Some("authenticate"), &json!("grok.com")));
    assert!(talk.logins.is_empty());
    // Not asked for: it is the end, and it is said how to sign in, as it was.
    let mut talk = Talk::new(grok());
    talk.ev(Ev::Start);
    let hello = lists(&talk, &[("grok.com", "Grok")]);
    talk.hears(hello);
    let session = last_id(&talk);
    talk.hears(wants_signing_in(session));
    assert_eq!(talk.exit, Some(1));
    assert!(talk.plain().contains("--auth: grok.com (Grok)"), "{}", talk.plain());
    assert!(talk.logins.is_empty() && !talk.sent_methods().iter().any(|method| method == "authenticate"), "{:?}", talk.sent_methods());
}

#[test]
fn the_ways_of_those_cards_that_have_no_page_stay_with_the_agent_and_are_sent_authenticate() {
    // The key of the person's own (`xai.api_key`, `gemini-api-key`), Vertex AI and the gateway, the Google Cloud project and the enterprise sign-in: a way that the card does not name is
    // asked of the agent as it was, and nothing is run at the terminal. The real Gemini CLI answered `authenticate` of its key with `{}` and went on in the Thread (`gemini_dialect.rs`).
    for at in &AT_TERMINAL {
        let name = at.card.spec().display_name;
        for (way, (id, _)) in at.ways.iter().enumerate().filter(|(way, _)| *way != at.page) {
            let mut talk = signed_out(thread_of(at.card), at.ways);
            let told = picks(&mut talk, way);
            let sent = talk.sent.last().unwrap().clone();
            assert_eq!((sent["method"].as_str(), &sent["params"]), (Some("authenticate"), &json!({"methodId": id})), "{name}: {id}");
            assert!(talk.logins.is_empty(), "{name}: {id}: nothing is run at the terminal for it: {:?}", talk.logins);
            // The Thread is told that the agent signs in, with the way out, as for any agent that does; and it goes on when the agent says that it is signed in.
            assert!(told.iter().any(|event| matches!(event, chat::Event::SignInByAgent { on: true, escape: true })), "{name}: {id}: {told:?}");
            assert!(!told.iter().any(|event| matches!(event, chat::Event::Login { on: true })), "{name}: {id}: {told:?}");
            talk.hears(json!({"jsonrpc": "2.0", "id": sent["id"].clone(), "result": {}}));
            assert_eq!(talk.sent.last().unwrap()["method"], "session/new", "{name}: {id}");
        }
    }
}

#[test]
fn the_card_of_a_sign_in_says_which_of_its_ways_go_to_the_terminal_and_the_card_of_any_other_agent_says_nothing() {
    for at in &AT_TERMINAL {
        let name = at.card.spec().display_name;
        let mut talk = signed_out(thread_of(at.card), at.ways);
        let expected: Vec<&str> = (0..at.ways.len()).map(|way| if way == at.page { chat::WAY_AT_TERMINAL } else { chat::WAY_AUTHENTICATE }).collect();
        assert_eq!(ways_said(&talk.heard()), expected, "{name}: one word for each way, in step with the offers");
    }
    // An agent whose card sends none to the terminal says nothing of its ways, so its card is what it was; and neither does one that no card knows.
    for (card, id, name) in IN_THREAD {
        let mut talk = signed_out(thread_of(card), &[(id, name)]);
        assert!(ways_said(&talk.heard()).is_empty(), "{}", card.spec().display_name);
    }
    let mut talk = signed_out(chatty(), &[("oauth", "Sign in with Google")]);
    assert!(ways_said(&talk.heard()).is_empty());
}

#[test]
fn a_way_that_is_asked_for_by_its_id_goes_as_its_card_says() {
    // `--auth` names a way. Gemini's card names `oauth-personal` for the terminal and no other, so that one is the card's line and the key is `authenticate`, as before.
    let gemini = AT_TERMINAL.iter().find(|at| at.card == VendorId::Gemini).expect("a row for Gemini CLI");
    let mut talk = Talk::new(Options { auth: Some("oauth-personal".into()), ..thread_of(VendorId::Gemini) });
    talk.ev(Ev::Start);
    let hello = lists(&talk, gemini.ways);
    talk.hears(hello);
    assert!(!talk.sent_methods().iter().any(|method| method == "authenticate"), "{:?}", talk.sent_methods());
    assert_eq!(line_of(&talk.login_programs[0], &talk.logins[0].0), "gemini");
    let mut talk = Talk::new(Options { auth: Some("gemini-api-key".into()), ..thread_of(VendorId::Gemini) });
    talk.ev(Ev::Start);
    let hello = lists(&talk, gemini.ways);
    talk.hears(hello);
    let sent = talk.sent.last().unwrap();
    assert_eq!((sent["method"].as_str(), &sent["params"]["methodId"]), (Some("authenticate"), &json!("gemini-api-key")));
    assert!(talk.logins.is_empty());
}

#[test]
fn switching_profiles_before_leaving_the_browser_never_lends_the_terminal() {
    let mut talk = signed_out(thread_of(VendorId::Codex), &[("browser", "Browser")]);
    let scratch = crate::testkit::scratch::Scratch::new("auth-escape-selection");
    let base = scratch.create();
    talk.engine.watch_account(base.to_path_buf(), crate::sessions::Product::Codex, None);
    picks_the_first_way(&mut talk);
    let late = last_id(&talk);
    crate::accounts::add_in(&base, crate::sessions::Product::Codex, "studio", 0).unwrap();
    crate::accounts::use_profile_in(&base, crate::sessions::Product::Codex, "studio", 0).unwrap();
    let before = talk.sent.len();
    talk.says(chat::Input::SignInAtTerminal);
    assert!(talk.logins.is_empty());
    assert_eq!(talk.exit, Some(1));
    talk.hears(json!({"jsonrpc": "2.0", "id": late, "result": {}}));
    assert_eq!(talk.sent.len(), before);
}

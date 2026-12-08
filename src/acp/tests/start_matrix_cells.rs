//! What a Thread is told when the start of each agent goes wrong, one test for each way it can go wrong and each over every agent that has a card with a start
//! line (the line is read from the card, so it is the one that the Thread would run): the words say what happened and where the way on is (a sign-in to press, or
//! what to do by hand), the end is told once, nothing is started a second time behind the first, no word of the system's number is shown, and the screen is never
//! left blank. The clock is `Talk::later`; nothing waits and no program is run.

use super::*;
use crate::vendors::VendorId;

const AGENTS: [VendorId; 7] = [VendorId::Omp, VendorId::Claude, VendorId::Codex, VendorId::Cursor, VendorId::OpenCode, VendorId::Dsh, VendorId::Pi];

/// What every agent that has no note of its own is told of a start that gave up, whatever the clock says.
const QUESTION: &str = "the agent did not answer when Cursio started it: does it speak the Agent Client Protocol?";

fn name_of(id: VendorId) -> &'static str {
    id.spec().display_name
}

fn options_of(id: VendorId, resume: Option<&str>) -> Options {
    let line = id.spec().default_acp_command.expect("a card with a start line");
    Options { command: line.split_whitespace().map(str::to_string).collect(), name: Some(name_of(id).to_string()), resume: resume.map(str::to_string), ..chatty() }
}

fn talk_of(id: VendorId, resume: Option<&str>) -> Talk {
    Talk::new(options_of(id, resume))
}

/// The answer of an agent to `initialize`, with the ways to sign in that it offers.
fn initialized(id: u64, ways: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {"protocolVersion": 1, "agentInfo": {"name": "stand-in"}, "agentCapabilities": {"loadSession": true}, "authMethods": ways}})
}

fn refused(id: u64, code: i64, message: &str, data: Option<Value>) -> Value {
    let mut error = json!({"code": code, "message": message});
    if let Some(data) = data {
        error["data"] = data;
    }
    json!({"jsonrpc": "2.0", "id": id, "error": error})
}

/// The red notes of the Thread, in the order they came.
fn red(told: &[chat::Event]) -> Vec<String> {
    told.iter().filter_map(|event| if let chat::Event::Note { text, bad: true } = event { Some(text.clone()) } else { None }).collect()
}

/// The quiet notes of the Thread (what the program printed, behind `Details`), in the order they came.
fn quiet(told: &[chat::Event]) -> Vec<String> {
    told.iter().filter_map(|event| if let chat::Event::Note { text, bad: false } = event { Some(text.clone()) } else { None }).collect()
}

fn overs(told: &[chat::Event]) -> usize {
    told.iter().filter(|event| matches!(event, chat::Event::Over)).count()
}

/// A start that failed, as every agent's Thread must tell it: the red words (returned), once, the end once, the program's exit or its staying as the cell says,
/// no second start, no number of the system in any word, and a screen with something on it. `exit` is what the program did (`None` where it stays for the window).
fn told_in_words(id: VendorId, cell: &str, talk: &Talk, exit: Option<i32>) -> Vec<String> {
    let who = name_of(id);
    let words = red(&talk.chat);
    assert_eq!(words.len(), 1, "{who}, {cell}: one red sentence says what happened: {:?}", talk.chat);
    assert!(!words[0].trim().is_empty(), "{who}, {cell}");
    assert_eq!(overs(&talk.chat), 1, "{who}, {cell}: the end is told once: {:?}", talk.chat);
    assert_eq!(talk.exit, exit, "{who}, {cell}");
    assert_eq!(talk.restarts, 0, "{who}, {cell}: nothing is started a second time behind the first");
    for event in &talk.chat {
        if let chat::Event::Note { text, .. } = event {
            assert!(!text.contains("os error"), "{who}, {cell}: no number of the system: {text}");
        }
    }
    assert!(!talk.plain().trim().is_empty(), "{who}, {cell}: the screen is never left blank");
    words
}

#[test]
fn a_program_that_is_not_there_is_told_with_its_code_and_in_words_for_every_agent() {
    for id in AGENTS {
        let who = name_of(id);
        let options = options_of(id, None);
        let program = options.command[0].clone();
        let (code, technical, events) = cli::spawn_failure_events(&options, &program, &std::io::Error::from(std::io::ErrorKind::NotFound));
        assert_eq!(code, 127, "{who}: the code that a shell gives a program it cannot find");
        assert_eq!(technical, format!("cursio: acp: cannot run {program}: it is not there"), "{who}");
        assert!(matches!(&events[0], chat::Event::Hello { ready: false, session: None, .. }), "{who}: the Thread says who it is with first: {:?}", events[0]);
        assert!(matches!(&events[1], chat::Event::Note { text, bad: true } if text == "the agent ended (exit code 127)"), "{who}: {:?}", events[1]);
        assert!(matches!(&events[2], chat::Event::Note { text, bad: false } if *text == technical), "{who}: what could not be run is behind Details: {:?}", events[2]);
        assert!(matches!(&events[3], chat::Event::Over), "{who}: {:?}", events[3]);
        // A program that is there and may not be run is no program that is not installed: another code, and the cause in words.
        let (code, technical, _) = cli::spawn_failure_events(&options, &program, &std::io::Error::from(std::io::ErrorKind::PermissionDenied));
        assert_eq!(code, 126, "{who}");
        assert_eq!(technical, format!("cursio: acp: cannot run {program}: permission was denied"), "{who}");
    }
}

#[test]
fn a_start_that_wants_signing_in_asks_to_sign_in_or_says_what_to_do_by_hand_for_every_agent() {
    for id in AGENTS {
        let who = name_of(id);
        // With a way: the person is asked, and nothing has ended.
        let mut talk = talk_of(id, None);
        talk.ev(Ev::Start);
        talk.hears(initialized(1, json!([{"id": "login", "name": "Log in"}])));
        talk.hears(wants_signing_in(2));
        let (_, kind, title, offers) = ask_of(&talk.chat);
        assert_eq!(kind, chat::AskKind::Question, "{who}");
        assert_eq!(title, format!("{who} is not signed in"), "the question names the agent");
        assert_eq!(offers, ["Log in"], "{who}: the way that the agent names is the button");
        assert!(red(&talk.chat).is_empty() && overs(&talk.chat) == 0 && talk.exit.is_none(), "{who}: a start that waits for a sign-in has not failed: {:?}", talk.chat);
        // With none: it is said, with the way that is left (by hand).
        let mut talk = talk_of(id, None);
        talk.ev(Ev::Start);
        talk.hears(initialized(1, json!([])));
        talk.hears(wants_signing_in(2));
        let words = told_in_words(id, "no way to sign in", &talk, Some(1));
        assert_eq!(words, [format!("no session: Authentication required; {who} wants you signed in and offers no way: start it by hand")]);
    }
}

#[test]
fn a_model_the_agent_does_not_know_is_told_in_the_agents_own_words_for_every_agent() {
    for id in AGENTS {
        let mut talk = talk_of(id, None);
        talk.ev(Ev::Start);
        talk.hears(initialized(1, json!([])));
        talk.hears(refused(2, -32603, "Internal error", Some(json!({"details": "Model 'foo-9' not found"}))));
        let words = told_in_words(id, "a model that it does not know", &talk, Some(1));
        assert_eq!(words, ["no session: Internal error (Model 'foo-9' not found)"], "{}: the agent's own words are kept whole", name_of(id));
    }
}

#[test]
fn a_model_that_the_session_holds_and_the_list_of_the_agent_does_not_name_is_the_model_the_thread_says_for_every_agent() {
    for id in AGENTS {
        let who = name_of(id);
        let mut talk = talk_of(id, None);
        talk.up_saying(json!({"models": {"currentModelId": "my-own-model", "availableModels": [{"modelId": "a", "name": "A"}, {"modelId": "b", "name": "B"}]}}));
        assert!(talk.chat.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "{who}: the Thread is up: {:?}", talk.chat);
        assert!(red(&talk.chat).is_empty() && overs(&talk.chat) == 0 && talk.exit.is_none(), "{who}: a model that nobody listed is no failure: {:?}", talk.chat);
        let settings = settings_told(&talk.chat);
        let model = settings.iter().find(|setting| setting.id == "model").unwrap_or_else(|| panic!("{who}: a model setting in {settings:?}"));
        assert_eq!(model.current, "my-own-model", "{who}: the Thread says the model that the session holds, listed or not");
        assert_eq!(model.choices.iter().map(|choice| choice.value.as_str()).collect::<Vec<_>>(), ["a", "b"], "{who}: the choices are the agent's own");
    }
}

#[test]
fn a_flag_the_agent_dropped_is_told_with_what_it_printed_and_its_code_for_every_agent() {
    for id in AGENTS {
        // The usage may come on its output or on its error: the engine is told both as what the program printed.
        for on_error in [false, true] {
            let mut talk = talk_of(id, None);
            talk.ev(Ev::Start);
            for line in ["error: unknown option '--acp'", "Usage: agent [options] [command]"] {
                talk.ev(if on_error { Ev::Log(line.into()) } else { Ev::Noise(line.into()) });
            }
            talk.ev(Ev::Gone(Some(2)));
            let words = told_in_words(id, "a flag that was dropped", &talk, Some(1));
            assert_eq!(words, ["the agent ended (exit code 2); the first it printed was: error: unknown option '--acp'"], "{}", name_of(id));
            assert_eq!(quiet(&talk.chat), ["error: unknown option '--acp'\nUsage: agent [options] [command]"], "{}: what it printed is behind Details", name_of(id));
            let screen = talk.plain();
            assert!(screen.contains("unknown option '--acp'") && screen.contains("Usage: agent"), "{}: the screen has its words: {screen}", name_of(id));
        }
    }
}

#[test]
fn a_banner_before_the_first_protocol_line_is_no_failure_and_a_start_that_never_answers_is_given_up_on_in_words_for_every_agent() {
    for id in AGENTS {
        let who = name_of(id);
        // Text first, then the protocol: the Thread comes up.
        let mut talk = talk_of(id, None);
        talk.ev(Ev::Start);
        talk.ev(Ev::Noise("Welcome to the agent v1.2".into()));
        talk.hears(initialized(1, json!([])));
        talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
        assert!(talk.chat.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session: Some(session), .. } if session == "s1")), "{who}: {:?}", talk.chat);
        assert!(red(&talk.chat).is_empty() && talk.exit.is_none(), "{who}: a banner is no failure: {:?}", talk.chat);
        // Nothing at all: a program on the disk is given up on after 30 seconds, a launcher that fetches what it runs says that it is still starting, and is given
        // up on after two minutes.
        let mut talk = talk_of(id, None);
        talk.ev(Ev::Start);
        talk.later(Duration::from_secs(31));
        talk.ev(Ev::Tick);
        let own = id.spec().acp_quirks.silent_start_note().unwrap_or(QUESTION);
        if talk.exit.is_none() {
            assert!(talk.plain().contains("still starting"), "{who}: a launcher that is slow says so, and no failure yet: {:?}", talk.plain());
            assert!(red(&talk.chat).is_empty(), "{who}: {:?}", talk.chat);
            talk.later(Duration::from_secs(100));
            talk.ev(Ev::Tick);
            let words = told_in_words(id, "a launcher that says nothing", &talk, Some(1));
            // Mended to the new fact (b5659): dsh's card says that its first start is long, so it is not a launcher and is given up on at its own number with words that say what is true of a slow start, not a launcher's.
            if id.spec().initialize_within_secs.is_some() && !crate::asked::fetches(&options_of(id, None).command[0]) {
                assert!(words[0].starts_with("the agent did not answer when Cursio started it, after "), "{who}: {words:?}");
                assert!(!words[0].contains("does it speak"), "{who}: a slow start is not asked whether it speaks the protocol: {words:?}");
            } else {
                assert!(words[0].contains(" did not start the agent in "), "{who}: {words:?}");
            }
        } else {
            let words = told_in_words(id, "a program that says nothing", &talk, Some(1));
            assert_eq!(words, [own], "{who}: the words of its card where it has them, and the question that is true of every agent where it has none");
        }
    }
}

#[test]
fn an_agent_that_ends_right_after_initialize_is_told_to_have_ended_with_its_code_for_every_agent() {
    for id in AGENTS {
        for (code, words) in [(Some(1), "the agent ended (exit code 1)"), (Some(0), "the agent ended (exit code 0)"), (None, "the agent ended")] {
            let mut talk = talk_of(id, None);
            talk.ev(Ev::Start);
            talk.hears(initialized(1, json!([])));
            talk.ev(Ev::Gone(code));
            assert_eq!(told_in_words(id, "an end after initialize", &talk, Some(1)), [words], "{}", name_of(id));
            assert!(talk.sent_methods().iter().all(|method| method != "session/prompt"), "{}: nothing is sent to an agent that is gone", name_of(id));
        }
    }
}

#[test]
fn a_session_to_go_back_to_that_is_gone_is_told_once_and_the_program_stays_for_the_window_for_every_agent() {
    for id in AGENTS {
        let who = name_of(id);
        let mut talk = talk_of(id, Some("sess-gone"));
        talk.ev(Ev::Start);
        talk.hears(initialized(1, json!([])));
        talk.hears(refused(2, -32002, "Resource not found", Some(json!({"uri": "sess-gone"}))));
        assert!(talk.chat.iter().any(|event| matches!(event, chat::Event::Hello { ready: false, session: Some(session), .. } if session == "sess-gone")), "{who}: the Thread names the session it was asked for");
        assert_eq!(talk.sent_methods(), ["initialize", "session/load"], "{who}");
        // The program stays, for the card that the window draws (`Try again`, the agent's own screen): no exit, and no second start.
        assert_eq!(told_in_words(id, "a session that is gone", &talk, None), ["no session: Resource not found"], "{who}");
    }
}

use super::*;


#[test]
fn an_agent_that_wants_signing_in_is_signed_in_or_told_how() {
    let hello = json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "authMethods": [{"id": "oauth", "name": "Sign in with Google"}, {"id": "key", "name": "key"}],
    }});
    // Not asked to sign in: the way it fails says how.
    let mut talk = Talk::new(options(false));
    talk.ev(Ev::Start);
    talk.hears(hello.clone());
    assert_eq!(talk.sent[1]["method"], "session/new");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32000, "message": "Authentication required"}}));
    let screen = talk.plain();
    assert!(screen.contains("--auth: oauth (Sign in with Google), key"), "{screen}");
    assert_eq!(talk.exit, Some(1));
    // Asked to: it does, before the session.
    let mut talk = Talk::new(Options { auth: Some("oauth".into()), ..options(false) });
    talk.ev(Ev::Start);
    talk.hears(hello);
    assert_eq!(talk.sent[1]["method"], "authenticate");
    assert_eq!(talk.sent[1]["params"]["methodId"], "oauth");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    assert_eq!(talk.sent[2]["method"], "session/new");
}

#[test]
fn an_agent_that_wants_signing_in_offers_the_ways_to_a_person_who_is_there() {
    // MENDED to the new fact: Gemini CLI signs in at the terminal of the pane now (`sign_in_route.rs`), so it no longer stands for an agent that is asked to `authenticate`: this is one with no card,
    // which does, with the two ways that Gemini listed.
    let hello = json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "fake", "title": "Fake agent"},
        "authMethods": [{"id": "oauth", "name": "Log in with Google"}, {"id": "key", "name": "API key"}],
    }});
    let wants = |id: u64| json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": "API key is missing"}});
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(hello.clone());
    assert_eq!(talk.sent[1]["method"], "session/new");
    talk.hears(wants(2));
    // Not the end: the ways are asked, in the window and on the screen, and nothing is sent yet.
    assert_eq!(talk.exit, None);
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    let told = talk.heard();
    let (ask, what, title, offers) = ask_of(&told);
    assert_eq!(what, chat::AskKind::Question);
    // Said as the fact it is, in the words of a person, and not as a question that the agent asks (build240, his A712).
    assert_eq!(title, "Fake agent is not signed in");
    assert_eq!(offers, ["Log in with Google", "API key"]);
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Ask { details, .. } if details == &vec![Detail::Output("API key is missing".into())])),
        "what the agent said goes with the question: {told:?}"
    );
    assert!(talk.told.iter().any(|told| told.state == Some(AgentState::Waiting)), "{:?}", talk.told);
    // The second way: it signs in with it, and goes on to the session when that is done.
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    let sent = talk.sent.last().unwrap();
    assert_eq!((&sent["method"], &sent["params"]["methodId"]), (&json!("authenticate"), &json!("key")));
    let id = sent["id"].as_u64().unwrap();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {}}));
    assert_eq!(talk.sent.last().unwrap()["method"], "session/new");
    let id = talk.sent.last().unwrap()["id"].as_u64().unwrap();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"sessionId": "s1"}}));
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })));
    assert_eq!(talk.exit, None);
    // The rail was told it was at work, while it signed in; once it is up, that is not left said of it.
    assert!(talk.told.iter().any(|told| told.activity.as_deref() == Some("Signing in\u{2026}")), "{:?}", talk.told);
    assert_eq!(talk.told.last().unwrap().state, None, "{:?}", talk.told);

    // A way that fails is not the end: the ways are asked again, with what went wrong.
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(hello.clone());
    talk.hears(wants(2));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    let id = talk.sent.last().unwrap()["id"].as_u64().unwrap();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "no key in the environment"}}));
    assert_eq!(talk.exit, None);
    let told = talk.heard();
    let (again, _, _, offers) = ask_of(&told);
    assert_ne!(again, ask);
    assert_eq!(offers.len(), 2);
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text == "signing in failed: no key in the environment")),
        "{told:?}"
    );
    // Given up, it ends, and says how to sign in by hand.
    talk.says(chat::Input::Answer { ask: again, choice: None });
    assert_eq!(talk.exit, Some(1));
    assert!(talk.plain().contains("--auth: oauth (Log in with Google), key (API key)"), "{}", talk.plain());

    // Given up the first time, it ends as it did before there was a question.
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(hello.clone());
    talk.hears(wants(2));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: None });
    assert_eq!(talk.exit, Some(1));
    assert!(talk.plain().contains("no session: API key is missing; sign in with --auth: oauth (Log in with Google), key (API key)"), "{}", talk.plain());
    assert!(!talk.sent_methods().contains(&"authenticate".to_string()));

    // Where nobody is to ask (not at a keyboard), it is said how, as it was.
    let mut talk = Talk::new(options(false));
    talk.ev(Ev::Start);
    talk.hears(hello);
    talk.hears(wants(2));
    assert_eq!(talk.exit, Some(1));
    assert!(!talk.sent_methods().contains(&"authenticate".to_string()));
}


#[test]
fn a_way_that_is_a_terminal_is_never_the_agents_to_sign_in_by() {
    // Asked for by `--auth` where nobody is at a terminal: not gone through, and not sent to the agent either.
    let mut talk = Talk::new(Options { auth: Some("pi_terminal_login".into()), ..options(false) });
    talk.ev(Ev::Start);
    talk.hears(pi_hello(1));
    assert_eq!(talk.sent_methods(), ["initialize"]);
    assert!(talk.logins.is_empty());
    assert_eq!(talk.exit, Some(1));
    let screen = talk.plain();
    assert!(screen.contains("Launch pi in the terminal wants a person at a terminal"), "{screen}");
    assert!(screen.contains("or by hand: `PI_X=1 /opt/fake/agent --acp --terminal-login`"), "{screen}");

    // Where a person is, it is gone through at the terminal, and still not sent to the agent.
    let mut talk = Talk::new(Options { auth: Some("pi_terminal_login".into()), ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(pi_hello(1));
    assert_eq!(talk.sent_methods(), ["initialize"]);
    assert_eq!(talk.logins, [(vec!["--terminal-login".to_string()], vec![("PI_X".to_string(), "1".to_string())])]);
    // It was not asked for from a list, so a sign-in that fails is the end, with how to do it by hand.
    talk.ev(Ev::LoginDone(Err("it ended with exit code 1".into())));
    assert_eq!(talk.exit, Some(1));
    assert!(talk.plain().contains(&format!("signing in failed: it ended with exit code 1; {BY_HAND}")), "{}", talk.plain());
    // One that works is not gone through twice: the agent is greeted again, and the session follows.
    let mut talk = Talk::new(Options { auth: Some("pi_terminal_login".into()), ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(pi_hello(1));
    talk.ev(Ev::LoginDone(Ok(())));
    assert_eq!(talk.sent_methods(), ["initialize", "initialize"]);
    talk.hears(pi_hello(last_id(&talk)));
    assert_eq!(talk.sent_methods(), ["initialize", "initialize", "session/new"]);
    assert_eq!(talk.logins.len(), 1);
}

/// The answer to `initialize` that a recorded wire holds (`wires/`): line 2 of the file, a record whose `line` is the frame.
fn recorded_hello(wire: &str) -> Value {
    let record: Value = serde_json::from_str(wire.lines().nth(1).expect("the answer to initialize")).expect("a record");
    serde_json::from_str(record["line"].as_str().expect("a frame")).expect("JSON")
}

#[test]
fn a_signed_out_claude_code_is_signed_in_by_the_line_its_adapter_means_and_told_to_type_that_line() {
    // The real adapter's answer, recorded, says each way twice: the protocol's `args` to add to the line the agent is started with (`--cli auth login --claudeai`),
    // and in the meta a command of its own, `node` and the path of the adapter's script, which is a path of the computer that the adapter was recorded on.
    let start: Vec<String> = ["npx", "-y", "@agentclientprotocol/claude-agent-acp@0.102.0"].iter().map(|word| word.to_string()).collect();
    let mut talk = Talk::new(Options { command: start, auth: Some("claude-ai-login".into()), ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(recorded_hello(include_str!("wires/claude-0.99.0-handshake.jsonl")));
    assert_eq!(talk.sent_methods(), ["initialize"], "a terminal way is never given to the agent");
    assert_eq!(talk.logins.len(), 1);
    assert_eq!(talk.logins[0].0, ["--cli", "auth", "login", "--claudeai"]);
    assert!(talk.logins[0].1.is_empty());
    assert_eq!(talk.login_programs, [None], "the line the agent is started with stays the program that is run");
    // It fails, and what a person is told to type by hand is the same line, for each way.
    talk.ev(Ev::LoginDone(Err("it ended with exit code 1".into())));
    assert_eq!(talk.exit, Some(1));
    let screen = talk.plain();
    assert!(
        screen.contains(
            "or by hand: `npx -y @agentclientprotocol/claude-agent-acp@0.102.0 --cli auth login --claudeai`, \
             `npx -y @agentclientprotocol/claude-agent-acp@0.102.0 --cli auth login --console`"
        ),
        "{screen}"
    );
}

#[test]
fn a_signed_out_opencode_is_signed_in_by_the_line_its_version_means_and_told_to_type_that_line() {
    let meta = json!({"terminal-auth": {"command": "opencode", "args": ["auth", "login"], "label": "OpenCode Login"}});
    let hello = |version: &str, way: Value| {
        json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "OpenCode", "version": version}, "authMethods": [way]}})
    };
    let begun = || {
        let mut talk = Talk::new(Options { command: vec!["opencode".into(), "acp".into()], auth: Some("opencode-login".into()), ..chatty() });
        talk.ev(Ev::Start);
        talk
    };
    // 1.19.0 says the meta alone: a line of its own, `opencode auth login`, which is the agent's program and the words after it, with no `acp`.
    let mut one = begun();
    one.hears(hello("1.19.0", json!({"id": "opencode-login", "name": "Login with opencode", "_meta": meta.clone()})));
    assert_eq!(one.logins.len(), 1);
    assert_eq!(one.logins[0].0, ["auth", "login"]);
    assert_eq!(one.login_programs, [Some("opencode".to_string())]);
    one.ev(Ev::LoginDone(Err("it ended with exit code 1".into())));
    assert!(one.plain().contains("or by hand: `opencode auth login`"), "{}", one.plain());
    // 2.2.7 says both, and its own `--login` goes after the line it is started with.
    let mut two = begun();
    two.hears(hello("2.2.7", json!({"id": "opencode-login", "name": "Login with opencode", "type": "terminal", "args": ["--login"], "_meta": meta})));
    assert_eq!(two.logins.len(), 1);
    assert_eq!(two.logins[0].0, ["--login"]);
    assert_eq!(two.login_programs, [None]);
    two.ev(Ev::LoginDone(Err("it ended with exit code 1".into())));
    assert!(two.plain().contains("or by hand: `opencode acp --login`"), "{}", two.plain());
}

#[test]
fn every_way_is_offered_as_the_agent_names_it_with_what_it_says_of_it() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(pi_hello(1));
    talk.hears(wants_signing_in(2));
    let told = talk.heard();
    let (_, what, title, offers) = ask_of(&told);
    assert_eq!(what, chat::AskKind::Question);
    assert_eq!(title, "pi is not signed in");
    // The way that is a command to run is offered as what the person does (build240); the screen's list below keeps the agent's own name for it.
    assert_eq!(offers, ["Sign in in a terminal", "API key"]);
    // What it says is under the name in a window (the way that says nothing has nothing), and after it on the screen.
    let notes = told.iter().rev().find_map(|event| match event {
        chat::Event::Ask { shape, .. } => Some(shape.notes.clone()),
        _ => None,
    });
    assert_eq!(notes, Some(vec!["Start pi to configure API keys or login".to_string(), String::new()]));
    let screen = talk.plain();
    assert!(screen.contains("Launch pi in the terminal") && screen.contains("Start pi to configure API keys"), "{screen}");

    // The agent of Cursor names one way and says what is to be done first: that is shown too, with no word of Cursor in it.
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "authMethods": [{"id": "cursor_login", "name": "Cursor Login", "description": "Run 'agent login' first"}],
    }}));
    talk.hears(wants_signing_in(2));
    let told = talk.heard();
    let (.., offers) = ask_of(&told);
    assert_eq!(offers, ["Cursor Login"]);
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Ask { shape, .. } if shape.notes == ["Run 'agent login' first"])),
        "{told:?}"
    );
    assert!(talk.plain().contains("Run 'agent login' first"), "{}", talk.plain());

    // Where none of them says anything, there are no notes: the card is what it was.
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "authMethods": [{"id": "key", "name": "API key"}]}}));
    talk.hears(wants_signing_in(2));
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Ask { shape, .. } if shape.notes.is_empty())));
}

#[test]
fn choosing_the_terminal_way_runs_the_agents_program_there_and_begins_again_once_signed_in() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(pi_hello(1));
    // A sign-in that nobody waits for ending is nothing.
    talk.ev(Ev::LoginDone(Ok(())));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    talk.hears(wants_signing_in(2));
    let (ask, ..) = ask_of(&talk.heard());
    assert!(talk.logins.is_empty());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    // The agent is not asked to sign in: the way is run here, with what it adds, and the window is told to show the screen.
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    assert_eq!(talk.logins, [(vec!["--terminal-login".to_string()], vec![("PI_X".to_string(), "1".to_string())])]);
    let told = talk.heard();
    let at = |wanted: &chat::Event| told.iter().position(|event| event == wanted);
    assert!(at(&chat::Event::Login { on: true }) > at(&chat::Event::Answered { id: ask, label: Some("Sign in in a terminal".into()), ok: true }), "{told:?}");
    // The way was chosen a moment ago, so its name (a command, in pi's words) is not said again (build240).
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: false } if text == "Signing in at the terminal of this pane (Ctrl-C there gives it up)")), "{told:?}");
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Waiting));
    // While it goes on nothing is written to the terminal, and nothing is said to the window: not even a beat.
    let written = talk.screen.len();
    talk.later(Duration::from_secs(120));
    talk.ev(Ev::Tick);
    assert_eq!((talk.screen.len(), talk.exit, talk.heard().len()), (written, None, 0));

    // It ended well: the agent that was is not the one that is signed in, so it is greeted again, and the session follows.
    talk.ev(Ev::LoginDone(Ok(())));
    assert!(talk.heard().contains(&chat::Event::Login { on: false }));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "initialize"]);
    assert_eq!(talk.sent.last().unwrap()["params"]["clientInfo"]["name"], "cursio");
    assert!(talk.plain().contains("signed in: Launch pi in the terminal"), "{}", talk.plain());
    assert_eq!(talk.told.last().unwrap().activity.as_deref(), Some("Signing in\u{2026}"));
    talk.hears(pi_hello(last_id(&talk)));
    assert_eq!(talk.sent.last().unwrap()["method"], "session/new");
    talk.hears(json!({"jsonrpc": "2.0", "id": last_id(&talk), "result": {"sessionId": "s2"}}));
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session, .. } if session.as_deref() == Some("s2"))));
    assert_eq!((talk.exit, talk.told.last().unwrap().state), (None, None));
    // Not asked again, and only once: the way is not run a second time.
    assert_eq!(talk.logins.len(), 1);
    assert!(talk.asks_is_empty());
}

#[test]
fn a_terminal_sign_in_that_does_not_end_well_is_said_with_how_to_do_it_by_hand_and_is_asked_again() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(pi_hello(1));
    talk.hears(wants_signing_in(2));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    talk.heard();
    talk.ev(Ev::LoginDone(Err("it ended with exit code 1".into())));
    assert_eq!(talk.exit, None);
    let told = talk.heard();
    assert!(told.contains(&chat::Event::Login { on: false }), "{told:?}");
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text == &format!("signing in failed: it ended with exit code 1; {BY_HAND}"))),
        "{told:?}"
    );
    // The ways are asked again, what went wrong with them, and the agent is not begun again.
    let (again, _, _, offers) = ask_of(&told);
    assert_ne!(again, ask);
    assert_eq!(offers, ["Sign in in a terminal", "API key"]);
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Waiting));
    // Another way is the agent's own, and goes the way it did before: it is asked to sign itself in.
    talk.says(chat::Input::Answer { ask: again, choice: Some(1) });
    let sent = talk.sent.last().unwrap();
    assert_eq!((&sent["method"], &sent["params"]["methodId"]), (&json!("authenticate"), &json!("key")));
    // Given up, it ends with the same words.
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(pi_hello(1));
    talk.hears(wants_signing_in(2));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    talk.ev(Ev::LoginDone(Err("it was ended by signal 2 (interrupt)".into())));
    let (again, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask: again, choice: None });
    assert_eq!(talk.exit, Some(1));
    assert!(talk.plain().contains(&format!("signing in failed: it was ended by signal 2 (interrupt); {BY_HAND}")), "{}", talk.plain());
    assert_eq!(talk.logins.len(), 1);
}

#[test]
fn an_agent_that_wants_signing_in_and_offers_no_way_says_to_start_it_by_hand() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "dsh"}, "authMethods": []}}));
    talk.hears(wants_signing_in(2));
    assert_eq!(talk.exit, Some(1));
    assert!(talk.plain().contains("no session: Authentication required; dsh wants you signed in and offers no way: start it by hand"), "{}", talk.plain());
    assert!(talk.logins.is_empty());
}

#[test]
fn a_way_to_sign_in_at_the_terminal_is_said_to_be_one_only_where_somebody_is_at_one() {
    let mut talk = Talk::new(options(true));
    talk.ev(Ev::Start);
    let said = &talk.sent[0]["params"]["clientCapabilities"];
    assert_eq!(said["auth"], json!({"terminal": true}));
    // What else is said is what it was: the agent is not to run terminals for it.
    assert_eq!((&said["terminal"], &said["elicitation"]), (&json!(false), &json!({"form": {}, "url": {}})));
    // Nobody to go through it: not said.
    let mut talk = Talk::new(Options { once: true, prompt: Some("go".into()), ..options(false) });
    talk.ev(Ev::Start);
    assert!(talk.sent[0]["params"]["clientCapabilities"].get("auth").is_none());
    // The connection that is begun again after a sign-in says the same as the first.
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(pi_hello(1));
    talk.hears(wants_signing_in(2));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    talk.ev(Ev::LoginDone(Ok(())));
    assert_eq!(talk.sent.last().unwrap()["method"], "initialize");
    assert_eq!(talk.sent.last().unwrap()["params"]["clientCapabilities"], talk.sent[0]["params"]["clientCapabilities"]);
    assert_eq!(talk.sent.last().unwrap()["params"]["clientCapabilities"]["auth"], json!({"terminal": true}));
}

// ---- a sign-in that is not waited for for ever

/// The greeting of an agent with no card that lists two ways and signs itself in (MENDED to the new fact: this was Gemini CLI's, which signs in at the terminal of the pane now).
fn signing_hello() -> Value {
    json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "fake", "title": "Fake agent"},
        "authMethods": [{"id": "oauth", "name": "Log in with Google"}, {"id": "key", "name": "API key"}]}})
}

const NO_SIGN: &str = "no sign of the sign-in for 15 minutes; run it again";

/// A chat where a person chose the first way from the list, and the agent was asked to sign itself in: the answer to that is waited for.
fn signing_in_by_the_agent() -> (Talk, Value) {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(signing_hello());
    talk.hears(wants_signing_in(2));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    let asked = talk.sent.last().unwrap().clone();
    assert_eq!(asked["method"], "authenticate");
    talk.heard();
    (talk, asked)
}

/// What a window was told since it last looked, but for the beat that says the program is there.
fn told_but_beats(talk: &mut Talk) -> Vec<chat::Event> {
    talk.heard().into_iter().filter(|event| !matches!(event, chat::Event::Beat)).collect()
}

#[test]
fn a_sign_in_that_the_agent_does_is_given_up_on_for_want_of_a_sign_of_life_and_is_run_again_by_the_person() {
    let (mut talk, asked) = signing_in_by_the_agent();
    // Nearly the time that there is, with nothing at all: not yet.
    talk.later(SIGN_IN_WITHIN - Duration::from_secs(5));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, None);
    assert!(talk.asks_is_empty() && told_but_beats(&mut talk).is_empty());
    // Past it: it failed as a sign-in does, with the ways to begin again asked, and what went wrong said.
    talk.later(Duration::from_secs(10));
    talk.ev(Ev::Tick);
    let told = talk.heard();
    let (again, _, _, offers) = ask_of(&told);
    assert_eq!(offers, ["Log in with Google", "API key"]);
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text == &format!("signing in failed: {NO_SIGN}"))), "{told:?}");
    assert!(talk.plain().contains(&format!("signing in failed: {NO_SIGN}")), "{}", talk.plain());
    assert_eq!(talk.exit, None);
    // The person is asked, and is not hurried: it is not said again however long the question is left.
    talk.later(SIGN_IN_WITHIN * 3);
    talk.ev(Ev::Tick);
    assert!(told_but_beats(&mut talk).is_empty());
    // What the agent says to the request that was given up on is not heard: the session is not begun by it.
    talk.hears(json!({"jsonrpc": "2.0", "id": asked["id"], "result": {}}));
    assert_eq!(talk.sent_methods().iter().filter(|method| *method == "session/new").count(), 1, "{:?}", talk.sent_methods());
    // The person runs it again, by the same way: the agent is asked again, and is waited for as it was.
    talk.says(chat::Input::Answer { ask: again, choice: Some(0) });
    let sent = talk.sent.last().unwrap().clone();
    assert_eq!((&sent["method"], &sent["params"]["methodId"]), (&json!("authenticate"), &json!("oauth")));
    assert_ne!(sent["id"], asked["id"]);
    talk.later(SIGN_IN_WITHIN / 2);
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, None);
    talk.hears(json!({"jsonrpc": "2.0", "id": sent["id"], "result": {}}));
    assert_eq!(talk.sent.last().unwrap()["method"], "session/new");
}

#[test]
fn what_the_agent_says_and_a_key_that_is_pressed_are_signs_of_life_of_a_sign_in_and_ctrl_c_leaves_at_any_time() {
    let (mut talk, _) = signing_in_by_the_agent();
    let almost = SIGN_IN_WITHIN - Duration::from_secs(60);
    let notice = parse(r#"{"jsonrpc":"2.0","method":"session/update","params":{}}"#).expect("a message");
    // After each sign nearly all of the time goes by, and it is not over: forty minutes and more, in all.
    let signs = [
        Ev::Agent(notice),
        Ev::Log("Waiting for you to sign in at https://example.com/device".into()),
        Ev::Noise("still here".into()),
        Ev::Key(Key::Char('a')),
    ];
    for sign in signs {
        talk.ev(sign);
        talk.later(almost);
        talk.ev(Ev::Tick);
        assert_eq!(talk.exit, None);
        assert!(talk.asks_is_empty(), "given up on though there was a sign of life: {}", talk.plain());
    }
    // No sign for the time: it is over, as it is without any.
    talk.later(Duration::from_secs(120));
    talk.ev(Ev::Tick);
    assert!(!talk.asks_is_empty());

    // Ctrl-C leaves at any time while it is waited for.
    let (mut talk, _) = signing_in_by_the_agent();
    talk.later(SIGN_IN_WITHIN - Duration::from_secs(30));
    talk.types(&[0x03]);
    assert_eq!(talk.exit, Some(130));
}

#[test]
fn a_sign_in_that_was_asked_for_by_name_is_the_end_of_the_chat_when_it_is_given_up_on() {
    let mut talk = Talk::new(Options { auth: Some("oauth".into()), ..options(false) });
    talk.ev(Ev::Start);
    talk.hears(signing_hello());
    assert_eq!(talk.sent.last().unwrap()["method"], "authenticate");
    talk.later(SIGN_IN_WITHIN - Duration::from_secs(5));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, None);
    talk.later(Duration::from_secs(10));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, Some(1));
    assert!(talk.plain().contains(&format!("signing in failed: {NO_SIGN}")), "{}", talk.plain());
}

#[test]
fn a_terminal_sign_in_that_was_given_up_on_is_said_with_how_to_do_it_by_hand_and_is_asked_again() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(pi_hello(1));
    talk.hears(wants_signing_in(2));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    talk.heard();
    // What `cli::run_login` ends with when there was no sign of the person at the terminal for the time.
    talk.ev(Ev::LoginDone(Err(no_sign_of_it(SIGN_IN_WITHIN))));
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text == &format!("signing in failed: {NO_SIGN}; {BY_HAND}"))),
        "{told:?}"
    );
    let (again, _, _, offers) = ask_of(&told);
    assert_ne!(again, ask);
    assert_eq!(offers, ["Sign in in a terminal", "API key"]);
    assert_eq!(talk.exit, None);
}

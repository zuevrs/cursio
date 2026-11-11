//! A program that fetches what it runs (`npx -y @agentclientprotocol/claude-agent-acp`, and `bunx`, `pnpx`, `uvx`, `pipx`) is given longer to
//! answer `initialize` than a program that is on the disk already (fix57). `npx -y` asks the npm registry when it starts and downloads a
//! new release before it runs it, so its first word comes after more than the 30 s that a program on disk has when the link is slow, and
//! the Thread that gave up on it asked a question about the protocol of an agent that had not been run yet. A launcher that is still
//! silent when its window ends is told by what it is and by what usually holds it up. The clock is `Talk::later`: nothing here waits.

use super::*;

/// The command that a Thread of Claude Code runs (`src/vendors/claude.rs`), with the program that starts it given.
fn launched(program: &str) -> Options {
    Options { command: vec![program.into(), "-y".into(), "@agentclientprotocol/claude-agent-acp".into()], ..chatty() }
}

/// What the Thread was told went wrong, as the window shows it: the red notes, in the order they came.
fn told_wrong(talk: &Talk) -> Vec<String> {
    talk.chat.iter().filter_map(|event| if let chat::Event::Note { text, bad: true } = event { Some(text.clone()) } else { None }).collect()
}

/// A conversation with a program that was started, said nothing, and is looked at once, `secs` later.
fn silent_for(options: Options, secs: u64) -> Talk {
    let mut talk = Talk::new(options);
    talk.ev(Ev::Start);
    talk.later(Duration::from_secs(secs));
    talk.ev(Ev::Tick);
    talk
}

/// What the terminal's own screen says, once, when a launcher is past the 30 s of a program on the disk and has more.
const STILL: &str = "still starting `npx`: it may be downloading a new release";
// fix125: the question is in plain words now (it said `initialize`, the protocol's own word for the first message).
const OLD_QUESTION: &str = "the agent did not answer when Cursio started it: does it speak the Agent Client Protocol?";

#[test]
fn a_silent_npx_is_waited_for_two_minutes_and_given_up_on_after_them() {
    let mut talk = Talk::new(launched("npx"));
    talk.ev(Ev::Start);
    assert_eq!(talk.sent[0]["method"], "initialize");
    // Inside the 30 s that a program on disk has: nothing more is said than that it was started.
    talk.later(Duration::from_secs(25));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, None, "{}", talk.plain());
    assert!(!talk.plain().contains("still starting"), "{}", talk.plain());
    // Past them, and well into what npx is given: it is at work, the screen says so, and says it once.
    talk.later(Duration::from_secs(10));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, None, "npx is still at work at 35 s: {}", talk.plain());
    assert_eq!(talk.plain().matches(STILL).count(), 1, "{}", talk.plain());
    talk.later(Duration::from_secs(65));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, None, "and at 100 s: {}", talk.plain());
    assert_eq!(talk.plain().matches(STILL).count(), 1, "{}", talk.plain());
    // The Thread is told nothing while it waits: the line `Starting NAME...` and the spinner under the field are drawn only while its
    // conversation has no row at all (`chat_ui/render.rs`), and a note would take them away at the moment they are most wanted.
    assert!(!talk.chat.iter().any(|event| matches!(event, chat::Event::Note { .. } | chat::Event::Over)), "{:?}", talk.chat);
    // The window ends at two minutes: a moment before it, it waits, and a moment after, it is given up on.
    talk.later(Duration::from_secs(19));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, None, "not yet at 2 minutes: {}", talk.plain());
    talk.later(Duration::from_secs(2));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, Some(1), "{}", talk.plain());
    assert_eq!(told_wrong(&talk).len(), 1, "{:?}", talk.chat);
    assert!(talk.chat.iter().any(|event| matches!(event, chat::Event::Over)), "{:?}", talk.chat);
    // On the screen, in the order it happened.
    let screen = talk.plain();
    let at = |text: &str| screen.find(text).unwrap_or_else(|| panic!("{text:?} is not on the screen: {screen}"));
    assert!(at("starting npx") < at(STILL) && at(STILL) < at("\u{2717}"), "{screen}");
}

#[test]
fn a_launcher_that_says_nothing_is_told_by_its_name_and_by_what_usually_holds_it_up_and_never_by_a_question_about_the_protocol() {
    // The words a person reads, as they are: what happened and the usual cause first (the card of a Thread that did not open keeps the
    // first sentence, at 84 characters), then what the launcher does, then the one thing to press.
    assert_eq!(
        told_wrong(&silent_for(launched("npx"), 125)),
        ["`npx` did not start the agent in 2m: a slow or missing network is the usual cause. It asks the npm registry when it starts and downloads a new release first. Try again starts it once more."]
    );
    // A launcher of Python's packages asks Python's index.
    assert_eq!(
        told_wrong(&silent_for(launched("uvx"), 125)),
        ["`uvx` did not start the agent in 2m: a slow or missing network is the usual cause. It asks PyPI when it starts and downloads a new release first. Try again starts it once more."]
    );
    // The others, and a path, which is told by the name of the program at its end.
    for (program, name, registry) in [("bunx", "bunx", "the npm registry"), ("pnpx", "pnpx", "the npm registry"), ("pipx", "pipx", "PyPI"), ("/opt/homebrew/bin/npx", "npx", "the npm registry")] {
        let talk = silent_for(launched(program), 125);
        assert_eq!(talk.exit, Some(1), "{program}: {}", talk.plain());
        let words = told_wrong(&talk).pop().unwrap_or_default();
        assert!(words.starts_with(&format!("`{name}` did not start the agent in 2m: ")), "{program}: {words}");
        assert!(words.contains("a slow or missing network is the usual cause") && words.contains(&format!("It asks {registry} when it starts")), "{program}: {words}");
        assert!(!words.contains("does it speak") && !talk.plain().contains("does it speak"), "{program}: {words}");
        // The terminal of the pane says the same, as it says every failure.
        assert!(talk.plain().contains(&format!("\u{2717} {words}")), "{program}: {}", talk.plain());
    }
}

#[test]
fn the_words_name_the_button_that_the_thread_has_for_how_it_ended_and_a_terminal_names_none() {
    // A Thread that goes back to a session fails into a card whose button is `Try again`; a new one, since `build240`, into a band whose button
    // is `Try again` too when its start was given up on (`chat_states::ended`: `Resume Thread` is for a program that stopped after it was up),
    // so the words are the same for both. The program stays for the window to let go of when a session was asked for, so there is no exit here.
    let resumed = silent_for(Options { resume: Some("sess-1".into()), ..launched("npx") }, 125);
    assert_eq!(resumed.exit, None, "{}", resumed.plain());
    assert_eq!(
        told_wrong(&resumed),
        ["`npx` did not start the agent in 2m: a slow or missing network is the usual cause. It asks the npm registry when it starts and downloads a new release first. Try again starts it once more."]
    );
    let new = silent_for(launched("npx"), 125);
    assert!(told_wrong(&new)[0].ends_with(" Try again starts it once more."), "{:?}", told_wrong(&new));
    assert_eq!(told_wrong(&new), told_wrong(&resumed), "one sentence for a new Thread and for one that goes back to a session");
    // `cursio acp` run by hand has no window and no button, and a Thread that forks a session has its own way out: they say no more.
    let by_hand = silent_for(Options { chat: false, ..launched("npx") }, 125);
    assert_eq!(by_hand.exit, Some(1), "{}", by_hand.plain());
    assert!(
        by_hand.plain().contains("\u{2717} `npx` did not start the agent in 2m: a slow or missing network is the usual cause. It asks the npm registry when it starts and downloads a new release first.\n"),
        "{}",
        by_hand.plain()
    );
    let forked = silent_for(Options { fork: Some("sess-1".into()), ..launched("npx") }, 125);
    assert!(told_wrong(&forked)[0].ends_with("downloads a new release first."), "{:?}", told_wrong(&forked));
    for talk in [&by_hand, &forked] {
        assert!(!talk.plain().contains("Resume Thread") && !talk.plain().contains("Try again"), "{}", talk.plain());
    }
}

#[test]
fn a_launcher_that_printed_a_line_first_keeps_the_words_about_what_it_printed_at_the_end_of_its_window() {
    let mut talk = Talk::new(launched("npx"));
    talk.ev(Ev::Start);
    talk.later(Duration::from_secs(10));
    talk.ev(Ev::Noise("npm WARN something".into()));
    // It printed, and is still fetching: the window is the launcher's, whatever it said.
    talk.later(Duration::from_secs(25));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, None, "{}", talk.plain());
    talk.later(Duration::from_secs(90));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, Some(1), "{}", talk.plain());
    // fix125: the words are plain now (they said `initialize`).
    assert_eq!(told_wrong(&talk), ["the agent did not answer when Cursio started it; the first it printed was: npm WARN something"]);
    assert!(!talk.plain().contains("does it speak") && !talk.plain().contains("did not start the agent"), "{}", talk.plain());
}

#[test]
fn an_initialize_answered_at_eighty_seconds_by_a_launched_agent_is_taken_and_the_session_goes_on() {
    let mut talk = Talk::new(launched("npx"));
    talk.ev(Ev::Start);
    for secs in [35, 44] {
        talk.later(Duration::from_secs(secs));
        talk.ev(Ev::Tick);
        assert_eq!(talk.exit, None, "{}", talk.plain());
    }
    // The release has been fetched: the agent answers, 80 s after it was asked.
    talk.later(Duration::from_secs(1));
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
        "agentCapabilities": {},
        "authMethods": [],
    }}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    assert_eq!(talk.exit, None, "{}", talk.plain());
    assert!(talk.chat.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "{:?}", talk.chat);
    assert!(told_wrong(&talk).is_empty(), "{:?}", talk.chat);
    // The window was for `initialize` alone, and the line that said it was at work was said once: a Thread that is up and quiet goes on
    // for as long as the person is away, and nothing is said of the start again.
    talk.later(Duration::from_secs(600));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, None, "{}", talk.plain());
    assert_eq!(talk.plain().matches(STILL).count(), 1, "{}", talk.plain());
    assert!(!talk.plain().contains("did not start the agent"), "{}", talk.plain());
}

#[test]
fn a_program_that_is_on_disk_keeps_its_thirty_seconds_and_the_old_question() {
    // Not a launcher: the agent itself, a program that only has `npx` in its arguments or in its name or in its folder's, and no program at all.
    for command in [vec!["/opt/fake/agent", "--acp"], vec!["/opt/fake/agent", "npx"], vec!["/opt/fake/npx-agent"], vec!["/opt/fake/bunx/agent"], vec![]] {
        let words: Vec<String> = command.iter().map(|word| word.to_string()).collect();
        let mut talk = Talk::new(Options { command: words, ..chatty() });
        talk.ev(Ev::Start);
        talk.later(Duration::from_secs(25));
        talk.ev(Ev::Tick);
        assert_eq!(talk.exit, None, "{command:?}: {}", talk.plain());
        talk.later(Duration::from_secs(10));
        talk.ev(Ev::Tick);
        assert_eq!(talk.exit, Some(1), "{command:?}: {}", talk.plain());
        assert_eq!(told_wrong(&talk), [OLD_QUESTION], "{command:?}");
        assert!(!talk.plain().contains("still starting"), "{command:?}: {}", talk.plain());
    }
}

/// The card of a Thread that did not open reads the words through `plain_error`. Mended by build240 (his A710): the engine still says which launcher
/// gave up, and the usual cause, on the screen of the Terminal, but the card of the Thread says ONE sentence of its own and guesses no cause: the
/// launcher printed nothing that could stand behind `Details`, and a slow network is something that the engine does not know.
#[cfg(feature = "gui")]
#[test]
fn the_card_of_a_thread_that_a_launcher_did_not_start_says_so_in_one_sentence_and_guesses_no_cause() {
    for program in ["npx", "bunx", "pnpx", "uvx", "pipx"] {
        let resumed = silent_for(Options { resume: Some("sess-1".into()), ..launched(program) }, 125);
        let words = told_wrong(&resumed).pop().expect("the words of the failure");
        assert!(words.contains(&format!("`{program}` did not start the agent in 2m")), "{program}: the engine's own words are as they were: {words}");
        let plain = crate::chat_states::plain_error(&words);
        assert_eq!(plain.line, crate::chat_states::words::DID_NOT_START, "{program}");
        assert!(!plain.line.contains("network"), "{program}: {}", plain.line);
        assert_eq!(plain.details, "", "{program}: the launcher printed nothing, and the engine's guess is not the agent's words");
    }
}

// ---- build154, B1: an agent with no card of ours that a launcher fetches is told to the Thread as it is for an adapter that Cursio installs itself

/// An agent that a person added from the registry (`npx -y @alpha/agent@1.2.3 --acp`): no card of Cursio's knows its package, so `adapters` puts
/// nothing on the computer for it and `npx` fetches it when it starts; the Thread is given the name that the line of the agent carries (`--name`).
fn added(program: &str) -> Options {
    Options { command: vec![program.into(), "-y".into(), "@alpha/agent@1.2.3".into(), "--acp".into()], name: Some("Alpha Agent".into()), ..chatty() }
}

/// What the Thread was told of the seconds that go by while the agent is got ready, in the order it was told.
fn preparing_told(talk: &Talk) -> Vec<(String, u32)> {
    talk.chat.iter().filter_map(|event| if let chat::Event::Preparing { who, secs } = event { Some((who.clone(), *secs)) } else { None }).collect()
}

/// What a window that heard all of it holds: the log that the Thread is drawn from.
fn window_of(talk: &Talk) -> chat::ChatLog {
    let mut log = chat::ChatLog::default();
    for event in &talk.chat {
        log.apply(event.clone());
    }
    log
}

#[test]
fn an_agent_that_a_launcher_fetches_and_that_has_no_card_is_told_to_the_thread_as_getting_ready_from_the_third_second() {
    let mut talk = Talk::new(added("npx"));
    talk.ev(Ev::Start);
    // A start that answers within the second or two that `npx` takes when it has the package already says nothing of it.
    talk.later(Duration::from_millis(2300));
    talk.ev(Ev::Tick);
    assert!(preparing_told(&talk).is_empty(), "{:?}", talk.chat);
    // From the third second it is told, once for each second that goes by, whatever the number of ticks in it.
    talk.later(Duration::from_millis(700));
    talk.ev(Ev::Tick);
    talk.ev(Ev::Tick);
    assert_eq!(preparing_told(&talk), [("Alpha Agent".to_string(), 3)], "{:?}", talk.chat);
    talk.later(Duration::from_secs(1));
    talk.ev(Ev::Tick);
    assert_eq!(preparing_told(&talk), [("Alpha Agent".to_string(), 3), ("Alpha Agent".to_string(), 4)], "{:?}", talk.chat);
    // The window has the count, in the words that the Thread draws for the first install of an adapter.
    let log = window_of(&talk);
    assert_eq!(log.preparing, Some(("Alpha Agent".to_string(), 4)));
    assert_eq!(crate::adapters::preparing_line(&log.who, 4), "Getting Alpha Agent ready (first time only)\u{2026} 4s");
    // It is no row of the conversation, so the line `Starting NAME...` that it stands in the place of is not taken away by it.
    assert!(!talk.chat.iter().any(|event| matches!(event, chat::Event::Note { .. } | chat::Event::Over)), "{:?}", talk.chat);
    // The agent answers: no more is told of getting it ready, and the window's line of the count ends with the answer, not with the session.
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "alpha"}, "agentCapabilities": {}, "authMethods": []}}));
    assert_eq!(window_of(&talk).preparing, None, "{:?}", talk.chat);
    let told = preparing_told(&talk).len();
    talk.later(Duration::from_secs(30));
    talk.ev(Ev::Tick);
    assert_eq!(preparing_told(&talk).len(), told, "{:?}", talk.chat);
}

#[test]
fn the_other_starts_are_told_no_such_thing() {
    // The adapter that a card names is made ready by `adapters` before the agent starts, and it tells its own seconds (the one that is started
    // through `npx` as it was given is told by the engine when it is told so: `npx_first_start.rs`); a program on the disk fetches
    // nothing; a pane that is no Thread has no window to tell (it has the screen's own line of a launcher that is past 30 s); and a package that
    // follows the newest asks the registry at every start, so `first time only` is not true of it and it is told as before: nothing.
    let unpinned = |package: &str| Options { command: vec!["npx".into(), "-y".into(), package.into(), "--acp".into()], name: Some("Alpha Agent".into()), ..chatty() };
    for (name, options) in [
        ("an adapter of a card", launched("npx")),
        ("a program on the disk", Options { command: vec!["/opt/fake/agent".into(), "--acp".into()], name: Some("Alpha Agent".into()), ..chatty() }),
        ("a terminal", Options { chat: false, ..added("npx") }),
        ("a package with no version", unpinned("@alpha/agent")),
        ("the newest", unpinned("@alpha/agent@latest")),
        ("a range", unpinned("@alpha/agent@^1.2.0")),
    ] {
        let mut talk = Talk::new(options);
        talk.ev(Ev::Start);
        for _ in 0..6 {
            talk.later(Duration::from_secs(1));
            talk.ev(Ev::Tick);
        }
        assert!(preparing_told(&talk).is_empty(), "{name}: {:?}", talk.chat);
    }
}

#[test]
fn every_launcher_is_told_the_same_and_a_line_with_no_name_is_told_by_its_program() {
    for program in ["npx", "bunx", "pnpx", "uvx", "pipx", "/opt/homebrew/bin/npx"] {
        let mut talk = Talk::new(added(program));
        talk.ev(Ev::Start);
        talk.later(Duration::from_secs(4));
        talk.ev(Ev::Tick);
        assert_eq!(preparing_told(&talk), [("Alpha Agent".to_string(), 4)], "{program}: {:?}", talk.chat);
    }
    // The version of a Python package is named with two equal signs.
    let mut talk = Talk::new(Options { command: vec!["uvx".into(), "kimi-cli==1.9.0".into(), "acp".into()], name: Some("Kimi".into()), ..chatty() });
    talk.ev(Ev::Start);
    talk.later(Duration::from_secs(4));
    talk.ev(Ev::Tick);
    assert_eq!(preparing_told(&talk), [("Kimi".to_string(), 4)], "{:?}", talk.chat);
    // A line that was typed by hand (`cursio acp -- npx -y something@1.0.0`) has no name: the Thread calls the agent what the engine does till
    // it says who it is, which is `Starting npx...` there already, and the count follows it.
    let mut talk = Talk::new(Options { name: None, ..added("npx") });
    talk.ev(Ev::Start);
    talk.later(Duration::from_secs(4));
    talk.ev(Ev::Tick);
    assert_eq!(preparing_told(&talk), [("npx".to_string(), 4)], "{:?}", talk.chat);
}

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
        ["`npx` did not start the agent in 2m: a slow or missing network is the usual cause. It asks the npm registry when it starts and downloads a new release first. Resume Thread tries again."]
    );
    // A launcher of Python's packages asks Python's index.
    assert_eq!(
        told_wrong(&silent_for(launched("uvx"), 125)),
        ["`uvx` did not start the agent in 2m: a slow or missing network is the usual cause. It asks PyPI when it starts and downloads a new release first. Resume Thread tries again."]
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
    // A Thread that goes back to a session fails into a card whose button is `Try again`; a new one, into a band whose button is `Resume Thread`
    // (`chat_states::ended`). The program stays for the window to let go of when a session was asked for, so there is no exit here.
    let resumed = silent_for(Options { resume: Some("sess-1".into()), ..launched("npx") }, 125);
    assert_eq!(resumed.exit, None, "{}", resumed.plain());
    assert_eq!(
        told_wrong(&resumed),
        ["`npx` did not start the agent in 2m: a slow or missing network is the usual cause. It asks the npm registry when it starts and downloads a new release first. Try again starts it once more."]
    );
    let new = silent_for(launched("npx"), 125);
    assert!(told_wrong(&new)[0].ends_with(" Resume Thread tries again."), "{:?}", told_wrong(&new));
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

/// The card of a Thread that did not open reads the words through `plain_error` and keeps the first sentence of them as its one line (cut
/// at 84 characters, and with the keyword rules of a classifier that turns some words into others): the line must be the cause, whole.
#[cfg(feature = "gui")]
#[test]
fn the_card_of_a_thread_that_did_not_open_says_the_launcher_and_the_usual_cause_in_its_one_line() {
    for program in ["npx", "bunx", "pnpx", "uvx", "pipx"] {
        let resumed = silent_for(Options { resume: Some("sess-1".into()), ..launched(program) }, 125);
        let words = told_wrong(&resumed).pop().expect("the words of the failure");
        let plain = crate::chat_states::plain_error(&words);
        assert_eq!(plain.line, format!("`{program}` did not start the agent in 2m: a slow or missing network is the usual cause"), "{program}");
        assert!(plain.line.chars().count() <= 84, "{program}: {}", plain.line);
        // The rest is what `Details` holds, as it was said.
        assert_eq!(plain.details, words, "{program}");
    }
}

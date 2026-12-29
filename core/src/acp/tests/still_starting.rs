//! A character typed at the screen of a Thread's own program while its agent starts is not lost in silence (b73). The engine reads no
//! characters until the agent is up (`Engine::key`: in `Init`, `Auth` and `Session` it keeps a paste and an Enter and drops the rest), so
//! the first one that it drops says, once for each start, that the agent is still starting. Who loses text this way: only a person at the
//! program's own screen (the Terminal face of the pane, or `cursio acp` run by hand). The Thread of a window keeps what is typed in its
//! field and cannot send until the agent is usable, so it loses nothing; and it is told nothing here, for any row in its log takes away its
//! line of the start (`Starting NAME...` is drawn while the log is empty), as it is for the launcher's `still starting` line.

use super::*;

const STILL: &str = "Still starting. Type again in a moment.";

/// What the program's own screen says of a start that is not over, as a person reads it.
fn said(talk: &Talk) -> usize {
    talk.plain().matches(STILL).count()
}

/// What an agent answers `initialize` with, offering the ways of signing in that `methods` lists.
fn hello(methods: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "fake"}, "agentCapabilities": {}, "authMethods": methods}})
}

/// A conversation in the phase `phase` of the start, with the method that the agent was last asked, which says which phase that is.
fn starting_in(phase: &str) -> Talk {
    let oauth = json!([{"id": "oauth", "name": "Log in with Google"}]);
    let mut talk = Talk::new(if phase == "auth" { Options { auth: Some("oauth".into()), ..chatty() } } else { chatty() });
    talk.ev(Ev::Start);
    match phase {
        "init" => assert_eq!(talk.sent_methods(), ["initialize"]),
        "session" => {
            talk.hears(hello(json!([])));
            assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
        }
        "auth" => {
            talk.hears(hello(oauth));
            assert_eq!(talk.sent_methods(), ["initialize", "authenticate"]);
        }
        other => panic!("no phase {other}"),
    }
    talk
}

#[test]
fn the_first_character_dropped_in_each_phase_of_the_start_says_so_once_and_the_thread_is_told_nothing() {
    for phase in ["init", "session", "auth"] {
        let mut talk = starting_in(phase);
        assert_eq!(said(&talk), 0, "{phase}: nothing is said before a character is dropped: {}", talk.plain());
        let told = talk.chat.clone();
        talk.types(b"h");
        assert_eq!(said(&talk), 1, "{phase}: {}", talk.plain());
        assert!(talk.plain().lines().any(|line| line.trim() == STILL), "{phase}: the words are a line of their own: {}", talk.plain());
        // Once, not for each key: the person who goes on typing is not answered again and again.
        talk.types(b"ello, are you there?");
        talk.later(Duration::from_secs(5));
        talk.types(b"?");
        assert_eq!(said(&talk), 1, "{phase}: {}", talk.plain());
        // The Thread is told nothing of it: a note would take away the line of the start that stands where the log is empty.
        assert_eq!(talk.chat, told, "{phase}");
        assert_eq!(talk.exit, None, "{phase}");
    }
}

#[test]
fn what_is_kept_or_meant_for_the_program_says_nothing_of_the_start() {
    for phase in ["init", "session", "auth"] {
        // A paste is kept for when the agent is up, an Enter has nothing to send, and Ctrl-C lets go: none of them is a character that is lost.
        let mut talk = starting_in(phase);
        talk.types(b"\x1b[200~pasted words\x1b[201~");
        talk.types(b"\r");
        assert_eq!(said(&talk), 0, "{phase}: {}", talk.plain());
        talk.types(b"\x03");
        assert_eq!(talk.exit, Some(130), "{phase}");
        assert_eq!(said(&talk), 0, "{phase}: {}", talk.plain());
    }
}

#[test]
fn a_thread_that_is_up_has_the_line_for_its_text_and_says_nothing_of_the_start() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.types(b"hello");
    assert_eq!(said(&talk), 0, "{}", talk.plain());
    // And one that said it while it started does not say it after.
    let mut talk = starting_in("init");
    talk.types(b"x");
    assert_eq!(said(&talk), 1);
    talk.hears(hello(json!([])));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    assert!(talk.chat.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "{:?}", talk.chat);
    talk.types(b"y");
    assert_eq!(said(&talk), 1, "{}", talk.plain());
}

#[test]
fn a_sign_in_at_the_terminal_says_nothing_of_the_start_and_the_start_that_follows_it_says_it_again() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.types(b"a");
    assert_eq!(said(&talk), 1, "{}", talk.plain());
    // The agent wants signing in, at the terminal: the person is asked, and chooses the way that is run where they are.
    talk.hears(pi_hello(1));
    talk.hears(wants_signing_in(2));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!(talk.logins.len(), 1);
    // The terminal is the sign-in's, and what is typed there is typed to it: the engine does not say that it is starting.
    let written = talk.screen.len();
    talk.types(b"b");
    assert_eq!((said(&talk), talk.screen.len()), (1, written), "{}", talk.plain());
    // It ended well: the agent is begun again, and that is another start, which says it once more.
    talk.ev(Ev::LoginDone(Ok(())));
    assert_eq!(talk.sent_methods().last().map(String::as_str), Some("initialize"));
    talk.types(b"c");
    assert_eq!(said(&talk), 2, "{}", talk.plain());
    talk.types(b"d");
    assert_eq!(said(&talk), 2, "{}", talk.plain());
}

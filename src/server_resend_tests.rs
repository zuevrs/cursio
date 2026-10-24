//! A window's own `Resend` is not a person at the keys. The server marks every write that a window sends as a person typing
//! (`PaneInner::last_human_key_at`), and an agent's prompt (`agent start --prompt`, `agent prompt`, `cursio send`) is refused for the
//! next five seconds ("the user is typing in that pane", exit 5). A window asks a Thread to tell its conversation again
//! (`chat::Input::Resend`) when it first hears one that began before it was there and when its link to the server comes back, and that
//! is just when an agent has started the Thread and is about to say its first prompt: the prompt was refused for a key that nobody
//! typed (b110). The panes are the server's test panes (no program, no terminal), and the two connections are socket pairs that the
//! server serves as it serves a window and a command line.

use super::*;

/// What a Thread shows when its engine is ready for a prompt (`control::THREAD_READY` is in it).
const READY: &str = "Agent \u{b7} ~/p\r\nCtrl-C stops what it is doing \u{b7} Ctrl-D leaves\r\n";

/// How long a test waits for the server to pass a write on: the write is in the pane's channel as soon as the server has read its frame.
const WITHIN: Duration = Duration::from_secs(5);

/// A Thread's pane (2) under an agent's pane (1), the agent's connection to the server (a command line, which asks) and a window's
/// (which writes into the pane). What is written into pane 2 comes out of `heard`, in the order it was written.
struct Seat {
    server: Arc<Server>,
    agent: Line,
    window: Line,
    heard: mpsc::Receiver<Vec<u8>>,
}

fn seated() -> Seat {
    let server = Server::new_test_server();
    let _agent = server.add_test_pane(1, None, "cursio", Some("claude"));
    let heard = server.add_test_pane(2, Some(1), "cursio", Some("agent"));
    server.feed_test_pane(2, READY);
    let connect = || {
        let (client, serving) = UnixStream::pair().unwrap();
        let on = server.clone();
        std::thread::spawn(move || on.serve(serving));
        Line::over(client).unwrap()
    };
    let (agent, window) = (connect(), connect());
    Seat { server: server.clone(), agent, window, heard }
}

/// What a window writes when it asks a Thread to tell its conversation again, as it is written (`Terminal::write`).
fn resend() -> Vec<u8> {
    crate::chat::input_command(&crate::chat::Input::Resend).into_bytes()
}

impl Seat {
    /// The window writes `bytes` into pane 2: one frame for each write (`Session::input`). Returns once the server has passed them on
    /// to the pane, which it does after it has marked the pane, or left it unmarked, as one that a person types in.
    fn window_writes(&mut self, bytes: &[u8]) {
        self.window.stream.write_all(&wire::input(2, bytes)).unwrap();
        let passed = self.heard.recv_timeout(WITHIN).expect("the server passes a window's write on to the pane");
        assert_eq!(passed, bytes, "what the window wrote reaches the program as it was written");
    }

    /// The agent in pane 1 says `text` to pane 2, as `cursio agent prompt` does, and the server's answer.
    fn agent_says(&mut self, text: &str) -> Reply {
        self.agent
            .call(&Request::Say { pane: 2, text: text.into(), enter: false, from: Some(1), when_idle: false, force: false })
            .unwrap()
    }

    /// Whether the server counts pane 2 as one that a person is typing in.
    fn person_is_typing(&self) -> bool {
        lock(&self.server.pane(2).expect("pane 2").inner).last_human_key_at.is_some()
    }
}

/// The refusal of an agent's prompt to a pane that a person is typing in, word for word (the table of `decide_input` has it too).
const TYPING: &str = "refused: the user is typing in that pane; pass --when idle to queue until idle";

#[test]
fn an_agents_prompt_is_not_refused_for_the_resend_that_a_window_wrote_just_before() {
    let mut seat = seated();
    seat.window_writes(&resend());
    assert!(!seat.person_is_typing(), "a window's own Resend marked the pane as one that a person types in");
    assert_eq!(seat.agent_says("do the work"), Reply::Ok, "a Resend is not a person typing");
    assert_eq!(seat.heard.recv_timeout(WITHIN), Ok(b"do the work".to_vec()), "the prompt is typed into the pane");
}

#[test]
fn agent_start_with_a_prompt_says_it_to_a_thread_that_its_window_has_just_asked_to_tell_its_conversation_again() {
    // `cursio agent start --prompt` from the agent in pane 1: the Thread shows that it is ready, and the prompt is said at once.
    let mut seat = seated();
    seat.window_writes(&resend());
    let said = control::agent_start_prompt_from(&mut seat.agent, Some(1), 2, "do the work", false, Some(Duration::from_secs(3)));
    assert_eq!(said, Ok(0), "the prompt was refused for a Resend that no person typed");
    assert_eq!(seat.heard.recv_timeout(WITHIN), Ok(b"do the work".to_vec()));
    // And its Return, a moment later.
    assert_eq!(seat.heard.recv_timeout(WITHIN), Ok(b"\r".to_vec()));
}

#[test]
fn agent_prompt_says_it_to_a_thread_that_its_window_has_just_asked_to_tell_its_conversation_again() {
    let mut seat = seated();
    seat.window_writes(&resend());
    let said = control::prompt_agent_once_up((&mut seat.agent, Some(1)), 2, "do the work", false, None, false, false, false);
    assert_eq!(said, Ok(0), "the prompt was refused for a Resend that no person typed");
    assert_eq!(seat.heard.recv_timeout(WITHIN), Ok(b"do the work".to_vec()));
}

#[test]
fn a_key_that_a_person_types_still_refuses_an_agents_prompt() {
    let mut seat = seated();
    assert!(!seat.person_is_typing(), "nobody has typed yet");
    seat.window_writes(b"x");
    assert!(seat.person_is_typing());
    assert_eq!(seat.agent_says("do the work"), Reply::Error { pane: Some(2), message: TYPING.into() });
    assert!(seat.heard.try_recv().is_err(), "nothing was typed into a pane that a person types in");
}

#[test]
fn what_a_person_sends_from_the_thread_still_refuses_an_agents_prompt() {
    // The window writes these as the person acts in the Thread (a message, Stop): they are not the window's own.
    let sent = [
        crate::chat::Input::Say { text: "and the tests".into(), files: Vec::new() },
        crate::chat::Input::Cancel,
        crate::chat::Input::Answer { ask: 1, choice: Some(0) },
    ];
    for input in sent {
        let mut seat = seated();
        seat.window_writes(crate::chat::input_command(&input).as_bytes());
        assert_eq!(seat.agent_says("do the work"), Reply::Error { pane: Some(2), message: TYPING.into() }, "{input:?}");
    }
}

#[test]
fn only_the_whole_resend_command_is_taken_for_the_windows_own() {
    let whole = resend();
    assert!(is_resend(&whole), "the command as the window writes it");
    // Whatever else comes near it is a person's, as every write was before: the guard keeps all it kept.
    let cases = [
        ("nothing", Vec::new()),
        ("a key", b"x".to_vec()),
        ("its first half", whole[..whole.len() / 2].to_vec()),
        ("it without its last byte", whole[..whole.len() - 1].to_vec()),
        ("it with a key after it", [whole.as_slice(), b"x"].concat()),
        ("it with a key before it", [b"x", whole.as_slice()].concat()),
        ("two of it in one write", [whole.as_slice(), whole.as_slice()].concat()),
        ("another command of the window", crate::chat::input_command(&crate::chat::Input::Cancel).into_bytes()),
        ("a message that says the word", crate::chat::input_command(&crate::chat::Input::Say { text: "resend".into(), files: Vec::new() }).into_bytes()),
    ];
    for (what, bytes) in cases {
        assert!(!is_resend(&bytes), "{what} is not the window's own Resend");
    }
}

#[test]
fn a_resend_neither_makes_the_mark_of_a_person_typing_nor_takes_it_away() {
    // A person types and then the window asks for the conversation again: the person was typing, and still is.
    let mut seat = seated();
    seat.window_writes(b"x");
    seat.window_writes(&resend());
    assert!(seat.person_is_typing(), "a Resend took away the mark of a person who typed");
    assert_eq!(seat.agent_says("do the work"), Reply::Error { pane: Some(2), message: TYPING.into() });
    // And the other way round: a key after a Resend counts as any key does.
    let mut seat = seated();
    seat.window_writes(&resend());
    seat.window_writes(b"x");
    assert_eq!(seat.agent_says("do the work"), Reply::Error { pane: Some(2), message: TYPING.into() });
}

//! A window's own `Resend` is not a person at the keys. The server marks every write that a window sends as a person typing
//! (`PaneInner::last_human_key_at`), and an agent's prompt (`agent start --prompt`, `agent prompt`, `cursio send`) is refused for the
//! next five seconds ("the user is typing in that pane", exit 5). A window asks a Thread to tell its conversation again
//! (`chat::Input::Resend`) when it first hears one that began before it was there and when its link to the server comes back, and that
//! is just when an agent has started the Thread and is about to say its first prompt: the prompt was refused for a key that nobody
//! typed (b110). The reports of focus that a window writes (`ESC [ I`, `ESC [ O`) are not typing either, and a pane that only got a
//! `Resend` or lost focus is not the one that `panes.focused` names (b135: `server::window_write`). The panes are the server's test
//! panes (no program, no terminal), and the two connections are socket pairs that the server serves as it serves a window and a command line.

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
    // b181 mended this pin to the NEW fact: the caller is the agent in pane 1, so the prompt is typed with its mark in front (`control::tagged`).
    assert_eq!(seat.heard.recv_timeout(WITHIN), Ok(b"[cursio: from pane 1 (pane-1)] do the work".to_vec()));
    // And its Return, a moment later.
    assert_eq!(seat.heard.recv_timeout(WITHIN), Ok(b"\r".to_vec()));
}

#[test]
fn agent_prompt_says_it_to_a_thread_that_its_window_has_just_asked_to_tell_its_conversation_again() {
    let mut seat = seated();
    seat.window_writes(&resend());
    let said = control::prompt_agent_once_up((&mut seat.agent, Some(1)), 2, "do the work", false, None, false, false, false);
    assert_eq!(said, Ok(0), "the prompt was refused for a Resend that no person typed");
    // b181 mended this pin to the NEW fact: the caller is the agent in pane 1, so the prompt is typed with its mark in front (`control::tagged`).
    assert_eq!(seat.heard.recv_timeout(WITHIN), Ok(b"[cursio: from pane 1 (pane-1)] do the work".to_vec()));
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

// ---- the focus reports of a window (b135) -------------------------------------------------------------------------------------------
//
// The window writes `ESC [ I` into a pane when the pane gains focus and `ESC [ O` when it loses it, if the program in it asked to hear of
// that (mode 1004: `Terminal::focus_changed`). They travel as any write does, so the server took each for a key: an agent's prompt within
// five seconds of a change of focus was refused as typing, and `panes.focused` of the plugin API named the pane of the last frame of any
// kind, so a Resend, or the report of the pane that LOST focus, made that pane the focused one.

/// What a window writes when a pane gains focus, and when it loses it.
const FOCUS_IN: &[u8] = b"\x1b[I";
const FOCUS_OUT: &[u8] = b"\x1b[O";

impl Seat {
    /// A second Thread under the agent's pane, pane 3, with what is written into it: a window that attaches to several at once.
    fn with_a_second_thread(&self) -> mpsc::Receiver<Vec<u8>> {
        let heard = self.server.add_test_pane(3, Some(1), "cursio", Some("agent"));
        self.server.feed_test_pane(3, READY);
        heard
    }

    /// The window writes `bytes` into `pane`, which is heard by `heard`: as `window_writes` does for pane 2.
    fn window_writes_into(&mut self, pane: u32, heard: &mpsc::Receiver<Vec<u8>>, bytes: &[u8]) {
        self.window.stream.write_all(&wire::input(pane, bytes)).unwrap();
        let passed = heard.recv_timeout(WITHIN).expect("the server passes a window's write on to the pane");
        assert_eq!(passed, bytes, "what the window wrote reaches the program as it was written");
    }

    /// The pane that the server names as the focused one, which is what `panes.focused` tells a plugin.
    fn focused(&self) -> Option<u64> {
        let told = self.server.handle_plugin_call("test", crate::plugin_proto::HostCall::PanesFocused).expect("panes.focused answers");
        told["pane"].as_u64()
    }
}

#[test]
fn the_focus_reports_that_a_window_writes_are_not_a_person_typing() {
    for (what, report) in [("a focus-in", FOCUS_IN), ("a focus-out", FOCUS_OUT)] {
        let mut seat = seated();
        seat.window_writes(report);
        assert!(!seat.person_is_typing(), "{what} marked the pane as one that a person types in");
        assert_eq!(seat.agent_says("do the work"), Reply::Ok, "{what} is not a person typing");
        assert_eq!(seat.heard.recv_timeout(WITHIN), Ok(b"do the work".to_vec()), "the prompt is typed into the pane after {what}");
    }
}

#[test]
fn agent_start_with_a_prompt_says_it_to_a_thread_whose_pane_has_just_lost_focus() {
    // The person left the pane a moment ago (a click elsewhere, a switch to another window): `cursio agent start --prompt` says its prompt.
    let mut seat = seated();
    seat.window_writes(FOCUS_OUT);
    let said = control::agent_start_prompt_from(&mut seat.agent, Some(1), 2, "do the work", false, Some(Duration::from_secs(3)));
    assert_eq!(said, Ok(0), "the prompt was refused for a focus report that no person typed");
    // b181 mended this pin to the NEW fact: the caller is the agent in pane 1, so the prompt is typed with its mark in front (`control::tagged`).
    assert_eq!(seat.heard.recv_timeout(WITHIN), Ok(b"[cursio: from pane 1 (pane-1)] do the work".to_vec()));
}

#[test]
fn a_focus_report_neither_makes_the_mark_of_a_person_typing_nor_takes_it_away() {
    // A person types and then the pane loses focus: the person was typing, and still is.
    let mut seat = seated();
    seat.window_writes(b"x");
    seat.window_writes(FOCUS_OUT);
    assert!(seat.person_is_typing(), "a focus report took away the mark of a person who typed");
    assert_eq!(seat.agent_says("do the work"), Reply::Error { pane: Some(2), message: TYPING.into() });
    // And the other way round: a key after a focus report counts as any key does.
    let mut seat = seated();
    seat.window_writes(FOCUS_IN);
    seat.window_writes(b"x");
    assert_eq!(seat.agent_says("do the work"), Reply::Error { pane: Some(2), message: TYPING.into() });
}

#[test]
fn a_resend_does_not_make_a_pane_the_focused_one() {
    // A window that attaches to several Threads asks each of them, one after the other, to tell its conversation again. It says nothing
    // of where the person is.
    let mut seat = seated();
    let heard3 = seat.with_a_second_thread();
    let before = seat.focused();
    seat.window_writes(&resend());
    seat.window_writes_into(3, &heard3, &resend());
    assert_eq!(seat.focused(), before, "a Resend moved the focused pane to the last Thread that was asked to tell its conversation again");
}

#[test]
fn the_pane_that_gained_focus_is_the_focused_one_in_whichever_order_the_two_reports_come() {
    // A window tells the pane that lost focus and the one that gained it in the order its views are notified in, which is not told.
    let mut seat = seated();
    let heard3 = seat.with_a_second_thread();
    seat.window_writes(FOCUS_IN);
    assert_eq!(seat.focused(), Some(2), "a pane that gained focus is the focused one");
    seat.window_writes_into(3, &heard3, FOCUS_IN);
    seat.window_writes(FOCUS_OUT);
    assert_eq!(seat.focused(), Some(3), "the pane that lost focus after the other gained it was named the focused one");
    seat.window_writes_into(3, &heard3, FOCUS_OUT);
    seat.window_writes(FOCUS_IN);
    assert_eq!(seat.focused(), Some(2), "and in the other order");
    // The last pane that had focus is still the one named when nothing has said that another gained it.
    seat.window_writes(FOCUS_OUT);
    assert_eq!(seat.focused(), Some(2), "a pane that lost focus, with no other to gain it, is still the last that had it");
}

#[test]
fn only_the_whole_focus_report_is_taken_for_the_windows_own() {
    // The server tells a write by its exact bytes, as `is_resend` does (its test is above): what comes near them is a person's, as every write was.
    assert_eq!(window_write(&resend()), WindowWrite::Resend);
    assert_eq!(window_write(FOCUS_IN), WindowWrite::FocusIn);
    assert_eq!(window_write(FOCUS_OUT), WindowWrite::FocusOut);
    let near = [
        ("nothing", Vec::new()),
        ("a key", b"x".to_vec()),
        ("the escape key", b"\x1b".to_vec()),
        ("the start of a report", b"\x1b[".to_vec()),
        ("an arrow key", b"\x1b[A".to_vec()),
        ("a report with a key after it", [FOCUS_IN, b"x"].concat()),
        ("a report with a key before it", [b"x", FOCUS_OUT].concat()),
        ("two reports in one write", [FOCUS_IN, FOCUS_OUT].concat()),
        ("a report that names a modifier", b"\x1b[1;5I".to_vec()),
        ("a report inside a paste", [b"\x1b[200~".as_slice(), FOCUS_IN, b"\x1b[201~"].concat()),
        ("a report in lower case", b"\x1b[i".to_vec()),
    ];
    for (what, bytes) in near {
        assert_eq!(window_write(&bytes), WindowWrite::Keys, "{what} is not the window's own report");
    }
    // What each kind says to the server: whether a person typed, and whether the pane is the one the person is in.
    for (kind, typed, focused) in [
        (WindowWrite::Keys, true, true),
        (WindowWrite::FocusIn, false, true),
        (WindowWrite::FocusOut, false, false),
        (WindowWrite::Resend, false, false),
    ] {
        assert_eq!((kind.is_typing(), kind.says_focused()), (typed, focused), "{kind:?}");
    }
}

#[test]
fn a_key_that_a_person_types_makes_its_pane_the_focused_one() {
    let mut seat = seated();
    let heard3 = seat.with_a_second_thread();
    seat.window_writes_into(3, &heard3, b"x");
    assert_eq!(seat.focused(), Some(3));
    seat.window_writes(b"y");
    assert_eq!(seat.focused(), Some(2));
}

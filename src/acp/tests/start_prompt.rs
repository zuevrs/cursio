//! `cursio agent start --prompt` against the real engine (fix47, b64). The command waits for the Thread it started to be up and
//! then says the prompt into the pane. The engine drops the characters that come before it is ready to be asked (`Engine::key`),
//! so a wait that ends while the program has not yet drawn anything loses the prompt: the Thread says it is ready, and has no
//! user line in its conversation.

use super::*;
use crate::control::{agent_start_prompt_from, prompt_agent_from, prompt_agent_once_up};
use crate::server::{Line, Server};
use crate::os_socket::Stream as UnixStream;
use std::sync::mpsc::Receiver;

/// The two answers that bring an agent that was just started up (`Talk::up` without the start).
fn answered(talk: &mut Talk) {
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
        "agentCapabilities": {},
        "authMethods": [],
    }}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
}

/// What the engine has printed since `shown` is put into the pane, as what a program prints reaches the server.
fn show(server: &Server, talk: &Talk, shown: &mut usize) {
    server.feed_test_pane(2, &talk.screen[*shown..].replace('\n', "\r\n").replace("\r\r\n", "\r\n"));
    *shown = talk.screen.len();
}

/// What was written into the pane since is read by the engine as keys, as a terminal would hand them over.
fn hear(typed: &Receiver<Vec<u8>>, talk: &mut Talk) {
    while let Ok(bytes) = typed.try_recv() {
        talk.types(&bytes);
    }
}

fn is_the_prompt(event: &chat::Event) -> bool {
    matches!(event, chat::Event::User { text, .. } if text == "do the work")
}

#[test]
fn what_is_typed_before_a_thread_is_up_is_lost_as_keys_and_kept_as_a_paste() {
    // Plain keys, as a pane writes them while its program has not asked for pastes to be marked: the engine is not ready for them.
    let mut keys = Talk::new(chatty());
    keys.ev(Ev::Start);
    keys.types(b"do the work\r");
    answered(&mut keys);
    assert!(prompts_sent(&keys).is_empty(), "{:?}", prompts_sent(&keys));
    assert!(!keys.chat.iter().any(is_the_prompt), "{:?}", keys.chat);
    // A paste is kept, and is said when the agent is up: so the prompt is safe from the first line the program prints, and no
    // sooner (until then the pane does not mark pastes, and the server types the prompt as keys).
    let mut paste = Talk::new(chatty());
    paste.ev(Ev::Start);
    paste.types(b"\x1b[200~do the work\x1b[201~\r");
    answered(&mut paste);
    assert_eq!(prompts_sent(&paste), ["do the work"]);
}

#[test]
fn a_prompt_said_by_agent_start_to_a_thread_that_is_slow_to_start_ends_in_its_conversation() {
    // A pane that holds the command that was typed and nothing else: `cursio` is in front, and it has not printed a line.
    let server = Server::new_test_server();
    let _manager = server.add_test_pane(1, None, "cursio", Some("claude"));
    let typed = server.add_test_pane(2, Some(1), "cursio", Some("agent"));
    server.feed_test_pane(2, "% \"$CURSIO_BIN\" acp -- agent\r\n");
    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    let serving = server.clone();
    std::thread::spawn(move || serving.serve(server_stream));
    let call = std::thread::spawn(move || {
        let mut line = Line::over(client_stream).unwrap();
        agent_start_prompt_from(&mut line, None, 2, "do the work", false, Some(Duration::from_secs(3)))
    });

    // It is slow: what the program does at once takes two seconds and more, on a machine that is busy.
    std::thread::sleep(Duration::from_millis(2200));
    let mut talk = Talk::new(chatty());
    let mut shown = 0;
    // It begins as `cursio acp` does: it asks for pastes to be marked, and prints its first line.
    talk.ev(Ev::Start);
    server.feed_test_pane(2, "\x1b[?2004h");
    show(&server, &talk, &mut shown);
    // What was written into the pane before it read a key reaches it now.
    hear(&typed, &mut talk);
    // The agent answers, and the Thread is ready.
    answered(&mut talk);
    show(&server, &talk, &mut shown);

    let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(6));
    while std::time::Instant::now() < until && !talk.chat.iter().any(is_the_prompt) {
        hear(&typed, &mut talk);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(talk.chat.iter().any(is_the_prompt), "the Thread is ready and never saw the prompt: {:?}", talk.chat);
    assert_eq!(prompts_sent(&talk), ["do the work"]);
    assert_eq!(call.join().unwrap(), Ok(0));
}

// ---- b90: `agent start` returns the pane's number at once, and the next call is `agent prompt`

#[test]
fn a_prompt_said_at_once_after_agent_start_is_lost_by_a_thread_that_is_slow_to_start() {
    // THE FAULT of b90, with the real engine. `prompt_agent_from` alone waits for nothing (`agent prompt` is `prompt_agent_once_up`, and
    // the test below has it): the pane has not asked for pastes yet, so the prompt is typed as keys, and the engine drops the keys that it
    // is not ready for. The Thread comes up, ready, with no user line in its conversation.
    let server = Server::new_test_server();
    let _manager = server.add_test_pane(1, None, "cursio", Some("claude"));
    let typed = server.add_test_pane(2, Some(1), "cursio", Some("agent"));
    server.feed_test_pane(2, "% \"$CURSIO_BIN\" acp -- agent\r\n");
    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    let serving = server.clone();
    std::thread::spawn(move || serving.serve(server_stream));
    let mut line = Line::over(client_stream).unwrap();

    prompt_agent_from(&mut line, None, 2, "do the work", false, Some(Duration::from_secs(3))).unwrap();
    // The Thread begins as `cursio acp` does, and what was written into the pane before it read a key reaches it now.
    let mut talk = Talk::new(chatty());
    let mut shown = 0;
    talk.ev(Ev::Start);
    server.feed_test_pane(2, "\x1b[?2004h");
    show(&server, &talk, &mut shown);
    hear(&typed, &mut talk);
    answered(&mut talk);
    show(&server, &talk, &mut shown);
    // All of it was said at once, so nothing more is to come.
    std::thread::sleep(Duration::from_millis(300));
    hear(&typed, &mut talk);
    assert!(!talk.chat.iter().any(is_the_prompt), "the Thread kept a prompt that was typed to it as keys: {:?}", talk.chat);
    assert!(prompts_sent(&talk).is_empty(), "{:?}", prompts_sent(&talk));
}

#[test]
fn a_prompt_said_after_the_wait_of_agent_prompt_to_a_thread_that_is_slow_to_start_ends_in_its_conversation() {
    let server = Server::new_test_server();
    let _manager = server.add_test_pane(1, None, "cursio", Some("claude"));
    let typed = server.add_test_pane(2, Some(1), "cursio", Some("agent"));
    server.feed_test_pane(2, "% \"$CURSIO_BIN\" acp -- agent\r\n");
    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    let serving = server.clone();
    std::thread::spawn(move || serving.serve(server_stream));
    let call = std::thread::spawn(move || {
        let mut line = Line::over(client_stream).unwrap();
        // What `agent prompt` itself does: it waits for a Thread that has said nothing, and then says the prompt.
        prompt_agent_once_up((&mut line, None), 2, "do the work", false, Some(Duration::from_secs(3)), false, false, false)
    });

    // The Thread is slow, as in the test above: its screen stays still for longer than `SETTLE` (1.5 s), so a wait that looked only for
    // a still screen, as it does for a program in its own screen, would end here. Nothing is typed meanwhile.
    std::thread::sleep(Duration::from_millis(2200));
    assert!(typed.try_recv().is_err(), "something was typed into a Thread that had printed nothing");
    let mut talk = Talk::new(chatty());
    let mut shown = 0;
    talk.ev(Ev::Start);
    server.feed_test_pane(2, "\x1b[?2004h");
    show(&server, &talk, &mut shown);
    hear(&typed, &mut talk);
    answered(&mut talk);
    show(&server, &talk, &mut shown);

    let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(6));
    while std::time::Instant::now() < until && !talk.chat.iter().any(is_the_prompt) {
        hear(&typed, &mut talk);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(talk.chat.iter().any(is_the_prompt), "the Thread is ready and never saw the prompt: {:?}", talk.chat);
    assert_eq!(prompts_sent(&talk), ["do the work"]);
    assert_eq!(call.join().unwrap(), Ok(0));
}

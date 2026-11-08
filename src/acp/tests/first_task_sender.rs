//! The first task of a helper that a Manager starts (`fix204` t4, b910): `cursio agent start --prompt` says it into the helper's Thread through the same
//! `prompt_agent_from` that every later message goes through, so it carries the same mark (`control::tagged`) and the Thread reads the same sender back from it
//! (`control::untagged`, which `chat_ui::rows::user_row` draws as the head over the card; the first item of a Thread is a row like any other, and
//! `chat_ui::window_tests::sender_head` has its first item sent by a Manager). The tests of `start_prompt` call it with no caller, which is a person at a
//! command line, and a person's own words are never marked; these call it as an agent in a pane does, with the real engine in the loop and no real agent.

use super::*;
use crate::control::{agent_start_prompt_from, tagged, untagged};
use crate::server::{Line, Server};
use crate::os_socket::Stream as UnixStream;
use std::sync::mpsc::Receiver;

/// The two answers that bring an agent that was just started up.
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

/// What the helper's conversation is told the user said, when `caller` (the pane the command runs in, none for a person) starts it with "do the work".
fn first_row_when_started_by(caller: Option<u32>) -> Vec<String> {
    // The Manager is pane 1, which the test server names `pane-1`; the helper is pane 2, a Thread that has printed nothing yet.
    let server = Server::new_test_server();
    let _manager = server.add_test_pane(1, None, "cursio", Some("claude"));
    let typed = server.add_test_pane(2, Some(1), "cursio", Some("agent"));
    server.feed_test_pane(2, "% \"$CURSIO_BIN\" acp -- agent\r\n");
    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    let serving = server.clone();
    std::thread::spawn(move || serving.serve(server_stream));
    let call = std::thread::spawn(move || {
        let mut line = Line::over(client_stream).unwrap();
        agent_start_prompt_from(&mut line, caller, 2, "do the work", false, Some(Duration::from_secs(3)))
    });
    let mut talk = Talk::new(chatty());
    let mut shown = 0;
    talk.ev(Ev::Start);
    server.feed_test_pane(2, "\x1b[?2004h");
    show(&server, &talk, &mut shown);
    hear(&typed, &mut talk);
    answered(&mut talk);
    show(&server, &talk, &mut shown);
    let users = |talk: &Talk| -> Vec<String> {
        talk.chat.iter().filter_map(|event| if let chat::Event::User { text, .. } = event { Some(text.clone()) } else { None }).collect()
    };
    let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(6));
    while std::time::Instant::now() < until && users(&talk).is_empty() {
        hear(&typed, &mut talk);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(call.join().unwrap(), Ok(0));
    users(&talk)
}

#[test]
fn the_first_task_that_a_manager_starts_a_helper_with_carries_the_senders_mark_like_every_later_message() {
    let said = first_row_when_started_by(Some(1));
    assert_eq!(said, [tagged("do the work", Some(1), Some("pane-1"))], "the helper's first row is the Manager's, marked: {said:?}");
    // The Thread reads the sender back from it as it does for the later messages: the head is the pane, and the card has the words alone.
    let sender = untagged(&said[0]).expect("the first row names its sender");
    assert_eq!((sender.pane, sender.name, sender.words), (1, Some("pane-1"), "do the work"));
}

#[test]
fn the_first_task_that_a_person_starts_a_helper_with_has_no_mark() {
    let said = first_row_when_started_by(None);
    assert_eq!(said, ["do the work"], "a person at a command line is nobody's pane: {said:?}");
    assert_eq!(untagged(&said[0]), None);
}

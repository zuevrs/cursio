//! The questions that plugins ask a person, as the server routes them (`server_plugin_prompts.rs`, b2918): who is asked, that the first answer is the answer and the other windows close theirs,
//! that a window that joins late is told, and that the last window going away ends the question for the plugin.
//!
//! The server is a test server whose plugin host is a recording one: what the server tells the host is read from its end, and each window is a client whose queue is read.

use super::*;
use crate::plugin_host::{ClosesSent, Handle};
use crate::plugin_proto::prompt::{PromptAnswer, PromptItem, PromptReason, PromptSpec};

/// A window (`outside`) or a command line of the test server, seated, with the queue of what it is sent.
fn seat(server: &Server, id: u64, outside: bool) -> (Arc<Client>, mpsc::Receiver<Frame>) {
    let (out, queue) = mpsc::sync_channel::<Frame>(1024);
    let (stream, _far_end) = UnixStream::pair().expect("a pair of sockets");
    let client = Arc::new(Client { id, out, stream, alive: Arc::new(AtomicBool::new(true)), outside, native: false, feeds: AtomicBool::new(false), tabs: false, lag: Arc::new(Lag::default()) });
    lock(&server.clients).push(client.clone());
    (client, queue)
}

/// What a window was sent since it was last read, oldest first.
fn told(queue: &mpsc::Receiver<Frame>) -> Vec<Reply> {
    std::iter::from_fn(|| queue.try_recv().ok())
        .filter_map(|frame| {
            let mut bytes: &[u8] = &frame;
            match wire::read_raw(&mut bytes).ok()?.into_outgoing().ok()? {
                wire::Outgoing::Reply(reply) => Some(reply),
                _ => None,
            }
        })
        .collect()
}

fn server_with_recording_host() -> (Arc<Server>, ClosesSent) {
    let server = Server::new_test_server();
    let (host, sent) = Handle::recording();
    *lock(&server.plugins) = Some(host);
    (server, sent)
}

fn field() -> PromptSpec {
    PromptSpec { title: "Branch name".into(), placeholder: "feature/".into(), timeout: 300, ..PromptSpec::default() }
}

fn pick() -> PromptSpec {
    let item = |id: &str| PromptItem { id: id.into(), title: id.into(), ..PromptItem::default() };
    PromptSpec {
        title: "Which one?".into(),
        timeout: 300,
        pick: Some(crate::plugin_proto::prompt::PickSpec { items: vec![item("a"), item("b")], multiple: false, allow_other: false }),
        ..PromptSpec::default()
    }
}

fn says_text(value: &str) -> PromptAnswer {
    PromptAnswer::Text { value: value.into() }
}

#[test]
fn a_question_is_told_only_to_windows_that_said_they_draw_it() {
    let (server, _sent) = server_with_recording_host();
    let (able, able_queue) = seat(&server, 1, true);
    let (_older, older_queue) = seat(&server, 2, true);
    let (line, line_queue) = seat(&server, 3, false);
    server.handle(&able, Request::PluginPrompts);
    // A command line may say it too, and is still never asked: the question is for a person at a window.
    server.handle(&line, Request::PluginPrompts);
    assert_eq!(server.plugin_prompt_open("demo", 5, &field()), Ok(()));
    assert_eq!(told(&able_queue), [Reply::PluginPrompt { prompt: 5, plugin: "demo".into(), spec: field() }]);
    assert!(told(&older_queue).is_empty(), "a window that never said it draws questions is sent nothing it cannot read");
    assert!(told(&line_queue).is_empty(), "a command line is not a person at a window");
}

#[test]
fn no_window_is_no_client_and_windows_that_cannot_are_unsupported() {
    let (server, _sent) = server_with_recording_host();
    assert_eq!(server.plugin_prompt_open("demo", 1, &field()), Err(PromptReason::NoClient), "nothing is attached");
    let (_line, _line_queue) = seat(&server, 3, false);
    assert_eq!(server.plugin_prompt_open("demo", 2, &field()), Err(PromptReason::NoClient), "a command line is not a window");
    let (_older, older_queue) = seat(&server, 2, true);
    assert_eq!(server.plugin_prompt_open("demo", 3, &field()), Err(PromptReason::Unsupported), "a window is attached and cannot draw it");
    assert!(told(&older_queue).is_empty());
    // What was refused was never open: a window that says it can, now, is not told a question that nobody asked.
    let (able, able_queue) = seat(&server, 1, true);
    server.handle(&able, Request::PluginPrompts);
    assert!(told(&able_queue).is_empty());
}

#[test]
fn the_first_answer_is_the_answer_and_the_other_windows_close_theirs() {
    let (server, sent) = server_with_recording_host();
    let (first, first_queue) = seat(&server, 1, true);
    let (second, second_queue) = seat(&server, 2, true);
    server.handle(&first, Request::PluginPrompts);
    server.handle(&second, Request::PluginPrompts);
    assert_eq!(server.plugin_prompt_open("demo", 8, &field()), Ok(()));
    assert_eq!(told(&first_queue).len(), 1);
    assert_eq!(told(&second_queue).len(), 1);

    server.handle(&second, Request::PluginPromptAnswer { prompt: 8, answer: says_text("topic") });
    assert_eq!(sent.prompts(), [(8, Ok(says_text("topic")))]);
    assert_eq!(told(&first_queue), [Reply::PluginPromptClosed { prompt: 8 }], "the window that was not first closes its question");
    assert!(told(&second_queue).is_empty(), "the window that answered has closed its own");

    // The window that was slower answers a question that is over: the plugin was answered once.
    server.handle(&first, Request::PluginPromptAnswer { prompt: 8, answer: says_text("late") });
    assert!(sent.prompts().is_empty());
    assert!(told(&second_queue).is_empty());
}

#[test]
fn a_window_that_closes_the_question_closes_it_for_all() {
    let (server, sent) = server_with_recording_host();
    let (first, first_queue) = seat(&server, 1, true);
    let (second, second_queue) = seat(&server, 2, true);
    server.handle(&first, Request::PluginPrompts);
    server.handle(&second, Request::PluginPrompts);
    assert_eq!(server.plugin_prompt_open("demo", 3, &pick()), Ok(()));
    let _ = (told(&first_queue), told(&second_queue));
    server.handle(&first, Request::PluginPromptAnswer { prompt: 3, answer: PromptAnswer::Cancelled });
    assert_eq!(sent.prompts(), [(3, Ok(PromptAnswer::Cancelled))]);
    assert_eq!(told(&second_queue), [Reply::PluginPromptClosed { prompt: 3 }]);
}

#[test]
fn an_answer_from_a_connection_that_was_never_asked_or_to_another_question_changes_nothing() {
    let (server, sent) = server_with_recording_host();
    let (able, _able_queue) = seat(&server, 1, true);
    let (stranger, stranger_queue) = seat(&server, 2, true);
    server.handle(&able, Request::PluginPrompts);
    assert_eq!(server.plugin_prompt_open("demo", 4, &field()), Ok(()));
    // A connection that never said it draws the questions was never asked this one.
    server.handle(&stranger, Request::PluginPromptAnswer { prompt: 4, answer: says_text("not yours") });
    // And the number of a question that is not the one that is open names nothing.
    server.handle(&able, Request::PluginPromptAnswer { prompt: 99, answer: says_text("other") });
    assert!(sent.prompts().is_empty());
    assert!(told(&stranger_queue).is_empty());
    // The question is still open for the window that was asked.
    server.handle(&able, Request::PluginPromptAnswer { prompt: 4, answer: says_text("mine") });
    assert_eq!(sent.prompts(), [(4, Ok(says_text("mine")))]);
}

#[test]
fn a_window_that_joins_while_a_question_is_open_is_told_it() {
    let (server, _sent) = server_with_recording_host();
    let (first, _first_queue) = seat(&server, 1, true);
    server.handle(&first, Request::PluginPrompts);
    assert_eq!(server.plugin_prompt_open("demo", 6, &pick()), Ok(()));
    let (late, late_queue) = seat(&server, 2, true);
    server.handle(&late, Request::PluginPrompts);
    assert_eq!(told(&late_queue), [Reply::PluginPrompt { prompt: 6, plugin: "demo".into(), spec: pick() }]);
}

#[test]
fn the_host_ending_a_question_closes_it_on_every_window_once() {
    let (server, sent) = server_with_recording_host();
    let (first, first_queue) = seat(&server, 1, true);
    let (second, second_queue) = seat(&server, 2, true);
    server.handle(&first, Request::PluginPrompts);
    server.handle(&second, Request::PluginPrompts);
    assert_eq!(server.plugin_prompt_open("demo", 2, &field()), Ok(()));
    let _ = (told(&first_queue), told(&second_queue));
    server.plugin_prompt_close(2);
    assert_eq!(told(&first_queue), [Reply::PluginPromptClosed { prompt: 2 }]);
    assert_eq!(told(&second_queue), [Reply::PluginPromptClosed { prompt: 2 }]);
    // Said again (the timeout and the stop of a plugin both say it), it is not told again; and an answer that comes now is too late.
    server.plugin_prompt_close(2);
    assert!(told(&first_queue).is_empty());
    server.handle(&first, Request::PluginPromptAnswer { prompt: 2, answer: says_text("late") });
    assert!(sent.prompts().is_empty());
}

#[test]
fn the_last_window_going_away_ends_the_question_with_no_client_and_another_window_keeps_it_open() {
    let (server, sent) = server_with_recording_host();
    let (first, _first_queue) = seat(&server, 1, true);
    let (second, _second_queue) = seat(&server, 2, true);
    server.handle(&first, Request::PluginPrompts);
    server.handle(&second, Request::PluginPrompts);
    assert_eq!(server.plugin_prompt_open("demo", 7, &field()), Ok(()));
    server.forget_prompts_of(1);
    assert!(sent.prompts().is_empty(), "a window is left that can answer");
    server.forget_prompts_of(2);
    assert_eq!(sent.prompts(), [(7, Err(PromptReason::NoClient))]);
    // The question is over for good: a window that comes back is not told it, and is asked the next one.
    let (back, back_queue) = seat(&server, 3, true);
    server.handle(&back, Request::PluginPrompts);
    assert!(told(&back_queue).is_empty());
    assert_eq!(server.plugin_prompt_open("demo", 8, &field()), Ok(()));
    assert_eq!(told(&back_queue).len(), 1);
}

#[test]
fn the_questions_have_their_own_word_in_the_greeting_and_a_window_needs_it() {
    assert_eq!(wire::READS_PLUGIN_PROMPTS, "plugin_prompts");
    // Mended in b1704 to the new fact: `read_at` came after it, so it is no longer the last of the list, and it still stands after every word that came before it.
    let reads = wire::reads();
    let place = |word: &str| reads.iter().position(|read| read == word).expect("a word of the greeting");
    assert!(place("away") < place("plugin_prompts") && place("plugin_prompts") < place("read_at"), "every new word is put at the end of the list: {reads:?}");
    assert_eq!(Request::PluginPrompts.needs_read(), Some("plugin_prompts"));
    assert_eq!(Request::PluginPromptAnswer { prompt: 1, answer: PromptAnswer::Cancelled }.needs_read(), Some("plugin_prompts"));
    assert!(Request::PluginPrompts.is_plugin(), "a server that runs no plugins is not asked");
}

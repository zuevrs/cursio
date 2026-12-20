use super::*;

#[test]
fn a_window_is_told_how_the_conversation_goes() {
    let mut talk = Talk::new(chatty());
    talk.up();
    let told = talk.heard();
    assert!(matches!(&told[0], chat::Event::Hello { ready: false, .. }), "{told:?}");
    assert!(
        told.iter().any(|event| matches!(event,
            chat::Event::Hello { ready: true, who, cwd, session } if who == "Fake Agent 1.2" && cwd == "/work/project" && session.as_deref() == Some("s1"))),
        "{told:?}"
    );
    // What it says is a prompt, and the window hears it was taken up.
    talk.says(chat::Input::Say { text: "fix it".into(), files: vec![] });
    assert_eq!(talk.sent_methods().last().map(String::as_str), Some("session/prompt"));
    assert_eq!(talk.sent.last().unwrap()["params"]["prompt"][0]["text"], "fix it");
    assert_eq!(talk.heard(), [chat::Event::User { text: "fix it".into(), queued: false, files: vec![] }, chat::Event::Started]);
    talk.update(said("Looking "));
    talk.update(said("now."));
    talk.update(call("t1", "Read main.rs", "read", "in_progress"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed"}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    let told = talk.heard();
    assert_eq!(told[0], chat::Event::Said { text: "Looking ".into(), fresh: false });
    assert_eq!(told[1], chat::Event::Said { text: "now.".into(), fresh: false });
    assert!(
        matches!(&told[2], chat::Event::ToolBegan { id, title, kind, .. } if id == "t1" && title == "Read main.rs" && kind == "read"),
        "{told:?}"
    );
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Working { doing: Some(doing), .. } if doing == "Read main.rs")),
        "{told:?}"
    );
    assert!(told.iter().any(|event| matches!(event, chat::Event::ToolEnded { id, ok: true, .. } if id == "t1")), "{told:?}");
    assert!(matches!(told.last(), Some(chat::Event::Done { how: chat::How::Fine, .. })), "{told:?}");
    // And the screen of the pane has it all the same.
    assert!(talk.plain().contains("Looking now."), "{}", talk.plain());
}

#[test]
fn what_is_not_asked_for_is_not_said_and_what_a_window_says_is_not_heard() {
    let mut talk = Talk::new(options(true));
    talk.up();
    talk.says(chat::Input::Say { text: "hello".into(), files: vec![] });
    talk.says(chat::Input::Resend);
    talk.update(said("Hi"));
    assert!(talk.chat.is_empty(), "{:?}", talk.chat);
    assert!(!talk.sent_methods().contains(&"session/prompt".to_string()));
    // Not typed either: the screen has nothing of it.
    assert!(!talk.plain().contains("7701"), "{}", talk.plain());
}

#[test]
fn what_is_said_while_it_works_waits_and_is_taken_up_in_its_turn() {
    let mut talk = Talk::new(Options { prompt: Some("first".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "second".into(), files: vec![] });
    // MENDED to the new fact: after a change of its queue the program also names its lines (`QueueFacts`), so that a window can pick them by name.
    assert_eq!(talk.heard(), [chat::Event::User { text: "second".into(), queued: true, files: vec![] }, chat::queue_join::names_of(&[(1, "second")])]);
    assert_eq!(talk.sent_methods().iter().filter(|method| *method == "session/prompt").count(), 1);
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    let told = talk.heard();
    // One that waited is not told again as said: it is taken up.
    assert!(matches!(&told[0], chat::Event::Done { how: chat::How::Fine, .. }), "{told:?}");
    assert_eq!(told[1], chat::Event::Started);
    assert!(!told.iter().any(|event| matches!(event, chat::Event::User { .. })), "{told:?}");
    assert_eq!(talk.sent_methods().iter().filter(|method| *method == "session/prompt").count(), 2);
    assert_eq!(talk.sent.last().unwrap()["params"]["prompt"][0]["text"], "second");
}

#[test]
fn a_message_that_waits_is_taken_back_and_is_then_never_said_to_the_agent() {
    let mut talk = Talk::new(Options { prompt: Some("first".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "second".into(), files: vec![] });
    talk.says(chat::Input::Say { text: "third".into(), files: vec![] });
    talk.heard();
    // It is the place the window says that is taken back, and the window is told.
    talk.says(chat::Input::Unqueue { at: 1, text: "third".into() });
    // MENDED to the new fact: after a change of its queue the program also names its lines (`QueueFacts`), so that a window can pick them by name.
    assert_eq!(talk.heard(), [chat::Event::Unqueued { at: 1 }, chat::queue_join::names_of(&[(1, "second")])]);
    talk.says(chat::Input::Say { text: "third".into(), files: vec![] });
    talk.heard();
    // The hand was on its way while the one before was taken up: the words find it where it moved to.
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    talk.heard();
    talk.says(chat::Input::Unqueue { at: 1, text: "third".into() });
    // Nothing waits any more, and the window is told so by an empty list of names.
    assert_eq!(talk.heard(), [chat::Event::Unqueued { at: 0 }, chat::queue_join::names_of(&[])]);
    // What is not waiting (it is at work, or was taken back already) is nothing to take back.
    talk.says(chat::Input::Unqueue { at: 0, text: "third".into() });
    talk.says(chat::Input::Unqueue { at: 0, text: "second".into() });
    assert!(talk.heard().is_empty());
    talk.hears(json!({"jsonrpc": "2.0", "id": 4, "result": {"stopReason": "end_turn"}}));
    assert_eq!(prompts_sent(&talk), ["first", "second"]);
}

#[test]
fn stop_drops_what_waits_instead_of_starting_it_at_once() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.says(chat::Input::Say { text: "second".into(), files: vec![] });
    talk.says(chat::Input::Say { text: "third".into(), files: vec![] });
    talk.heard();
    talk.says(chat::Input::Cancel);
    let told = talk.heard();
    assert_eq!(told.iter().filter(|event| **event == chat::Event::Unqueued { at: 0 }).count(), 2, "{told:?}");
    assert!(talk.sent_methods().contains(&"session/cancel".to_string()), "{:?}", talk.sent_methods());
    assert!(talk.plain().contains("2 messages that waited were dropped"), "{}", talk.plain());
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    let told = talk.heard();
    assert!(matches!(told.last(), Some(chat::Event::Done { how: chat::How::Stopped, .. })), "{told:?}");
    assert!(!told.contains(&chat::Event::Started), "the next one is not begun: {told:?}");
    assert_eq!(prompts_sent(&talk), ["go"]);
    // What a window that comes later is told of it leaves nothing waiting.
    talk.says(chat::Input::Resend);
    let mut log = chat::ChatLog::default();
    for event in talk.heard() {
        log.apply(event);
    }
    assert!(!log.items.iter().any(|item| matches!(item, chat::Item::User { queued: true, .. })), "{:?}", log.describe());
    // The agent is free for what comes next: it is taken up at once.
    talk.says(chat::Input::Say { text: "after".into(), files: vec![] });
    assert_eq!(prompts_sent(&talk), ["go", "after"]);
}

#[test]
fn it_says_now_and_then_that_it_is_there_and_does_not_keep_what_it_says_so() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.ev(Ev::Tick);
    assert!(talk.heard().is_empty(), "not yet");
    talk.later(Duration::from_secs(2));
    talk.ev(Ev::Tick);
    assert_eq!(talk.heard(), [chat::Event::Beat]);
    talk.ev(Ev::Tick);
    assert!(talk.heard().is_empty(), "not again at once");
    // What is told again to a window that comes later is the conversation, not this.
    talk.says(chat::Input::Resend);
    let told = talk.heard();
    assert!(matches!(told.first(), Some(chat::Event::Reset)) && !told.contains(&chat::Event::Beat), "{told:?}");
    // A program that has no window to tell says nothing of the kind.
    let mut quiet = Talk::new(options(true));
    quiet.up();
    quiet.later(Duration::from_secs(5));
    quiet.ev(Ev::Tick);
    assert!(quiet.chat.is_empty(), "{:?}", quiet.chat);
}

#[test]
fn what_an_agent_numbers_its_tools_by_may_begin_again_in_the_next_turn() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.says(chat::Input::Say { text: "one".into(), files: vec![] });
    talk.update(call("t1", "Read a", "read", "in_progress"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed"}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    talk.heard();
    talk.says(chat::Input::Say { text: "two".into(), files: vec![] });
    talk.update(call("t1", "Read b", "read", "in_progress"));
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::ToolBegan { id, title, .. } if id == "t1" && title == "Read b")),
        "{told:?}"
    );
}

#[test]
fn a_window_stops_the_agent_and_what_was_asked_is_let_go_of() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.update(call("t1", "Long", "execute", "in_progress"));
    talk.hears(permission_request(42, "t1", &ALLOW_OR_NOT));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Cancel);
    assert!(talk.sent_methods().contains(&"session/cancel".to_string()), "{:?}", talk.sent_methods());
    let told = talk.heard();
    assert!(told.contains(&chat::Event::Answered { id: ask, label: None, ok: false }), "{told:?}");
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Working { doing: Some(doing), .. } if doing.starts_with("cancelling"))),
        "{told:?}"
    );
    // What it was in the middle of is not left running, and is not said to have failed: it was stopped.
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::ToolEnded { id, ok: false, stopped: true, .. } if id == "t1")),
        "{told:?}"
    );
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    assert!(matches!(talk.heard().last(), Some(chat::Event::Done { how: chat::How::Stopped, .. })));
}


#[test]
fn a_window_that_comes_late_is_told_it_all_again() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.update(said("One "));
    talk.update(said("two."));
    talk.update(call("t1", "Read", "read", "in_progress"));
    talk.heard();
    talk.later(Duration::from_secs(5));
    talk.says(chat::Input::Resend);
    let told = talk.heard();
    assert_eq!(told[0], chat::Event::Reset);
    assert!(matches!(&told[1], chat::Event::Hello { ready: true, .. }), "{told:?}");
    // What came in pieces is one message now.
    assert!(told.contains(&chat::Event::Said { text: "One two.".into(), fresh: false }), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::ToolBegan { id, .. } if id == "t1")), "{told:?}");
    // And it is at work still, for as long as it has been.
    assert!(
        matches!(told.last(), Some(chat::Event::Working { doing: Some(doing), secs: 5.. }) if doing == "Read"),
        "{told:?}"
    );
    // Replayed on a model, it is what the first window saw.
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    assert!(log.items.iter().any(|item| matches!(item, chat::Item::Said(text) if text == "One two.")));
}

#[test]
fn what_is_kept_for_a_window_that_comes_late_is_bounded() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    let piece = "x".repeat(1000);
    for _ in 0..3000 {
        talk.update(said(&piece));
    }
    // 3 MB of words are kept as a part of 1 MB: with the end of it.
    assert!(talk.engine.chat.size <= MOST_KEPT + MOST_PIECE + 1000, "{}", talk.engine.chat.size);
    assert!(talk.engine.chat.kept.iter().all(|event| match event {
        chat::Event::Said { text, .. } => text.len() <= MOST_PIECE + 1000,
        _ => true,
    }));
    for index in 0..5000 {
        talk.update(call(&format!("t{index}"), "Step", "read", "in_progress"));
    }
    assert!(talk.engine.chat.kept.len() <= MOST_KEPT_EVENTS);
}

#[test]
fn one_update_heavier_than_all_that_is_kept_does_not_take_the_newest_turns_with_it() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    for index in 0..50 {
        talk.update(call(&format!("t{index}"), "Step", "read", "in_progress"));
    }
    // One update of 3 MB, which is all that is kept three times over, and one small one after it.
    talk.update(said(&format!("{}THE END", "y".repeat(3 << 20))));
    talk.update(call("last", "Step", "read", "in_progress"));
    let chat = &talk.engine.chat;
    assert!(chat.size <= MOST_KEPT + 2 * MOST_PIECE + 1000, "{}", chat.size);
    assert!(matches!(chat.kept.back(), Some(chat::Event::ToolBegan { id, .. }) if id == "last"), "the newest is kept");
    let words: String = chat
        .kept
        .iter()
        .filter_map(|event| match event {
            chat::Event::Said { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(words.ends_with("THE END"), "the end of the heavy one is kept");
    assert!(words.len() > MOST_KEPT / 2, "{}", words.len());
    // No event of what is told again is too long for a window to take.
    assert!(chat.kept.iter().all(|event| Telling::weight(event) <= 2 * MOST_PIECE + 1000));
    // A message of the user that long is cut where a character ends, and the turn after it is there.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.says(chat::Input::Say { text: "\u{20ac}".repeat(MOST_PIECE), files: vec![] });
    talk.update(said("and the answer"));
    let user = talk
        .engine
        .chat
        .kept
        .iter()
        .filter_map(|event| match event {
            chat::Event::User { text, .. } => Some(text.clone()),
            _ => None,
        })
        .max_by_key(String::len);
    assert!(user.is_some_and(|text| text.len() <= MOST_PIECE + 3 && text.ends_with('\u{2026}')));
    assert!(talk.engine.chat.kept.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text.contains("and the answer"))));
}

#[test]
fn an_agent_that_ends_says_so_to_the_window_too() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.ev(Ev::Gone(Some(3)));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. })), "{told:?}");
    assert_eq!(told.last(), Some(&chat::Event::Over));
}


#[test]
fn a_session_that_is_gone_back_to_is_loaded_and_what_was_said_in_it_is_shown_again() {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    assert_eq!(talk.sent[1]["method"], "session/load");
    assert_eq!((&talk.sent[1]["params"]["sessionId"], &talk.sent[1]["params"]["cwd"]), (&json!("sess-9"), &json!("/work/project")));
    // It tells what was said in it: the user's words in pieces of a message, what it said, what it did.
    in_session(&mut talk, "sess-9", user_said("m1", "fix the "));
    in_session(&mut talk, "sess-9", user_said("m1", "build"));
    in_session(&mut talk, "sess-9", said("Looking."));
    in_session(&mut talk, "sess-9", call("t1", "Read main.rs", "read", "completed"));
    in_session(&mut talk, "sess-9", user_said("m2", "thanks"));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    let told = talk.heard();
    let users: Vec<&str> = told
        .iter()
        .filter_map(|event| match event {
            chat::Event::User { text, queued: false, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(users, ["fix the build", "thanks"], "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text == "Looking.")), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::ToolBegan { id, .. } if id == "t1")), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "{told:?}");
    // What was done long ago is not what is being done: no turn, and the rail is not told it works.
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Working { .. } | chat::Event::Started)), "{told:?}");
    assert!(talk.told.iter().all(|told| told.state != Some(AgentState::Working)), "{:?}", talk.told);
    // What is said next goes to that session.
    talk.says(chat::Input::Say { text: "go on".into(), files: vec![] });
    let prompt = talk.sent.last().unwrap();
    assert_eq!((&prompt["method"], &prompt["params"]["sessionId"]), (&json!("session/prompt"), &json!("sess-9")));
    let screen = talk.plain();
    assert!(screen.contains("\u{203a} fix the build") && screen.contains("Looking.") && screen.contains("thanks"), "{screen}");
}

fn waiting_notes(told: &[chat::Event]) -> usize {
    told.iter()
        .filter(|event| matches!(event, chat::Event::Note { text, bad: false } if text.contains("waiting for the program")))
        .count()
}

#[test]
fn a_session_that_another_program_still_holds_is_asked_for_again_until_it_is_let_go_of() {
    let held = json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32600, "message": "Invalid request: This Codex session is in use by another Codex client. (thread x already has an active writer)"}});
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(held);
    // Not the end: it is said that it waits, and nothing was asked yet.
    assert_eq!(talk.exit, None);
    assert!(talk.plain().contains("waiting for the program that has this session open"), "{}", talk.plain());
    // The window is told, so that it does not show a chat that is starting for a minute without a word.
    let told = talk.heard();
    assert_eq!(waiting_notes(&told), 1, "{told:?}");
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"]);
    // A moment later it is asked for again, with a new id, and now it is let go of.
    talk.later(Duration::from_millis(500));
    talk.ev(Ev::Tick);
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"], "too early");
    talk.later(HELD_RETRY_AFTER);
    talk.ev(Ev::Tick);
    assert_eq!(talk.sent_methods(), ["initialize", "session/load", "session/load"]);
    let again = talk.sent.last().unwrap()["id"].as_u64().unwrap();
    talk.hears(json!({"jsonrpc": "2.0", "id": again, "result": {}}));
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })));
    assert_eq!(talk.exit, None);

    // One that is held for good is given up on, with what the agent said.
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    for id in 2..=u64::from(HELD_RETRIES) + 2 {
        talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32600, "message": "the session is in use by another client"}}));
        talk.later(HELD_RETRY_AFTER);
        talk.ev(Ev::Tick);
    }
    // A window shows why, with the ways out, and the program stays for that.
    assert_eq!(talk.exit, None);
    assert!(talk.plain().contains("no session: the session is in use by another client"), "{}", talk.plain());
    // It was said once that it waits, and not at every try.
    let told = talk.heard();
    assert_eq!(waiting_notes(&told), 1, "{told:?}");
    // (The program is there still, and says so now and then.)
    assert_eq!(told.iter().rev().find(|event| **event != chat::Event::Beat), Some(&chat::Event::Over), "{told:?}");
    // What is another kind of failure is not asked again.
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32603, "message": "no such session"}}));
    assert_eq!(talk.exit, None);
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"]);
}

#[test]
fn a_session_is_resumed_where_it_cannot_be_loaded_and_not_at_all_where_it_can_be_neither() {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"sessionCapabilities": {"resume": {}}}));
    assert_eq!(talk.sent[1]["method"], "session/resume");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })));
    talk.says(chat::Input::Say { text: "go on".into(), files: vec![] });
    assert_eq!(talk.sent.last().unwrap()["params"]["sessionId"], "sess-9");

    // Mended to the new fact: a Thread whose agent can neither load nor resume begins a new session and says so (the notes are in `thread_caps.rs`), where it used to end with
    // `cannot go back to a session`. Where there is no window to say it to, it ends as it did.
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    assert_eq!(talk.exit, None);
    let mut alone = Talk::new(Options { resume: Some("sess-9".into()), ..options(true) });
    up_with(&mut alone, json!({}));
    assert_eq!(alone.exit, Some(1));
}

#[test]
fn a_session_that_could_not_be_gone_back_to_is_told_to_the_window_once_and_the_program_stays_until_it_is_let_go_of() {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32603, "message": "Internal error", "data": {"details": "ACP session load was cancelled: sess-9"}}}));
    let told = talk.heard();
    let bad: Vec<&str> = told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: true } => Some(text.as_str()), _ => None }).collect();
    assert_eq!(bad, ["no session: Internal error (ACP session load was cancelled: sess-9)"], "{told:?}");
    assert_eq!(told.last(), Some(&chat::Event::Over), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "{told:?}");
    assert_eq!(talk.exit, None);
    // The agent that is gone after that, and the time that goes by, say nothing more.
    talk.ev(Ev::Gone(Some(1)));
    talk.later(Duration::from_secs(60));
    talk.ev(Ev::Tick);
    let later = talk.heard();
    assert!(!later.iter().any(|event| matches!(event, chat::Event::Note { .. } | chat::Event::Over)), "{later:?}");
    assert_eq!(talk.exit, None);
    // The window letting go of it (the terminal going away, or Ctrl-C there) is the end.
    talk.ev(Ev::Key(Key::Ctrl('c')));
    assert_eq!(talk.exit, Some(130));
}

#[test]
fn a_session_that_was_gone_back_to_tells_the_window_how_it_went() {
    // Loaded: what it told, counted.
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    in_session(&mut talk, "sess-9", user_said("m1", "hello"));
    in_session(&mut talk, "sess-9", said("Hi."));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    let told = talk.heard();
    assert!(told.contains(&chat::Event::Resumed { loaded: true, told: 2 }), "{told:?}");
    // Loaded, and nothing told: that is said as it is.
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    assert!(talk.heard().contains(&chat::Event::Resumed { loaded: true, told: 0 }));
    // Only resumed: what was said is not shown, and that is said.
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"sessionCapabilities": {"resume": {}}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    assert!(talk.heard().contains(&chat::Event::Resumed { loaded: false, told: 0 }));
    // A new session is not one that was gone back to.
    let mut talk = Talk::new(chatty());
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    assert!(!talk.heard().iter().any(|event| matches!(event, chat::Event::Resumed { .. })));
}

#[test]
fn a_session_to_go_back_to_is_named_on_the_command_line() {
    let words = |text: &str| -> Vec<String> { text.split_whitespace().map(str::to_string).collect() };
    let options = parse_args(&words("--resume 0f5c-12ab_9 -- agent"), false, false, 80).unwrap();
    assert_eq!(options.resume.as_deref(), Some("0f5c-12ab_9"));
    assert_eq!(parse_args(&words("-- agent"), false, false, 80).unwrap().resume, None);
    for bad in ["--resume", "--resume a;b -- agent", "--resume $(x) -- agent"] {
        assert!(parse_args(&words(bad), false, false, 80).is_err(), "{bad}");
    }
}

#[test]
fn how_many_of_the_tools_a_chat_has_is_named_on_the_command_line_and_is_none_unless_asked() {
    use crate::config::ChatTools;
    let words = |text: &str| -> Vec<String> { text.split_whitespace().map(str::to_string).collect() };
    assert_eq!(parse_args(&words("-- agent"), false, false, 80).unwrap().tools, ChatTools::None);
    for (level, tools) in [("none", ChatTools::None), ("read", ChatTools::Read), ("panes", ChatTools::Panes), ("all", ChatTools::All), ("ALL", ChatTools::All)] {
        let options = parse_args(&words(&format!("--tools {level} --name x -- agent --tools none")), false, false, 80).unwrap();
        assert_eq!(options.tools, tools, "{level}");
        // What the agent is run with is not mistaken for what this is; and the servers are made where the program is known,
        // not by reading the words.
        assert_eq!(options.command, ["agent", "--tools", "none"]);
        assert!(options.mcp_servers.is_empty());
    }
    for bad in ["--tools", "--tools everything -- agent", "--tools --name x -- agent", "--tools 1 -- agent"] {
        assert!(parse_args(&words(bad), false, false, 80).is_err(), "{bad}");
    }
}

#[test]
fn the_tool_servers_of_a_chat_go_in_the_requests_that_begin_its_session_and_none_is_the_empty_list() {
    let server = cursio_server(&["mcp", "--read-only"]).to_json();
    let mut talk = Talk::new(with_tools(chatty()));
    talk.up();
    assert_eq!(talk.sent[1]["method"], "session/new");
    assert_eq!(talk.sent[1]["params"]["mcpServers"], json!([server]));
    assert_eq!(talk.sent[1]["params"]["mcpServers"][0]["env"], json!([{"name": "CURSIO_PANE", "value": "7"}]));
    // A chat that was given no tools sends the list, empty, as it always did.
    let mut talk = Talk::new(chatty());
    talk.up();
    assert_eq!(talk.sent[1]["params"]["mcpServers"], json!([]));
    // A session that is gone back to carries them too, however the agent lets it be gone back to.
    for (capabilities, method) in
        [(json!({"loadSession": true}), "session/load"), (json!({"sessionCapabilities": {"resume": {}}}), "session/resume")]
    {
        let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..with_tools(chatty()) });
        up_with(&mut talk, capabilities);
        assert_eq!(talk.sent[1]["method"], method);
        assert_eq!(talk.sent[1]["params"]["sessionId"], "sess-9");
        assert_eq!(talk.sent[1]["params"]["mcpServers"], json!([server]), "{method}");
    }
}

#[test]
fn an_agent_that_takes_no_tools_is_asked_again_without_them_once_and_the_chat_says_so_quietly() {
    let mut talk = Talk::new(with_tools(chatty()));
    up_with(&mut talk, json!({}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    let mut told = talk.heard();
    talk.hears(refuses_servers(2));
    // Not the end: the same request again, with a new id and no tool servers.
    assert_eq!(talk.exit, None);
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/new"]);
    let again = talk.sent.last().unwrap();
    assert_eq!(again["id"], 3);
    assert_eq!((&again["params"]["cwd"], &again["params"]["mcpServers"]), (&json!("/work/project"), &json!([])));
    // One line that says why there are none: on the screen at once.
    assert_eq!(talk.plain().matches("does not take tools").count(), 1, "{}", talk.plain());
    told.extend(talk.heard());
    // And the chat is one like any other after it. A window is told when the chat is up and not before, which is no
    // error: a chat takes back what it was told while it started, and this is to stay.
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"sessionId": "s1"}}));
    told.extend(talk.heard());
    let up = told.iter().position(|event| matches!(event, chat::Event::Hello { ready: true, .. })).expect("up");
    // It is a state of the thread, not something that happened in it: the footer's word, said once the chat is up, and no row.
    let said = told.iter().position(|event| matches!(event, chat::Event::Quiet { key: chat::QuietKey::Tools, quiet: Some(quiet) } if quiet.word == "No tools"));
    assert!(said > Some(up), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { .. })), "no note of it: {told:?}");
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    assert!(log.items.iter().all(|item| !matches!(item, chat::Item::Note { .. })), "{:?}", log.describe());
    assert_eq!(log.quiet_of(chat::QuietKey::Tools).map(|quiet| quiet.word.as_str()), Some("No tools"), "{:?}", log.describe());
    talk.says(chat::Input::Say { text: "hello".into(), files: vec![] });
    assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt");
    assert_eq!(talk.exit, None);

    // The same refusal again is not asked about again: it is a failure like any other.
    let mut talk = Talk::new(with_tools(chatty()));
    up_with(&mut talk, json!({}));
    talk.hears(refuses_servers(2));
    talk.hears(refuses_servers(3));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/new"]);
    assert_eq!(talk.exit, Some(1));
    assert!(talk.plain().contains("no session:"), "{}", talk.plain());

    // A refusal that is not of the tools is not taken for one, and a chat that was given none has none to leave out.
    let mut talk = Talk::new(with_tools(chatty()));
    up_with(&mut talk, json!({}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32603, "message": "no model is set up"}}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    assert_eq!(talk.exit, Some(1));
    let mut talk = Talk::new(chatty());
    up_with(&mut talk, json!({}));
    talk.hears(refuses_servers(2));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    assert_eq!(talk.exit, Some(1));
}

#[test]
fn a_session_that_is_gone_back_to_is_asked_for_again_without_the_tools_an_agent_does_not_take() {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..with_tools(chatty()) });
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(refuses_servers(2));
    assert_eq!(talk.exit, None);
    assert_eq!(talk.sent_methods(), ["initialize", "session/load", "session/load"]);
    let again = talk.sent.last().unwrap();
    assert_eq!((&again["params"]["sessionId"], &again["params"]["mcpServers"]), (&json!("sess-9"), &json!([])));
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {}}));
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })));
}

#[test]
fn an_agent_that_refuses_mcp_servers_still_opens_its_thread() {
    let fresh = crate::config::Config::default();
    assert_eq!(fresh.chat_tools(), crate::config::ChatTools::Panes);
    let spec = crate::acp::tools::server(
        fresh.chat_tools(),
        Path::new("/opt/cursio"),
        |name| (name == "CURSIO_PANE").then(|| "7".to_string()),
    )
    .expect("panes level builds a server");
    let expected = json!([{
        "name": "cursio",
        "command": "/opt/cursio",
        "args": ["mcp"],
        "env": [{"name": "CURSIO_PANE", "value": "7"}],
    }]);
    assert_eq!(json!([spec.to_json()]), expected);

    let default_options = || Options { mcp_servers: vec![spec.clone()], ..chatty() };
    for (capabilities, method, resume) in [
        (json!({}), "session/new", None),
        (json!({"loadSession": true}), "session/load", Some("sess-9".to_string())),
        (json!({"sessionCapabilities": {"resume": {}}}), "session/resume", Some("sess-9".to_string())),
    ] {
        let mut talk = Talk::new(Options { resume, ..default_options() });
        up_with(&mut talk, capabilities);
        assert_eq!(talk.sent[1]["method"], method);
        assert_eq!(talk.sent[1]["params"]["mcpServers"], expected, "{method}");
    }

    let mut talk = Talk::new(default_options());
    up_with(&mut talk, json!({}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    assert_eq!(talk.sent[1]["params"]["mcpServers"], expected);
    let mut told = talk.heard();
    talk.hears(refuses_servers(2));
    assert_eq!(talk.exit, None);
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/new"]);
    assert_eq!(talk.sent[2]["params"]["mcpServers"], json!([]));
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"sessionId": "s-clean"}}));
    told.extend(talk.heard());
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    assert!(log.ready, "thread opens cleanly");
    let bad_notes = log.items.iter().filter(|item| matches!(item, chat::Item::Note { bad: true, .. })).count();
    let notes = log.items.iter().filter(|item| matches!(item, chat::Item::Note { .. })).count();
    assert_eq!((bad_notes, notes, log.quiet_of(chat::QuietKey::Tools).is_some()), (0, 0, true), "{:?}", log.describe());
}

#[test]
fn an_agent_that_never_opens_the_session_is_given_up_on_and_one_that_goes_on_saying_things_is_not() {
    // Silent for the time there is: it is said, and the chat ends.
    let mut talk = Talk::new(Options { prompt: Some("test it".into()), ..options(true) });
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentCapabilities": {}, "authMethods": []}}));
    assert_eq!(talk.sent[1]["method"], "session/new");
    talk.later(SESSION_WITHIN - Duration::from_secs(5));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, None, "not yet");
    talk.later(Duration::from_secs(10));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, Some(1));
    assert!(talk.plain().contains("said nothing for 2m"), "{}", talk.plain());

    // Loading a session tells all of it, for longer than that: what is heard is not silence.
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    for n in 0..6 {
        talk.later(SESSION_WITHIN / 2);
        in_session(&mut talk, "sess-9", user_said(&format!("m{n}"), "hello"));
        talk.ev(Ev::Tick);
    }
    assert_eq!(talk.exit, None, "{}", talk.plain());
}
#[test]
fn a_long_message_is_told_live_in_events_that_a_window_takes_whole_as_it_is_kept_for_one_that_comes_late() {
    // Words are a byte each as JSON, a quote is two, and a line end, a tab and a backslash are two as well (the engine takes the other
    // control characters out of what an agent says): the same length of each is a different size to take.
    for (what, unit, count) in [("words", "y", 3usize << 20), ("quotes", "\"", 1 << 20), ("mixed", "a\n\"\t\\", 400_000)] {
        let long = unit.repeat(count);
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
        talk.up();
        talk.heard();
        talk.update(said(&long));
        talk.update(json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": long}}));
        let live = talk.heard();
        talk.says(chat::Input::Resend);
        let again = talk.heard();
        for (when, told) in [("live", live), ("told again", again)] {
            let widest = told.iter().map(|event| chat::event_command(&key(), event).len()).max().unwrap_or(0);
            assert!(widest < crate::osc::REPORT_LIMIT, "{what}, {when}: an event of {widest} bytes is more than a window takes");
            // What the window puts together from the pieces is what the agent said.
            let mut log = chat::ChatLog::default();
            for event in told {
                log.apply(event);
            }
            let words: String = log.items.iter().filter_map(|item| match item { chat::Item::Said(text) => Some(text.as_str()), _ => None }).collect();
            let thought: String = log.items.iter().filter_map(|item| match item { chat::Item::Thought(text) => Some(text.as_str()), _ => None }).collect();
            if when == "live" {
                assert_eq!((words.len(), thought.len()), (long.len(), long.len()), "{what}, {when}");
            } else {
                // What is kept is the end of it, as much as is kept: what the agent did last (the thought) is there to its end, and what it
                // said before that may have gone to make room for it.
                assert!(thought.ends_with(&long[long.len() - 1000..]), "{what}, {when}");
                assert!(words.is_empty() || words.ends_with(&long[long.len() - 1000..]), "{what}, {when}");
            }
        }
    }
    // The user's own message of 100 KiB is told in what a window takes, cut as the one that is kept is.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "x".repeat(100 << 10), files: vec![] });
    let told = talk.heard();
    assert!(told.iter().all(|event| chat::event_command(&key(), event).len() < crate::osc::REPORT_LIMIT), "{:?}", told.iter().map(|event| chat::event_command(&key(), event).len()).max());
    assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, .. } if text.starts_with("xxxx") && text.ends_with('\u{2026}'))), "the message is shown, cut");
    // A control character is six bytes as JSON, and the cut is made by that size too.
    talk.says(chat::Input::Say { text: "\u{1}".repeat(100 << 10), files: vec![] });
    let told = talk.heard();
    assert!(told.iter().all(|event| chat::event_command(&key(), event).len() < crate::osc::REPORT_LIMIT), "{:?}", told.iter().map(|event| chat::event_command(&key(), event).len()).max());
    assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, .. } if text.starts_with('\u{1}') && text.ends_with('\u{2026}'))), "the message is shown, cut: {told:?}");
}

#[test]
fn a_session_to_fork_is_named_on_the_command_line_and_is_not_one_to_go_back_to() {
    let words = |text: &str| -> Vec<String> { text.split_whitespace().map(str::to_string).collect() };
    let options = parse_args(&words("--fork 0f5c-12ab_9 -- agent"), false, false, 80).unwrap();
    assert_eq!((options.fork.as_deref(), options.resume), (Some("0f5c-12ab_9"), None));
    assert_eq!(parse_args(&words("-- agent"), false, false, 80).unwrap().fork, None);
    for bad in ["--fork", "--fork a;b -- agent", "--fork $(x) -- agent", "--fork a --resume b -- agent", "--fork a --list -- agent"] {
        assert!(parse_args(&words(bad), false, false, 80).is_err(), "{bad}");
    }
}

/// What an agent that can fork a session, and go back to one, says it can.
fn forkable() -> Value {
    json!({"loadSession": true, "sessionCapabilities": {"fork": {}}})
}

fn bad_notes(told: &[chat::Event]) -> Vec<&str> {
    told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: true } => Some(text.as_str()), _ => None }).collect()
}

#[test]
fn what_an_agent_says_of_forking_is_told_to_the_window_and_again_to_one_that_comes_later() {
    let mut talk = Talk::new(chatty());
    up_with(&mut talk, forkable());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Forkable { can: true })));
    talk.says(chat::Input::Resend);
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Forkable { can: true })));
    // An agent that says nothing of it cannot: the window has no button for it, and says so where it is asked.
    let mut talk = Talk::new(chatty());
    talk.up();
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Forkable { can: false })));
}

#[test]
fn a_session_is_forked_from_its_end_and_the_one_it_made_is_gone_back_to_so_that_what_was_said_in_it_is_shown() {
    let mut talk = Talk::new(Options { fork: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, forkable());
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork"]);
    assert_eq!((&talk.sent[1]["params"]["sessionId"], &talk.sent[1]["params"]["cwd"]), (&json!("sess-9"), &json!("/work/project")));
    // The protocol has no way to name a message to fork from: the fork is of the whole of it.
    assert!(talk.sent[1]["params"].get("messageId").is_none(), "{}", talk.sent[1]);
    let asked = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "result": {"sessionId": "sess-10"}}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork", "session/load"]);
    assert_eq!(talk.sent[2]["params"]["sessionId"], "sess-10");
    in_session(&mut talk, "sess-10", user_said("m1", "fix the build"));
    in_session(&mut talk, "sess-10", said("Looking."));
    let load = talk.sent[2]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": load, "result": {}}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, .. } if text == "fix the build")), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text == "Looking.")), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session: Some(id), .. } if id == "sess-10")), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Resumed { loaded: true, .. })), "{told:?}");
    assert!(bad_notes(&told).is_empty(), "{told:?}");
    // What is said next goes to the new session, and the first is left as it was.
    talk.says(chat::Input::Say { text: "go on".into(), files: vec![] });
    let prompt = talk.sent.last().unwrap();
    assert_eq!((&prompt["method"], &prompt["params"]["sessionId"]), (&json!("session/prompt"), &json!("sess-10")));
    assert!(talk.sent_methods().iter().all(|method| method != "session/cancel" && method != "session/close"), "{:?}", talk.sent_methods());
}

#[test]
fn a_fork_that_cannot_be_shown_is_up_in_the_new_session_at_once_and_the_window_is_told_that_nothing_is_shown() {
    let mut talk = Talk::new(Options { fork: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"sessionCapabilities": {"fork": {}}}));
    let asked = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "result": {"sessionId": "sess-10"}}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork"], "an agent that cannot load is not asked to");
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session: Some(id), .. } if id == "sess-10")), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Resumed { loaded: false, told: 0 })), "{told:?}");
    talk.says(chat::Input::Say { text: "go on".into(), files: vec![] });
    assert_eq!(talk.sent.last().unwrap()["params"]["sessionId"], "sess-10");
}

#[test]
fn a_fork_that_was_made_and_cannot_be_gone_back_to_is_up_all_the_same_and_says_what_the_agent_said() {
    let mut talk = Talk::new(Options { fork: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, forkable());
    let asked = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "result": {"sessionId": "sess-10"}}));
    let load = talk.sent[2]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": load, "error": {"code": -32603, "message": "ACP session not found: sess-10"}}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session: Some(id), .. } if id == "sess-10")), "{told:?}");
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: false } if text.contains("would not show") && text.contains("ACP session not found: sess-10"))),
        "{told:?}"
    );
    assert!(bad_notes(&told).is_empty(), "it is a chat that works: {told:?}");
    assert_eq!(talk.exit, None);
}

#[test]
fn an_agent_that_cannot_fork_is_not_asked_to_and_one_that_fails_it_is_shown_failing_with_the_pane_kept_for_it() {
    let mut talk = Talk::new(Options { fork: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    assert_eq!(talk.sent_methods(), ["initialize"]);
    assert_eq!(talk.exit, None, "the window shows why");
    assert!(talk.plain().contains("cannot fork a session"), "{}", talk.plain());
    assert!(bad_notes(&talk.heard()).iter().any(|words| words.contains("cannot fork a session")));

    let mut talk = Talk::new(Options { fork: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, forkable());
    let asked = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "error": {"code": -32603, "message": "ACP session cannot be forked before it is persisted: sess-9"}}));
    assert_eq!(talk.exit, None);
    let told = talk.heard();
    assert!(bad_notes(&told).iter().any(|words| words.contains("cannot be forked before it is persisted")), "{told:?}");
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork"], "nothing is begun in its place");
}

#[test]
fn an_empty_id_in_the_answer_to_a_fork_is_no_session_made_and_is_met_as_an_answer_with_no_id_is() {
    // An agent that finds no such session may answer the fork with an empty id (Hermes does). That names no session: it is not gone back to (`session/load` of nothing), and the fork is met as
    // one that made no session is. A Thread with no words to begin with says that the agent made none.
    let mut talk = Talk::new(Options { fork: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, forkable());
    let asked = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "result": {"sessionId": ""}}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork"], "an empty id is not gone back to: {:?}", talk.sent);
    let told = talk.heard();
    assert!(bad_notes(&told).iter().any(|words| words.contains("made no session of the one it was asked to fork")), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "no chat is up on an id that is none: {told:?}");

    // An agent that forks in its own word is met as it is when it names no session. Mended to the new fact: a Thread with no brief of its own to begin from (`--prompt`) no longer begins a new session
    // in the fork's place, with a message of Cursio's own as its first words; it ends as it does for the protocol's own word, and a brief is what makes the new session (`fork_refusal.rs`).
    let caps = json!({"loadSession": true, "sessionCapabilities": {"unstable_forkSession": {}}});
    let mut talk = Talk::new(Options { fork: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, caps);
    let asked = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "result": {"sessionId": ""}}));
    assert_eq!(talk.sent_methods(), ["initialize", "unstable_forkSession"], "no session is begun in its place: {:?}", talk.sent);
    assert_eq!(talk.exit, None, "the window shows why");
    assert!(bad_notes(&talk.heard()).iter().any(|words| words.contains("made no session of the one it was asked to fork")));
}

#[test]
fn a_line_the_window_wants_kept_is_kept_with_the_conversation_and_told_again_to_a_window_that_comes_later() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.says(chat::Input::Note { text: "  Handed off to Codex ".into() });
    let said = |told: &[chat::Event]| told.iter().filter(|event| matches!(event, chat::Event::Note { text, bad: false } if text == "Handed off to Codex")).count();
    assert_eq!(said(&talk.heard()), 1);
    talk.says(chat::Input::Resend);
    assert_eq!(said(&talk.heard()), 1, "kept like what the agent said");
    // Nothing is a line of nothing.
    talk.says(chat::Input::Note { text: "   ".into() });
    assert!(!talk.heard().iter().any(|event| matches!(event, chat::Event::Note { .. })));
}

#[test]
fn omp_unstable_fork_session_is_invoked_when_advertised_and_falls_back_to_handoff_replay_on_failure() {
    let omp_caps = json!({
        "loadSession": true,
        "sessionCapabilities": {"unstable_forkSession": {}, "list": {}, "resume": {}}
    });
    let mut talk = Talk::new(Options { fork: Some("omp-sess-1".into()), ..chatty() });
    up_with(&mut talk, omp_caps.clone());
    assert_eq!(talk.sent_methods(), ["initialize", "unstable_forkSession"]);
    assert_eq!(
        (&talk.sent[1]["params"]["sessionId"], &talk.sent[1]["params"]["cwd"]),
        (&json!("omp-sess-1"), &json!("/work/project"))
    );
    let fork_id = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": fork_id, "result": {"sessionId": "omp-sess-2"}}));
    assert_eq!(talk.sent_methods(), ["initialize", "unstable_forkSession", "session/load"]);
    let load_id = talk.sent[2]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": load_id, "result": {}}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Forkable { can: true })));
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session: Some(id), .. } if id == "omp-sess-2")));

    // When `unstable_forkSession` fails, Engine falls back to `session/new` and replays the handoff prompt.
    let mut fallback = Talk::new(Options {
        fork: Some("omp-sess-1".into()),
        prompt: Some("Handoff brief from omp-sess-1".into()),
        ..chatty()
    });
    up_with(&mut fallback, omp_caps);
    assert_eq!(fallback.sent_methods(), ["initialize", "unstable_forkSession"]);
    let fork_id = fallback.sent[1]["id"].clone();
    fallback.hears(json!({"jsonrpc": "2.0", "id": fork_id, "error": {"code": -32601, "message": "Method not found"}}));
    assert_eq!(fallback.sent_methods(), ["initialize", "unstable_forkSession", "session/new"]);
    let new_id = fallback.sent[2]["id"].clone();
    fallback.hears(json!({"jsonrpc": "2.0", "id": new_id, "result": {"sessionId": "omp-sess-new"}}));
    assert_eq!(
        fallback.sent_methods(),
        ["initialize", "unstable_forkSession", "session/new", "session/prompt"]
    );
    assert_eq!(fallback.sent[3]["params"]["sessionId"], "omp-sess-new");
    let mut log = chat::ChatLog::default();
    for event in fallback.heard() {
        log.apply(event);
    }
    // fix125: the note is in plain words now (it said `falling back to transcript-replay handoff`, a thing that a person has never heard of).
    assert!(
        log.items.iter().any(|item| matches!(item, chat::Item::Note { text, bad: false } if text.contains("starts a new session with what was said before"))),
        "fork fallback note must survive Hello(ready=true) in ChatLog: {:?}",
        log.items
    );
}

#[test]
fn fork_retries_without_mcp_servers_or_after_session_lock_before_falling_back() {
    let omp_caps = json!({
        "loadSession": true,
        "sessionCapabilities": {"unstable_forkSession": {}, "list": {}, "resume": {}}
    });
    // 1. Agent rejects `mcpServers` on `unstable_forkSession`: Engine retries `unstable_forkSession` without `mcpServers` instead of abandoning the fork.
    let mut talk = Talk::new(Options {
        fork: Some("omp-sess-1".into()),
        prompt: Some("Handoff brief".into()),
        mcp_servers: vec![cursio_server(&["mcp", "--read-only"])],
        ..chatty()
    });
    up_with(&mut talk, omp_caps.clone());
    assert_eq!(talk.sent_methods(), ["initialize", "unstable_forkSession"]);
    let first_id = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": first_id, "error": {"code": -32602, "message": "mcpServers is not supported"}}));
    assert_eq!(
        talk.sent_methods(),
        ["initialize", "unstable_forkSession", "unstable_forkSession"],
        "must retry native fork without mcpServers before falling back to session/new"
    );
    assert_eq!(talk.sent[2]["params"]["mcpServers"], json!([]));

    // 2. Source session is briefly held by another process: Engine schedules a lock retry instead of abandoning the fork.
    let mut held = Talk::new(Options {
        fork: Some("omp-sess-1".into()),
        prompt: Some("Handoff brief".into()),
        ..chatty()
    });
    up_with(&mut held, omp_caps);
    let fork_id = held.sent[1]["id"].clone();
    held.hears(json!({"jsonrpc": "2.0", "id": fork_id, "error": {"code": -32000, "message": "session is locked by another process"}}));
    assert_eq!(
        held.sent_methods(),
        ["initialize", "unstable_forkSession"],
        "must wait for held session instead of immediately falling back to session/new"
    );
    held.later(HELD_RETRY_AFTER);
    held.ev(Ev::Tick);
    assert_eq!(
        held.sent_methods(),
        ["initialize", "unstable_forkSession", "unstable_forkSession"]
    );
}

#[test]
fn session_info_update_with_name_flag_reaches_the_window_without_overwriting_who() {
    let mut talk = Talk::new(Options { name: Some("omp".into()), ..chatty() });
    talk.up();
    let mut log = chat::ChatLog::default();
    for ev in talk.heard() {
        log.apply(ev);
    }
    assert_eq!(log.who, "omp");
    assert_eq!(log.title, None);

    talk.update(titled(json!("Fix login race")));
    for ev in talk.heard() {
        log.apply(ev);
    }
    assert_eq!(titles_of(&talk.screen), ["Fix login race"]);
    assert_eq!(log.title.as_deref(), Some("Fix login race"));
    assert_eq!(log.who, "omp", "the agent product identity stays omp");
    assert_eq!(talk.told.last().and_then(|t| t.task.as_deref()), Some("Fix login race"));

    // A window that connects later also learns the session title.
    talk.says(chat::Input::Resend);
    let mut late = chat::ChatLog::default();
    for ev in talk.heard() {
        late.apply(ev);
    }
    assert_eq!(late.title.as_deref(), Some("Fix login race"));
    assert_eq!(late.who, "omp");
}

#[test]
fn compact_turn_status_replies_become_quiet_notes_instead_of_assistant_bubbles() {
    let mut talk = Talk::new(Options { name: Some("omp".into()), ..chatty() });
    talk.up();
    talk.heard();

    // 1. "Compaction failed: Nothing to compact" -> non-error Note ("Nothing to compact yet", bad: false)
    talk.says(chat::Input::Say { text: "/compact".into(), files: vec![] });
    let id = last_id(&talk);
    talk.heard();
    talk.update(said("Compaction failed: Nothing to compact"));
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
    let events = talk.heard();
    assert!(!events.iter().any(|ev| matches!(ev, chat::Event::Said { .. })), "{events:?}");
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::Note { text, bad: false } if text == "Nothing to compact yet")),
        "{events:?}"
    );

    // 2. "Compaction failed: Already compacted" -> non-error Note ("Already compacted", bad: false)
    talk.says(chat::Input::Say { text: "/compact focus on auth".into(), files: vec![] });
    let id = last_id(&talk);
    talk.heard();
    talk.update(said("Compaction failed: Already compacted"));
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
    let events = talk.heard();
    assert!(!events.iter().any(|ev| matches!(ev, chat::Event::Said { .. })), "{events:?}");
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::Note { text, bad: false } if text == "Already compacted")),
        "{events:?}"
    );

    // 3. "Context compacted." -> non-error Note ("Context compacted.", bad: false)
    talk.says(chat::Input::Say { text: "/compact".into(), files: vec![] });
    let id = last_id(&talk);
    talk.heard();
    talk.update(said("Context compacted."));
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
    let events = talk.heard();
    assert!(!events.iter().any(|ev| matches!(ev, chat::Event::Said { .. })), "{events:?}");
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::Note { text, bad: false } if text == "Context compacted.")),
        "{events:?}"
    );

    // 4. Real compaction failure -> error Note (bad: true)
    talk.says(chat::Input::Say { text: "/compact".into(), files: vec![] });
    let id = last_id(&talk);
    talk.heard();
    talk.update(said("Compaction failed: Rate limit exceeded"));
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
    let events = talk.heard();
    assert!(!events.iter().any(|ev| matches!(ev, chat::Event::Said { .. })), "{events:?}");
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::Note { text, bad: true } if text.contains("Rate limit exceeded"))),
        "{events:?}"
    );
}

#[test]
fn truncate_input_sends_omp_branch_with_user_turn_index_only_when_omp_rpc_is_enabled() {
    let end_turn = |id: u64| json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}});
    // 1. Without omp_rpc: Truncate emits Event::Truncated without sending omp/branch, and can_rewind is false.
    let mut plain = Talk::new(chatty());
    plain.up();
    plain.says(chat::Input::Say { text: "first turn".into(), files: vec![] });
    plain.update(said("first reply"));
    plain.hears(end_turn(3));
    plain.says(chat::Input::Say { text: "second turn".into(), files: vec![] });
    plain.update(said("second reply"));
    plain.hears(end_turn(4));

    let mut plain_log = chat::ChatLog::default();
    for ev in plain.heard() {
        plain_log.apply(ev);
    }
    assert!(!plain_log.can_rewind, "standard ACP session should have can_rewind == false");
    let second_user_ix = plain_log
        .items
        .iter()
        .enumerate()
        .filter(|(_, item)| matches!(item, chat::Item::User { queued: false, .. }))
        .nth(1)
        .map(|(ix, _)| ix)
        .expect("second user item");

    let sent_before = plain.sent.len();
    plain.says(chat::Input::Truncate { keep: second_user_ix });
    assert_eq!(plain.sent.len(), sent_before, "non-omp_rpc session must not send omp/branch");
    assert!(plain.heard().iter().any(|ev| matches!(ev, chat::Event::Truncated { keep } if *keep == second_user_ix)));

    // 2. With omp_rpc: can_rewind is true and Truncate sends omp/branch with the user_turn_index in items[..keep].
    let mut rpc = Talk::new(Options { omp_rpc: true, ..chatty() });
    rpc.up();
    rpc.says(chat::Input::Say { text: "turn zero".into(), files: vec![] });
    rpc.update(said("reply zero"));
    rpc.hears(end_turn(3));
    rpc.says(chat::Input::Say { text: "turn one".into(), files: vec![] });
    rpc.update(said("reply one"));
    rpc.hears(end_turn(4));
    rpc.says(chat::Input::Say { text: "turn two".into(), files: vec![] });
    rpc.update(said("reply two"));
    rpc.hears(end_turn(5));

    let mut rpc_log = chat::ChatLog::default();
    for ev in rpc.heard() {
        rpc_log.apply(ev);
    }
    assert!(rpc_log.can_rewind, "omp_rpc session must expose can_rewind == true");

    // Truncating before the 2nd user turn (turn one, index 1) has 1 prior user turn in items[..keep].
    let turn_one_ix = rpc_log
        .items
        .iter()
        .enumerate()
        .filter(|(_, item)| matches!(item, chat::Item::User { queued: false, .. }))
        .nth(1)
        .map(|(ix, _)| ix)
        .expect("turn one item");
    rpc.says(chat::Input::Truncate { keep: turn_one_ix });
    let last_sent = rpc.sent.last().expect("omp/branch notice sent");
    assert_eq!(last_sent["method"], "omp/branch");
    assert_eq!(last_sent["params"]["userTurnIndex"], 1);

    // Truncating to keep = 0 (before turn zero, index 0) has 0 prior user turns in items[..0].
    rpc.says(chat::Input::Truncate { keep: 0 });
    let last_sent = rpc.sent.last().expect("omp/branch notice sent for turn 0");
    assert_eq!(last_sent["method"], "omp/branch");
    assert_eq!(last_sent["params"]["userTurnIndex"], 0);
}

#[test]
fn a_held_session_in_waiting_or_failed_recovers_on_try_again_or_continues_in_a_copy_with_replay_fallback() {
    let held_err = |id: u64| {
        json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": {
                "code": -32600,
                "message": "Invalid request: This Codex session is in use by another Codex client. (thread sess-9 already has an active writer)"
            }
        })
    };

    // 1. Stand-in returns the held answer on load -> engine enters waiting -> a fresh Try again (`ResumeThread`) succeeds.
    let mut waiting = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut waiting, json!({"loadSession": true}));
    waiting.hears(held_err(2));
    assert_eq!(waiting.exit, None);
    let waiting_events = waiting.heard();
    assert_eq!(waiting_notes(&waiting_events), 1, "{waiting_events:?}");
    let mut waiting_log = chat::ChatLog::default();
    for ev in waiting_events {
        waiting_log.apply(ev);
    }
        assert!(crate::thread_states::waiting_for_holder(&waiting_log));

    let mut retry = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut retry, json!({"loadSession": true}));
    assert_eq!(retry.sent_methods(), ["initialize", "session/load"]);
    in_session(&mut retry, "sess-9", user_said("m1", "earlier question"));
    in_session(&mut retry, "sess-9", said("earlier answer"));
    retry.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    assert!(
        retry.heard().iter().any(|ev| matches!(ev, chat::Event::Hello { ready: true, session: Some(id), .. } if id == "sess-9")),
        "Try again opens the held session once released"
    );

    // 2. Stand-in stays held -> Continue in a copy (`ForkThread`) opens a forked session (`sess-9-copy`).
    let mut forked = Talk::new(Options { fork: Some("sess-9".into()), ..chatty() });
    up_with(&mut forked, forkable());
    assert_eq!(forked.sent_methods(), ["initialize", "session/fork"]);
    assert_eq!(forked.sent[1]["params"]["sessionId"], "sess-9");
    let fork_id = forked.sent[1]["id"].clone();
    forked.hears(json!({"jsonrpc": "2.0", "id": fork_id, "result": {"sessionId": "sess-9-copy"}}));
    assert_eq!(forked.sent_methods(), ["initialize", "session/fork", "session/load"]);
    let load_id = forked.sent[2]["id"].clone();
    in_session(&mut forked, "sess-9-copy", user_said("m1", "earlier question"));
    forked.hears(json!({"jsonrpc": "2.0", "id": load_id, "result": {}}));
    assert!(
        forked.heard().iter().any(|ev| matches!(ev, chat::Event::Hello { ready: true, session: Some(id), .. } if id == "sess-9-copy")),
        "Continue in a copy opens the forked session"
    );

    // 3. When fork (`unstable_forkSession`) is refused and a handoff prompt is present, it falls back to replay (`session/new` + `session/prompt`).
    let omp_caps = json!({
        "loadSession": true,
        "sessionCapabilities": {"unstable_forkSession": {}, "list": {}, "resume": {}}
    });
    let mut refused = Talk::new(Options {
        fork: Some("sess-9".into()),
        prompt: Some("Replay from sess-9".into()),
        ..chatty()
    });
    up_with(&mut refused, omp_caps);
    let refused_id = refused.sent[1]["id"].clone();
    refused.hears(json!({"jsonrpc": "2.0", "id": refused_id, "error": {"code": -32603, "message": "cannot fork held session"}}));
    assert_eq!(refused.sent_methods(), ["initialize", "unstable_forkSession", "session/new"]);
    let new_id = refused.sent[2]["id"].clone();
    refused.hears(json!({"jsonrpc": "2.0", "id": new_id, "result": {"sessionId": "sess-replay"}}));
    assert_eq!(refused.sent_methods(), ["initialize", "unstable_forkSession", "session/new", "session/prompt"]);
    assert_eq!(refused.sent[3]["params"]["sessionId"], "sess-replay");
}

#[cfg(unix)]
#[test]
fn a_stand_in_that_starts_a_grandchild_in_its_own_session_leaves_nothing_of_the_old_agent_alive_when_ended() {
    let lock_file = std::env::temp_dir().join(format!("cursio-setsid-holder-{}", std::process::id()));
    let (tx, rx) = mpsc::channel();
    let backlog = std::sync::Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let _ = std::fs::remove_file(&lock_file);
    // The stand-in writes a lock file, starts a grandchild in its own session (`setsid`) that inherits stdout/stderr,
    // and removes the lock file when ended by SIGTERM (as switching Thread -> Terminal -> Thread ends the first `cursio acp`).
    let script = format!(
        "trap 'rm -f \"{}\"; exit 0' TERM; echo $$ > \"{}\"; \
         python3 -c 'import os, sys, time; os.setsid(); print(os.getpid(), flush=True); time.sleep(30)' & \
         wait",
        lock_file.display(),
        lock_file.display(),
    );
    let cmd = vec!["sh".to_string(), "-c".to_string(), script];
    let agent = cli::start_agent(&cmd, &std::env::temp_dir(), &tx, &backlog).expect("start stand-in");
    // The line is what is waited for, as long as a starved machine needs to start a shell and a python: a stand-in that never says it ends this wait.
    let said_by = Instant::now() + Duration::from_secs(60);
    let grandchild_pid: i32 = loop {
        match rx.recv_timeout(said_by.saturating_duration_since(Instant::now())) {
            Ok(Ev::Noise(line)) => {
                if let Ok(pid) = line.trim().parse::<i32>() {
                    break pid;
                }
            }
            Ok(_) => {}
            Err(_) => panic!("stand-in did not report its setsid grandchild pid"),
        }
    };
    assert!(lock_file.exists(), "the first stand-in holds the session lock while running");

    let cli::Agent { pid, to, .. } = agent;
    drop(to);
    cli::end_group(pid, &rx);
    // The grandchild sleeps for 30 s in a session of its own, where the signals to the group do not reach it. An ending that waited on its pipes
    // could only have returned when it did, so that it is still there when `end_group` returns says that nothing was waited on. (This was a bound
    // of two seconds on how long the ending took, which a machine that did not run the test for that long was enough to break.)
    let waited_on_the_grandchild = unsafe { libc::kill(grandchild_pid, 0) } != 0;
    // Clean up the detached grandchild before asserting.
    unsafe {
        libc::kill(grandchild_pid, libc::SIGKILL);
    }
    // `end_group` returns when no one of the group can be signalled, and an agent that has ended and is not yet waited for is no one who can be (a
    // signal to its group says it is not there, and one to the agent says it is: it is a zombie). That it is waited for is the waiter thread's, a
    // moment after. So it is waited for here, and it is the end of the old agent that is asked about.
    let waited_for_by = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
    while unsafe { libc::kill(pid, 0) } == 0 && Instant::now() < waited_for_by {
        std::thread::sleep(Duration::from_millis(2));
    }
    let old_agent_alive = unsafe { libc::kill(pid, 0) } == 0 || unsafe { libc::kill(-pid, 0) } == 0;
    let still_locked = lock_file.exists();
    let _ = std::fs::remove_file(&lock_file);

    assert!(!waited_on_the_grandchild, "ending the first stand-in did not return before the setsid grandchild was gone: it waited on its pipes");
    assert!(!old_agent_alive, "nothing of the old stand-in process group is still alive when the next cursio acp loads the session");
    assert!(!still_locked, "the first stand-in released its session lock when ended");
}

#[test]
fn a_held_session_shows_waiting_within_a_second_and_reaches_failed_in_about_ten_seconds_not_eighty() {
    assert_eq!(HELD_RETRIES, 5);
    assert_eq!(HELD_RETRY_AFTER, Duration::from_secs(2));
    let retry_budget = HELD_RETRY_AFTER * HELD_RETRIES;
    assert_eq!(retry_budget, Duration::from_secs(10));

    let held_err = |id: u64| {
        json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": {
                "code": -32600,
                "message": "Invalid request: This Codex session is in use by another Codex client."
            }
        })
    };

    let mut talk = Talk::new(Options {
        name: Some("Codex".into()),
        resume: Some("sess-9".into()),
        ..chatty()
    });
    up_with(&mut talk, json!({"loadSession": true}));

    // On the first refusal (within 0 s, before any retry tick), the engine immediately emits the waiting note.
    talk.hears(held_err(2));
    assert_eq!(talk.exit, None);
    let first_events = talk.heard();
    assert_eq!(waiting_notes(&first_events), 1, "{first_events:?}");
        {
        let mut log = chat::ChatLog::default();
        for ev in &first_events {
            log.apply(ev.clone());
        }
        assert!(crate::thread_states::waiting_for_holder(&log));
        assert_eq!(
            crate::thread_states::describe(&crate::thread_states::state_of(&log, None, false), "Codex"),
            "loading: Another program has this conversation open. Codex lets only one write to it."
        );
    }

    // After 5 retries of 2 s (10 s total, not 80 s), the engine gives up and enters the failed state.
    let mut waited = Duration::ZERO;
    for id in 3..=u64::from(HELD_RETRIES) + 2 {
        talk.later(HELD_RETRY_AFTER);
        waited += HELD_RETRY_AFTER;
        talk.ev(Ev::Tick);
        talk.hears(held_err(id));
    }
    assert_eq!(waited, Duration::from_secs(10), "retry budget must be 10 s, not 80 s");
    assert!(talk.plain().contains("no session: Invalid request: This Codex session is in use by another Codex client."), "{}", talk.plain());
    let final_events = talk.heard();
    assert_eq!(waiting_notes(&final_events), 0, "waiting note is emitted only on the first refusal: {final_events:?}");
    assert_eq!(final_events.iter().rev().find(|ev| **ev != chat::Event::Beat), Some(&chat::Event::Over));
        {
        let mut log = chat::ChatLog::default();
        for ev in first_events.iter().chain(&final_events) {
            log.apply(ev.clone());
        }
        assert!(crate::thread_states::did_not_open(&log));
        assert_eq!(
            crate::thread_states::describe(&crate::thread_states::state_of(&log, None, false), "Codex"),
            // Mended to the new fact: the title of the card names the agent.
            "failed: Codex did not open this Thread: Another program has this conversation open. Codex lets only one write to it. [1 lines]"
        );
    }
}

#[test]
fn every_phrase_of_the_unified_held_list_is_recognised_by_both_engine_and_chat_states() {
    let expected = [
        "session is in use",
        "already in use",
        "in use by another",
        "active writer",
        "is locked by",
        "locked by another",
        "another process is using",
        // MENDED to the new fact: dsh's refusal of a session that a write handle holds is a held session too (`held_by_dsh.rs`).
        "active write handle",
    ];
    assert_eq!(HELD_SESSION_PHRASES, &expected);

    for phrase in HELD_SESSION_PHRASES {
        let failure = Failure {
            code: -32600,
            message: format!("Invalid request: {phrase}"),
            data: None,
        };
        assert!(held_by_another(&failure), "acp::engine::held_by_another missed {phrase:?}");

        let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
        up_with(&mut talk, json!({"loadSession": true}));
        talk.hears(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32600, "message": format!("Invalid request: {phrase}")}}));
        assert_eq!(waiting_notes(&talk.heard()), 1, "engine did not enter waiting state on {phrase:?}");
        talk.later(HELD_RETRY_AFTER);
        talk.ev(Ev::Tick);
        assert_eq!(talk.sent_methods(), ["initialize", "session/load", "session/load"], "engine did not retry on {phrase:?}");

                assert!(
            crate::thread_states::is_held_failure(&format!("no session: Invalid request: {phrase}")),
            "thread_states::is_held_failure missed {phrase:?}"
        );
    }
}


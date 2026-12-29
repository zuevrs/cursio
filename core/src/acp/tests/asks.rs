use super::*;

#[test]
fn a_permission_is_a_list_that_the_rail_can_read_and_answer() {
    let mut talk = Talk::new(Options { prompt: Some("test it".into()), ..options(true) });
    talk.up();
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Run cargo test", "kind": "execute",
        "status": "pending", "rawInput": {"command": "cargo test --release"},
    }));
    talk.hears(permission_request(40, "t1", &ALLOW_OR_NOT));
    // Nothing is answered yet, and the pane is told it is waited for.
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()));
    let told = talk.told.last().unwrap();
    assert_eq!(told.state, Some(AgentState::Waiting));
    assert_eq!(told.message.as_deref(), Some("Permission: Run cargo test"));
    assert_eq!(told.agent.as_deref(), Some("Fake Agent 1.2"));

    // The screen is a list as the agents of the terminal draw theirs.
    let menu = menu::find(&talk.plain()).expect("a list to choose from");
    assert_eq!(menu.options, ["Allow once", "Always allow", "Reject"]);
    assert_eq!(menu.cursor, Some(0));
    assert_eq!(menu.question.as_deref(), Some("Allow \u{201c}Run cargo test\u{201d}?"));
    assert!(talk.plain().contains("$ cargo test --release"), "{}", talk.plain());

    // What the rail presses to answer "Reject" is understood.
    for press in menu::answer(&menu, 2) {
        talk.types(&press.bytes(false));
    }
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["id"], 40);
    assert_eq!(answer["result"]["outcome"], json!({"outcome": "selected", "optionId": "no"}));
    // The list is gone from the screen, and what was chosen is said.
    assert!(strip_after_erase(&talk.screen).contains("\u{2717} Reject"), "{}", talk.plain());
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Working));
    // The turn goes on.
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Done));
}


#[test]
fn the_cursor_and_return_choose_too() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.update(call("t1", "Write a file", "edit", "pending"));
    talk.hears(permission_request(41, "t1", &ALLOW_OR_NOT));
    talk.types(b"\x1b[B");
    assert!(talk.screen.ends_with('\n'));
    let again = strip_after_erase(&talk.screen);
    assert!(again.contains("\u{276f} 2. Always allow"), "{again}");
    talk.types(b"\r");
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], "always");
    assert!(strip_after_erase(&talk.screen).contains("\u{2713} Always allow"));
    // Escape says no, when no is offered.
    talk.hears(permission_request(42, "t1", &ALLOW_OR_NOT));
    talk.types(b"\x1b");
    talk.ev(Ev::Key(Key::Esc));
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], "no");
    // And a number is the option it names.
    talk.hears(permission_request(43, "t1", &ALLOW_OR_NOT));
    talk.types(b"1");
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], "once");
}

#[test]
fn something_pasted_and_a_return_are_not_a_yes() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.update(call("t1", "rm -rf build", "execute", "pending"));
    talk.hears(permission_request(44, "t1", &ALLOW_OR_NOT));
    // What the rail does with words typed into its card: a paste, and a
    // moment later a Return. That Return was meant for a question, and
    // is not what allows this.
    let before = talk.sent.len();
    talk.ev(Ev::Key(Key::Paste("sure, go ahead".into())));
    talk.later(Duration::from_millis(160));
    talk.ev(Ev::Key(Key::Enter));
    assert_eq!(talk.sent.len(), before, "nothing was answered");
    // A Return that is the user's own, a while after, is.
    talk.later(Duration::from_secs(3));
    talk.ev(Ev::Key(Key::Enter));
    assert_eq!(talk.sent.len(), before + 1);
}

#[test]
fn what_may_be_done_without_asking_is_what_was_said() {
    let run = |approve: Approve, kind: &str| {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), approve, ..options(true) });
        talk.up();
        talk.update(call("t1", "Some tool", kind, "pending"));
        talk.hears(permission_request(40, "t1", &ALLOW_OR_NOT));
        talk
    };
    // Asked: it waits.
    let talk = run(Approve::Ask, "read");
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Waiting));
    // Looking is allowed without asking, changing and running are not.
    for (kind, allowed) in [("read", true), ("search", true), ("fetch", true), ("think", true), ("edit", false), ("execute", false), ("delete", false), ("other", false)] {
        let talk = run(Approve::Read, kind);
        let answered = talk.sent.last().unwrap()["id"] == 40;
        assert_eq!(answered, allowed, "{kind}");
        if allowed {
            assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], "once");
            assert_ne!(talk.told.last().unwrap().state, Some(AgentState::Waiting));
        } else {
            assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Waiting), "{kind}");
        }
    }
    let talk = run(Approve::All, "execute");
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], "once");
    assert!(talk.plain().contains("(--approve)"));
    // An agent that offers only to allow always is allowed that.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), approve: Approve::All, ..options(true) });
    talk.up();
    talk.hears(permission_request(9, "unknown", &[("a", "Always", "allow_always"), ("n", "No", "reject_once")]));
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], "a");
}

#[test]
fn a_change_that_was_allowed_without_asking_is_shown_when_it_is_made() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), approve: Approve::All, ..options(true) });
    talk.up();
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "e1", "title": "Edit a.rs", "kind": "edit", "status": "pending",
        "content": [{"type": "diff", "path": "a.rs", "oldText": "old line", "newText": "new line"}],
    }));
    talk.hears(permission_request(61, "e1", &ALLOW_OR_NOT));
    assert!(!talk.plain().contains("+ new line"), "it was not asked about, so not shown yet");
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "e1", "status": "completed"}));
    assert!(talk.plain().contains("- old line") && talk.plain().contains("+ new line"), "{}", talk.plain());
}

#[test]
fn with_nobody_to_ask_the_answer_is_no() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), once: true, ..options(false) });
    talk.up();
    talk.update(call("t1", "rm -rf /", "execute", "pending"));
    talk.hears(permission_request(40, "t1", &ALLOW_OR_NOT));
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"], json!({"outcome": "selected", "optionId": "no"}));
    assert!(talk.plain().contains("not allowed: rm -rf /"), "{}", talk.plain());
    // And when it offers no way of saying no, the turn is what is given up.
    talk.hears(permission_request(41, "t1", &[("a", "Yes", "allow_once")]));
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"], json!({"outcome": "cancelled"}));
}

#[test]
fn several_permissions_are_asked_one_at_a_time() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.update(call("t1", "First", "edit", "pending"));
    talk.update(call("t2", "Second", "edit", "pending"));
    talk.hears(permission_request(50, "t1", &ALLOW_OR_NOT));
    talk.hears(permission_request(51, "t2", &ALLOW_OR_NOT));
    assert!(talk.plain().contains("Allow \u{201c}First\u{201d}?"));
    assert!(!talk.plain().contains("Allow \u{201c}Second\u{201d}?"));
    talk.types(b"1");
    assert_eq!(talk.sent.last().unwrap()["id"], 50);
    // The next is asked, and the pane still waits.
    assert!(strip_after_erase(&talk.screen).contains("Allow \u{201c}Second\u{201d}?"), "{}", talk.plain());
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Waiting));
    assert_eq!(talk.told.last().unwrap().message.as_deref(), Some("Permission: Second"));
    talk.types(b"3");
    assert_eq!(talk.sent.last().unwrap()["id"], 51);
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Working));
}

#[test]
fn the_diff_asked_about_is_not_shown_twice() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "e1", "title": "Edit a.rs", "kind": "edit", "status": "pending",
        "content": [{"type": "diff", "path": "a.rs", "oldText": "old line", "newText": "new line"}],
    }));
    talk.hears(permission_request(60, "e1", &ALLOW_OR_NOT));
    assert!(talk.plain().contains("- old line") && talk.plain().contains("+ new line"));
    talk.types(b"1");
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "e1", "status": "completed"}));
    let after = strip_after_erase(&talk.screen);
    assert!(!after.contains("a.rs") && !after.contains("+ new line"), "{after}");
}

// ---- what is asked by elicitation

fn elicits(id: u64, message: &str, properties: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": {
        "mode": "form", "sessionId": "s1", "message": message,
        "requestedSchema": {"type": "object", "properties": properties},
    }})
}

/// What omp sends for a question that has answers to choose from, and one with answers of which any may be chosen.
fn dialog_of_two() -> Value {
    elicits(
        60,
        "Answer 2 questions",
        json!({
            "q0": {"type": "string", "title": "What to work on?", "description": "mp-skills",
                   "oneOf": [{"const": "Clean", "title": "Clean", "description": "Check what is in progress"},
                             {"const": "Review", "title": "Review"}],
                   "default": "Review"},
            "q0__other": {"type": "string", "title": "Other (type your own)"},
            "q1": {"type": "array", "title": "Which parts?",
                   "items": {"anyOf": [{"const": "docs", "title": "Docs"}, {"const": "tests", "title": "Tests"}]}},
            "q1__other": {"type": "string", "title": "Other (type your own)"},
        }),
    )
}

#[test]
fn what_is_said_of_the_client_has_the_form_only_where_somebody_can_fill_it_in() {
    let mut talk = Talk::new(options(true));
    talk.ev(Ev::Start);
    assert_eq!(talk.sent[0]["params"]["clientCapabilities"]["elicitation"], json!({"form": {}, "url": {}}));
    let mut talk = Talk::new(Options { once: true, prompt: Some("go".into()), ..options(false) });
    talk.ev(Ev::Start);
    assert!(talk.sent[0]["params"]["clientCapabilities"].get("elicitation").is_none());
}

#[test]
fn a_select_is_a_list_and_a_number_answers_it() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(elicits(61, "Pick one", json!({"value": {"type": "string", "enum": ["alpha", "beta"]}})));
    let told = talk.told.last().unwrap();
    assert_eq!(told.state, Some(AgentState::Waiting));
    assert_eq!(told.message.as_deref(), Some("Question: Pick one"));
    let menu = menu::find(&talk.plain()).expect("a list to choose from");
    assert_eq!(menu.options, ["alpha", "beta"]);
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "nothing is answered yet");
    // The rail answers it as it answers any list.
    for press in menu::answer(&menu, 1) {
        talk.types(&press.bytes(false));
    }
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["id"], 61);
    assert_eq!(answer["result"], json!({"action": "accept", "content": {"value": "beta"}}));
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Working));
    assert!(talk.asks_is_empty());
    assert!(talk.plain().contains("Pick one: beta"), "{}", talk.plain());
}

#[test]
fn a_tool_that_begins_after_the_question_is_asked_does_not_take_the_agent_back_to_work() {
    // What omp really sends: the question first, and then the tool call that is the asking.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(elicits(63, "Which colour?", json!({"value": {"type": "string", "enum": ["Red", "Blue"]}})));
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Waiting));
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "q1", "title": "Asking which colour", "kind": "other",
        "status": "pending",
    }));
    let told = talk.told.last().unwrap();
    assert_eq!(told.state, Some(AgentState::Waiting), "it is still waited for");
    assert_eq!(told.message.as_deref(), Some("Question: Which colour?"));
    // Answered, it is at work, and at what it began.
    talk.types(b"2");
    let told = talk.told.last().unwrap();
    assert_eq!(told.state, Some(AgentState::Working));
    assert_eq!(told.activity.as_deref(), Some("Asking which colour"));
}

#[test]
fn a_confirmation_is_a_yes_or_a_no_and_a_line_is_written() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(elicits(62, "Delete it?\n\nIt cannot be undone.", json!({"value": {"type": "boolean"}})));
    let shown = talk.plain();
    assert!(shown.contains("Delete it?") && shown.contains("It cannot be undone.") && shown.contains("1. Yes"), "{shown}");
    talk.types(b"2");
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "accept", "content": {"value": false}}));
    assert!(talk.plain().contains("Delete it?: No"), "{}", talk.plain());

    // A line of text: typed, and sent with Return; what is typed is not taken for choosing.
    talk.hears(elicits(63, "What name?", json!({"value": {"type": "string", "description": "for the branch"}})));
    assert!(talk.plain().contains("Type the answer"), "{}", talk.plain());
    talk.types(b"12 j");
    assert!(!talk.asks_is_empty(), "typing is not answering");
    talk.types(b"\r");
    assert_eq!(talk.sent.last().unwrap()["id"], 63);
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "accept", "content": {"value": "12 j"}}));

    // Escape lets go of it, and the agent is told so.
    talk.hears(elicits(64, "What name?", json!({"value": {"type": "string"}})));
    talk.ev(Ev::Key(Key::Esc));
    assert_eq!(talk.sent.last().unwrap()["id"], 64);
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "cancel"}));
    assert!(talk.asks_is_empty());
}

#[test]
fn a_number_that_is_not_one_is_asked_again_with_what_was_typed() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(elicits(65, "How many?", json!({"value": {"type": "integer"}})));
    talk.types(b"1.5\r");
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "1.5 is not a whole number");
    assert!(!talk.asks_is_empty());
    // What was typed is there to be mended.
    talk.types(b"\x7f\x7f");
    talk.types(b"\r");
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "accept", "content": {"value": 1}}));
}

#[test]
fn the_questions_of_omp_are_asked_one_after_the_other_and_answered_together() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(dialog_of_two());
    let shown = talk.plain();
    assert!(shown.contains("What to work on? (1/2)") && shown.contains("mp-skills"), "{shown}");
    assert!(shown.contains("1. Clean \u{2014} Check what is in progress") && shown.contains("3. Other (type your own)"), "{shown}");
    assert_eq!(talk.told.last().unwrap().message.as_deref(), Some("Question: What to work on?"));
    // The recommended one is where the cursor is.
    assert!(shown.contains("\u{276f} 2. Review"), "{shown}");
    // The rail reads the first of two as one that goes on, so that the card stays for the second.
    let first = menu::find(&shown).expect("a list");
    assert!(first.more && menu::leaves_it_open(&first, 0), "{shown}");
    talk.types(b"1");
    // The next, a list in which more than one can be marked.
    let shown = strip_after_erase(&talk.screen);
    assert!(shown.contains("Which parts? (2/2)") && shown.contains("1. [ ] Docs") && shown.contains("4. Send"), "{shown}");
    // The last of them: a box that is marked leaves it open, and the row that sends does not.
    let second = menu::find(&shown).expect("a list of boxes");
    assert!(!second.more && menu::leaves_it_open(&second, 0) && !menu::leaves_it_open(&second, 3), "{shown}");
    assert_eq!(talk.told.last().unwrap().message.as_deref(), Some("Question: Which parts?"));
    talk.types(b"1");
    talk.types(b"2");
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "marking is not answering");
    talk.types(b"4");
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["id"], 60);
    assert_eq!(answer["result"], json!({"action": "accept", "content": {"q0": "Clean", "q1": ["docs", "tests"]}}));
    assert!(talk.asks_is_empty());
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Working));
}

#[test]
fn words_of_the_users_own_stand_beside_the_choices() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(dialog_of_two());
    // The row that is for them asks for the words, and Escape goes back to the list.
    talk.types(b"3");
    assert!(talk.plain().contains("Type the answer"), "{}", talk.plain());
    talk.ev(Ev::Key(Key::Esc));
    assert!(!talk.asks_is_empty());
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "Escape in the words goes back to the list");
    talk.types(b"3");
    talk.types(b"tidy up\r");
    // Docs is marked; the row for their own words is marked, then what is marked is sent.
    talk.types(b"1");
    talk.types(b"3");
    talk.types(b"4");
    talk.types(b"and more\r");
    let answer = talk.sent.last().unwrap();
    // What they wrote is sent beside the field, and the field has no choice in it.
    assert_eq!(
        answer["result"],
        json!({"action": "accept", "content": {"q0__other": "tidy up", "q1": ["docs"], "q1__other": "and more"}})
    );
}

#[test]
fn a_window_answers_a_form_by_clicking_by_picking_and_by_writing() {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.heard();
    talk.hears(dialog_of_two());
    let told = talk.heard();
    let Some(chat::Event::Ask { id, what, title, offers, shape, .. }) = told.iter().rev().find(|event| matches!(event, chat::Event::Ask { .. })) else {
        panic!("a question in {told:?}");
    };
    assert_eq!((*what, title.as_str()), (chat::AskKind::Question, "What to work on?"));
    // The offers are the choices, with the words that go with them, and no row for words of their own.
    assert_eq!(offers, &["Clean", "Review"]);
    assert_eq!(shape.notes, ["Check what is in progress", ""]);
    assert_eq!((shape.pick, shape.head.as_deref(), shape.step), (Some(1), Some("mp-skills"), Some((0, 2))));
    assert_eq!(shape.free.as_deref(), Some("Other (type your own)"));
    assert!(!shape.multi);
    let first = *id;
    // Words are the answer, where the field lets them be. (Mended to the new fact, his A948f: the fields of a form that a window shows are one
    // ask with one id, paged through, so the window is told nothing of an answer until the last field is given, and the second field has the id
    // of the first.)
    talk.says(chat::Input::Reply { ask: first, text: "something else".into() });
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Answered { .. })), "the form is answered once, at its last field: {told:?}");
    let (second, _, title, offers) = ask_of(&told);
    assert_eq!(second, first);
    assert_eq!((title.as_str(), offers.as_slice()), ("Which parts?", &["Docs".to_string(), "Tests".to_string()][..]));
    let Some(chat::Event::Ask { shape, .. }) = told.iter().rev().find(|event| matches!(event, chat::Event::Ask { .. })) else {
        panic!("a question");
    };
    assert!(shape.multi);
    assert_eq!(shape.step, Some((1, 2)));
    // An answer to what is not asked is nothing (the id of another ask: the form's own id is the one that is asked now).
    talk.says(chat::Input::Pick { ask: first + 1000, chosen: vec![0], text: None });
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()));
    talk.says(chat::Input::Pick { ask: second, chosen: vec![1, 0, 1, 9], text: Some("  and docs  ".into()) });
    let answer = talk.sent.last().unwrap();
    assert_eq!(
        answer["result"],
        json!({"action": "accept", "content": {"q0__other": "something else", "q1": ["tests", "docs"], "q1__other": "and docs"}})
    );
    let told = talk.heard();
    assert_eq!(
        told.iter().filter(|event| matches!(event, chat::Event::Answered { .. })).collect::<Vec<_>>(),
        [&chat::Event::Answered { id: first, label: Some("something else \u{b7} Docs, Tests, and docs".into()), ok: true }],
        "the window is told once, with the answer of each field: {told:?}"
    );
    assert!(talk.asks_is_empty());
    // A question of one choice is answered by a click on it, and one that is let go of is let go of.
    talk.hears(elicits(66, "Pick one", json!({"value": {"type": "string", "enum": ["a", "b"]}})));
    let told = talk.heard();
    let (id, _, _, _) = ask_of(&told);
    talk.says(chat::Input::Answer { ask: id, choice: Some(1) });
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "accept", "content": {"value": "b"}}));
    talk.hears(elicits(67, "Pick one", json!({"value": {"type": "string", "enum": ["a", "b"]}})));
    let told = talk.heard();
    let (id, _, _, _) = ask_of(&told);
    talk.says(chat::Input::Answer { ask: id, choice: None });
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "cancel"}));
    // Words to a question that wants a choice and has no place for words are not an answer.
    talk.hears(elicits(68, "Pick one", json!({"value": {"type": "string", "enum": ["a", "b"]}})));
    let told = talk.heard();
    let (id, _, _, _) = ask_of(&told);
    talk.says(chat::Input::Reply { ask: id, text: "c".into() });
    assert!(!talk.asks_is_empty());
    assert_eq!(talk.sent.last().unwrap()["id"], 67);
}

#[test]
fn a_form_is_given_up_with_the_turn_and_declined_where_nobody_is_or_it_is_not_one() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(dialog_of_two());
    talk.types(&[0x03]);
    let answers: Vec<&Value> = talk.sent.iter().filter(|value| value["id"] == 60).collect();
    assert_eq!(answers[0]["result"], json!({"action": "cancel"}));
    assert!(talk.sent_methods().contains(&"session/cancel".to_string()));
    // Nobody to ask: it is declined, and said.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), once: true, ..options(false) });
    talk.up();
    talk.hears(elicits(69, "Pick one", json!({"value": {"type": "string", "enum": ["a", "b"]}})));
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "decline"}));
    assert!(talk.plain().contains("not answered: Pick one (nobody to ask)"), "{}", talk.plain());
    // What is not a form is declined.
    talk.hears(json!({"jsonrpc": "2.0", "id": 70, "method": "elicitation/create",
        "params": {"mode": "url", "message": "Sign in", "url": "https://example.com"}}));
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "decline"}));
    // A link is no form either, and where nobody is to ask it is not opened.
    talk.hears(opens(71, "Sign in", "https://example.com/login"));
    assert_eq!(talk.sent.last().unwrap()["id"], 71);
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "decline"}));
    assert!(talk.plain().contains("not answered: Open example.com in your browser? (nobody to ask)"), "{}", talk.plain());
}

/// What an agent sends to have a link opened (`elicitation/create` of `mode: "url"`).
fn opens(id: u64, message: &str, url: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": {
        "mode": "url", "sessionId": "s1", "elicitationId": "e-1", "message": message, "url": url,
    }})
}

const LOGIN: &str = "https://github.com/login/device?code=AB-12";

fn opened(told: &[chat::Event]) -> Vec<&String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::OpenUrl { url } => Some(url),
            _ => None,
        })
        .collect()
}

#[test]
fn a_link_that_the_agent_asks_to_open_is_shown_and_opened_when_the_user_says_yes_and_not_before() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.hears(opens(70, "Sign in to GitHub to go on", LOGIN));
    let told = talk.heard();
    let (ask, what, title, offers) = ask_of(&told);
    assert_eq!((what, offers.as_slice()), (chat::AskKind::Question, ["Open link".to_string(), "Cancel".to_string()].as_slice()));
    // What it says and where it leads are what the person decides by: the domain, the whole address, and the agent's words.
    assert!(title.contains("github.com"), "{title}");
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Ask { details, shape, .. }
            if details == &vec![Detail::Output(LOGIN.into())] && shape.head.as_deref() == Some("Sign in to GitHub to go on"))),
        "{told:?}"
    );
    // Nothing is opened, and nothing is answered, until the person has said.
    assert!(opened(&told).is_empty(), "{told:?}");
    assert!(talk.sent.iter().all(|sent| sent["id"] != 70), "{:?}", talk.sent);
    assert!(!talk.asks_is_empty());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    let answer = talk.sent.last().unwrap();
    assert_eq!((&answer["id"], &answer["result"]), (&json!(70), &json!({"action": "accept"})));
    let told = talk.heard();
    assert_eq!(opened(&told), [LOGIN], "{told:?}");
    assert!(told.contains(&chat::Event::Answered { id: ask, label: Some("Open link".into()), ok: true }), "{told:?}");
    assert!(talk.asks_is_empty());
    // A window that comes later is told what was said, and is not told to open it again.
    talk.later(Duration::from_secs(5));
    talk.says(chat::Input::Resend);
    let told = talk.heard();
    assert_eq!(told[0], chat::Event::Reset);
    assert!(told.iter().any(|event| matches!(event, chat::Event::Answered { id, ok: true, .. } if *id == ask)), "{told:?}");
    assert!(opened(&told).is_empty(), "{told:?}");
}

#[test]
fn a_link_that_the_user_does_not_want_is_not_opened() {
    // The row that says no is a decline; a question that is let go of is a cancel.
    for (choice, answer) in [(Some(1), json!({"action": "decline"})), (None, json!({"action": "cancel"}))] {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
        talk.up();
        talk.heard();
        talk.hears(opens(71, "Sign in", LOGIN));
        let (ask, ..) = ask_of(&talk.heard());
        talk.says(chat::Input::Answer { ask, choice });
        let sent = talk.sent.last().unwrap();
        assert_eq!((&sent["id"], &sent["result"]), (&json!(71), &answer), "{choice:?}");
        let told = talk.heard();
        assert!(opened(&told).is_empty(), "{told:?}");
        assert!(told.iter().any(|event| matches!(event, chat::Event::Answered { id, ok: false, .. } if *id == ask)), "{told:?}");
        assert!(talk.asks_is_empty());
    }
    // So is one that the turn's end gives up.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(opens(72, "Sign in", LOGIN));
    talk.types(&[0x03]);
    let answers: Vec<&Value> = talk.sent.iter().filter(|value| value["id"] == 72).collect();
    assert_eq!(answers[0]["result"], json!({"action": "cancel"}));
}

#[test]
fn a_link_is_answered_at_the_keyboard_and_said_on_the_screen_where_there_is_no_window() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(opens(73, "Sign in", LOGIN));
    let screen = talk.plain();
    assert!(screen.contains("Open github.com in your browser?") && screen.contains(LOGIN) && screen.contains("Sign in"), "{screen}");
    assert!(screen.contains("Open link") && screen.contains("Cancel"), "{screen}");
    talk.types(b"1");
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "accept"}));
    assert!(talk.plain().contains(&format!("\u{2713} Open link: {LOGIN}")), "{}", talk.plain());
    assert!(talk.asks_is_empty());
}

#[test]
fn a_link_that_is_not_a_plain_web_address_is_declined_without_asking() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    let urls = ["file:///etc/passwd", "javascript:alert(1)", "https://good.example@evil.example/", "https://exa mple.com", ""];
    for (at, url) in urls.into_iter().enumerate() {
        let id = 80 + at as u64;
        talk.hears(opens(id, "Open it", url));
        let sent = talk.sent.last().unwrap();
        assert_eq!((&sent["id"], &sent["result"]), (&json!(id), &json!({"action": "decline"})), "{url:?}");
        let told = talk.heard();
        assert!(!told.iter().any(|event| matches!(event, chat::Event::Ask { .. } | chat::Event::OpenUrl { .. })), "{url:?}: {told:?}");
        assert!(talk.asks_is_empty());
    }
}

#[test]
fn the_end_of_an_elicitation_that_the_agent_tells_of_is_no_answer_and_no_harm() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.hears(opens(74, "Sign in", LOGIN));
    let (ask, ..) = ask_of(&talk.heard());
    let sent = talk.sent.len();
    talk.hears(json!({"jsonrpc": "2.0", "method": "elicitation/complete", "params": {"elicitationId": "e-1"}}));
    assert_eq!(talk.sent.len(), sent, "{:?}", talk.sent);
    assert_eq!(talk.exit, None);
    let told = talk.heard();
    assert!(told.iter().all(|event| !matches!(event, chat::Event::Note { bad: true, .. })), "{told:?}");
    // The question stays for the person to answer.
    assert!(!talk.asks_is_empty());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "accept"}));
}
#[test]
fn a_permission_is_asked_of_a_window_and_answered_by_it() {
    let mut talk = Talk::new(Options { prompt: Some("test it".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Run cargo test", "kind": "execute",
        "status": "pending", "rawInput": {"command": "cargo test"},
    }));
    talk.hears(permission_request(40, "t1", &ALLOW_OR_NOT));
    let told = talk.heard();
    let (ask, what, title, offers) = ask_of(&told);
    assert_eq!(what, chat::AskKind::Permission);
    assert_eq!(title, "Run cargo test");
    assert_eq!(offers, ["Allow once", "Always allow", "Reject"]);
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Ask { details, .. }
            if details.contains(&Detail::Output("$ cargo test".into())))),
        "{told:?}"
    );
    // An answer to something else is not the answer.
    talk.says(chat::Input::Answer { ask: ask + 7, choice: Some(0) });
    talk.says(chat::Input::Answer { ask, choice: Some(9) });
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "{:?}", talk.sent);
    // The offer at 1 is a yes.
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["id"], 40);
    assert_eq!(answer["result"]["outcome"], json!({"outcome": "selected", "optionId": "always"}));
    assert_eq!(talk.heard(), [chat::Event::Answered { id: ask, label: Some("Always allow".into()), ok: true }]);
    assert!(talk.asks_is_empty());
    // The screen of the pane has said so too.
    assert!(strip_after_erase(&talk.screen).contains("\u{2713} Always allow"), "{}", talk.plain());
}

#[test]
fn a_question_let_go_of_is_a_no() {
    let mut talk = Talk::new(Options { prompt: Some("test it".into()), ..chatty() });
    talk.up();
    talk.update(call("t1", "Run it", "execute", "pending"));
    talk.hears(permission_request(41, "t1", &ALLOW_OR_NOT));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: None });
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["result"]["outcome"], json!({"outcome": "selected", "optionId": "no"}));
    assert_eq!(talk.heard(), [chat::Event::Answered { id: ask, label: Some("Reject".into()), ok: false }]);
}

#[test]
fn questions_come_to_a_window_one_after_the_other_as_one_ask_that_is_answered_once() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.hears(cursor_asks(50, two_questions()));
    let (first, what, title, offers) = ask_of(&talk.heard());
    assert_eq!((what, title.as_str()), (chat::AskKind::Question, "Which mode?"));
    assert_eq!(offers, ["Agent", "Plan"]);
    talk.says(chat::Input::Answer { ask: first, choice: Some(1) });
    let told = talk.heard();
    // The same ask is told again at the next question, and nothing is said to be answered before all of them are.
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Answered { .. })), "{told:?}");
    let (second, _, title, offers) = ask_of(&told);
    assert_eq!(first, second);
    assert_eq!((title.as_str(), offers.as_slice()), ("Run the tests?", ["Yes".to_string(), "No".to_string()].as_slice()));
    // What was not asked is no more to answer.
    talk.says(chat::Input::Answer { ask: first + 1, choice: Some(0) });
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()));
    talk.says(chat::Input::Answer { ask: second, choice: Some(0) });
    assert!(talk.heard().contains(&chat::Event::Answered { id: first, label: Some("Plan \u{b7} Yes".into()), ok: true }));
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["id"], 50);
    assert_eq!(
        answer["result"]["outcome"]["answers"],
        json!([
            {"questionId": "mode", "selectedOptionIds": ["plan"]},
            {"questionId": "tests", "selectedOptionIds": ["yes"]},
        ])
    );
}

#[test]
fn a_plan_is_a_message_with_the_choices_of_what_to_do_with_it() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": 60, "method": "cursor/create_plan", "params": {
        "toolCallId": "p1", "name": "Tidy up", "overview": "Two small steps.", "plan": "1. Look\n2. Change",
    }}));
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Said { text, fresh: true }
            if text.contains("Plan: Tidy up") && text.contains("Two small steps.") && text.contains("2. Change"))),
        "{told:?}"
    );
    let (ask, what, ..) = ask_of(&told);
    assert_eq!(what, chat::AskKind::Plan);
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!(talk.heard(), [chat::Event::Answered { id: ask, label: Some("Plan accepted".into()), ok: true }]);
    assert_eq!(talk.sent.last().unwrap()["id"], 60);
}

/// The asks among what a window was told, in the order they were told.
fn asks_told(told: &[chat::Event]) -> Vec<(u64, String, chat::Shape)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Ask { id, title, shape, .. } => Some((*id, title.clone(), shape.clone())),
            _ => None,
        })
        .collect()
}

fn parser_question(id: u64) -> Value {
    elicits(id, "Which parser?", json!({"parser": {"type": "string", "title": "Which parser?", "oneOf": [
        {"const": "hand", "title": "Hand-written"}, {"const": "pest", "title": "pest"}]}}))
}

#[test]
fn what_was_answered_stays_in_what_a_window_is_told_again() {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.heard();
    talk.hears(parser_question(70));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    let told = talk.heard();
    assert!(told.contains(&chat::Event::Answered { id: ask, label: Some("Hand-written".into()), ok: true }), "{told:?}");
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "accept", "content": {"parser": "hand"}}));
    // A window that comes late, or that asks again after its link was cut, is told the question and then its answer: what was answered
    // is a line of the conversation that it does not lose.
    talk.later(Duration::from_secs(5));
    talk.says(chat::Input::Resend);
    let told = talk.heard();
    assert_eq!(told[0], chat::Event::Reset);
    let asked = told.iter().position(|event| matches!(event, chat::Event::Ask { id, .. } if *id == ask)).expect("the question");
    let answered = told
        .iter()
        .position(|event| matches!(event, chat::Event::Answered { id, label: Some(label), ok: true } if *id == ask && label == "Hand-written"))
        .expect("the answer");
    assert!(asked < answered, "{told:?}");
    // It is told once: a window that reads it twice does not have two lines.
    assert_eq!(told.iter().filter(|event| matches!(event, chat::Event::Ask { id, .. } if *id == ask)).count(), 1, "{told:?}");
}

#[test]
fn an_ask_that_was_let_go_of_says_skipped_and_one_that_was_stopped_says_nothing() {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.heard();
    // A question let go of is Skipped, and the agent is told it was not answered.
    talk.hears(parser_question(71));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: None });
    let told = talk.heard();
    assert!(told.contains(&chat::Event::Answered { id: ask, label: Some(chat::SKIPPED.into()), ok: false }), "{told:?}");
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "cancel"}));
    // A permission let go of is refused where the agent offers a refusal, and says Skipped where it offers none.
    talk.update(call("t1", "Run it", "execute", "in_progress"));
    talk.hears(permission_request(72, "t1", &ALLOW_OR_NOT));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: None });
    assert!(talk.heard().contains(&chat::Event::Answered { id: ask, label: Some("Reject".into()), ok: false }));
    talk.hears(permission_request(73, "t1", &[("once", "Allow once", "allow_once")]));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: None });
    assert!(talk.heard().contains(&chat::Event::Answered { id: ask, label: Some(chat::SKIPPED.into()), ok: false }));
    // What was stopped with the turn was not answered by anybody: it says nothing, and the window words it "Not answered".
    talk.hears(permission_request(74, "t1", &ALLOW_OR_NOT));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Cancel);
    assert!(talk.heard().contains(&chat::Event::Answered { id: ask, label: None, ok: false }));
}

#[test]
fn a_second_ask_waits_behind_the_first_and_never_takes_its_place() {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.update(call("t1", "Run a", "execute", "in_progress"));
    talk.update(call("t2", "Run b", "execute", "in_progress"));
    talk.heard();
    talk.hears(permission_request(42, "t1", &ALLOW_OR_NOT));
    let told = talk.heard();
    let asks = asks_told(&told);
    assert_eq!(asks.len(), 1, "{told:?}");
    let first = asks[0].0;
    // What the window needs to word each offer is told with it, so that it does not guess from the names.
    assert_eq!(asks[0].2.ways, ["allow_once", "allow_always", "reject_once"]);
    assert_eq!(asks[0].2.behind, 0);
    // A second request while the first is open: the first is told again with how many wait behind it, and the second is not asked yet.
    talk.hears(permission_request(43, "t2", &ALLOW_OR_NOT));
    let told = talk.heard();
    let asks = asks_told(&told);
    assert_eq!(asks.len(), 1, "{told:?}");
    assert_eq!((asks[0].0, asks[0].2.behind), (first, 1));
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "nobody has answered yet");
    // Answered, the first goes to its own request, and the second is asked with nobody behind it.
    talk.says(chat::Input::Answer { ask: first, choice: Some(0) });
    let sent = talk.sent.last().unwrap();
    assert_eq!((sent["id"].clone(), sent["result"]["outcome"]["optionId"].clone()), (json!(42), json!("once")));
    let told = talk.heard();
    let (second, ..) = ask_of(&told);
    assert_ne!(second, first);
    assert_eq!(asks_told(&told).last().unwrap().2.behind, 0);
    talk.says(chat::Input::Answer { ask: second, choice: Some(2) });
    let sent = talk.sent.last().unwrap();
    assert_eq!((sent["id"].clone(), sent["result"]["outcome"]["optionId"].clone()), (json!(43), json!("no")));
    assert!(talk.asks_is_empty());
    // A window that comes late is told the first once, with the answer it got, and not the first twice.
    talk.later(Duration::from_secs(5));
    talk.says(chat::Input::Resend);
    let told = talk.heard();
    let asks = asks_told(&told);
    assert_eq!(asks.iter().map(|(id, ..)| *id).collect::<Vec<_>>(), [first, second], "{told:?}");
}

#[test]
fn the_questions_of_one_form_are_asked_in_order_and_answered_in_order() {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.heard();
    talk.hears(elicits(
        80,
        "Answer 3 questions",
        json!({
            "q0": {"type": "string", "title": "Which parser?", "oneOf": [{"const": "hand", "title": "Hand-written"}, {"const": "pest", "title": "pest"}]},
            "q1": {"type": "array", "title": "Which checks?", "items": {"anyOf": [{"const": "fmt", "title": "Format"}, {"const": "lint", "title": "Lint"}]}},
            "q2": {"type": "string", "title": "Which branch?", "oneOf": [{"const": "main", "title": "main"}, {"const": "dev", "title": "dev"}]},
        }),
    ));
    let told = talk.heard();
    let asks = asks_told(&told);
    assert_eq!((asks.len(), asks[0].1.as_str(), asks[0].2.step), (1, "Which parser?", Some((0, 3))), "{told:?}");
    // Mended to the new fact (his A948f): the fields are one ask that is paged through, so an answer is held and not told as given until the
    // last field is, and the fields have the one id.
    talk.says(chat::Input::Answer { ask: asks[0].0, choice: Some(1) });
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Answered { .. })), "{told:?}");
    let asks_two = asks_told(&told);
    assert_eq!((asks_two.len(), asks_two[0].1.as_str(), asks_two[0].2.step, asks_two[0].2.multi), (1, "Which checks?", Some((1, 3)), true), "{told:?}");
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "the agent is told when the last one is answered, not before");
    talk.says(chat::Input::Pick { ask: asks_two[0].0, chosen: vec![1, 0], text: None });
    let told = talk.heard();
    let asks_three = asks_told(&told);
    assert_eq!((asks_three.len(), asks_three[0].1.as_str(), asks_three[0].2.step), (1, "Which branch?", Some((2, 3))), "{told:?}");
    // The three questions are one ask, with one id.
    assert!(asks[0].0 == asks_two[0].0 && asks_two[0].0 == asks_three[0].0);
    talk.says(chat::Input::Answer { ask: asks_three[0].0, choice: Some(1) });
    assert_eq!(
        talk.sent.last().unwrap()["result"],
        json!({"action": "accept", "content": {"q0": "pest", "q1": ["lint", "fmt"], "q2": "dev"}})
    );
    let told = talk.heard();
    assert!(told.contains(&chat::Event::Answered { id: asks[0].0, label: Some("pest \u{b7} Format, Lint \u{b7} dev".into()), ok: true }), "{told:?}");
    assert!(talk.asks_is_empty());
}

#[test]
fn a_permission_that_offers_nothing_to_choose_is_cancelled_and_not_asked() {
    // Enter on a list with no row used to answer row 0, and `ask.offers[0]` was not there: the chat panicked.
    for offered in [json!([]), json!([{"name": "no id", "kind": "allow_once"}]), Value::Null] {
        let mut talk = Talk::new(Options { prompt: Some("test it".into()), ..options(true) });
        talk.up();
        let mut request = permission_request(40, "t1", &[]);
        request["params"]["options"] = offered.clone();
        talk.hears(request);
        talk.types(b"\r");
        assert!(talk.asks_is_empty(), "{offered}: nothing can be chosen, so nothing is asked");
        let answer = talk.sent.last().unwrap();
        assert_eq!(answer["id"], 40, "{offered}");
        assert_eq!(answer["result"]["outcome"], json!({"outcome": "cancelled"}), "{offered}");
        assert_eq!(talk.exit, None, "{offered}");
    }
}

#[test]
fn a_permission_that_comes_after_stop_is_cancelled_and_not_asked() {
    let mut talk = Talk::new(Options { prompt: Some("test it".into()), ..options(true) });
    talk.up();
    talk.types(&[0x03]);
    assert!(talk.sent_methods().contains(&"session/cancel".to_string()), "{:?}", talk.sent);
    // The turn is being cancelled: a request that arrives now is for a turn that is over, and Ctrl-C at its list would leave.
    talk.hears(permission_request(41, "t1", &ALLOW_OR_NOT));
    assert!(talk.asks_is_empty());
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["id"], 41);
    assert_eq!(answer["result"]["outcome"], json!({"outcome": "cancelled"}));
    assert_eq!(talk.exit, None);
}

// ---- what is left at the end of a turn, and a session that is never opened

#[test]
fn a_permission_that_is_still_asked_when_the_turn_ends_is_answered_cancelled() {
    let mut talk = Talk::new(Options { prompt: Some("test it".into()), ..options(true) });
    talk.up();
    talk.hears(permission_request(42, "t1", &ALLOW_OR_NOT));
    assert!(!talk.asks_is_empty(), "the user is asked");
    // The agent ends the turn without waiting for the answer.
    let turn = talk.sent.iter().find(|value| value["method"] == "session/prompt").expect("a prompt").clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": turn["id"], "result": {"stopReason": "end_turn"}}));
    assert!(talk.asks_is_empty(), "nothing is asked of the user any more");
    let answer = talk.sent.iter().find(|value| value["id"] == 42 && value.get("method").is_none()).expect("the request was answered");
    assert_eq!(answer["result"]["outcome"], json!({"outcome": "cancelled"}));
    assert_eq!(talk.exit, None);
}

// ---- a set of questions that can be paged through (`Shape::kept`, `Input::Step`) ----------------------------------------------

/// Three questions of Cursor's: a choice of one, a choice of several, and a choice of one.
fn three_questions() -> Value {
    json!([
        {"id": "mode", "prompt": "Which mode?", "options": [{"id": "agent", "label": "Agent"}, {"id": "plan", "label": "Plan"}]},
        {"id": "parts", "prompt": "Which parts?", "allowMultiple": true,
         "options": [{"id": "docs", "label": "Docs"}, {"id": "tests", "label": "Tests"}, {"id": "lint", "label": "Lint"}]},
        {"id": "run", "prompt": "Run the tests?", "options": [{"id": "yes", "label": "Yes"}, {"id": "no", "label": "No"}]},
    ])
}

/// A conversation in which a window is told a set of three questions: the number the window knows the set by, and what it was told.
fn asked_three() -> (Talk, u64, Vec<chat::Event>) {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.heard();
    talk.hears(cursor_asks(80, three_questions()));
    let told = talk.heard();
    let (id, ..) = ask_of(&told);
    (talk, id, told)
}

/// Every ask a window was told, as (id, title, shape), and how many times it was told that something was answered.
fn asks_and_answers(told: &[chat::Event]) -> (Vec<(u64, String, chat::Shape)>, usize) {
    (asks_told(told), told.iter().filter(|event| matches!(event, chat::Event::Answered { .. })).count())
}

/// What the agent was answered to its request `rpc` (the set of `asked_three` is request 80).
fn the_answer_to_the_agent(talk: &Talk, rpc: u64) -> Option<&Value> {
    talk.sent.iter().rev().find(|value| value["id"] == rpc)
}

#[test]
fn a_set_of_questions_is_one_ask_for_the_window_from_the_first_question_to_the_last() {
    let (mut talk, id, told) = asked_three();
    let (asks, answered) = asks_and_answers(&told);
    assert_eq!((asks.len(), answered, asks[0].1.as_str()), (1, 0, "Which mode?"), "{told:?}");
    assert_eq!((asks[0].2.step, asks[0].2.kept, asks[0].2.picked.is_empty()), (Some((0, 3)), true, true), "{told:?}");
    // The first is answered: the same ask is told again at the second, and nothing is said to have been answered.
    talk.says(chat::Input::Answer { ask: id, choice: Some(1) });
    let told = talk.heard();
    let (asks, answered) = asks_and_answers(&told);
    assert_eq!((asks.len(), answered), (1, 0), "{told:?}");
    assert_eq!((asks[0].0, asks[0].1.as_str(), asks[0].2.step, asks[0].2.multi), (id, "Which parts?", Some((1, 3)), true), "{told:?}");
    // The second, in which several are chosen.
    talk.says(chat::Input::Pick { ask: id, chosen: vec![0, 1], text: None });
    let told = talk.heard();
    let (asks, answered) = asks_and_answers(&told);
    assert_eq!((asks.len(), answered, asks[0].0, asks[0].1.as_str(), asks[0].2.step), (1, 0, id, "Run the tests?", Some((2, 3))), "{told:?}");
    assert!(the_answer_to_the_agent(&talk, 80).is_none(), "the agent is told when the last is answered, not before");
    // The last: the set is answered once, and the agent is told all of it.
    talk.says(chat::Input::Answer { ask: id, choice: Some(0) });
    let told = talk.heard();
    let (asks, answered) = asks_and_answers(&told);
    assert_eq!((asks.len(), answered), (0, 1), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Answered { id: was, ok: true, .. } if *was == id)), "{told:?}");
    assert_eq!(
        the_answer_to_the_agent(&talk, 80).unwrap()["result"],
        json!({"outcome": {"outcome": "answered", "answers": [
            {"questionId": "mode", "selectedOptionIds": ["plan"]},
            {"questionId": "parts", "selectedOptionIds": ["docs", "tests"]},
            {"questionId": "run", "selectedOptionIds": ["yes"]},
        ]}})
    );
    assert!(talk.asks_is_empty());
}

#[test]
fn a_step_keeps_what_is_picked_and_written_and_going_back_tells_it_again() {
    let (mut talk, id, _) = asked_three();
    // On to the second with the first picked and nothing said to the agent.
    talk.says(chat::Input::Step { ask: id, to: 1, chosen: vec![1], text: None });
    let told = talk.heard();
    let (asks, answered) = asks_and_answers(&told);
    assert_eq!((asks.len(), answered, asks[0].0, asks[0].2.step), (1, 0, id, Some((1, 3))), "{told:?}");
    assert!(asks[0].2.picked.is_empty(), "the second has not been answered: {told:?}");
    // Back from it, with two rows and words picked in it: the first comes again as it was left.
    talk.says(chat::Input::Step { ask: id, to: 0, chosen: vec![0, 2], text: Some("and the rest".into()) });
    let told = talk.heard();
    let (asks, answered) = asks_and_answers(&told);
    assert_eq!((asks.len(), answered, asks[0].1.as_str(), asks[0].2.step), (1, 0, "Which mode?", Some((0, 3))), "{told:?}");
    assert_eq!((asks[0].2.picked.as_slice(), asks[0].2.typed.as_deref()), (&[1][..], None), "{told:?}");
    // Forward again: the second comes with the rows and the words that were kept when it was left.
    talk.says(chat::Input::Step { ask: id, to: 1, chosen: vec![1], text: None });
    let told = talk.heard();
    let (asks, _) = asks_and_answers(&told);
    assert_eq!((asks[0].1.as_str(), asks[0].2.picked.as_slice(), asks[0].2.typed.as_deref()), ("Which parts?", &[0, 2][..], Some("and the rest")), "{told:?}");
    assert!(the_answer_to_the_agent(&talk, 80).is_none(), "no step said anything to the agent");
    assert!(!talk.asks_is_empty());
    // A step to where it is, and one past the end, keep nothing and move nothing.
    talk.says(chat::Input::Step { ask: id, to: 1, chosen: vec![2], text: None });
    talk.says(chat::Input::Step { ask: id, to: 7, chosen: vec![2], text: None });
    talk.says(chat::Input::Step { ask: id + 50, to: 0, chosen: vec![1], text: None });
    let told = talk.heard();
    assert!(asks_told(&told).iter().all(|(_, _, shape)| shape.step == Some((1, 3)) && shape.picked == [0, 2]), "{told:?}");
}

#[test]
fn the_answer_that_goes_to_the_agent_has_what_was_changed_in_an_earlier_question() {
    let (mut talk, id, _) = asked_three();
    talk.says(chat::Input::Answer { ask: id, choice: Some(0) });
    talk.says(chat::Input::Pick { ask: id, chosen: vec![2], text: None });
    // The third is asked. Back to the first, and the first is changed: Plan in place of Agent.
    talk.says(chat::Input::Step { ask: id, to: 1, chosen: vec![], text: None });
    talk.says(chat::Input::Step { ask: id, to: 0, chosen: vec![2], text: None });
    talk.heard();
    talk.says(chat::Input::Answer { ask: id, choice: Some(1) });
    let told = talk.heard();
    let (asks, answered) = asks_and_answers(&told);
    assert_eq!((asks[0].1.as_str(), asks[0].2.step, asks[0].2.picked.as_slice()), ("Which parts?", Some((1, 3)), &[2][..]), "{told:?}");
    assert_eq!(answered, 0, "{told:?}");
    talk.says(chat::Input::Step { ask: id, to: 2, chosen: vec![2], text: None });
    talk.says(chat::Input::Answer { ask: id, choice: Some(1) });
    assert_eq!(
        the_answer_to_the_agent(&talk, 80).unwrap()["result"]["outcome"]["answers"],
        json!([
            {"questionId": "mode", "selectedOptionIds": ["plan"]},
            {"questionId": "parts", "selectedOptionIds": ["lint"]},
            {"questionId": "run", "selectedOptionIds": ["no"]},
        ]),
        "the changed first answer is in the reply, with the other two"
    );
    let told = talk.heard();
    assert_eq!(told.iter().filter(|event| matches!(event, chat::Event::Answered { ok: true, .. })).count(), 1, "{told:?}");
    // What is said of the set after it was answered is not heard.
    talk.says(chat::Input::Step { ask: id, to: 0, chosen: vec![0], text: None });
    assert!(talk.heard().is_empty());
    assert_eq!(talk.sent.iter().filter(|value| value["id"] == 80).count(), 1, "answered once");
}

#[test]
fn a_set_that_is_let_go_of_is_answered_once_as_skipped() {
    let (mut talk, id, _) = asked_three();
    talk.says(chat::Input::Answer { ask: id, choice: Some(0) });
    talk.says(chat::Input::Step { ask: id, to: 0, chosen: vec![0], text: None });
    talk.heard();
    talk.says(chat::Input::Answer { ask: id, choice: None });
    let told = talk.heard();
    let answers: Vec<&chat::Event> = told.iter().filter(|event| matches!(event, chat::Event::Answered { .. })).collect();
    assert_eq!(answers, [&chat::Event::Answered { id, label: Some(chat::SKIPPED.into()), ok: false }], "{told:?}");
    assert_eq!(the_answer_to_the_agent(&talk, 80).unwrap()["result"]["outcome"]["outcome"], "skipped");
    assert!(talk.asks_is_empty());
    // The turn that ends while a set waits lets it go the same way, once.
    let (mut talk, _, _) = asked_three();
    talk.types(&[0x03]);
    let told = talk.heard();
    assert_eq!(told.iter().filter(|event| matches!(event, chat::Event::Answered { ok: false, .. })).count(), 1, "{told:?}");
}

#[test]
fn a_pick_and_words_are_sent_together_and_the_label_says_both_in_that_order() {
    // A question that is asked alone: the choice and the words of the user's own are one answer.
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.heard();
    talk.hears(cursor_asks(81, json!([{"id": "mode", "prompt": "Which mode?", "options": [{"id": "agent", "label": "Agent"}, {"id": "plan", "label": "Plan"}]}])));
    let told = talk.heard();
    let (id, _, title, _) = ask_of(&told);
    assert_eq!(title, "Which mode?");
    let shape = &asks_told(&told)[0].2;
    assert_eq!((shape.step, shape.kept), (None, true), "a set of one has no pager, and its pick still carries words: {told:?}");
    talk.says(chat::Input::Pick { ask: id, chosen: vec![1], text: Some("  but read it twice  ".into()) });
    let told = talk.heard();
    assert!(told.contains(&chat::Event::Answered { id, label: Some("Plan, but read it twice".into()), ok: true }), "{told:?}");
    assert_eq!(
        the_answer_to_the_agent(&talk, 81).unwrap()["result"]["outcome"]["answers"],
        json!([{"questionId": "mode", "selectedOptionIds": ["plan"], "freeformText": "but read it twice"}])
    );
    // In a set, the first of three carries both through to the one reply.
    let (mut talk, id, _) = asked_three();
    talk.says(chat::Input::Pick { ask: id, chosen: vec![0], text: Some("quickly".into()) });
    let told = talk.heard();
    assert_eq!(asks_told(&told)[0].2.step, Some((1, 3)));
    talk.says(chat::Input::Step { ask: id, to: 0, chosen: vec![], text: None });
    let told = talk.heard();
    let shape = &asks_told(&told)[0].2;
    assert_eq!((shape.picked.as_slice(), shape.typed.as_deref()), (&[0][..], Some("quickly")), "{told:?}");
    talk.says(chat::Input::Pick { ask: id, chosen: vec![0], text: Some("quickly".into()) });
    talk.says(chat::Input::Pick { ask: id, chosen: vec![1], text: None });
    talk.says(chat::Input::Answer { ask: id, choice: Some(1) });
    assert_eq!(
        the_answer_to_the_agent(&talk, 80).unwrap()["result"]["outcome"]["answers"][0],
        json!({"questionId": "mode", "selectedOptionIds": ["agent"], "freeformText": "quickly"})
    );
}

#[test]
fn a_window_that_comes_late_is_told_the_question_that_the_set_is_at() {
    let (mut talk, id, _) = asked_three();
    talk.says(chat::Input::Answer { ask: id, choice: Some(1) });
    talk.says(chat::Input::Pick { ask: id, chosen: vec![1], text: Some("more".into()) });
    talk.heard();
    talk.says(chat::Input::Resend);
    let told = talk.heard();
    let asks = asks_told(&told);
    assert_eq!(asks.len(), 1, "the set once, as it is now: {told:?}");
    assert_eq!((asks[0].0, asks[0].1.as_str(), asks[0].2.step, asks[0].2.kept), (id, "Run the tests?", Some((2, 3)), true), "{told:?}");
    // Back to the second: what it was given comes with it.
    talk.says(chat::Input::Step { ask: id, to: 1, chosen: vec![], text: None });
    talk.heard();
    talk.says(chat::Input::Resend);
    let told = talk.heard();
    let asks = asks_told(&told);
    assert_eq!((asks.len(), asks[0].2.step, asks[0].2.picked.as_slice(), asks[0].2.typed.as_deref()), (1, Some((1, 3)), &[1][..], Some("more")), "{told:?}");
}

// Mended to the new fact (his A948f), and renamed: it said that the questions of a form do not page and have an id each. A form that a window
// shows is paged through like a kept set (`form_pages`), with one id for all of it, and is not `kept`: its answers are a row or words, never both.
#[test]
fn the_questions_of_a_form_page_with_one_id_and_are_not_kept() {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.heard();
    talk.hears(elicits(
        82,
        "Answer 2 questions",
        json!({
            "q0": {"type": "string", "title": "Which parser?", "oneOf": [{"const": "hand", "title": "Hand-written"}, {"const": "pest", "title": "pest"}]},
            "q1": {"type": "string", "title": "Which branch?", "oneOf": [{"const": "main", "title": "main"}, {"const": "dev", "title": "dev"}]},
        }),
    ));
    let told = talk.heard();
    let first = asks_told(&told).pop().unwrap();
    assert_eq!((first.2.step, first.2.kept, first.2.paged), (Some((0, 2)), false, true), "{told:?}");
    talk.says(chat::Input::Answer { ask: first.0, choice: Some(0) });
    let told = talk.heard();
    let second = asks_told(&told).pop().unwrap();
    assert_eq!(second.0, first.0);
    assert_eq!((second.2.step, second.2.kept, second.2.paged), (Some((1, 2)), false, true), "{told:?}");
}

#[test]
fn pasted_answers_settle_plan_and_freeform_questions_without_settling_unrecognised_permissions() {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.heard();

    // 1. A pasted "yes" answers a Plan ask, and the trailing Return from `reply_to` is swallowed.
    talk.hears(json!({"jsonrpc": "2.0", "id": 90, "method": "cursor/create_plan", "params": {
        "toolCallId": "p1", "name": "Tidy up", "overview": "Two small steps.", "plan": "1. Look\n2. Change",
    }}));
    let (plan_ask, ..) = ask_of(&talk.heard());
    talk.ev(Ev::Key(Key::Paste("yes".into())));
    talk.later(Duration::from_millis(160));
    talk.ev(Ev::Key(Key::Enter));
    assert_eq!(talk.heard(), [chat::Event::Answered { id: plan_ask, label: Some("Plan accepted".into()), ok: true }]);
    assert_eq!(the_answer_to_the_agent(&talk, 90).unwrap()["result"]["outcome"], json!({"outcome": "accepted"}));

    // 2. A pasted free-form string answers a Questions ask that has `other` (`freeformText`).
    talk.hears(cursor_asks(
        91,
        json!([{"id": "mode", "prompt": "Which mode?", "options": [{"id": "agent", "label": "Agent"}, {"id": "plan", "label": "Plan"}]}]),
    ));
    let (q_ask, ..) = ask_of(&talk.heard());
    talk.ev(Ev::Key(Key::Paste("custom mode".into())));
    talk.later(Duration::from_millis(160));
    talk.ev(Ev::Key(Key::Enter));
    assert_eq!(talk.heard(), [chat::Event::Answered { id: q_ask, label: Some("custom mode".into()), ok: true }]);
    assert_eq!(
        the_answer_to_the_agent(&talk, 91).unwrap()["result"]["outcome"]["answers"],
        json!([{"questionId": "mode", "selectedOptionIds": [], "freeformText": "custom mode"}])
    );

    // 3. An unrecognised paste on a Permission ask does not settle it (nor does the trailing Return).
    talk.later(Duration::from_secs(3));
    talk.update(call("t1", "rm -rf build", "execute", "pending"));
    talk.hears(permission_request(92, "t1", &ALLOW_OR_NOT));
    talk.heard();
    talk.ev(Ev::Key(Key::Paste("not a choice".into())));
    talk.later(Duration::from_millis(160));
    talk.ev(Ev::Key(Key::Enter));
    assert!(the_answer_to_the_agent(&talk, 92).is_none(), "unrecognised paste must not settle a permission ask");
    assert!(!talk.asks_is_empty());
}






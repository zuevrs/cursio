use super::*;


#[test]
fn a_message_is_read_for_what_it_is() {
    assert_eq!(
        parse(r#"{"jsonrpc":"2.0","id":3,"method":"session/request_permission","params":{"a":1}}"#),
        Some(Message::Request { id: json!(3), method: "session/request_permission".into(), params: json!({"a": 1}) })
    );
    assert_eq!(
        parse(r#"{"jsonrpc":"2.0","method":"session/update","params":{}}"#),
        Some(Message::Notice { method: "session/update".into(), params: json!({}) })
    );
    assert_eq!(
        parse(r#"{"jsonrpc":"2.0","id":"x","method":"m"}"#),
        Some(Message::Request { id: json!("x"), method: "m".into(), params: Value::Null })
    );
    assert_eq!(
        parse(r#"{"jsonrpc":"2.0","id":1,"result":{"sessionId":"s"}}"#),
        Some(Message::Response { id: json!(1), result: Ok(json!({"sessionId": "s"})) })
    );
    let Some(Message::Response { result: Err(failure), .. }) =
        parse(r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32000,"message":"Auth required","data":{"details":"no token"}}}"#)
    else {
        panic!("an error");
    };
    assert_eq!((failure.code, failure.said().as_str()), (-32000, "Auth required (no token)"));
    // Not messages: what a program prints when it starts.
    assert_eq!(parse("Loading..."), None);
    assert_eq!(parse(""), None);
    assert_eq!(parse("[1,2]"), None);
    assert_eq!(parse(r#"{"hello":1}"#), None);
}

#[test]
fn what_is_sent_is_one_line_of_json_rpc() {
    let line = request(7, "session/prompt", json!({"sessionId": "s1", "prompt": [{"type": "text", "text": "a\nb"}]}));
    assert!(!line.contains('\n'));
    let value: Value = serde_json::from_str(&line).unwrap();
    assert_eq!((value["jsonrpc"].as_str(), value["id"].as_u64()), (Some("2.0"), Some(7)));
    assert_eq!(value["params"]["prompt"][0]["text"], "a\nb");
    let answer: Value = serde_json::from_str(&reply(&json!("abc"), json!({"ok": true}))).unwrap();
    assert_eq!(answer["id"], "abc");
    let refusal: Value = serde_json::from_str(&refuse(&json!(1), NO_SUCH_METHOD, "no")).unwrap();
    assert_eq!(refusal["error"]["code"], -32601);
    let said: Value = serde_json::from_str(&notice("session/cancel", json!({"sessionId": "s"}))).unwrap();
    assert!(said.get("id").is_none());
}

#[test]
fn the_command_line_says_what_to_run_and_how() {
    let words = |text: &str| -> Vec<String> { text.split_whitespace().map(str::to_string).collect() };
    let options = parse_args(&words("--approve read --prompt hi --once -- gemini --experimental-acp"), false, false, 80).unwrap();
    assert_eq!(options.command, ["gemini", "--experimental-acp"]);
    assert_eq!(options.approve, Approve::Read);
    assert_eq!((options.prompt.as_deref(), options.once), (Some("hi"), true));
    // Without the dashes, the first word that is not an option is the agent.
    let options = parse_args(&words("--thoughts agent --flag"), true, true, 80).unwrap();
    assert_eq!(options.command, ["agent", "--flag"]);
    assert!(options.thoughts && options.interactive && options.color);
    // What an agent is run with is not mistaken for what this is.
    let options = parse_args(&words("-- agent --approve all"), false, false, 80).unwrap();
    assert_eq!((options.command.len(), options.approve), (3, Approve::Ask));
    // A name for the rail.
    let options = parse_args(&words("--name dsh -- agent"), false, false, 80).unwrap();
    assert_eq!(options.name.as_deref(), Some("dsh"));
    assert_eq!(parse_args(&words("-- agent"), false, false, 80).unwrap().name, None);
    for bad in ["", "--bogus -- a", "--approve sometimes -- a", "--once -- a", "--approve", "--name"] {
        assert!(parse_args(&words(bad), false, false, 80).is_err(), "{bad}");
    }
    // Mended to the new fact (b438): a folder that is gone is no mistake of the line, so it is not in the list above. `command` says it, alone
    // and in words, and the usage is for the lines above (`folder_gone.rs`).
    assert!(parse_args(&words("--cwd /no/such/place -- a"), false, false, 80).is_ok());
    assert_eq!(parse_args(&words("--help"), false, false, 80).unwrap_err(), "");
    assert_eq!(Approve::parse("ALL"), Some(Approve::All));
    assert_eq!(Approve::parse("maybe"), None);
}

#[test]
fn it_begins_with_a_greeting_and_a_session_in_the_folder() {
    let mut talk = Talk::new(options(true));
    talk.ev(Ev::Start);
    let hello = &talk.sent[0];
    assert_eq!(hello["id"], 1);
    assert_eq!(hello["params"]["protocolVersion"], 1);
    assert_eq!(hello["params"]["clientInfo"]["name"], "cursio");
    // What it cannot do for the agent it says it cannot.
    assert_eq!(hello["params"]["clientCapabilities"]["terminal"], false);
    assert_eq!(hello["params"]["clientCapabilities"]["fs"]["readTextFile"], false);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
    }}));
    let session = &talk.sent[1];
    assert_eq!(session["method"], "session/new");
    assert_eq!(session["params"]["cwd"], "/work/project");
    assert_eq!(session["params"]["mcpServers"], json!([]));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    let screen = talk.plain();
    assert!(screen.contains("Fake Agent 1.2"), "{screen}");
    assert!(screen.contains("/work/project"), "{screen}");
    assert!(screen.contains("\u{203a} "), "the prompt: {screen}");
    // Nothing is said of the pane until there is something to say: the
    // pane is not an agent that is done, only because it started.
    assert!(talk.told.is_empty());
    assert_eq!(talk.exit, None);
}

#[test]
fn an_agent_is_called_what_it_was_named_and_not_what_it_says() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), name: Some("dsh".into()), ..options(false) });
    talk.up();
    assert_eq!(talk.told[0].agent.as_deref(), Some("dsh"));
    assert!(talk.plain().contains("dsh"), "{}", talk.plain());
    assert!(!talk.plain().contains("Fake Agent"), "{}", talk.plain());
}

#[test]
fn a_prompt_goes_to_the_agent_and_what_comes_of_it_is_shown_and_told() {
    let mut talk = Talk::new(Options { prompt: Some("fix the build".into()), once: true, ..options(false) });
    talk.up();
    let prompt = talk.sent[2].clone();
    assert_eq!(prompt["method"], "session/prompt");
    assert_eq!(prompt["id"], 3);
    assert_eq!(prompt["params"]["sessionId"], "s1");
    assert_eq!(prompt["params"]["prompt"], json!([{"type": "text", "text": "fix the build"}]));
    assert_eq!(talk.told.len(), 1);
    assert_eq!(talk.told[0].state, Some(AgentState::Working));
    assert_eq!(talk.told[0].task.as_deref(), Some("fix the build"));
    assert_eq!(talk.told[0].agent.as_deref(), Some("Fake Agent 1.2"));

    // It says it in pieces, takes a step, and says the rest.
    talk.update(said("Looking "));
    talk.update(said("at it.\n"));
    talk.update(call("t1", "Read src/lib.rs", "read", "pending"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed"}));
    talk.update(said("Fixed it.\nAll green."));
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));

    let screen = talk.plain();
    let at = |needle: &str| screen.find(needle).unwrap_or_else(|| panic!("{needle:?} in\n{screen}"));
    assert!(at("\u{203a} fix the build") < at("Looking at it."));
    assert!(at("Looking at it.") < at("\u{25cf} Read src/lib.rs"));
    assert!(at("\u{25cf} Read src/lib.rs") < at("Fixed it."));
    assert!(at("Fixed it.") < at("\u{2713} done"));
    // A step is on a line of its own, and set apart from the words.
    assert!(screen.contains("\n\n\u{25cf} Read src/lib.rs"), "{screen}");
    assert!(screen.contains("Fixed it.\nAll green.\n\n\u{2713} done"), "{screen}");

    let last = talk.told.last().unwrap();
    assert_eq!(last.state, Some(AgentState::Done));
    // What it ends on is what it said after its last step.
    assert_eq!(last.message.as_deref(), Some("Fixed it."));
    assert!(talk.told.iter().any(|told| told.activity.as_deref() == Some("Read src/lib.rs")));
    assert_eq!(talk.exit, Some(0));
}

#[test]
fn a_turn_that_did_not_end_well_says_so_and_the_exit_code_does() {
    for (reason, state, code) in [
        ("end_turn", AgentState::Done, 0),
        ("cancelled", AgentState::Done, 1),
        ("max_tokens", AgentState::Done, 1),
        ("max_turn_requests", AgentState::Done, 1),
        ("refusal", AgentState::Error, 1),
    ] {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), once: true, ..options(false) });
        talk.up();
        talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": reason}}));
        assert_eq!(talk.told.last().unwrap().state, Some(state), "{reason}");
        assert_eq!(talk.exit, Some(code), "{reason}");
    }
    // An error is the agent failing at it.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), once: true, ..options(false) });
    talk.up();
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "error": {"code": -32603, "message": "out of credit"}}));
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Error));
    assert!(talk.plain().contains("out of credit"), "{}", talk.plain());
    assert_eq!(talk.exit, Some(1));
}

#[test]
fn what_is_said_in_messages_is_set_apart_and_what_is_said_in_pieces_is_not() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(false) });
    talk.up();
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "messageId": "m1", "content": {"type": "text", "text": "first "}}));
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "messageId": "m1", "content": {"type": "text", "text": "part"}}));
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "messageId": "m2", "content": {"type": "text", "text": "second"}}));
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "image", "data": "x", "mimeType": "image/png"}}));
    let screen = talk.plain();
    assert!(screen.contains("first part\n\nsecond"), "{screen}");
    assert!(screen.contains("[image]"), "{screen}");
}

#[test]
fn a_step_is_shown_when_it_begins_and_what_came_of_it_when_it_ends() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(false) });
    talk.up();
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "e1", "title": "Edit src/lib.rs", "kind": "edit", "status": "in_progress",
        "content": [{"type": "diff", "path": "src/lib.rs", "oldText": "a\nb\nc\n", "newText": "a\nB\nB2\nc\n"}],
    }));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "e1", "status": "completed"}));
    talk.update(call("x1", "cargo test", "execute", "in_progress"));
    talk.update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "x1", "status": "failed",
        "content": [{"type": "content", "content": {"type": "text", "text": "test a ... ok\ntest b ... FAILED\n"}}],
    }));
    // Told again, it is not shown again.
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "x1", "status": "failed"}));
    let screen = talk.plain();
    assert!(screen.contains("\u{25cf} Edit src/lib.rs  edit"), "{screen}");
    assert!(screen.contains("~ src/lib.rs"), "{screen}");
    assert!(screen.contains("- b\n"), "{screen}");
    assert!(screen.contains("+ B\n"), "{screen}");
    assert!(screen.contains("+ B2\n"), "{screen}");
    // What is the same at the start and at the end is not shown.
    assert!(!screen.contains("- a") && !screen.contains("+ a") && !screen.contains("- c"), "{screen}");
    assert!(screen.contains("\u{25cf} cargo test  execute"), "{screen}");
    assert!(screen.contains("\u{2717} failed"), "{screen}");
    assert!(screen.contains("\u{2502} test b ... FAILED"), "{screen}");
    assert_eq!(screen.matches("failed").count(), 1, "{screen}");
    // Every step is what it is doing, for the rail.
    let doing: Vec<_> = talk.told.iter().filter_map(|told| told.activity.as_deref()).collect();
    assert_eq!(doing, ["Edit src/lib.rs", "cargo test"]);
}

#[test]
fn a_change_is_told_line_by_line_with_a_little_around_it_and_what_is_between_counted() {
    let lines = |texts: &[&str]| texts.join("\n");
    // One line of a block changed: it is that line, with two on each side, and not the whole block.
    let old = lines(&["fn f() {", "    a();", "    b();", "    c();", "    d();", "    e();", "}"]);
    let new = old.replace("c();", "C();");
    assert_eq!(
        diff_lines(&old, &new),
        [
            Detail::Same("    a();".into()),
            Detail::Same("    b();".into()),
            Detail::Removed("    c();".into()),
            Detail::Added("    C();".into()),
            Detail::Same("    d();".into()),
            Detail::Same("    e();".into()),
        ]
    );
    // Two changes with a stretch between them: the stretch is counted, with two of its lines kept on each side.
    let old = lines(&["l0", "l1", "l2", "l3", "l4", "l5", "l6", "l7", "l8", "l9", "l10", "l11"]);
    let new = old.replace("l1\n", "x1\n").replace("l9\n", "x9\n");
    assert_eq!(
        diff_lines(&old, &new),
        [
            Detail::Same("l0".into()),
            Detail::Removed("l1".into()),
            Detail::Added("x1".into()),
            Detail::Same("l2".into()),
            Detail::Same("l3".into()),
            Detail::Skip(3),
            Detail::Same("l7".into()),
            Detail::Same("l8".into()),
            Detail::Removed("l9".into()),
            Detail::Added("x9".into()),
            Detail::Same("l10".into()),
            Detail::Same("l11".into()),
        ]
    );
    // A line put in the middle is that line alone; a file that is new is all of it; the same is nothing.
    assert_eq!(
        diff_lines("a\nb\nc\nd\n", "a\nb\nX\nc\nd\n"),
        [Detail::Same("a".into()), Detail::Same("b".into()), Detail::Added("X".into()), Detail::Same("c".into()), Detail::Same("d".into())]
    );
    assert_eq!(diff_lines("", "one\ntwo\n"), [Detail::Added("one".into()), Detail::Added("two".into())]);
    assert_eq!(diff_lines("same\n", "same\r\n"), Vec::<Detail>::new());
    // What is between is told in order, though a line is moved: the longest run that both have stays.
    let moved = diff_lines("a\nb\nc\n", "b\nc\na\n");
    assert_eq!(moved.iter().filter(|detail| matches!(detail, Detail::Same(_))).count(), 2, "{moved:?}");
    // Texts that are long where they differ are not compared line by line (that is slow), and are shown as they are.
    let long_old: String = (0..500).map(|n| format!("old {n}\n")).collect();
    let long_new: String = (0..500).map(|n| format!("new {n}\n")).collect();
    let long = diff_lines(&long_old, &long_new);
    assert_eq!((long.len(), long[0].clone(), long[500].clone()), (1000, Detail::Removed("old 0".into()), Detail::Added("new 0".into())));
}

#[test]
fn a_terminal_shows_what_changed_and_how_much_more_there_is_and_a_change_is_let_have_more_lines() {
    let mut details = vec![Detail::File("a.rs".into()), Detail::Same("x".into())];
    details.extend((0..20).map(|n| Detail::Removed(format!("old {n}"))));
    details.extend([Detail::Added("new".into()), Detail::Skip(3), Detail::More(5)]);
    let shown = glance(&details);
    assert_eq!(shown.len(), MOST_DETAIL * 2 + 1);
    assert_eq!(shown[0], Detail::File("a.rs".into()));
    assert!(!shown.iter().any(|detail| matches!(detail, Detail::Same(_) | Detail::Skip(_))));
    // 1 file, 20 gone and 1 new are 22 lines, 16 shown; and 5 were beyond them already.
    assert_eq!(shown.last(), Some(&Detail::More(22 - MOST_DETAIL * 2 + 5)));
    // The cap that the engine keeps is wider for a change than for what was printed.
    let printed: Vec<Detail> = (0..30).map(|n| Detail::Output(format!("line {n}"))).collect();
    assert_eq!(cap(printed).len(), MOST_DETAIL * 2 + 1);
    let changed: Vec<Detail> = (0..30).map(|n| Detail::Added(format!("line {n}"))).collect();
    assert_eq!(cap(changed).len(), 30);
    let many: Vec<Detail> = (0..60).map(|n| Detail::Added(format!("line {n}"))).collect();
    // Mended to the new fact (`change_cut`): what a long change leaves out is told where the lines were left out, as the words that count
    // them (`Detail::Cut`), and they stand among the entries that the card keeps: 39 lines and the words that say 21 more, not 40 lines and `More`.
    let cut = cap(many);
    assert_eq!((cut.len(), cut.last()), (MOST_DETAIL * 5, Some(&Detail::Cut { added: 60 - (MOST_DETAIL * 5 - 1), removed: 0, files: 0 })));
}

fn printed_lines(count: usize) -> Vec<Detail> {
    (0..count).map(|n| Detail::Output(format!("line {n}"))).collect()
}

#[test]
fn what_was_printed_is_cut_in_its_middle_and_it_is_said_how_much_is_left_out() {
    // What a card shows is all of it, and so is one line more: a note that it is left out would take its room.
    for count in [0, 1, HEAD + TAIL, HEAD + TAIL + 1] {
        assert_eq!(cap(printed_lines(count)), printed_lines(count), "{count}");
        assert!(!is_cut(&printed_lines(count)), "{count}");
    }
    // More than that has its first lines and its last, and how many are between.
    assert!(is_cut(&printed_lines(HEAD + TAIL + 2)));
    let capped = cap(printed_lines(60));
    assert_eq!(capped.len(), HEAD + TAIL + 1);
    assert_eq!(capped[HEAD - 1], Detail::Output(format!("line {}", HEAD - 1)));
    assert_eq!(capped[HEAD], Detail::Left(60 - HEAD - TAIL));
    assert_eq!(capped[HEAD + 1], Detail::Output(format!("line {}", 60 - TAIL)));
    assert_eq!(capped.last(), Some(&Detail::Output("line 59".into())));
    assert_eq!(chat::count_lines(&capped), (HEAD + TAIL, 60 - HEAD - TAIL));
    // A change to a file is not cut in its middle, and a terminal shows what a card does, with the end of it.
    let changed: Vec<Detail> = (0..60).map(|n| Detail::Added(format!("line {n}"))).collect();
    assert!(!is_cut(&changed) && !cap(changed).iter().any(|detail| matches!(detail, Detail::Left(_))));
    let shown = glance(&capped);
    assert_eq!(shown, capped);
}

#[test]
fn what_a_card_is_opened_to_is_far_more_than_it_shows_and_less_than_a_window_can_take() {
    assert_eq!(whole_of(&printed_lines(60)), printed_lines(60));
    let huge = whole_of(&printed_lines(5000));
    assert_eq!(huge.len(), WHOLE_HEAD + WHOLE_TAIL + 1);
    assert_eq!(huge[WHOLE_HEAD], Detail::Left(5000 - WHOLE_HEAD - WHOLE_TAIL));
    assert_eq!(huge.last(), Some(&Detail::Output("line 4999".into())));
    // Lines that are escapes, as a build in colour prints, are six times as long as JSON: fewer are kept, and the
    // event that tells them is short enough for a window to take, whatever the tool's id is.
    let dense: Vec<Detail> = (0..1000).map(|_| Detail::Output("\x1b[0m".repeat(40))).collect();
    let kept = whole_of(&dense);
    assert!(kept.len() < WHOLE_HEAD + WHOLE_TAIL && kept.len() > HEAD + TAIL, "{}", kept.len());
    let event = chat::Event::Output { id: "toolu_".repeat(20), lines: kept };
    let told = chat::event_command(&key(), &event).len();
    assert!(told < crate::osc::REPORT_LIMIT, "{told}");
    // The program keeps no more of them than it has room for.
    assert_eq!(Telling::weight(&event), 64 + 80 * match &event { chat::Event::Output { lines, .. } => lines.len(), _ => 0 });
}

#[test]
fn a_tool_that_printed_more_than_a_card_shows_has_its_first_and_last_lines_and_the_rest_to_open() {
    let mut talk = Talk::new(Options { prompt: Some("test it".into()), ..chatty() });
    talk.up();
    talk.heard();
    let mut output: String = (0..59).map(|n| format!("test case_{n} ... ok\n")).collect();
    output.push_str("\ntest result: FAILED. 59 passed; 1 failed\n");
    talk.update(call("t1", "Run cargo test", "execute", "in_progress"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "failed",
        "content": [{"type": "content", "content": {"type": "text", "text": output}}]}));
    let told = talk.heard();
    let at = told.iter().position(|event| matches!(event, chat::Event::ToolEnded { id, .. } if id == "t1")).expect("it ended");
    let chat::Event::ToolEnded { ok: false, details, .. } = &told[at] else { panic!("{told:?}") };
    // The card has the first lines and the last ones, with a note of how many are not there (an empty line is no line).
    assert_eq!(details.len(), HEAD + TAIL + 1);
    assert_eq!(details[HEAD], Detail::Left(60 - HEAD - TAIL));
    assert_eq!(details.last(), Some(&Detail::Output("test result: FAILED. 59 passed; 1 failed".into())));
    // The rest is told right after it, as an event of its own, and has all sixty.
    let Some(chat::Event::Output { id, lines }) = told.get(at + 1) else { panic!("{told:?}") };
    assert_eq!(id, "t1");
    assert_eq!(lines.len(), 60);
    assert_eq!(lines[0], Detail::Output("test case_0 ... ok".into()));
    // The screen of the pane says what the card says, with the end of it.
    let screen = talk.plain();
    assert!(screen.contains("test result: FAILED") && screen.contains("44 lines left out"), "{screen}");
    assert!(!screen.contains("case_30 "), "{screen}");
    // A window that comes later is told both.
    talk.says(chat::Input::Resend);
    let again = talk.heard();
    assert!(again.iter().any(|event| matches!(event, chat::Event::ToolEnded { id, .. } if id == "t1")), "{again:?}");
    assert!(again.iter().any(|event| matches!(event, chat::Event::Output { id, lines } if id == "t1" && lines.len() == 60)), "{again:?}");
    // What is short enough for a card has no more to open to.
    talk.update(call("t2", "Run ls", "execute", "in_progress"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t2", "status": "completed",
        "content": [{"type": "content", "content": {"type": "text", "text": "a\nb\nc\n"}}]}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::ToolEnded { id, ok: true, .. } if id == "t2")), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Output { .. })), "{told:?}");
}

#[test]
fn ctrl_c_stops_the_turn_and_a_second_one_leaves() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.update(call("t1", "Long thing", "execute", "in_progress"));
    talk.hears(permission_request(70, "t1", &ALLOW_OR_NOT));
    talk.types(&[0x03]);
    let methods = talk.sent_methods();
    // The agent is told to stop, and what was asked of the user is answered with nothing. Mended to the new fact in b1794: the agent is told FIRST, as the protocol
    // has it, so that an agent that ends its turn on the answer ends it as a stopped one (`stop_cancel_first.rs`); it was the other way round.
    let n = methods.len();
    assert_eq!(methods[n - 2], "session/cancel");
    assert_eq!(talk.sent[n - 2]["params"]["sessionId"], "s1");
    assert!(talk.sent[n - 2].get("id").is_none());
    assert_eq!(methods[n - 1], "(answer)");
    assert_eq!(talk.sent[n - 1]["result"]["outcome"], json!({"outcome": "cancelled"}));
    assert_eq!(talk.exit, None);
    // It ends the turn, as cancelled; that is a turn that went well enough
    // for a person to go on.
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Done));
    assert_eq!(talk.told.last().unwrap().message.as_deref(), Some("Cancelled"));
    assert!(talk.plain().contains("cancelled"));
    assert_eq!(talk.exit, None);
    // Another turn, which does not stop, and is left.
    talk.types(b"again\r");
    talk.types(&[0x03]);
    assert_eq!(talk.exit, None);
    talk.later(Duration::from_secs(11));
    talk.ev(Ev::Tick);
    assert!(talk.plain().contains("it is not stopping"), "{}", talk.plain());
    talk.types(&[0x03]);
    assert_eq!(talk.exit, Some(130));
}

#[test]
fn a_line_is_typed_edited_and_sent_and_the_agent_works_below_it() {
    let mut talk = Talk::new(options(true));
    talk.up();
    talk.types("привет, мир".as_bytes());
    assert!(talk.plain().contains("привет, мир"));
    talk.types(b"\x7f\x7f\x7f");
    talk.types("агент".as_bytes());
    talk.types(b"\r");
    let prompt = talk.sent.last().unwrap();
    assert_eq!(prompt["method"], "session/prompt");
    assert_eq!(prompt["params"]["prompt"][0]["text"], "привет, агент");
    assert_eq!(talk.told.last().unwrap().task.as_deref(), Some("привет, агент"));
    // The next thing written is below the line that was sent.
    talk.update(said("Здравствуйте"));
    assert!(talk.plain().contains("привет, агент\n\nЗдравствуйте"), "{}", talk.plain());
    // What is typed while it works is not a line.
    talk.types(b"more\r");
    assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt");
    assert_eq!(talk.sent.len(), 3);
    // And when it is done the prompt is back, to say the next thing.
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    assert!(talk.plain().trim_end().ends_with("\u{203a}"), "{:?}", talk.plain());
    talk.types(b"ok\r");
    assert_eq!(talk.sent.last().unwrap()["id"], 4);
}

#[test]
fn a_pasted_prompt_may_have_lines_and_ctrl_d_leaves() {
    let mut talk = Talk::new(options(true));
    talk.up();
    talk.types(b"\x1b[200~line one\nline two\x1b[201~");
    talk.types(b"\r");
    assert_eq!(talk.sent.last().unwrap()["params"]["prompt"][0]["text"], "line one\nline two");
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    talk.types(&[0x04]);
    assert_eq!(talk.exit, Some(0));
}

#[test]
fn at_work_there_is_a_line_that_shows_it_and_it_is_taken_away_for_what_is_written() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.update(call("t1", "Searching", "search", "in_progress"));
    talk.later(Duration::from_millis(300));
    talk.ev(Ev::Tick);
    assert!(talk.screen.ends_with("Searching \u{b7} <1s\u{1b}[0m") || talk.screen.contains("Searching \u{b7} "), "{:?}", talk.screen);
    let drawn = talk.screen.len();
    talk.update(said("found it"));
    // What is written next starts by taking the line away.
    assert!(talk.screen[drawn..].starts_with("\r\x1b[K"), "{:?}", &talk.screen[drawn..]);
    // Not while there is a question: the list is not to be written over.
    talk.update(call("t2", "Edit", "edit", "pending"));
    talk.hears(permission_request(80, "t2", &ALLOW_OR_NOT));
    let drawn = talk.screen.len();
    talk.later(Duration::from_millis(300));
    talk.ev(Ev::Tick);
    assert_eq!(talk.screen.len(), drawn);
    // And not without a person, who is the one to see it.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(false) });
    talk.up();
    talk.ev(Ev::Tick);
    assert!(!talk.screen.contains("\r\x1b[K"));
}

#[test]
fn the_agent_that_ends_is_an_error_with_what_it_said_last() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.ev(Ev::Log("Error: no API key".into()));
    talk.ev(Ev::Gone(Some(1)));
    let screen = talk.plain();
    assert!(screen.contains("the agent ended (exit code 1)") && screen.contains("no API key"), "{screen}");
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Error));
    assert_eq!(talk.exit, Some(1));
}

#[test]
fn an_agent_that_never_answers_is_not_waited_for_for_ever() {
    let mut talk = Talk::new(options(true));
    talk.ev(Ev::Start);
    talk.later(Duration::from_secs(10));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, None);
    talk.ev(Ev::Noise("npm WARN something".into()));
    talk.later(Duration::from_secs(25));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, Some(1));
    // It printed something, and the first of it is what is said (a stack trace says what went wrong in its first line): the
    // question is for an agent that said nothing.
    assert!(talk.plain().contains("the first it printed was: npm WARN something"), "{}", talk.plain());
    assert!(!talk.plain().contains("does it speak the Agent Client Protocol"), "{}", talk.plain());
    let mut silent = Talk::new(options(true));
    silent.ev(Ev::Start);
    silent.later(Duration::from_secs(35));
    silent.ev(Ev::Tick);
    assert_eq!(silent.exit, Some(1));
    assert!(silent.plain().contains("does it speak the Agent Client Protocol"), "{}", silent.plain());
}

#[test]
fn an_agent_that_dies_on_a_stack_trace_says_what_it_printed_first_and_not_what_it_printed_last() {
    let mut talk = Talk::new(options(true));
    talk.ev(Ev::Start);
    talk.ev(Ev::Log("node:internal/process: EPERM: operation not permitted, uv_cwd".into()));
    for frame in 0..12 {
        talk.ev(Ev::Log(format!("    at frame {frame} (node:internal/x:{frame})")));
    }
    talk.ev(Ev::Gone(Some(1)));
    let screen = talk.plain();
    assert!(screen.contains("the agent ended (exit code 1); the first it printed was: node:internal/process: EPERM"), "{screen}");
    // An agent that was up and ends is worded as it was.
    let mut up = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    up.up();
    up.ev(Ev::Log("Error: first".into()));
    up.ev(Ev::Log("Error: second".into()));
    up.ev(Ev::Gone(Some(1)));
    assert!(up.plain().contains("the agent ended (exit code 1)") && !up.plain().contains("the first it printed"), "{}", up.plain());
}

#[test]
fn another_version_of_the_protocol_is_not_spoken() {
    let mut talk = Talk::new(options(false));
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 2}}));
    assert_eq!(talk.exit, Some(1));
    assert!(talk.plain().contains("version 2"), "{}", talk.plain());
}

#[test]
fn what_the_agent_asks_that_this_does_not_do_is_refused_not_ignored() {
    let mut talk = Talk::new(options(false));
    talk.up();
    talk.hears(json!({"jsonrpc": "2.0", "id": "r1", "method": "fs/read_text_file", "params": {"path": "/x"}}));
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["id"], "r1");
    assert_eq!(answer["error"]["code"], -32601);
    // A notice of another session, or one it does not know, is nothing.
    talk.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "other", "update": said("not for us")}}));
    talk.hears(json!({"jsonrpc": "2.0", "method": "unheard/of", "params": {}}));
    talk.update(json!({"sessionUpdate": "available_commands_update", "availableCommands": []}));
    assert!(!talk.plain().contains("not for us"));
}

#[test]
fn lines_said_while_it_is_busy_wait_their_turn_and_the_end_of_them_ends_it() {
    let mut talk = Talk::new(options(false));
    talk.ev(Ev::Start);
    // Said before there is a session: kept.
    talk.ev(Ev::Said("first".into()));
    talk.ev(Ev::Said("second".into()));
    talk.ev(Ev::InputEnd);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    assert_eq!(talk.sent[2]["params"]["prompt"][0]["text"], "first");
    // Not sent while the first is worked on.
    assert_eq!(talk.sent.len(), 3);
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    assert_eq!(talk.sent[3]["params"]["prompt"][0]["text"], "second");
    assert_eq!(talk.exit, None);
    talk.hears(json!({"jsonrpc": "2.0", "id": 4, "result": {"stopReason": "end_turn"}}));
    assert_eq!(talk.exit, Some(0));
}

#[test]
fn a_stranger_s_words_are_shown_without_what_could_move_the_screen() {
    // An agent's text is what it is; a plan or a title is cut to what fits.
    let long = "x".repeat(300);
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(false) });
    talk.up();
    talk.update(call("t1", &long, "other", "pending"));
    let screen = talk.plain();
    let line = screen.lines().find(|line| line.starts_with('\u{25cf}')).unwrap();
    assert!(line.chars().count() <= 80, "{}", line.chars().count());
    assert!(line.ends_with('\u{2026}'));
    // The pane is told it in a few words.
    assert!(talk.told.last().unwrap().activity.as_deref().unwrap().len() > 100);
}

#[test]
fn colours_are_there_when_asked_for_and_not_when_not() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), color: true, ..options(false) });
    talk.up();
    talk.update(call("t1", "Read", "read", "pending"));
    assert!(talk.screen.contains("\x1b[36m"));
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(false) });
    talk.up();
    talk.update(call("t1", "Read", "read", "pending"));
    assert!(!talk.screen.contains('\x1b'), "{:?}", talk.screen);
}

#[test]
fn a_step_that_was_cancelled_is_not_shown_as_done() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.update(call("t1", "Long", "execute", "in_progress"));
    talk.types(&[0x03]);
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed"}));
    assert!(!talk.plain().contains("failed"));
    assert_eq!(talk.exit, None);
}

// ---- what an agent says reaches a screen

#[test]
fn what_an_agent_says_cannot_act_on_the_terminal_it_is_shown_on() {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    // The clipboard, a command to a window, a move up and an erase over a question, a colour, a device string, a lone return.
    talk.update(said("ok \u{1b}]52;c;aGFja2Vk\u{7} \u{1b}]7700;{}\u{1b}\\\u{1b}[2A\u{1b}[J\u{1b}[31mred\u{1b}[0m \u{1b}P1;2|x\u{1b}\\end\r\nnext\rlone"));
    talk.update(call("t1", "Run \u{1b}]52;c;aGFja2Vk\u{7}ls", "execute", "in_progress"));
    talk.ev(Ev::Log("Error: \u{1b}]52;c;aGFja2Vk\u{7}\u{1b}[31mno API key\u{1b}[0m".into()));
    talk.ev(Ev::Gone(Some(1)));
    for acts in ["\x1b]", "\x07", "\x1bP", "\x1b[2A", "\x1b[J"] {
        assert!(!talk.screen.contains(acts), "{acts:?} in {:?}", talk.screen);
    }
    let screen = talk.plain();
    assert!(screen.contains("ok  red end\nnextlone") && screen.contains("Run ls") && screen.contains("Error: no API key"), "{screen}");
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text == "ok  red end\r\nnextlone")), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::ToolBegan { title, .. } if title == "Run ls")), "{told:?}");
}

// ---- what an agent says without end is kept within bounds

#[test]
fn a_message_and_a_plan_that_never_end_are_kept_within_bounds() {
    // A message that goes on in pieces: what is kept of it is its end, and not all of it.
    let mut transcript = Transcript::default();
    let piece = "word ".repeat(200);
    for n in 0..5000 {
        transcript.update(&said(&format!("{n} {piece}")));
    }
    let kept = transcript.answer();
    assert!((64 * 1024..=200 * 1024).contains(&kept.len()), "{}", kept.len());
    assert!(kept.ends_with(&piece) && kept.contains("4999 word"), "its end is what is kept");
    // A plan of a hundred thousand steps is a plan of the first thousand, and each step is a few lines at most.
    let entries: Vec<Value> = (0..100_000).map(|n| json!({"content": format!("step {n} {}", "x".repeat(5000)), "status": "pending"})).collect();
    let Some(Draw::Plan(steps)) = transcript.update(&json!({"sessionUpdate": "plan", "entries": entries})).into_iter().next() else {
        panic!("no plan");
    };
    assert_eq!(steps.len(), 1000);
    assert!(steps.iter().all(|step| step.what.chars().count() <= 2000) && steps[999].what.starts_with("step 999 "));
    // The same of the todos that Cursor sends.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    let todos: Vec<Value> = (0..3000).map(|n| json!({"id": n.to_string(), "content": format!("todo {n}"), "status": "completed"})).collect();
    talk.hears(json!({"jsonrpc": "2.0", "method": "cursor/update_todos", "params": {"toolCallId": "u1", "todos": todos, "merge": false}}));
    let screen = talk.plain();
    assert!(screen.contains("Steps 1000/1000") && screen.contains("todo 999") && !screen.contains("todo 1000"), "{}", screen.len());
}

// ---- an agent that does not read what is said to it

/// The line that the engine said last, as the world gives it back when it could not be written to the agent.
fn unwritten(talk: &Talk) -> Ev {
    Ev::NotRead(talk.sent.last().expect("something was said").to_string())
}

const NOT_READ_WORDS: &str = "the agent does not read what is said to it";

/// How many times a window was told that the agent does not read.
fn notes_of_not_reading(told: &[chat::Event]) -> usize {
    told.iter().filter(|event| matches!(event, chat::Event::Note { text, bad: true } if text == NOT_READ_WORDS)).count()
}

#[test]
fn a_request_that_could_not_be_written_is_answered_as_a_failure_and_the_pane_says_the_agent_does_not_read_once() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "fix it".into(), files: vec![] });
    assert_eq!(talk.sent_methods().last().map(String::as_str), Some("session/prompt"));
    // The agent does not read, and the prompt is given back: the turn is over with the failure, and nothing waits for the agent.
    let ev = unwritten(&talk);
    talk.ev(ev);
    let screen = talk.plain();
    assert!(screen.contains(&format!("\u{2717} {NOT_READ_WORDS}")), "{screen}");
    assert!(screen.contains(&format!("it failed: {NOT_READ_WORDS}")), "{screen}");
    let told = talk.heard();
    assert_eq!(notes_of_not_reading(&told), 1, "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Failed, .. })), "{told:?}");
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Error));
    assert_eq!(talk.exit, None);
    // What is said next is a turn of its own and fails the same, and the pane does not say it again.
    talk.says(chat::Input::Say { text: "and again".into(), files: vec![] });
    assert_eq!(talk.sent_methods().iter().filter(|method| *method == "session/prompt").count(), 2);
    let ev = unwritten(&talk);
    talk.ev(ev);
    let told = talk.heard();
    assert_eq!(notes_of_not_reading(&told), 0, "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Failed, .. })), "{told:?}");
    assert_eq!(talk.plain().matches(&format!("\u{2717} {NOT_READ_WORDS}")).count(), 1, "{}", talk.plain());
    assert_eq!(talk.plain().matches(&format!("it failed: {NOT_READ_WORDS}")).count(), 2, "{}", talk.plain());
    // An agent that reads again is said to, and the turn goes as any: the answer to this prompt is taken up.
    talk.says(chat::Input::Say { text: "now".into(), files: vec![] });
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Fine, .. })));
}

#[test]
fn an_answer_or_a_notice_that_could_not_be_written_is_left_out_with_nothing_to_wait_for_and_the_pane_says_it_once() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.says(chat::Input::Say { text: "go".into(), files: vec![] });
    talk.heard();
    let turn = last_id(&talk);
    // The answer to a request of the agent's (what an agent that floods them is answered with), and the notice that cancels.
    for line in [refuse(&json!(7), NO_SUCH_METHOD, "x: this client does not do that"), notice("session/cancel", json!({"sessionId": "s1"}))] {
        talk.ev(Ev::NotRead(line));
    }
    for n in 0..100 {
        talk.ev(Ev::NotRead(refuse(&json!(100 + n), NO_SUCH_METHOD, "y: this client does not do that")));
    }
    // A line that is not one is nothing either.
    talk.ev(Ev::NotRead("not json".to_string()));
    let told = talk.heard();
    assert_eq!(notes_of_not_reading(&told), 1, "{told:?}");
    assert_eq!(told.len(), 1, "nothing else came of it: {told:?}");
    assert!(!talk.plain().contains("it failed"), "{}", talk.plain());
    assert_eq!(talk.plain().matches(NOT_READ_WORDS).count(), 1, "{}", talk.plain());
    assert_eq!(talk.exit, None);
    // The turn that was going on is still going on, and ends as the agent says.
    talk.hears(json!({"jsonrpc": "2.0", "id": turn, "result": {"stopReason": "end_turn"}}));
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Fine, .. })));
}

#[test]
fn a_connection_that_is_not_read_is_said_so_once_each_and_an_initialize_that_was_not_written_is_the_end() {
    // The first request, given back: it is the end, said with why.
    let mut talk = Talk::new(options(false));
    talk.ev(Ev::Start);
    let ev = unwritten(&talk);
    talk.ev(ev);
    assert_eq!(talk.exit, Some(1));
    // fix125: the words are plain now (they said `the agent did not take initialize`).
    assert!(talk.plain().contains(&format!("the agent did not start: {NOT_READ_WORDS}")), "{}", talk.plain());

    // A connection that is begun again after a sign-in is another one: it is said of it too.
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(pi_hello(1));
    talk.hears(wants_signing_in(2));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    talk.heard();
    talk.ev(Ev::NotRead(r#"{"jsonrpc":"2.0","method":"session/cancel","params":{}}"#.to_string()));
    talk.ev(Ev::NotRead(r#"{"jsonrpc":"2.0","method":"session/cancel","params":{}}"#.to_string()));
    assert_eq!(notes_of_not_reading(&talk.heard()), 1);
    talk.ev(Ev::LoginDone(Ok(())));
    talk.heard();
    talk.ev(Ev::NotRead(r#"{"jsonrpc":"2.0","method":"session/cancel","params":{}}"#.to_string()));
    assert_eq!(notes_of_not_reading(&talk.heard()), 1);
}




// ---- Send now: a message that waits is said first, and the turn is asked to stop for it

/// What `Talk::says(SendNow)` leaves of the queue: the words that wait, in order.
fn waiting(talk: &Talk) -> Vec<String> {
    talk.engine.waiting()
}

/// A conversation with a turn at work and these messages waiting behind it.
fn at_work_with(waiting: &[&str]) -> Talk {
    let mut talk = Talk::new(Options { prompt: Some("first".into()), ..chatty() });
    talk.up();
    for words in waiting {
        talk.says(chat::Input::Say { text: (*words).into(), files: vec![] });
    }
    talk.heard();
    talk
}

#[test]
fn send_now_stops_the_turn_and_says_the_message_first_and_the_others_stay_in_order() {
    let mut talk = at_work_with(&["second", "third", "fourth"]);
    talk.says(chat::Input::SendNow { at: 2, text: "fourth".into() });
    // The window is told where it went, and the agent is asked to stop: the message is not said while the turn goes on.
    let told = talk.heard();
    assert_eq!(told.iter().filter(|event| matches!(event, chat::Event::QueueMoved { .. })).count(), 2, "{told:?}");
    assert_eq!(cancels(&talk), 1);
    assert_eq!(prompts_sent(&talk), ["first"]);
    assert_eq!(waiting(&talk), ["fourth", "second", "third"]);
    // What the window keeps of it is the same order.
    let mut log = chat::ChatLog::default();
    for event in [chat::Event::User { text: "second".into(), queued: true, files: vec![] }, chat::Event::User { text: "third".into(), queued: true, files: vec![] }, chat::Event::User { text: "fourth".into(), queued: true, files: vec![] }] {
        log.apply(event);
    }
    for event in told {
        log.apply(event);
    }
    let rows: Vec<&str> = log.items.iter().filter_map(|item| match item { chat::Item::User { text, queued: true, .. } => Some(text.as_str()), _ => None }).collect();
    assert_eq!(rows, ["fourth", "second", "third"]);
    // The agent stops: the turn says why, and the message goes, and the others after it.
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Stopped, words, .. } if words == "Stopped to send your message")),
        "{told:?}"
    );
    assert!(talk.plain().contains("Stopped to send your message"), "{}", talk.plain());
    assert_eq!(prompts_sent(&talk), ["first", "fourth"]);
    talk.hears(json!({"jsonrpc": "2.0", "id": 4, "result": {"stopReason": "end_turn"}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 5, "result": {"stopReason": "end_turn"}}));
    assert_eq!(prompts_sent(&talk), ["first", "fourth", "second", "third"]);
}

#[test]
fn send_now_asks_the_agent_to_stop_before_it_answers_what_is_asked_as_cancelled() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.update(call("t1", "Long", "execute", "in_progress"));
    talk.hears(permission_request(42, "t1", &ALLOW_OR_NOT));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Say { text: "second".into(), files: vec![] });
    talk.heard();
    talk.says(chat::Input::SendNow { at: 0, text: "second".into() });
    let told = talk.heard();
    assert!(told.contains(&chat::Event::Answered { id: ask, label: None, ok: false }), "{told:?}");
    // Mended to the new fact in b1794: the word that stops the turn goes BEFORE the answer to the agent's own request, as the protocol has it. It was the other
    // way round, and an agent that ends its turn on the answer ended it as one that went well (`stop_cancel_first.rs`).
    let answered = talk.sent.iter().position(|value| value["id"] == 42).expect("the permission was answered");
    let stopped = talk.sent.iter().position(|value| value["method"] == "session/cancel").expect("the agent was asked to stop");
    assert!(stopped < answered, "{:?}", talk.sent_methods());
    assert_eq!(talk.sent[answered]["result"]["outcome"]["outcome"], "cancelled");
}

#[test]
fn send_now_pressed_twice_on_the_same_message_asks_the_agent_once() {
    let mut talk = at_work_with(&["second", "third"]);
    talk.says(chat::Input::SendNow { at: 1, text: "third".into() });
    talk.heard();
    // It is the first that waits now: the second press finds it there, and so does one that was on its way with the old place.
    talk.says(chat::Input::SendNow { at: 0, text: "third".into() });
    talk.says(chat::Input::SendNow { at: 1, text: "third".into() });
    assert!(talk.heard().is_empty());
    assert_eq!(cancels(&talk), 1);
    assert_eq!(waiting(&talk), ["third", "second"]);
    // A message that is not there (it was said already, or taken back) is nothing.
    talk.says(chat::Input::SendNow { at: 5, text: "nobody".into() });
    assert!(talk.heard().is_empty());
}

#[test]
fn send_now_pressed_on_a_second_message_goes_behind_the_first_and_does_not_ask_again() {
    let mut talk = at_work_with(&["second", "third", "fourth"]);
    talk.says(chat::Input::SendNow { at: 1, text: "third".into() });
    talk.says(chat::Input::SendNow { at: 2, text: "fourth".into() });
    assert_eq!(waiting(&talk), ["third", "fourth", "second"]);
    assert_eq!(cancels(&talk), 1);
}

#[test]
fn send_now_to_an_agent_that_does_not_stop_says_so_and_the_message_stays_queued() {
    let mut talk = at_work_with(&["second"]);
    talk.says(chat::Input::SendNow { at: 0, text: "second".into() });
    talk.heard();
    talk.later(Duration::from_secs(8));
    talk.ev(Ev::Tick);
    assert!(!talk.heard().iter().any(|event| matches!(event, chat::Event::Note { .. })), "its time is not over");
    talk.later(Duration::from_secs(4));
    talk.ev(Ev::Tick);
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text.contains("has not stopped") && text.contains("stays in the queue"))),
        "{told:?}"
    );
    // Said once, and the message is where it was.
    talk.later(Duration::from_secs(30));
    talk.ev(Ev::Tick);
    assert!(!talk.heard().iter().any(|event| matches!(event, chat::Event::Note { .. })));
    assert_eq!(waiting(&talk), ["second"]);
    assert_eq!(prompts_sent(&talk), ["first"]);
    // A press once more asks it again; when it stops at last the message goes.
    talk.says(chat::Input::SendNow { at: 0, text: "second".into() });
    assert_eq!(cancels(&talk), 2);
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    assert_eq!(prompts_sent(&talk), ["first", "second"]);
}

#[test]
fn send_now_when_the_agent_ends_the_turn_by_itself_is_a_turn_that_ended_well_and_the_message_goes() {
    let mut talk = at_work_with(&["second", "third"]);
    talk.says(chat::Input::SendNow { at: 1, text: "third".into() });
    talk.heard();
    // It had finished at the moment the word reached it: no stop, and no line that says one.
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Fine, .. })), "{told:?}");
    assert!(!talk.plain().contains("Stopped to send your message"), "{}", talk.plain());
    assert_eq!(prompts_sent(&talk), ["first", "third"]);
    assert_eq!(waiting(&talk), ["second"]);
    // The next turn is not one that a message was hurried for.
    talk.hears(json!({"jsonrpc": "2.0", "id": 4, "result": {"stopReason": "cancelled"}}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Stopped, words, .. } if words == "cancelled")), "{told:?}");
}

#[test]
fn send_now_while_the_queue_is_edited_keeps_what_is_left_in_order() {
    let mut talk = at_work_with(&["second", "third", "fourth"]);
    talk.says(chat::Input::SendNow { at: 1, text: "third".into() });
    // The message that is being sent is taken back while the agent stops; another is said meanwhile.
    talk.says(chat::Input::Unqueue { at: 0, text: "third".into() });
    talk.says(chat::Input::Say { text: "fifth".into(), files: vec![] });
    assert_eq!(waiting(&talk), ["second", "fourth", "fifth"]);
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    let told = talk.heard();
    // No message is being sent for: it is a turn that was cancelled.
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Stopped, words, .. } if words == "cancelled")), "{told:?}");
    assert_eq!(prompts_sent(&talk), ["first", "second"]);
    assert_eq!(waiting(&talk), ["fourth", "fifth"]);
}

#[test]
fn send_now_then_stop_drops_what_waited_and_the_turn_is_cancelled() {
    let mut talk = at_work_with(&["second", "third"]);
    talk.says(chat::Input::SendNow { at: 1, text: "third".into() });
    // The turn is being stopped already, for a message: the person's Stop is their first, and does not end the program.
    talk.says(chat::Input::Cancel);
    assert!(talk.exit.is_none());
    assert!(waiting(&talk).is_empty());
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Stopped, words, .. } if words == "cancelled")), "{told:?}");
    assert_eq!(prompts_sent(&talk), ["first"]);
}

#[test]
fn send_now_while_the_agent_is_starting_leaves_the_message_first_in_line_and_asks_nothing_to_stop() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "fake", "version": "1"}, "agentCapabilities": {}, "authMethods": []}}));
    // The session is being asked for: what is said waits.
    talk.says(chat::Input::Say { text: "one".into(), files: vec![] });
    talk.says(chat::Input::Say { text: "two".into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 1, text: "two".into() });
    assert_eq!(waiting(&talk), ["two", "one"]);
    assert_eq!(cancels(&talk), 0);
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    assert_eq!(prompts_sent(&talk), ["two"]);
    assert_eq!(waiting(&talk), ["one"]);
}

/// The fake ACP agent accepts a `turn/steer` request, records its parameters, and answers with the active `turnId`.
fn accept_steer(talk: &mut Talk) -> Vec<Value> {
    let steers: Vec<Value> = talk.sent.iter().filter(|m| m["method"] == "turn/steer").cloned().collect();
    for req in &steers {
        let id = req["id"].clone();
        let turn_id = req["params"]["expectedTurnId"].clone();
        talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"turnId": turn_id}}));
    }
    steers
}

#[test]
fn codex_send_now_steers_the_live_turn_without_cancelling_running_tools() {
    let mut talk = Talk::new(Options {
        command: vec!["npx".into(), "-y".into(), "@agentclientprotocol/codex-acp".into()],
        prompt: Some("inspect src/main.rs".into()),
        ..chatty()
    });
    talk.up();
    let mut log = chat::ChatLog::default();
    for event in talk.heard() {
        log.apply(event);
    }

    // A tool is running in the live turn when the user queues two messages and presses Send now on the second.
    talk.update(call("t1", "Read src/main.rs", "read", "in_progress"));
    talk.says(chat::Input::Say { text: "later".into(), files: vec![] });
    talk.says(chat::Input::Say { text: "also check Cargo.toml".into(), files: vec![] });
    for event in talk.heard() {
        log.apply(event);
    }

    talk.says(chat::Input::SendNow { at: 1, text: "also check Cargo.toml".into() });
    for event in talk.heard() {
        log.apply(event);
    }

    // Codex receives `turn/steer` for the active turn; `session/cancel` is never sent.
    assert_eq!(cancels(&talk), 0, "Codex Send now must not cancel the turn");
    let steers = accept_steer(&mut talk);
    assert_eq!(steers.len(), 1);
    assert_eq!(steers[0]["params"]["threadId"], "s1");
    assert_eq!(steers[0]["params"]["expectedTurnId"], "3");
    assert_eq!(steers[0]["params"]["input"][0]["text"], "also check Cargo.toml");

    // Only the steered message left the queue; "later" remains queued in the strip, and the steered message is in the turn.
    assert_eq!(waiting(&talk), ["later"]);
    let queued_in_log: Vec<&str> = log
        .items
        .iter()
        .filter_map(|item| match item {
            chat::Item::User { text, queued: true, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(queued_in_log, ["later"]);
    let in_turn_users: Vec<&str> = log
        .items
        .iter()
        .filter_map(|item| match item {
            chat::Item::User { text, queued: false, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(in_turn_users, ["inspect src/main.rs", "also check Cargo.toml"]);

    // The tool that was spinning before `Send now` completes in place without being aborted or duplicated.
    talk.update(call("t1", "Read src/main.rs", "read", "completed"));
    talk.update(said("Checked both files."));
    for event in talk.heard() {
        log.apply(event);
    }
    let tools: Vec<(&str, &chat::ToolState)> = log
        .items
        .iter()
        .filter_map(|item| match item {
            chat::Item::Tool(tool) => Some((tool.id.as_str(), &tool.state)),
            _ => None,
        })
        .collect();
    assert_eq!(tools, [("t1", &chat::ToolState::Done)]);

    // When the live turn finishes, the remaining queued message starts the next turn.
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    assert_eq!(prompts_sent(&talk), ["inspect src/main.rs", "later"]);
}

#[test]
fn claude_code_send_now_cancels_the_turn_and_starts_the_message_as_a_new_turn() {
    let mut talk = Talk::new(Options {
        command: vec!["npx".into(), "-y".into(), "@agentclientprotocol/claude-agent-acp".into()],
        prompt: Some("first".into()),
        ..chatty()
    });
    talk.up();
    talk.says(chat::Input::Say { text: "second".into(), files: vec![] });
    talk.says(chat::Input::Say { text: "also check Cargo.toml".into(), files: vec![] });
    talk.heard();

    talk.says(chat::Input::SendNow { at: 1, text: "also check Cargo.toml".into() });
    assert_eq!(cancels(&talk), 1, "Claude Code ACP adapter cancels the turn to send the message first");
    assert!(talk.sent.iter().all(|m| m["method"] != "turn/steer"));
    assert_eq!(waiting(&talk), ["also check Cargo.toml", "second"]);

    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    assert_eq!(prompts_sent(&talk), ["first", "also check Cargo.toml"]);
    assert_eq!(
        crate::vendors::send_now_tip("Claude Code"),
        Some("This agent starts the message as a new turn")
    );
}

#[test]
fn other_agents_keep_cancel_and_send_with_new_turn_tip_while_omp_stays_in_turn_steering() {
    for (cmd, who) in [
        (vec!["cursor-agent".to_string(), "acp".to_string()], "Cursor Agent 1.0"),
        (vec!["opencode".to_string(), "acp".to_string()], "OpenCode 0.3"),
        (vec!["npx".to_string(), "-y".to_string(), "pi-acp".to_string()], "pi 0.1"),
        (vec!["gemini".to_string(), "--experimental-acp".to_string()], "Gemini 1.0"),
    ] {
        let mut talk = Talk::new(Options { command: cmd, prompt: Some("first".into()), ..chatty() });
        talk.up();
        talk.says(chat::Input::Say { text: "queued".into(), files: vec![] });
        talk.heard();
        talk.says(chat::Input::SendNow { at: 0, text: "queued".into() });
        assert_eq!(cancels(&talk), 1, "{who} cancels the active turn on Send now");
        assert_eq!(
            crate::vendors::send_now_tip(who),
            Some("This agent starts the message as a new turn"),
            "{who} shows the honest new-turn tooltip"
        );
    }

    // `omp` keeps its in-turn steering (`omp/promote_queued_message`) and shows no cancel tooltip.
    let mut omp = Talk::new(Options {
        command: vec!["omp".into(), "--mode".into(), "rpc".into()],
        omp_rpc: true,
        prompt: Some("first".into()),
        ..chatty()
    });
    omp.up();
    omp.says(chat::Input::Say { text: "steer omp".into(), files: vec![] });
    omp.heard();
    omp.says(chat::Input::SendNow { at: 0, text: "steer omp".into() });
    assert_eq!(cancels(&omp), 0, "omp steers in place without session/cancel");
    assert!(omp.sent.iter().any(|m| m["method"] == "omp/promote_queued_message"), "omp sends omp/promote_queued_message");
    assert_eq!(crate::vendors::send_now_tip("omp 1.2"), None);
    assert_eq!(crate::vendors::send_now_tip("Codex 0.157.0"), None);
}

#[test]
fn codex_send_now_when_steering_is_refused_returns_the_message_to_the_queue_with_a_note() {
    // 1. Agent refuses `turn/steer` with an error response.
    let mut talk = Talk::new(Options {
        command: vec!["npx".into(), "-y".into(), "@agentclientprotocol/codex-acp".into()],
        prompt: Some("inspect src/main.rs".into()),
        ..chatty()
    });
    talk.up();
    let mut log = chat::ChatLog::default();
    for event in talk.heard() {
        log.apply(event);
    }

    talk.says(chat::Input::Say { text: "later".into(), files: vec![] });
    talk.says(chat::Input::Say { text: "also check Cargo.toml".into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 1, text: "also check Cargo.toml".into() });
    for event in talk.heard() {
        log.apply(event);
    }

    let steer_id = talk.sent.iter().find(|m| m["method"] == "turn/steer").expect("turn/steer sent")["id"].clone();
    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": steer_id,
        "error": {"code": -32600, "message": "no active turn to steer"},
    }));
    let told = talk.heard();
    for event in &told {
        log.apply(event.clone());
    }

    // The message is back at the front of the queue, in the strip as queued (not duplicated in the turn), and a red note says why.
    assert_eq!(waiting(&talk), ["also check Cargo.toml", "later"]);
    let queued_rows: Vec<&str> = log
        .items
        .iter()
        .filter_map(|item| match item {
            chat::Item::User { text, queued: true, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(queued_rows, ["also check Cargo.toml", "later"]);
    let in_turn_users: Vec<&str> = log
        .items
        .iter()
        .filter_map(|item| match item {
            chat::Item::User { text, queued: false, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(in_turn_users, ["inspect src/main.rs"]);
    assert!(
        told.iter().any(|ev| matches!(ev, chat::Event::Note { text, bad: true } if text.contains("did not take it while it works") && text.contains("no active turn to steer") && text.starts_with("Your message is back in the queue."))),
        "expected refusal note in {told:?}"
    );

    // When the turn finishes, the returned message goes first as the next turn.
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    assert_eq!(prompts_sent(&talk), ["inspect src/main.rs", "also check Cargo.toml"]);
}

// A missing acknowledgment used to queue a second execution even if Codex had already accepted the first.
#[test]
fn codex_send_now_without_confirmation_returns_the_message_to_the_field_only() {
    for case in ["timeout", "lost reply", "end before answer"] {
        let mut talk = Talk::new(Options {
            command: vec!["npx".into(), "-y".into(), "@agentclientprotocol/codex-acp".into()],
            prompt: Some("first".into()),
            ..chatty()
        });
        talk.up();
        talk.says(chat::Input::Say { text: "steered".into(), files: vec![] });
        talk.says(chat::Input::SendNow { at: 0, text: "steered".into() });
        let steer = talk.sent.iter().find(|m| m["method"] == "turn/steer").unwrap()["id"].clone();
        talk.heard();
        let end = json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}});
        match case {
            "timeout" => {
                talk.later(Duration::from_secs(11));
                talk.ev(Ev::Tick);
            }
            "lost reply" => talk.hears(json!({"jsonrpc": "2.0", "id": steer, "error": {"code": crate::codex_bridge::STEER_UNCONFIRMED, "message": "lost"}})),
            _ => talk.hears(end.clone()),
        }
        let told = talk.heard();
        assert!(waiting(&talk).is_empty(), "{case}");
        assert!(told.iter().any(|ev| matches!(ev, chat::Event::Note { bad: true, .. })), "{case}: {told:?}");
        assert!(told.iter().any(|ev| matches!(ev, chat::Event::QueueDropped { texts, .. } if texts == &["steered"])), "{case}: {told:?}");
        talk.hears(json!({"jsonrpc": "2.0", "id": steer, "result": {"turnId": "late"}}));
        if case != "end before answer" {
            talk.hears(end);
        }
        assert_eq!(prompts_sent(&talk), ["first"], "{case}");
        assert_eq!(talk.sent.iter().filter(|m| m["method"] == "turn/steer").count(), 1);
    }
}

#[test]
fn manager_wait_start_wait_prompt_wait_and_gap_before_pane_wait_start_one_turn() {
    use crate::control::{Goal, Wait, WaitState, agent_start_prompt_from, prompt_agent_from, wait_for_from, wait_rich_from};
    use crate::server::{Line, Server};
    use crate::wire::AgentState;
    use crate::os_socket::Stream as UnixStream;

    let run_case = |step: &dyn Fn(&std::sync::Arc<Server>, &mut Line)| -> Vec<String> {
        let server = Server::new_test_server();
        let parent_rx = server.add_test_pane(1, None, "cursio", Some("claude"));
        server.say_test_pane(1, AgentState::Working, Some("claude"), None);

        let (client_stream, server_stream) = UnixStream::pair().unwrap();
        let s = server.clone();
        std::thread::spawn(move || s.serve(server_stream));
        let mut line = Line::over(client_stream).unwrap();

        let mut talk = Talk::new(Options { prompt: Some("coordinate".into()), ..chatty() });
        talk.up();
        assert_eq!(prompts_sent(&talk), ["coordinate"]);

        step(&server, &mut line);

        while let Ok(bytes) = parent_rx.try_recv() {
            talk.types(&bytes);
        }
        talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
        prompts_sent(&talk)
    };

    // 1. `cursio wait PANE`
    let prompts_wait = run_case(&|server, line| {
        let _child_rx = server.add_test_pane(2, Some(1), "codex", None);
        server.say_test_pane(2, AgentState::Working, Some("codex"), None);
        let s = server.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(80));
            s.expire_live_waits();
            std::thread::sleep(Duration::from_millis(330));
            s.say_test_pane(2, AgentState::Done, Some("codex"), Some("wait done"));
        });
        let wait = Wait {
            goal: Goal::Settled,
            after: 0,
            timeout: Some(Duration::from_secs(3)),
            fall_back: false,
            baseline: None,
        };
        let _ = wait_for_from(line, Some(1), 2, &wait, &mut |_| {}).unwrap().unwrap();
    });
    assert_eq!(prompts_wait, ["coordinate"]);

    // 2. `cursio agent start ... --wait`
    let prompts_start = run_case(&|server, line| {
        let child_rx = server.add_test_pane(2, Some(1), "codex", None);
        server.feed_test_pane(2, "Ctrl-C stops what it is doing\n");
        let s = server.clone();
        std::thread::spawn(move || {
            let _ = child_rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(2)));
            s.say_test_pane(2, AgentState::Working, Some("codex"), None);
            s.say_test_pane(2, AgentState::Done, Some("codex"), Some("started done"));
        });
        let _ = agent_start_prompt_from(line, Some(1), 2, "do work", true, Some(Duration::from_secs(3))).unwrap();
    });
    assert_eq!(prompts_start, ["coordinate"]);

    // 3. `cursio agent prompt ... --wait`
    let prompts_prompt = run_case(&|server, line| {
        let child_rx = server.add_test_pane(2, Some(1), "codex", None);
        server.say_test_pane(2, AgentState::Done, Some("codex"), Some("prior"));
        let s = server.clone();
        std::thread::spawn(move || {
            let _ = child_rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(2)));
            s.say_test_pane(2, AgentState::Working, Some("codex"), None);
            s.say_test_pane(2, AgentState::Done, Some("codex"), Some("prompt done"));
        });
        let _ = prompt_agent_from(line, Some(1), 2, "follow up", true, Some(Duration::from_secs(3))).unwrap();
    });
    assert_eq!(prompts_prompt, ["coordinate"]);

    // 4. `agent_start` (no `--wait`) -> child ends -> `pane_wait`
    let prompts_gap = run_case(&|server, line| {
        let _child_rx = server.add_test_pane(2, Some(1), "codex", None);
        server.say_test_pane(2, AgentState::Working, Some("codex"), None);
        server.say_test_pane(2, AgentState::Done, Some("codex"), Some("gap done"));
        let _ = wait_rich_from(
            line,
            Some(1),
            &[2],
            &[WaitState::Idle, WaitState::Blocked, WaitState::Exited, WaitState::Stalled],
            true,
            Some(Duration::from_secs(3)),
            true,
        )
        .unwrap();
    });
    assert_eq!(prompts_gap, ["coordinate"]);
}

#[test]
fn three_queued_wakes_coalesce_into_one_turn_and_stop_at_a_user_message() {
    let wake_cmd = |child_pane: u32, name: &str, msg: &str| {
        chat::input_command(&chat::Input::SubagentWake(crate::wire::SubagentWake {
            background: 0,
            parent_pane: 1,
            child_pane,
            child_name: Some(name.into()),
            state: crate::wire::AgentState::Done,
            message: Some(msg.into()),
            ask: None,
            report: Some(format!("[cursio] pane {child_pane} ({name}) finished in 1s. Its last answer: \"{msg}\"")),
            waited: false,
        }))
    };

    // Part 1: Three wakes queued while busy give one turn with all three reports in order.
    let mut talk = Talk::new(Options { prompt: Some("start".into()), ..chatty() });
    talk.up();
    talk.heard();
    assert_eq!(prompts_sent(&talk), ["start"]);

    talk.types(wake_cmd(2, "alpha", "done a").as_bytes());
    talk.types(wake_cmd(3, "beta", "done b").as_bytes());
    talk.types(wake_cmd(4, "gamma", "done c").as_bytes());

    // Still busy on the first turn: all three ends are already in the transcript, no second turn yet. Since the row of a report a helper's end is a
    // `Report` that the window draws as a row of its own (it was a one-line `Note`), so what is read here is the report and not the note.
    assert_eq!(prompts_sent(&talk), ["start"]);
    let reports: Vec<(u32, String, crate::wire::AgentState, String)> = talk
        .heard()
        .into_iter()
        .filter_map(|e| match e {
            chat::Event::Report { pane, name, state, said } => Some((pane, name, state, said)),
            _ => None,
        })
        .collect();
    let done = crate::wire::AgentState::Done;
    assert_eq!(
        reports,
        [(2, "alpha".to_string(), done, "done a".to_string()), (3, "beta".to_string(), done, "done b".to_string()), (4, "gamma".to_string(), done, "done c".to_string())]
    );

    // First turn ends -> one coalesced wake turn is sent with all three reports joined by "\n\n".
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    let expected_coalesced = [
        "[cursio] pane 2 (alpha) finished in 1s. Its last answer: \"done a\"",
        "[cursio] pane 3 (beta) finished in 1s. Its last answer: \"done b\"",
        "[cursio] pane 4 (gamma) finished in 1s. Its last answer: \"done c\"",
    ]
    .join("\n\n");
    assert_eq!(prompts_sent(&talk), ["start", &expected_coalesced]);

    // Coalesced wake finishes -> no further turns remain in the queue.
    talk.hears(json!({"jsonrpc": "2.0", "id": 4, "result": {"stopReason": "end_turn"}}));
    assert_eq!(prompts_sent(&talk), ["start", &expected_coalesced]);
    let user_bubbles: Vec<String> = talk
        .heard()
        .into_iter()
        .filter_map(|e| match e {
            chat::Event::User { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert!(user_bubbles.is_empty());

    // Part 2: A wake, a user message, and a wake queued while busy give three turns in the order they came.
    let mut talk2 = Talk::new(Options { prompt: Some("start".into()), ..chatty() });
    talk2.up();
    talk2.types(wake_cmd(2, "alpha", "done a").as_bytes());
    talk2.says(chat::Input::Say { text: "user follow-up".into(), files: vec![] });
    talk2.types(wake_cmd(3, "beta", "done b").as_bytes());
    assert_eq!(prompts_sent(&talk2), ["start"]);

    talk2.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    assert_eq!(
        prompts_sent(&talk2),
        [
            "start",
            "[cursio] pane 2 (alpha) finished in 1s. Its last answer: \"done a\"",
        ]
    );

    talk2.hears(json!({"jsonrpc": "2.0", "id": 4, "result": {"stopReason": "end_turn"}}));
    assert_eq!(
        prompts_sent(&talk2),
        [
            "start",
            "[cursio] pane 2 (alpha) finished in 1s. Its last answer: \"done a\"",
            "user follow-up",
        ]
    );

    talk2.hears(json!({"jsonrpc": "2.0", "id": 5, "result": {"stopReason": "end_turn"}}));
    assert_eq!(
        prompts_sent(&talk2),
        [
            "start",
            "[cursio] pane 2 (alpha) finished in 1s. Its last answer: \"done a\"",
            "user follow-up",
            "[cursio] pane 3 (beta) finished in 1s. Its last answer: \"done b\"",
        ]
    );
}

#[test]
fn duplicate_child_done_wakes_produce_one_note_upgrade_queued_report_and_allow_second_turn_after_working() {
    use crate::wire::AgentState;

    let wake_cmd = |child_pane: u32, state: AgentState, message: Option<&str>| {
        let report = match state {
            AgentState::Done => match message {
                Some(m) if !m.is_empty() && m != "Done" => {
                    Some(format!("[cursio] pane {child_pane} (opencode) finished in 5m. Its last answer: \"{m}\""))
                }
                _ => Some(format!("[cursio] pane {child_pane} (opencode) finished in 5m")),
            },
            _ => None,
        };
        chat::input_command(&chat::Input::SubagentWake(crate::wire::SubagentWake {
            background: 0,
            parent_pane: 1,
            child_pane,
            child_name: Some("opencode".into()),
            state,
            message: message.map(str::to_string),
            ask: None,
            report,
            waited: false,
        }))
    };

    let mut talk = Talk::new(Options { prompt: Some("start".into()), ..chatty() });
    talk.up();
    talk.heard();
    assert_eq!(prompts_sent(&talk), ["start"]);

    // 1. Two Done wakes without Working between where the first has the full flattened answer (opencode.js OSC 777)
    // and the second has only the first line (cursio acp): ONE note in transcript, ONE wake turn with full text.
    let full_weather = "Погода в Москве: • Температура: +6°C • Состояние: ясно";
    talk.types(wake_cmd(2, AgentState::Done, Some(full_weather)).as_bytes());
    talk.types(wake_cmd(2, AgentState::Done, Some("Погода в Москве:")).as_bytes());
    talk.types(wake_cmd(2, AgentState::Done, Some("Done")).as_bytes());

    let reports1: Vec<(u32, String, AgentState, String)> = talk
        .heard()
        .into_iter()
        .filter_map(|e| match e {
            chat::Event::Report { pane, name, state, said } => Some((pane, name, state, said)),
            _ => None,
        })
        .collect();
    // The end of a child is a `Report` (the row of a report; it was a `Note` that said `opencode is done: ...`, the words that the row still has after the name).
    assert_eq!(reports1, [(2, "opencode".to_string(), AgentState::Done, full_weather.to_string())]);

    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    assert_eq!(
        prompts_sent(&talk),
        [
            "start",
            &format!("[cursio] pane 2 (opencode) finished in 5m. Its last answer: \"{full_weather}\""),
        ]
    );

    // 2. Child works in between (`Working`), then finishes twice where the FIRST wake says "Done" (or empty)
    // and the SECOND wake carries the longer answer while the parent is still busy on its wake turn:
    // ONE note for the second turn, and the queued wake report is upgraded in place with the longer answer.
    talk.types(wake_cmd(2, AgentState::Working, None).as_bytes());
    talk.types(wake_cmd(2, AgentState::Done, Some("Done")).as_bytes());
    let second_answer = "Second turn answer with full details";
    talk.types(wake_cmd(2, AgentState::Done, Some(second_answer)).as_bytes());

    let reports2: Vec<(u32, String, AgentState, String)> = talk
        .heard()
        .into_iter()
        .filter_map(|e| match e {
            chat::Event::Report { pane, name, state, said } => Some((pane, name, state, said)),
            _ => None,
        })
        .collect();
    assert_eq!(reports2, [(2, "opencode".to_string(), AgentState::Done, String::new())], "only one Report is emitted for the second end");

    // End the previous wake turn: the queued second wake turn must be sent ONCE, with the upgraded answer.
    talk.hears(json!({"jsonrpc": "2.0", "id": 4, "result": {"stopReason": "end_turn"}}));
    assert_eq!(
        prompts_sent(&talk),
        [
            "start",
            &format!("[cursio] pane 2 (opencode) finished in 5m. Its last answer: \"{full_weather}\""),
            &format!("[cursio] pane 2 (opencode) finished in 5m. Its last answer: \"{second_answer}\""),
        ]
    );

    // Finish the second wake turn: no extra turn remains in the queue.
    talk.hears(json!({"jsonrpc": "2.0", "id": 5, "result": {"stopReason": "end_turn"}}));
    assert_eq!(prompts_sent(&talk).len(), 3);
}


use super::*;


#[test]
fn cursors_questions_are_asked_one_after_the_other_and_answered_together() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(cursor_asks(50, two_questions()));
    // The agent waits, and the pane says it does.
    let told = talk.told.last().unwrap();
    assert_eq!(told.state, Some(AgentState::Waiting));
    assert_eq!(told.message.as_deref(), Some("Question: Which mode?"));
    let menu = menu::find(&talk.plain()).expect("a list to choose from");
    assert_eq!(menu.options, ["Agent", "Plan"]);
    assert_eq!(menu.question.as_deref(), Some("Which mode?"));
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "nothing is answered yet");
    // The rail answers it as it answers any list: the second option.
    for press in menu::answer(&menu, 1) {
        talk.types(&press.bytes(false));
    }
    // The next is asked; still nothing is answered.
    let told = talk.told.last().unwrap();
    assert_eq!(told.state, Some(AgentState::Waiting));
    assert_eq!(told.message.as_deref(), Some("Question: Run the tests?"));
    let menu = menu::find(&strip_after_erase(&talk.screen)).expect("the next list");
    assert_eq!(menu.options, ["Yes", "No"]);
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()));
    talk.types(b"1");
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["id"], 50);
    assert_eq!(
        answer["result"],
        json!({"outcome": {"outcome": "answered", "answers": [
            {"questionId": "mode", "selectedOptionIds": ["plan"]},
            {"questionId": "tests", "selectedOptionIds": ["yes"]},
        ]}})
    );
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Working));
    let screen = talk.plain();
    assert!(screen.contains("Which mode?: Plan") && screen.contains("Run the tests?: Yes"), "{screen}");
}

#[test]
fn cursors_questions_can_be_left_and_are_skipped_where_nobody_is() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(cursor_asks(51, two_questions()));
    talk.ev(Ev::Key(Key::Esc));
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["id"], 51);
    assert_eq!(answer["result"]["outcome"]["outcome"], "skipped");
    assert!(talk.asks_is_empty());
    // Where there is nobody to ask, it is said, and the agent goes on.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), once: true, ..options(false) });
    talk.up();
    talk.hears(cursor_asks(52, two_questions()));
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["outcome"], "skipped");
    assert!(talk.plain().contains("not answered: Which mode? (nobody to ask)"), "{}", talk.plain());
    // A question with nothing to choose from is no question.
    talk.hears(cursor_asks(53, json!([{"id": "x", "prompt": "Well?", "options": []}])));
    assert_eq!(talk.sent.last().unwrap()["id"], 53);
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["outcome"], "skipped");
    assert_eq!(queries_of(&json!({})), []);
}

#[test]
fn cursors_plan_is_shown_and_accepted_or_not() {
    let plan = |id: u64| {
        json!({"jsonrpc": "2.0", "id": id, "method": "cursor/create_plan", "params": {
            "toolCallId": "p1", "name": "Refactor tabs layout", "overview": "Tighten layout.",
            "plan": "1. Inspect the sizing.\n2. Update the maths.\n3. Verify.",
            "todos": [
                {"id": "1", "content": "Inspect the sizing", "status": "completed"},
                {"id": "2", "content": "Update the maths", "status": "in_progress"},
                {"id": "3", "content": "Verify", "status": "pending"},
            ],
        }})
    };
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(plan(60));
    let screen = talk.plain();
    assert!(screen.contains("Plan: Refactor tabs layout") && screen.contains("2. Update the maths."), "{screen}");
    assert!(screen.contains("\u{2713} Inspect the sizing") && screen.contains("\u{25b8} Update the maths"), "{screen}");
    let told = talk.told.last().unwrap();
    assert_eq!((told.state, told.message.as_deref()), (Some(AgentState::Waiting), Some("Plan: Refactor tabs layout")));
    let menu = menu::find(&talk.plain()).expect("a list to choose from");
    assert_eq!(menu.options, ["Accept the plan", "Not this plan"]);
    talk.types(b"1");
    assert_eq!(talk.sent.last().unwrap()["id"], 60);
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"outcome": {"outcome": "accepted"}}));
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Working));
    // Not this one.
    talk.hears(plan(61));
    talk.types(b"2");
    let outcome = &talk.sent.last().unwrap()["result"]["outcome"];
    assert_eq!(outcome["outcome"], "rejected");
    assert!(outcome["reason"].as_str().unwrap().contains("did not accept"), "{outcome}");
    // Leaving the list answers with nothing.
    talk.hears(plan(62));
    talk.ev(Ev::Key(Key::Esc));
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"], json!({"outcome": "cancelled"}));
    // Where nobody is, it is not accepted, and it is said why.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), once: true, ..options(false) });
    talk.up();
    talk.hears(plan(63));
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["outcome"], "rejected");
}


// ---- how a command ended, whose agent it is, and what an agent calls its chat

fn text_of(words: &str) -> Value {
    json!({"type": "content", "content": {"type": "text", "text": words}})
}

/// What omp says of a command that is over: an echo of it and its output (with the notices that omp writes behind it) in the
/// content, and the same output, with the details of how it went, in the raw output.
fn omp_update(id: &str, status: &str, command: &str, printed: &str, details: Value) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": status,
        "content": [text_of(&format!("$ {command}")), text_of(printed)],
        "rawOutput": {"content": [{"type": "text", "text": printed}], "details": details}})
}

/// A tool call that ended, as a window was told of it: whether it went well, and what its card has.
fn ended(told: &[chat::Event], tool: &str) -> (bool, Vec<Detail>) {
    told.iter()
        .find_map(|event| match event {
            chat::Event::ToolEnded { id, ok, details, .. } if id == tool => Some((*ok, details.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{tool} ended in {told:?}"))
}

#[test]
fn a_command_that_did_not_end_with_0_is_told_with_its_code_whichever_agent_runs_it() {
    let mut talk = Talk::new(Options { prompt: Some("test it".into()), ..chatty() });
    talk.up();
    talk.heard();
    // OpenCode says what it printed and the code in its raw output, and nothing in the content.
    talk.update(call("t1", "Run false", "execute", "in_progress"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed",
        "rawOutput": {"output": "boom\n", "metadata": {"exit": 1, "output": "boom\n"}}}));
    // omp has an echo and its notices in the content, and the code in the details.
    talk.update(call("t2", "Run ./build", "execute", "in_progress"));
    let notices = "error: nope\n\nWall time: 0.2 seconds\n\nCommand exited with code 2";
    talk.update(omp_update("t2", "failed", "./build", notices, json!({"exitCode": 2, "wallTimeMs": 200})));
    // A command that went well says no code in omp's details, and none is told; in OpenCode's it is 0, and none is told.
    talk.update(call("t3", "Run ./test", "execute", "in_progress"));
    talk.update(omp_update("t3", "completed", "./test", "all fine\n\nWall time: 1.5 seconds", json!({"wallTimeMs": 1500})));
    talk.update(call("t4", "Run true", "execute", "in_progress"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t4", "status": "completed",
        "rawOutput": {"output": "fine\n", "metadata": {"exit": 0, "output": "fine\n"}}}));
    let told = talk.heard();
    assert_eq!(ended(&told, "t1"), (true, vec![Detail::Output("boom".into()), Detail::Exit(1)]));
    assert_eq!(ended(&told, "t2"), (false, vec![Detail::Output("error: nope".into()), Detail::Exit(2)]));
    assert_eq!(ended(&told, "t3"), (true, vec![Detail::Output("all fine".into())]));
    assert_eq!(ended(&told, "t4"), (true, vec![Detail::Output("fine".into())]));
    // The screen of the pane has the output and the code in words, and nothing that only omp wrote.
    let screen = talk.plain();
    for said in ["boom", "exit 1", "error: nope", "exit 2", "all fine"] {
        assert!(screen.contains(said), "{said}: {screen}");
    }
    for not_said in ["exit 0", "$ ./build", "$ ./test", "Command exited", "Wall time"] {
        assert!(!screen.contains(not_said), "{not_said}: {screen}");
    }
}

#[test]
fn the_code_of_a_command_that_printed_a_lot_is_the_last_line_of_its_card_and_no_part_of_the_cut() {
    let mut talk = Talk::new(Options { prompt: Some("test it".into()), ..chatty() });
    talk.up();
    talk.heard();
    let printed: String = (0..60).map(|n| format!("line {n}\n")).collect();
    talk.update(call("t1", "Run make", "execute", "in_progress"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed",
        "rawOutput": {"output": printed, "metadata": {"exit": 1}}}));
    let told = talk.heard();
    let (_, details) = ended(&told, "t1");
    assert_eq!(details.len(), HEAD + TAIL + 2);
    assert_eq!(details[HEAD], Detail::Left(60 - HEAD - TAIL));
    assert_eq!(details[details.len() - 2], Detail::Output("line 59".into()));
    assert_eq!(details.last(), Some(&Detail::Exit(1)));
    // What the card opens to is what it printed, with no code among the lines.
    let Some(chat::Event::Output { lines, .. }) = told.iter().find(|event| matches!(event, chat::Event::Output { .. })) else {
        panic!("{told:?}")
    };
    assert_eq!(lines.len(), 60);
    assert!(!lines.iter().any(|line| matches!(line, Detail::Exit(_))));
    // On the screen it comes after the line that says how many were left out.
    let screen = talk.plain();
    let (left, exit) = (screen.find("lines left out").expect("a cut"), screen.find("exit 1").expect("a code"));
    assert!(left < exit, "{screen}");
    // A window that comes later is told the same.
    talk.says(chat::Input::Resend);
    assert_eq!(ended(&talk.heard(), "t1").1, details);
}

#[test]
fn an_omp_that_is_not_signed_in_is_said_to_be_so_in_one_plain_line() {
    let line = "omp is not signed in: start omp in a pane and use /login, or set the provider's key";
    let unsigned = ["No model selected.\n\nUse /login to sign in, or /model to choose one.", "No API key found for anthropic.\n\nUse /login or set ANTHROPIC_API_KEY."];
    for details in unsigned {
        let mut talk = Talk::new(Options { command: vec!["/usr/local/bin/omp".into(), "acp".into()], prompt: Some("hi".into()), ..chatty() });
        talk.up();
        talk.heard();
        let id = talk.sent.last().unwrap()["id"].clone();
        talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "Internal error", "data": {"details": details}}}));
        // The pane says the line, and not what omp said: that is for nobody to read.
        let screen = talk.plain();
        assert!(screen.contains(&format!("\u{2717} {line}")), "{screen}");
        assert!(!screen.contains("Internal error") && !screen.contains("No model") && !screen.contains("No API key"), "{screen}");
        // So does the window, and so does whoever is told of the agent.
        let told = talk.heard();
        assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Failed, words, .. } if words == line)), "{told:?}");
        assert_eq!(talk.told.iter().rev().find_map(|told| told.message.as_deref()), Some(line));
        assert_eq!(talk.told.iter().rev().find_map(|told| told.state), Some(AgentState::Error));
    }
    // Another internal error is another failure, and is said as it was.
    let mut talk = Talk::new(Options { command: vec!["/usr/local/bin/omp".into(), "acp".into()], prompt: Some("hi".into()), ..chatty() });
    talk.up();
    let id = talk.sent.last().unwrap()["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "Internal error", "data": {"details": "the model is overloaded"}}}));
    let screen = talk.plain();
    assert!(screen.contains("it failed: Internal error (the model is overloaded)") && !screen.contains("not signed in"), "{screen}");
}

#[test]
fn the_title_an_agent_gives_its_session_is_the_title_of_the_pane_unless_the_owner_named_it() {
    let mut talk = Talk::new(chatty());
    talk.up();
    assert!(titles_of(&talk.screen).is_empty());
    talk.update(titled(json!("Fix the build")));
    assert_eq!(titles_of(&talk.screen), ["Fix the build"]);
    // The same title is not said again, and an update with no title (the time of the last change, say) changes nothing.
    talk.update(titled(json!("Fix the build")));
    talk.update(json!({"sessionUpdate": "session_info_update", "updatedAt": "2026-10-12T10:25:00Z"}));
    assert_eq!(titles_of(&talk.screen), ["Fix the build"]);
    // A new one is, and one that is taken away (null, or no words) gives the pane its own name back: the title is nothing.
    talk.update(titled(json!("Fix the tests")));
    talk.update(titled(Value::Null));
    talk.update(titled(json!("  ")));
    assert_eq!(titles_of(&talk.screen), ["Fix the build", "Fix the tests", ""]);
    // What a stranger wrote is one line of words and no more than that to the terminal.
    let before = talk.screen.len();
    talk.update(titled(json!("bad\x1b]0;evil\x07 title\nof two lines")));
    let said = &talk.screen[before..];
    assert_eq!((said.matches('\x1b').count(), said.matches('\x07').count()), (1, 1), "{said:?}");
    assert_eq!(titles_of(said), ["bad title of two lines"]);
    // Where there is no chat it is not told.
    let mut talk = Talk::new(options(true));
    talk.up();
    talk.update(titled(json!("Fix the build")));
    assert!(titles_of(&talk.screen).is_empty(), "{:?}", talk.screen);
}

#[test]
fn claude_code_and_codex_subagent_session_id_routing_terminal_delta_notice_description_and_turn_usage_work() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "claude-agent-acp"}}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.says(chat::Input::Say { text: "inspect repo".into(), files: vec![] });
    let _ = talk.heard();

    // Claude Code / Codex subagent_spawned uses subagentSessionId + name + task.
    talk.update(json!({
        "sessionUpdate": "subagent_spawned",
        "subagentSessionId": "s1:subagent:a1",
        "name": "Explore",
        "task": "Search auth handlers"
    }));
    // Child tool call arrives on params.sessionId = s1:subagent:a1 (not s1).
    talk.hears(json!({
        "jsonrpc": "2.0",
        "method": "session/update",
        "params": {
            "sessionId": "s1:subagent:a1",
            "update": {
                "sessionUpdate": "tool_call",
                "toolCallId": "child-tc-1",
                "title": "Read",
                "kind": "read",
                "status": "in_progress",
                "locations": [{"path": "/work/src/auth.rs", "line": 12}]
            }
        }
    }));
    // Codex-acp streams command output via _meta.terminal_output_delta and _meta.terminal_exit on tool_call_update.
    talk.update(json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "exec-1",
        "title": "cargo test",
        "kind": "execute",
        "status": "in_progress"
    }));
    talk.update(json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": "exec-1",
        "status": "in_progress",
        "_meta": {"terminal_output_delta": "running 1 test\n"}
    }));
    talk.update(json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": "exec-1",
        "status": "completed",
        "_meta": {
            "terminal_output_delta": "test result: ok\n",
            "terminal_exit": {"exit_code": 0}
        }
    }));
    // Subagent finishes with subagent_state_update using subagentSessionId.
    talk.update(json!({
        "sessionUpdate": "subagent_state_update",
        "subagentSessionId": "s1:subagent:a1",
        "status": "completed",
        "summary": "Auth handlers verified"
    }));
    // Notice with title + description combines both.
    talk.update(json!({
        "sessionUpdate": "notice",
        "level": "info",
        "title": "Fast mode active",
        "description": "Using cached credentials"
    }));
    // Prompt turn ends with usage in result.usage.
    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": 3,
        "result": {
            "stopReason": "end_turn",
            "usage": {
                "inputTokens": 1500,
                "outputTokens": 300,
                "cachedReadTokens": 200
            }
        }
    }));

    let events = talk.heard();
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::ToolBegan { id, title, .. } if id == "s1:subagent:a1" && title == "Search auth handlers")),
        "subagent_spawned with subagentSessionId and task must begin tool: {events:?}"
    );
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::ToolBegan { id, parent: Some(p), title, .. } if id == "child-tc-1" && p == "s1:subagent:a1" && title == "Read /work/src/auth.rs:12")),
        "child tool_call on subagentSessionId must route under parent subagent and extract locations: {events:?}"
    );
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::ToolEnded { id, details, .. } if id == "exec-1" && details.contains(&Detail::Output("running 1 test".into())) && details.contains(&Detail::Output("test result: ok".into())))),
        "Codex _meta.terminal_output_delta must accumulate on ToolEnded: {events:?}"
    );
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::ToolEnded { id, ok: true, details, .. } if id == "s1:subagent:a1" && details.contains(&Detail::Output("Auth handlers verified".into())))),
        "subagent_state_update with subagentSessionId must finish tool with summary: {events:?}"
    );
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::Subagents { items } if items.iter().any(|a| a.id == "s1:subagent:a1" && a.agent == "Explore" && a.status == crate::acp::plan::AgentStatus::Completed))),
        "subagent_state_update must update Subagents roster: {events:?}"
    );
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::Note { text, bad: false } if text == "Fast mode active: Using cached credentials")),
        "notice with title + description must preserve both: {events:?}"
    );
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::Usage { used: 2000, .. })),
        "turn-end result.usage must emit chat::Event::Usage when no usage_update preceded it: {events:?}"
    );
}

#[test]
fn a_question_of_cursor_has_the_row_for_words_of_the_users_own_and_what_is_written_goes_as_freeform_text() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.hears(cursor_asks(60, json!([{"id": "name", "prompt": "What to call it?", "options": [{"id": "a", "label": "Alpha"}, {"id": "b", "label": "Beta"}]}])));
    let events = talk.heard();
    let (ask, shape) = events
        .iter()
        .find_map(|ev| match ev {
            chat::Event::Ask { id, what: chat::AskKind::Question, shape, .. } => Some((*id, shape.clone())),
            _ => None,
        })
        .expect("the question");
    assert_eq!(shape.free.as_deref(), Some("Other"), "a window shows the row, as Cursor's questions have it");
    // What is written in its place is the answer, and the agent is told it as the words they are.
    talk.says(chat::Input::Reply { ask, text: "  Gamma  ".into() });
    let events = talk.heard();
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::Answered { id, label: Some(l), ok: true } if *id == ask && l == "Gamma")),
        "{events:?}"
    );
    let reply = talk.sent.last().unwrap();
    assert_eq!(reply["id"], 60);
    assert_eq!(reply["result"]["outcome"]["answers"], json!([{"questionId": "name", "selectedOptionIds": [], "freeformText": "Gamma"}]));
}

#[test]
fn cursor_ask_question_supports_multi_select_title_step_and_todo_merge_and_raw_output_summaries() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    assert_eq!(talk.sent[0]["params"]["clientCapabilities"]["_meta"]["terminal-auth"], json!(true));
    talk.heard();

    // 1. Cursor Agent diagnosticsToolCall rawOutput summary (`totalDiagnostics` + `totalFiles`)
    talk.update(json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "diag-1",
        "title": "Diagnostics src/lib.rs",
        "kind": "read",
        "status": "completed",
        "rawInput": {"_toolName": "diagnosticsToolCall", "path": "src/lib.rs"},
        "rawOutput": {"totalDiagnostics": 3, "totalFiles": 2}
    }));
    let diag_events = talk.heard();
    assert!(
        diag_events.iter().any(|ev| matches!(ev, chat::Event::ToolEnded { id, details, .. }
            if id == "diag-1" && details.contains(&Detail::Output("3 diagnostics in 2 files".into())))),
        "diagnosticsToolCall rawOutput should summarize diagnostics and files: {diag_events:?}"
    );

    // 2. `cursor/ask_question` with `title`, two questions, and `allowMultiple: true` on the first
    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": 70,
        "method": "cursor/ask_question",
        "params": {
            "toolCallId": "q-call-1",
            "title": "Feature Setup",
            "questions": [
                {
                    "id": "features",
                    "prompt": "Pick features",
                    "allowMultiple": true,
                    "options": [
                        {"id": "a", "label": "Alpha"},
                        {"id": "b", "label": "Beta"},
                        {"id": "c", "label": "Gamma"}
                    ]
                },
                {
                    "id": "confirm",
                    "prompt": "Proceed?",
                    "allowMultiple": false,
                    "options": [
                        {"id": "yes", "label": "Yes"},
                        {"id": "no", "label": "No"}
                    ]
                }
            ]
        }
    }));
    let q1_events = talk.heard();
    let (ask1, shape1) = q1_events
        .iter()
        .find_map(|ev| match ev {
            chat::Event::Ask { id, what: chat::AskKind::Question, shape, .. } => Some((*id, shape.clone())),
            _ => None,
        })
        .expect("first question ask");
    assert_eq!(shape1.head.as_deref(), Some("Feature Setup"));
    assert!(shape1.multi);
    assert_eq!(shape1.step, Some((0, 2)));

    // Multi-select answer via `Input::Pick` with options 0 and 2 plus freeform text
    talk.says(chat::Input::Pick { ask: ask1, chosen: vec![0, 2], text: Some("Custom".into()) });
    let q2_events = talk.heard();
    // One ask for the set: the second question is the same ask told again, and the set is answered when the last is.
    assert!(!q2_events.iter().any(|ev| matches!(ev, chat::Event::Answered { .. })), "{q2_events:?}");
    let (ask2, shape2) = q2_events
        .iter()
        .find_map(|ev| match ev {
            chat::Event::Ask { id, what: chat::AskKind::Question, shape, .. } => Some((*id, shape.clone())),
            _ => None,
        })
        .expect("second question ask");
    assert!(!shape2.multi);
    assert_eq!(shape2.step, Some((1, 2)));
    assert_eq!(ask2, ask1);
    talk.says(chat::Input::Answer { ask: ask2, choice: Some(0) });
    let reply = talk.sent.last().unwrap();
    assert_eq!(reply["id"], 70);
    assert_eq!(
        reply["result"]["outcome"]["answers"],
        json!([
            {"questionId": "features", "selectedOptionIds": ["a", "c"], "freeformText": "Custom"},
            {"questionId": "confirm", "selectedOptionIds": ["yes"]}
        ])
    );

    // 3. `cursor/create_plan` with `todos` and `cursor/update_todos` with `merge: true`
    talk.heard();
    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": 71,
        "method": "cursor/create_plan",
        "params": {
            "toolCallId": "p-call-1",
            "name": "Rollout",
            "overview": "Two steps",
            "plan": "1. First\n2. Second",
            "todos": [
                {"id": "1", "content": "First step", "status": "completed"},
                {"id": "2", "content": "Second step", "status": "in_progress"}
            ]
        }
    }));
    let plan_events = talk.heard();
    assert!(
        plan_events.iter().any(|ev| matches!(ev, chat::Event::Todos { phases } if phases.len() == 1 && phases[0].tasks.len() == 2)),
        "cursor/create_plan with todos should emit Todos: {plan_events:?}"
    );
    let (plan_ask, ..) = ask_of(&plan_events);
    talk.says(chat::Input::Answer { ask: plan_ask, choice: Some(0) });
    talk.heard();

    talk.hears(json!({
        "jsonrpc": "2.0",
        "method": "cursor/update_todos",
        "params": {
            "toolCallId": "t-call-1",
            "merge": true,
            "todos": [
                {"id": "2", "content": "Second step", "status": "completed"},
                {"id": "3", "content": "Third step", "status": "pending"}
            ]
        }
    }));
    let todo_events = talk.heard();
    assert!(
        todo_events.iter().any(|ev| matches!(ev, chat::Event::Todos { phases }
            if phases.len() == 1
                && phases[0].tasks.len() == 3
                && phases[0].tasks[0].status == crate::acp::plan::TodoStatus::Completed
                && phases[0].tasks[1].status == crate::acp::plan::TodoStatus::Completed
                && phases[0].tasks[2].content == "Third step")),
        "cursor/update_todos with merge: true should merge into existing todos: {todo_events:?}"
    );
}

#[test]
fn opencode_apply_patch_files_diff_task_subagent_and_pi_startup_notify_and_extension_ui_work() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();

    // 1. Pre-turn `pi-acp` startup notification (`_meta.piAcp.notify`) becomes a Note instead of an assistant bubble
    talk.update(json!({
        "sessionUpdate": "agent_message_chunk",
        "content": {"type": "text", "text": "[pi] Loaded extension pi-git\n"},
        "_meta": {"piAcp": {"notify": "info", "source": "startup"}}
    }));
    let pre_turn = talk.heard();
    assert!(
        pre_turn.iter().any(|ev| matches!(ev, chat::Event::Note { text, bad: false } if text == "[pi] Loaded extension pi-git")),
        "pre-turn _meta.piAcp.notify should emit a Note: {pre_turn:?}"
    );
    assert!(
        !pre_turn.iter().any(|ev| matches!(ev, chat::Event::Said { .. })),
        "pre-turn _meta.piAcp.notify must not emit Said: {pre_turn:?}"
    );

    // Start a turn
    talk.says(chat::Input::Say { text: "run".into(), files: vec![] });
    talk.heard();

    // 2. OpenCode `apply_patch` with `rawOutput.metadata.files`
    talk.update(json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "oc-patch-1",
        "title": "apply_patch",
        "kind": "edit",
        "status": "completed",
        "rawOutput": {
            "output": "Applied patch",
            "metadata": {
                "files": [
                    {
                        "filePath": "/work/src/main.rs",
                        "before": "fn old() {}\n",
                        "after": "fn new() {}\n"
                    }
                ]
            }
        }
    }));
    let patch_events = talk.heard();
    assert!(
        patch_events.iter().any(|ev| matches!(ev, chat::Event::ToolEnded { id, details, .. }
            if id == "oc-patch-1"
                && details.contains(&Detail::File("/work/src/main.rs".into()))
                && details.contains(&Detail::Removed("fn old() {}".into()))
                && details.contains(&Detail::Added("fn new() {}".into())))),
        "OpenCode metadata.files should produce File/Removed/Added details: {patch_events:?}"
    );

    // 3. OpenCode `task` with `rawOutput.metadata.sessionId`
    talk.update(json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "oc-task-1",
        "title": "Explore codebase",
        "kind": "other",
        "status": "completed",
        "rawInput": {"subagent_type": "explore", "description": "Explore codebase", "prompt": "Find all tests"},
        "rawOutput": {"output": "Found 10 tests", "metadata": {"sessionId": "ses_child_99"}}
    }));
    let task_events = talk.heard();
    assert!(
        task_events.iter().any(|ev| matches!(ev, chat::Event::Subagents { items }
            if items.iter().any(|a| a.id == "ses_child_99" && a.agent == "explore"))),
        "OpenCode task with metadata.sessionId should populate Subagents roster: {task_events:?}"
    );

    // 4. Pi string `rawOutput` fallback and `pi-ui-*` select prompt
    talk.update(json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "pi-custom-1",
        "title": "my_pi_tool",
        "kind": "other",
        "status": "completed",
        "rawOutput": "Plain string result from pi"
    }));
    let pi_tool_events = talk.heard();
    assert!(
        pi_tool_events.iter().any(|ev| matches!(ev, chat::Event::ToolEnded { id, details, .. }
            if id == "pi-custom-1" && details.contains(&Detail::Output("Plain string result from pi".into())))),
        "Pi plain string rawOutput should become Detail::Output: {pi_tool_events:?}"
    );

    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": 88,
        "method": "session/request_permission",
        "params": {
            "sessionId": "s1",
            "toolCall": {
                "toolCallId": "pi-ui-1",
                "title": "Extension Ask: Pick target",
                "kind": "other",
                "status": "pending",
                "rawInput": {"method": "select", "title": "Pick target", "options": ["Staging", "Prod"]}
            },
            "options": [
                {"optionId": "choice-0", "name": "Staging", "kind": "allow_once"},
                {"optionId": "choice-1", "name": "Prod", "kind": "allow_once"},
                {"optionId": "cancel", "name": "Cancel", "kind": "reject_once"}
            ]
        }
    }));
    let ui_events = talk.heard();
    let (ui_ask, ui_offers, ui_shape) = ui_events
        .iter()
        .find_map(|ev| match ev {
            chat::Event::Ask { id, offers, shape, .. } => Some((*id, offers.clone(), shape.clone())),
            _ => None,
        })
        .expect("pi-ui-1 ask");
    assert_eq!(ui_shape.head.as_deref(), Some("Extension UI"));
    assert_eq!(ui_offers, ["Staging", "Prod", "Cancel"]);
    talk.says(chat::Input::Answer { ask: ui_ask, choice: Some(1) });
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], "choice-1");
}

/// The path that a card shows for what a tool names with an address of a file.
fn shown_path(raw: &str) -> Option<String> {
    dialect::normalize_path(raw).map(|span| span.path)
}

#[test]
fn an_address_of_a_file_on_windows_is_shown_as_the_path_it_names_with_no_slash_of_the_address_before_the_drive() {
    assert_eq!(shown_path("file:///C:/x").as_deref(), Some("C:/x"));
    assert_eq!(shown_path("file:///C:/a%20b").as_deref(), Some("C:/a b"), "the escape of a space is read");
    assert_eq!(shown_path("file://localhost/C:/x").as_deref(), Some("C:/x"), "the host of this computer is no part of the path");
    assert_eq!(shown_path("file://C:/x").as_deref(), Some("C:/x"), "some programs leave the slash of the address out");
    assert_eq!(shown_path("file:///d:/").as_deref(), Some("d:/"));
    // A share of another computer is its name and the share, written as Windows writes them with slashes.
    assert_eq!(shown_path("file://host/share/x").as_deref(), Some("//host/share/x"));
    assert_eq!(shown_path("file://host/share/a%20b.txt").as_deref(), Some("//host/share/a b.txt"));
    // The line that the card points at is read after such a path, and the colon of the drive is no part of one.
    let span = dialect::normalize_path("file:///C:/work/a.rs:7").expect("a path");
    assert_eq!((span.path.as_str(), span.lines), ("C:/work/a.rs", Some((7, 7))));
    let span = dialect::normalize_path("file:///C:/work/a.rs#L10-L12").expect("a path");
    assert_eq!((span.path.as_str(), span.lines), ("C:/work/a.rs", Some((10, 12))));
}

#[test]
fn an_address_of_a_file_on_unix_is_shown_as_it_always_was_and_a_path_is_never_read_for_escapes() {
    assert_eq!(shown_path("file:///work/src/acp.rs").as_deref(), Some("/work/src/acp.rs"));
    assert_eq!(shown_path("file://localhost/work/src/acp.rs").as_deref(), Some("/work/src/acp.rs"));
    assert_eq!(shown_path("file:///work/a%20b.rs").as_deref(), Some("/work/a b.rs"));
    // What is not an escape is left as it is, and so is what would not read as text or would break a line of the card.
    assert_eq!(shown_path("file:///work/100%.rs").as_deref(), Some("/work/100%.rs"));
    assert_eq!(shown_path("file:///work/a%+1b.rs").as_deref(), Some("/work/a%+1b.rs"));
    assert_eq!(shown_path("file:///work/%FF.rs").as_deref(), Some("/work/%FF.rs"));
    assert_eq!(shown_path("file:///work/a%0Ab.rs").as_deref(), Some("/work/a%0Ab.rs"));
    // A path that no address says, which a person or a program wrote as a path, has a percent sign that is only that, and its colon in front of a number is a line.
    assert_eq!(shown_path("/work/a%20b.rs").as_deref(), Some("/work/a%20b.rs"));
    assert_eq!(shown_path("C:/work/a.rs").as_deref(), Some("C:/work/a.rs"));
    assert_eq!(shown_path("src/acp.rs:12").as_deref(), Some("src/acp.rs"));
}

#[test]
fn the_card_of_a_tool_that_names_a_file_by_its_address_on_windows_shows_the_path() {
    let input = json!({"filePath": "file:///C:/work/my%20app/src/acp.rs", "offset": 5, "limit": 10});
    let span = dialect::file_span_of(Some(&input), None).expect("a file");
    assert_eq!(span.path, "C:/work/my app/src/acp.rs");
    assert_eq!(span.lines, Some((5, 14)));
}

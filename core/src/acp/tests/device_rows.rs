use super::*;
use crate::acp::omp_rpc::{self, RpcEvent};
use crate::activity::{self, Tally};

fn apply_rpc_events_via_acp(talk: &mut Talk, log: &mut chat::ChatLog, events: &[RpcEvent]) {
    for ev in events {
        for msg in omp_rpc::translate_event_to_acp("sess-1", ev, 1) {
            if let wire::Message::Notice { params, .. } = msg
                && let Some(update) = params.get("update").cloned()
            {
                talk.update(update);
            }
        }
    }
    for ev in talk.heard() {
        log.apply(ev);
    }
}

#[test]
fn write_to_xd_device_is_a_call_with_quiet_intent_and_never_an_edit() {
    let mut talk = Talk::new(Options { chat: true, ..options(false) });
    talk.up();
    talk.says(chat::Input::Say { text: "start helper".into(), files: vec![] });
    let mut log = chat::ChatLog::default();
    for ev in talk.heard() {
        log.apply(ev);
    }

    let args = json!({
        "i": "Starting first omp agent",
        "path": "xd://agent_start",
        "content": "{\"agent\":\"omp\",\"prompt\":\"Say hello\"}\n"
    });
    let rpc_events = [
        RpcEvent::ToolExecutionStart {
            tool_call_id: "2-write_xd_1".into(),
            tool_name: "write".into(),
            args: args.clone(),
            intent: Some("Starting first omp agent".into()),
        },
    ];
    apply_rpc_events_via_acp(&mut talk, &mut log, &rpc_events);

    let tool = log
        .items
        .iter()
        .find_map(|item| match item {
            chat::Item::Tool(t) if t.id == "2-write_xd_1" => Some(t.clone()),
            _ => None,
        })
        .expect("tool row for 2-write_xd_1");

    assert_ne!(tool.kind, "edit", "a write to xd://agent_start must never have kind edit");
    assert_eq!(tool.kind, "other");
    assert_eq!(tool.title, "agent_start");
    assert_eq!(tool.args.as_deref(), Some("Starting first omp agent"));
    assert!(
        !tool.details.iter().any(|d| matches!(d, chat::Detail::File(_))),
        "device call must not emit Detail::File: {:?}",
        tool.details
    );
    assert!(omp_rpc::tool_locations(&args, None).is_empty());

    // Mended on purpose (b3374): this row said the raw name of the tool (`Calling agent_start`); it now says what the call does, in words of our own
    // (`chat_tools/call_verbs_tests.rs` pins the verbs for each state).
    #[cfg(feature = "gui")]
    {
        // Mended to the new fact: what a Manager starts is called a worker in every word a person reads, and this row says it so too.
        assert_eq!(
            crate::chat_tools::words(&tool, chat::ToolState::Running),
            ("Starting".to_string(), "a worker".to_string())
        );
        assert_eq!(
            crate::chat_tools::words(&tool, chat::ToolState::Done),
            ("Started".to_string(), "a worker".to_string())
        );
    }

    // Complete the call and verify the file tally has 0 edited files.
    let end_events = [RpcEvent::ToolExecutionEnd {
        tool_call_id: "2-write_xd_1".into(),
        tool_name: "write".into(),
        result: json!({"content": [{"type": "text", "text": "{\"pane_id\": 2}"}]}),
        is_error: false,
    }];
    apply_rpc_events_via_acp(&mut talk, &mut log, &end_events);

    let doing = activity::of_items(&log.items, false);
    assert_eq!(doing.tally.edited, 0, "device write must not count as an edited file");
    assert_eq!(doing.tally.files, 0);

    // Other omp internal URI schemes (`proc://`, `skill://`, `agent://`) also map away from `edit`.
    for uri in ["proc://job_1/kill", "skill://commit", "agent://0-task_1"] {
        assert_eq!(omp_rpc::tool_kind_for("write", &json!({"path": uri})), "other", "{uri}");
        assert_eq!(omp_rpc::tool_kind_for("edit", &json!({"path": uri})), "other", "{uri}");
    }
}

#[test]
fn read_of_xd_device_says_read_and_agent_start_and_counts_zero_explored_files() {
    let mut talk = Talk::new(Options { chat: true, ..options(false) });
    talk.up();
    talk.says(chat::Input::Say { text: "check docs".into(), files: vec![] });
    let mut log = chat::ChatLog::default();
    for ev in talk.heard() {
        log.apply(ev);
    }

    let events = [
        RpcEvent::ToolExecutionStart {
            tool_call_id: "1-read_xd".into(),
            tool_name: "read".into(),
            args: json!({"path": "xd://agent_start"}),
            intent: None,
        },
        RpcEvent::ToolExecutionEnd {
            tool_call_id: "1-read_xd".into(),
            tool_name: "read".into(),
            result: json!({"content": [{"type": "text", "text": "# xd://agent_start\nStarts an agent."}]}),
            is_error: false,
        },
    ];
    apply_rpc_events_via_acp(&mut talk, &mut log, &events);

    let tool = log
        .items
        .iter()
        .find_map(|item| match item {
            chat::Item::Tool(t) if t.id == "1-read_xd" => Some(t.clone()),
            _ => None,
        })
        .expect("tool row for 1-read_xd");

    assert_eq!(tool.kind, "read");
    assert_eq!(tool.title, "Read agent_start docs");
    assert!(tool.title.contains("Read") && tool.title.contains("agent_start"));

    #[cfg(feature = "gui")]
    {
        let (verb, object) = crate::chat_tools::words(&tool, chat::ToolState::Done);
        assert_eq!(verb, "Read");
        assert!(object.contains("agent_start"), "expected object to name agent_start, got {object:?}");
    }

    let doing = activity::of_items(&log.items, false);
    assert_eq!(doing.tally.read, 0, "read of xd:// device must not count as an explored file");
}

#[test]
fn tool_result_aborted_before_execution_is_stopped_not_failed_and_counts_zero_everywhere() {
    let mut talk = Talk::new(Options { chat: true, ..options(false) });
    talk.up();
    talk.says(chat::Input::Say { text: "run".into(), files: vec![] });
    let mut log = chat::ChatLog::default();
    for ev in talk.heard() {
        log.apply(ev);
    }

    let events = [
        RpcEvent::ToolExecutionStart {
            tool_call_id: "3-write_xd_2".into(),
            tool_name: "write".into(),
            args: json!({
                "i": "Starting second omp agent",
                "path": "xd://agent_start",
                "content": "{}\n"
            }),
            intent: Some("Starting second omp agent".into()),
        },
        RpcEvent::ToolExecutionEnd {
            tool_call_id: "3-write_xd_2".into(),
            tool_name: "write".into(),
            result: json!({
                "content": [{
                    "type": "text",
                    "text": "Tool was not executed because the run was aborted: Interrupted by user."
                }]
            }),
            is_error: true,
        },
    ];
    apply_rpc_events_via_acp(&mut talk, &mut log, &events);

    let tool = log
        .items
        .iter()
        .find_map(|item| match item {
            chat::Item::Tool(t) if t.id == "3-write_xd_2" => Some(t.clone()),
            _ => None,
        })
        .expect("tool row for 3-write_xd_2");

    assert_eq!(tool.state, chat::ToolState::Stopped, "call aborted before execution must be Stopped, not Failed");

    let mut tally = Tally::default();
    activity::count_tool(&mut tally, &tool);
    assert_eq!(tally, Tally::default(), "a call that never ran must have 0 in every tally: {tally:?}");
}

#[test]
fn replay_of_real_session_four_tool_calls_counts_zero_explored_zero_edited_and_zero_failed() {
    let mut talk = Talk::new(Options { chat: true, ..options(false) });
    talk.up();
    talk.says(chat::Input::Say {
        text: "запусти с помощью инструмента параллельно 3 агента омп".into(),
        files: vec![],
    });
    let mut log = chat::ChatLog::default();
    for ev in talk.heard() {
        log.apply(ev);
    }

    let events = [
        RpcEvent::ToolExecutionStart {
            tool_call_id: "1-read_xd".into(),
            tool_name: "read".into(),
            args: json!({"i": "Reading agent_start docs", "path": "xd://agent_start"}),
            intent: Some("Reading agent_start docs".into()),
        },
        RpcEvent::ToolExecutionEnd {
            tool_call_id: "1-read_xd".into(),
            tool_name: "read".into(),
            result: json!({"content": [{"type": "text", "text": "# xd://agent_start\nStarts a coding agent."}]}),
            is_error: false,
        },
        RpcEvent::ToolExecutionStart {
            tool_call_id: "2-write_xd_1".into(),
            tool_name: "write".into(),
            args: json!({
                "i": "Starting first omp agent",
                "path": "xd://agent_start",
                "content": "{\"agent\":\"omp\",\"prompt\":\"Say hello and tell me your current directory in one sentence.\"}\n"
            }),
            intent: Some("Starting first omp agent".into()),
        },
        RpcEvent::ToolExecutionEnd {
            tool_call_id: "2-write_xd_1".into(),
            tool_name: "write".into(),
            result: json!({"content": [{"type": "text", "text": "Aborted: Cancelled"}]}),
            is_error: true,
        },
        RpcEvent::ToolExecutionStart {
            tool_call_id: "3-write_xd_2".into(),
            tool_name: "write".into(),
            args: json!({
                "i": "Starting second omp agent",
                "path": "xd://agent_start",
                "content": "{\"agent\":\"omp\",\"prompt\":\"Say hello and tell me the current git branch in one sentence.\"}\n"
            }),
            intent: Some("Starting second omp agent".into()),
        },
        RpcEvent::ToolExecutionEnd {
            tool_call_id: "3-write_xd_2".into(),
            tool_name: "write".into(),
            result: json!({
                "content": [{
                    "type": "text",
                    "text": "Tool was not executed because the run was aborted: Interrupted by user."
                }]
            }),
            is_error: true,
        },
        RpcEvent::ToolExecutionStart {
            tool_call_id: "4-write_xd_3".into(),
            tool_name: "write".into(),
            args: json!({
                "i": "Starting third omp agent",
                "path": "xd://agent_start",
                "content": "{\"agent\":\"omp\",\"prompt\":\"Say hello and tell me the latest git commit hash in one sentence.\"}\n"
            }),
            intent: Some("Starting third omp agent".into()),
        },
        RpcEvent::ToolExecutionEnd {
            tool_call_id: "4-write_xd_3".into(),
            tool_name: "write".into(),
            result: json!({
                "content": [{
                    "type": "text",
                    "text": "Tool was not executed because the run was aborted: Interrupted by user."
                }]
            }),
            is_error: true,
        },
    ];
    apply_rpc_events_via_acp(&mut talk, &mut log, &events);

    let tools: Vec<&chat::Tool> = log
        .items
        .iter()
        .filter_map(|item| match item {
            chat::Item::Tool(t) => Some(t),
            _ => None,
        })
        .collect();
    assert_eq!(tools.len(), 4);
    assert_eq!(tools[0].kind, "read");
    assert_eq!(tools[0].state, chat::ToolState::Done);

    for (tool, expected_intent) in [
        (tools[1], "Starting first omp agent"),
        (tools[2], "Starting second omp agent"),
        (tools[3], "Starting third omp agent"),
    ] {
        assert_eq!(tool.kind, "other");
        assert_eq!(tool.title, "agent_start");
        assert_eq!(tool.args.as_deref(), Some(expected_intent));
        assert_eq!(tool.state, chat::ToolState::Stopped);
    }

    let doing = activity::of_items(&log.items, false);
    assert_eq!(doing.tally.read, 0, "0 files explored: {:?}", doing.tally);
    assert_eq!(doing.tally.edited, 0, "0 files edited: {:?}", doing.tally);
    assert_eq!(doing.tally.failed, 0, "0 failed: {:?}", doing.tally);
}

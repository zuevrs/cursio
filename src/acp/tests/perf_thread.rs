use super::*;

#[test]
fn pre_session_replay_updates_do_not_report_working_to_the_rail_or_window() {
    let mut talk = Talk::new(chatty());
    up_with(&mut talk, json!({"loadSession": true}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    talk.told.clear();
    talk.heard();

    // Stream 50 tool calls before replying to `session/new` (id 2), as a session replay during `Phase::Session` does.
    for turn in 0..50 {
        let tid = format!("t-{turn}");
        in_session(&mut talk, "perf-session", call(&tid, &format!("Read src/mod_{turn}.rs"), "read", "in_progress"));
        in_session(
            &mut talk,
            "perf-session",
            json!({"sessionUpdate": "tool_call_update", "toolCallId": tid, "status": "completed"}),
        );
    }
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "perf-session"}}));

    let told = talk.heard();
    assert!(
        talk.told.iter().all(|told| told.state != Some(AgentState::Working)),
        "pre-session replay tool calls must not emit Out::Told(Working) IPC round-trips: {:?}",
        talk.told
    );
    assert!(
        !told.iter().any(|event| matches!(event, chat::Event::Working { .. } | chat::Event::Started)),
        "pre-session replay tool calls must not emit Event::Working frames: {told:?}"
    );
}

//! The seven commands that omp 18.13.0 has and 18.6.1 had not (they came in 18.6.3 and 18.7.0, by the header of `omp_wire_frames.txt`) and the two frames of a side question, as `RpcCommand` and `RpcEvent` of omp's
//! `pi-coding-agent/src/modes/rpc/rpc-types.ts` word them (copies of that file were kept with the study `research18_tern_omp_surfaces`).
//! Before them the bridge dropped a line of a window that named one of the commands, without a word, and did not read the frames.

use super::*;
use crate::acp::omp_rpc::{OmpRpcBridge, RpcCommand, RpcEvent, RpcStdoutFrame, parse_command, parse_stdout_frame, translate_event_to_acp, translate_event_to_chat};
use crate::acp::wire::Message;

/// The commands that 18.13.0 has and 18.6.1 did not have, each with the line that omp reads for it.
fn added() -> Vec<(RpcCommand, Value)> {
    vec![
        (RpcCommand::Btw { question: "why is it slow?".into(), record_id: None }, json!({"type": "btw", "question": "why is it slow?"})),
        (
            RpcCommand::Btw { question: "and now?".into(), record_id: Some("r-1".into()) },
            json!({"type": "btw", "question": "and now?", "recordId": "r-1"}),
        ),
        (RpcCommand::BtwCancel { record_id: None }, json!({"type": "btw_cancel"})),
        (RpcCommand::BtwCancel { record_id: Some("r-1".into()) }, json!({"type": "btw_cancel", "recordId": "r-1"})),
        (RpcCommand::GetBtwHistory, json!({"type": "get_btw_history"})),
        (RpcCommand::GetLogoutAccounts { provider_id: "anthropic".into() }, json!({"type": "get_logout_accounts", "providerId": "anthropic"})),
        (
            RpcCommand::Logout { provider_id: "anthropic".into(), credential_id: 7 },
            json!({"type": "logout", "providerId": "anthropic", "credentialId": 7}),
        ),
        (RpcCommand::SetSlowMode { enabled: true }, json!({"type": "set_slow_mode", "enabled": true})),
        (RpcCommand::AbortAndRestoreQueue, json!({"type": "abort_and_restore_queue"})),
    ]
}

#[test]
fn the_seven_commands_that_omp_added_have_the_words_that_omp_reads() {
    let mut names: Vec<&str> = added().iter().map(|(command, _)| command.kind_name()).collect();
    names.dedup();
    assert_eq!(
        names,
        ["btw", "btw_cancel", "get_btw_history", "get_logout_accounts", "logout", "set_slow_mode", "abort_and_restore_queue"],
        "all seven of rpc-types.ts, once each in the table"
    );
    for (command, line) in added() {
        assert_eq!(serde_json::to_value(&command).unwrap(), line, "{command:?} is written as omp reads it");
        assert_eq!(command.kind_name(), line["type"], "{command:?} is named as it is typed");
        let framed = command.clone().into_frame("req_9").to_json_line();
        let back = parse_command(&framed).unwrap_or_else(|| panic!("{framed} is read back"));
        assert_eq!((back.id.as_deref(), back.command), (Some("req_9"), command));
    }
}

#[test]
fn a_line_of_a_window_that_names_one_of_them_reaches_omp_with_an_id_and_is_not_dropped() {
    for (command, line) in added() {
        let mut bridge = OmpRpcBridge::new();
        let (to_omp, to_window) = bridge.from_engine(&line.to_string());
        assert_eq!(to_omp.len(), 1, "{line} is passed on: {to_omp:?}");
        assert!(to_window.is_empty(), "and nothing is said to the window of it: {to_window:?}");
        let sent: Value = serde_json::from_str(&to_omp[0]).unwrap();
        assert!(sent["id"].as_str().is_some_and(|id| !id.is_empty()), "an id is given, so that the answer can be told from the rest: {sent}");
        let mut without_id = sent.clone();
        without_id.as_object_mut().unwrap().remove("id");
        assert_eq!(without_id, line, "{command:?} is what omp is given");

        // A window that gives its own id has it kept.
        let mut named = line.clone();
        named["id"] = json!("mine");
        let (to_omp, _) = OmpRpcBridge::new().from_engine(&named.to_string());
        assert_eq!(to_omp.len(), 1);
        assert_eq!(serde_json::from_str::<Value>(&to_omp[0]).unwrap()["id"], "mine");
    }
}

#[test]
fn the_frames_of_a_side_question_are_read_and_told_to_the_window_as_updates_and_never_to_the_thread() {
    let delta_line = r#"{"type":"btw_delta","recordId":"r-1","delta":"Because of the lock."}"#;
    let record = json!({"id": "r-1", "question": "why is it slow?", "answer": "Because of the lock.", "status": "complete"});
    let record_line = format!(r#"{{"type":"btw_record","record":{record}}}"#);
    let event_of = |line: &str| match parse_stdout_frame(line) {
        Some(RpcStdoutFrame::Event(event)) => event,
        other => panic!("{line} is an event of omp, and not {other:?}"),
    };
    let (delta, update) = (event_of(delta_line), event_of(&record_line));
    assert_eq!(delta, RpcEvent::BtwDelta { record_id: "r-1".into(), delta: "Because of the lock.".into() });
    assert_eq!(update, RpcEvent::BtwRecord { record: record.clone() });

    let updates = |messages: Vec<Message>| -> Vec<Value> {
        messages
            .into_iter()
            .map(|message| match message {
                Message::Notice { method, params } => {
                    assert_eq!(method, "session/update");
                    params["update"].clone()
                }
                other => panic!("an update is a notice: {other:?}"),
            })
            .collect()
    };
    let (said_delta, said_record) = (
        json!({"sessionUpdate": "btw_delta", "recordId": "r-1", "delta": "Because of the lock."}),
        json!({"sessionUpdate": "btw_record", "record": record}),
    );
    assert_eq!(updates(translate_event_to_acp("s1", &delta, 1)), std::slice::from_ref(&said_delta));
    assert_eq!(updates(translate_event_to_acp("s1", &update, 1)), std::slice::from_ref(&said_record));
    for event in [&delta, &update] {
        assert!(translate_event_to_chat(event, 1).is_empty(), "a side answer is no word of the agent's and no row of the Thread: {event:?}");
    }

    // The same through the bridge that reads omp's lines: nothing is sent back, and the window is told the one update.
    let mut bridge = OmpRpcBridge::new();
    for (line, said) in [(delta_line, said_delta), (record_line.as_str(), said_record)] {
        let (to_omp, to_window) = bridge.from_rpc(line);
        assert!(to_omp.is_empty(), "{line} asks nothing of omp: {to_omp:?}");
        assert_eq!(updates(to_window), [said]);
    }
}

#[test]
fn the_answers_to_them_are_left_alone_until_a_window_asks_for_them() {
    // The replies of 18.13.0 for the two groups that a window will need first (rpc-types.ts, `RpcResponse`). A sign-out that omp HAS done is not among them any
    // more: since build72_omp_windows_2 (q1) it makes the bridge read the models again, and the next test says so (r110 mend; the failed one stays left alone).
    // MENDED to the new fact (b2395): the replies of `btw` and `get_btw_history` are read now, for the window has a panel of side questions that sends them; what they make is
    // pinned in `omp_btw.rs`. The reply of `btw_cancel` says only that a stop was taken, which the panel does not need, and stays left alone.
    let replies = [
        r#"{"id":"rpc_2","type":"response","command":"btw_cancel","success":true,"data":{"cancelled":true}}"#,
        r#"{"id":"rpc_4","type":"response","command":"get_logout_accounts","success":true,"data":{"accounts":[{"credentialId":7,"label":"me@example.com"}]}}"#,
        r#"{"id":"rpc_6","type":"response","command":"logout","success":false,"error":"no such credential","code":"not_found"}"#,
    ];
    for reply in replies {
        let (to_omp, to_window) = OmpRpcBridge::new().from_rpc(reply);
        assert!(to_omp.is_empty() && to_window.is_empty(), "{reply} is read, and nothing is made of it yet: {to_omp:?} {to_window:?}");
    }
}

#[test]
fn a_sign_out_that_omp_has_done_makes_the_bridge_read_the_models_again() {
    // Which providers have models to offer changes with a sign-in or a sign-out (build72_omp_windows_2, q1), so the list that the window was told is asked for
    // again; nothing goes to the window until that answer comes. The one with `success: false` changed nothing and asks nothing (the test above).
    let signed_out = r#"{"id":"rpc_5","type":"response","command":"logout","success":true,"data":{"remainingSource":"env"}}"#;
    let (to_omp, to_window) = OmpRpcBridge::new().from_rpc(signed_out);
    assert_eq!(to_omp, [r#"{"id":"rpc_1","type":"get_available_models"}"#], "a sign-out asks omp for the models again");
    assert!(to_window.is_empty(), "and tells the window nothing yet: {to_window:?}");
}

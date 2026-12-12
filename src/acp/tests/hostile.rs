//! An agent that speaks badly (the audit `night_wire_hostile_agent`): what the engine does when a message comes out of its order, in
//! the wrong shape, in the wrong bytes, in a flood, not at all, or asks for what this does not give. Each test is a row or a few cells
//! of the matrix of the report; a stand-in agent is a list of messages, never a real one.
//!
//! What every test holds to: no panic, the turn that is at work can still be ended (by the agent, or by Stop), a new prompt can be
//! sent after it, and a request of the agent is answered once, never twice and never not at all (it waits for its answer).

use super::*;
use crate::acp::cli::{MOST_MESSAGE, each_line, event_of};
use crate::acp::omp_rpc::{MAX_RPC_LINE_BYTES, OmpRpcBridge, parse_stdout_frame};
use crate::acp::wire::Message;

/// A Thread whose first turn (the request with the id 3) is at work.
pub(super) fn at_work() -> Talk {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt");
    talk.heard();
    talk
}

pub(super) fn ends_turn(talk: &mut Talk, id: u64) {
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
}

/// What a window keeps of what it was told since it last looked.
pub(super) fn thread_of(talk: &mut Talk, log: &mut chat::ChatLog) {
    for event in talk.heard() {
        log.apply(event);
    }
}

pub(super) fn dones(told: &[chat::Event]) -> usize {
    told.iter().filter(|event| matches!(event, chat::Event::Done { .. })).count()
}

/// How many times the agent was given an answer to its request `id`.
pub(super) fn answers_to(talk: &Talk, id: &Value) -> usize {
    talk.sent.iter().filter(|sent| sent.get("method").is_none() && sent["id"] == *id).count()
}

pub(super) fn tools_of(log: &chat::ChatLog, id: &str) -> Vec<chat::ToolState> {
    log.items
        .iter()
        .filter_map(|item| match item {
            chat::Item::Tool(tool) if tool.id == id => Some(tool.state),
            _ => None,
        })
        .collect()
}

fn update_line(update: Value) -> String {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": update}}).to_string()
}

/// What the process layer makes of the bytes that an agent writes to its standard output: each line, as the engine is given it.
fn from_the_pipe(talk: &mut Talk, bytes: &[u8], most: usize) {
    each_line(bytes, most, |line, long| {
        talk.ev(event_of(line, long));
        true
    });
}

/// One line of the agent, as the process layer takes it: a message where it is one, and talk where it is not (`Talk::hears` expects a message).
fn says_line(talk: &mut Talk, value: Value) {
    talk.ev(event_of(value.to_string(), false));
}

// ---- out of order

#[test]
fn a_tool_that_begins_after_the_turn_ended_does_not_leave_the_thread_or_the_rail_working() {
    let mut talk = at_work();
    let mut log = chat::ChatLog::default();
    ends_turn(&mut talk, 3);
    thread_of(&mut talk, &mut log);
    assert!(log.working.is_none());
    let told_before = talk.told.len();
    // The turn is over and the agent goes on: words, a tool that begins, and one whose end is told with no beginning.
    talk.update(said("words after the end"));
    talk.update(call("late", "Late", "other", "in_progress"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "later", "title": "Later", "status": "completed"}));
    thread_of(&mut talk, &mut log);
    // What it did is not hidden ...
    assert_eq!(tools_of(&log, "late").len(), 1);
    assert_eq!(tools_of(&log, "later"), [chat::ToolState::Done]);
    // ... but nothing is at work that Stop could stop: no turn is open, and Stop sends nothing.
    assert!(log.working.is_none(), "the Thread would show Working, and its Stop does nothing");
    assert!(talk.told[told_before..].iter().all(|told| told.state != Some(AgentState::Working)), "{:?}", &talk.told[told_before..]);
    talk.says(chat::Input::Cancel);
    assert_eq!(cancels(&talk), 0);
    // A prompt after it goes as any prompt does.
    talk.says(chat::Input::Say { text: "next".into(), files: vec![] });
    assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt");
}

#[test]
fn a_tool_that_begins_between_turns_is_still_work_while_omps_goal_goes_on_and_is_none_when_it_is_done() {
    let mut talk = at_work();
    let mut log = chat::ChatLog::default();
    ends_turn(&mut talk, 3);
    thread_of(&mut talk, &mut log);
    assert!(log.working.is_none());
    // The goal is what omp goes on with when no turn is open: what it begins then is work, as it was before the mend.
    talk.update(json!({"sessionUpdate": "goal_updated", "goal": {"id": "g1", "objective": "ship it", "status": "active"}}));
    talk.update(call("g-tool", "Working on the goal", "other", "in_progress"));
    thread_of(&mut talk, &mut log);
    assert!(log.working.is_some(), "a goal that goes on is work");
    assert_eq!(talk.told.last().and_then(|told| told.activity.as_deref()), Some("Working on the goal"), "the rail is told what it begins");
    // A goal that is paused, or done, is none.
    for status in ["paused", "completed"] {
        let mut talk = at_work();
        let mut log = chat::ChatLog::default();
        ends_turn(&mut talk, 3);
        talk.update(json!({"sessionUpdate": "goal_updated", "goal": {"id": "g1", "objective": "ship it", "status": status}}));
        let told_before = talk.told.len();
        talk.update(call("g-tool", "After the goal", "other", "in_progress"));
        thread_of(&mut talk, &mut log);
        assert!(log.working.is_none(), "{status}");
        assert!(talk.told[told_before..].iter().all(|told| told.state != Some(AgentState::Working)), "{status}: {:?}", &talk.told[told_before..]);
    }
}

#[test]
fn a_compaction_that_the_agent_does_between_turns_does_not_leave_the_thread_working() {
    let mut talk = at_work();
    let mut log = chat::ChatLog::default();
    ends_turn(&mut talk, 3);
    thread_of(&mut talk, &mut log);
    let told_before = talk.told.len();
    // omp compacts a full context by itself, and may do it after it ended the turn: what it says of that is shown, and is no turn.
    talk.update(json!({"sessionUpdate": "compaction_update", "status": "in_progress", "reason": "threshold"}));
    talk.update(json!({"sessionUpdate": "compaction_update", "status": "completed", "tokensBefore": 150_000, "tokensAfter": 20_000}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, .. } if text.starts_with("compacted"))), "{told:?}");
    for event in told {
        log.apply(event);
    }
    assert!(log.working.is_none(), "the Thread would show Working, and its Stop does nothing");
    assert!(talk.told[told_before..].iter().all(|told| told.state != Some(AgentState::Working)), "{:?}", &talk.told[told_before..]);
    talk.says(chat::Input::Cancel);
    assert_eq!(cancels(&talk), 0);
}

#[test]
fn a_permission_that_comes_when_no_turn_is_open_is_asked_and_answered_once_and_the_thread_is_not_made_to_work() {
    let mut talk = at_work();
    let mut log = chat::ChatLog::default();
    ends_turn(&mut talk, 3);
    thread_of(&mut talk, &mut log);
    talk.hears(permission_request(81, "late", &ALLOW_OR_NOT));
    let told = talk.heard();
    let (ask, ..) = ask_of(&told);
    for event in told {
        log.apply(event);
    }
    assert!(log.asked().is_some(), "it is asked of the person, whatever the turn");
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    thread_of(&mut talk, &mut log);
    assert_eq!(answers_to(&talk, &json!(81)), 1);
    assert!(log.asked().is_none());
    assert!(log.working.is_none(), "no turn is open: nothing for Stop to stop");
    // Mended (build21, `b150`; it pinned Working before: told as for an ask in a turn, and no end of a turn came to take it away): no turn
    // is open, so once the ask is answered the rail goes back to Done. An ask inside a turn is not this: `hostile_bounds` pins that the
    // rail stays Working there until the turn ends.
    assert_eq!(talk.told.last().and_then(|told| told.state), Some(AgentState::Done));
    talk.says(chat::Input::Say { text: "next".into(), files: vec![] });
    assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt");
}

#[test]
fn a_tool_result_that_comes_before_its_call_is_one_row_that_stays_done() {
    let mut talk = at_work();
    let mut log = chat::ChatLog::default();
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t9", "title": "Read a", "status": "completed",
        "content": [{"type": "content", "content": {"type": "text", "text": "one line"}}]}));
    talk.update(call("t9", "Read a", "read", "in_progress"));
    talk.update(call("t9", "Read a", "read", "pending"));
    thread_of(&mut talk, &mut log);
    assert_eq!(tools_of(&log, "t9"), [chat::ToolState::Done], "the call that is told after its end does not begin it again");
    ends_turn(&mut talk, 3);
    thread_of(&mut talk, &mut log);
    assert!(log.working.is_none());
}

#[test]
fn a_second_answer_to_one_prompt_and_an_old_answer_to_a_new_one_end_nothing() {
    let mut talk = at_work();
    ends_turn(&mut talk, 3);
    assert_eq!(dones(&talk.heard()), 1);
    ends_turn(&mut talk, 3);
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "error": {"code": -32603, "message": "again"}}));
    assert_eq!(talk.heard(), []);
    assert_eq!(prompts_sent(&talk), ["go"]);
    // The turn that follows is not ended by the answer of the one before it.
    talk.says(chat::Input::Say { text: "again".into(), files: vec![] });
    assert_eq!(last_id(&talk), 4);
    talk.heard();
    ends_turn(&mut talk, 3);
    assert_eq!(dones(&talk.heard()), 0);
    ends_turn(&mut talk, 4);
    assert_eq!(dones(&talk.heard()), 1);
    assert_eq!(talk.exit, None);
}

#[test]
fn an_ask_that_is_answered_twice_is_answered_to_the_agent_once() {
    let mut talk = at_work();
    talk.hears(permission_request(80, "t1", &ALLOW_OR_NOT));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    talk.says(chat::Input::Answer { ask, choice: Some(2) });
    talk.says(chat::Input::Answer { ask, choice: None });
    assert_eq!(answers_to(&talk, &json!(80)), 1);
    ends_turn(&mut talk, 3);
    assert_eq!(answers_to(&talk, &json!(80)), 1, "the end of the turn does not answer it again");
}

#[test]
fn a_stop_for_a_turn_that_is_gone_sends_nothing_and_does_not_leave() {
    let mut talk = at_work();
    ends_turn(&mut talk, 3);
    for _ in 0..3 {
        talk.says(chat::Input::Cancel);
    }
    assert_eq!(cancels(&talk), 0);
    assert_eq!(talk.exit, None);
    // Stop is pressed, the agent ends the turn as cancelled, and Stop is pressed again, late: that is no second Stop of one turn.
    talk.says(chat::Input::Say { text: "more".into(), files: vec![] });
    talk.says(chat::Input::Cancel);
    assert_eq!(cancels(&talk), 1);
    talk.hears(json!({"jsonrpc": "2.0", "id": 4, "result": {"stopReason": "cancelled"}}));
    talk.says(chat::Input::Cancel);
    talk.says(chat::Input::Cancel);
    assert_eq!(cancels(&talk), 1);
    assert_eq!(talk.exit, None);
}

#[test]
fn a_session_that_the_agent_never_gives_is_given_up_on_in_words_whichever_way_it_was_asked_for() {
    for (capabilities, method) in
        [(json!({}), "session/new"), (json!({"loadSession": true}), "session/load"), (json!({"sessionCapabilities": {"resume": {}}}), "session/resume")]
    {
        let resume = (method != "session/new").then(|| "sess-9".to_string());
        let mut talk = Talk::new(Options { resume, ..chatty() });
        up_with(&mut talk, capabilities);
        assert_eq!(talk.sent[1]["method"], method);
        talk.later(Duration::from_secs(60));
        talk.ev(Ev::Tick);
        assert!(!talk.heard().iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. })), "{method}: not yet");
        talk.later(Duration::from_secs(70));
        talk.ev(Ev::Tick);
        let told = talk.heard();
        assert!(
            told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text.contains("said nothing for"))),
            "{method}: {told:?}"
        );
        assert_eq!(told.iter().rev().find(|event| **event != chat::Event::Beat), Some(&chat::Event::Over), "{method}");
    }
}

#[test]
fn an_answer_that_nobody_asked_for_is_left_out_whatever_its_id_is() {
    let mut talk = at_work();
    let sent = talk.sent.len();
    let ids = [
        json!(1),
        json!(2),
        json!(9999),
        json!(0),
        json!(u64::MAX),
        json!(-3),
        json!(2.5),
        json!(3.0),
        // Mended to the NEW fact (a121db70df): the text of the number of a request that was sent, `"3"` for 3, is the answer to that request now, so a stray text is one that is not a number as it is
        // written (`"03"`) or a number that nobody sent (`"9999"`).
        json!("03"),
        json!("9999"),
        json!("x"),
        json!(null),
        json!(true),
        json!([3]),
        json!({"id": 3}),
    ];
    for id in ids {
        for body in [
            json!({"result": {"stopReason": "end_turn"}}),
            json!({"result": null}),
            json!({"result": {"turnId": "t-stray"}}),
            json!({"error": {"code": -1, "message": "no"}}),
            json!({"error": 7}),
        ] {
            let mut message = json!({"jsonrpc": "2.0", "id": id.clone()});
            message.as_object_mut().unwrap().extend(body.as_object().unwrap().clone());
            talk.hears(message);
        }
    }
    assert_eq!(talk.sent.len(), sent, "nothing is said back to an answer");
    assert_eq!(dones(&talk.heard()), 0, "none of them ends the turn that is at work");
    assert_eq!(talk.exit, None);
    ends_turn(&mut talk, 3);
    assert_eq!(dones(&talk.heard()), 1);
}

// ---- the wrong shape

/// Notices of every kind with what is in them of another kind than it should be.
fn badly_shaped_notices() -> Vec<(&'static str, Value)> {
    let update = |update: Value| json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": update}});
    vec![
        ("params null", json!({"jsonrpc": "2.0", "method": "session/update", "params": null})),
        ("no params", json!({"jsonrpc": "2.0", "method": "session/update"})),
        ("params an array", json!({"jsonrpc": "2.0", "method": "session/update", "params": [1, 2]})),
        ("update null", update(Value::Null)),
        ("update a string", update(json!("x"))),
        ("update a number", update(json!(7))),
        ("kind a number", update(json!({"sessionUpdate": 7}))),
        ("kind null", update(json!({"sessionUpdate": null}))),
        ("kind unknown", update(json!({"sessionUpdate": "banana", "x": 1}))),
        ("chunk with no content", update(json!({"sessionUpdate": "agent_message_chunk"}))),
        ("chunk content a string", update(json!({"sessionUpdate": "agent_message_chunk", "content": "text"}))),
        ("chunk text a number", update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": 7}}))),
        ("chunk content an array", update(json!({"sessionUpdate": "agent_message_chunk", "content": [1, 2]}))),
        ("thought text null", update(json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": null}}))),
        ("user chunk of numbers", update(json!({"sessionUpdate": "user_message_chunk", "messageId": 7, "content": 7}))),
        ("tool of numbers", update(json!({"sessionUpdate": "tool_call", "toolCallId": 7, "title": 8, "kind": 9, "status": 10}))),
        ("tool with no id", update(json!({"sessionUpdate": "tool_call", "title": "x"}))),
        ("tool of unknown words", update(json!({"sessionUpdate": "tool_call", "toolCallId": "bad1", "title": "x", "status": "banana", "kind": "banana"}))),
        (
            "tool content a string",
            update(json!({"sessionUpdate": "tool_call", "toolCallId": "bad2", "title": "x", "content": "text", "rawInput": "x", "rawOutput": 7, "locations": 7})),
        ),
        (
            "tool content of holes",
            update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "bad2", "status": "completed",
                "content": [null, 7, "a", {"type": "diff"}, {"type": "diff", "path": 7, "newText": null}, {"type": "content", "content": null}]})),
        ),
        ("tool id an array", update(json!({"sessionUpdate": "tool_call_update", "toolCallId": [1], "status": {"x": 1}}))),
        ("plan entries a string", update(json!({"sessionUpdate": "plan", "entries": "x"}))),
        (
            "plan entries of holes",
            update(json!({"sessionUpdate": "plan", "entries": [null, 7, {"content": 7, "status": "banana", "priority": null}, {}]})),
        ),
        ("usage of strings", update(json!({"sessionUpdate": "usage_update", "used": "7", "size": -1, "cost": {"amount": "x", "currency": 7}}))),
        ("usage that does not fit", update(json!({"sessionUpdate": "usage_update", "used": u64::MAX, "size": 0}))),
        ("options a string", update(json!({"sessionUpdate": "config_option_update", "configOptions": "x"}))),
        (
            "options of holes",
            update(json!({"sessionUpdate": "config_option_update", "configOptions": [null, 7, {"id": 7, "options": "x"},
                {"id": "a", "type": "select", "options": [null, {"group": 7, "options": 9}], "currentValue": []}]})),
        ),
        ("commands an object", update(json!({"sessionUpdate": "available_commands_update", "availableCommands": {}}))),
        (
            "commands of holes",
            update(json!({"sessionUpdate": "available_commands_update", "availableCommands": [null, 7, {"name": 7}, {"name": "ok", "input": 7}]})),
        ),
        ("mode a number", update(json!({"sessionUpdate": "current_mode_update", "currentModeId": 7}))),
        ("title a number", update(json!({"sessionUpdate": "session_info_update", "title": 7, "updatedAt": []}))),
        ("subagent of numbers", update(json!({"sessionUpdate": "subagent_spawned", "subagentId": 7, "title": [1]}))),
        ("subagent state of numbers", update(json!({"sessionUpdate": "subagent_state_update", "subagentId": [], "status": 7, "summary": 7}))),
        ("queue of strings", update(json!({"sessionUpdate": "queue_update", "steering": "x", "followUp": [1, null]}))),
        ("goal a string", update(json!({"sessionUpdate": "goal_updated", "goal": "x"}))),
        ("notice of numbers", update(json!({"sessionUpdate": "notice", "message": 7, "level": []}))),
        ("compaction of strings", update(json!({"sessionUpdate": "compaction_update", "status": "completed", "tokensBefore": "x", "tokensAfter": -1}))),
        ("open url a number", update(json!({"sessionUpdate": "open_url", "url": 7}))),
        ("session an array", json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": [7], "update": {"sessionUpdate": "tool_call", "toolCallId": "x"}}})),
        ("a method that is a number", json!({"jsonrpc": "2.0", "method": 7, "params": {}})),
        ("a method that is not known", json!({"jsonrpc": "2.0", "method": "unheard/of", "params": {"x": [1, 2, 3]}})),
        ("no method and no id", json!({"jsonrpc": "2.0", "params": {}})),
        ("a bare array", json!([1, 2, 3])),
        ("a bare string", json!("session/update")),
    ]
}

/// Requests of every kind that wait for an answer, with what is in them of another kind than it should be: the method, and the params.
fn badly_shaped_requests() -> Vec<(&'static str, Value)> {
    vec![
        ("session/request_permission", Value::Null),
        ("session/request_permission", json!([])),
        ("session/request_permission", json!({"sessionId": "s1"})),
        ("session/request_permission", json!({"options": "x", "toolCall": 7})),
        ("session/request_permission", json!({"options": []})),
        ("session/request_permission", json!({"options": [null, 7, {}], "toolCall": {"toolCallId": 7}})),
        ("session/request_permission", json!({"options": [{"optionId": 7, "name": null, "kind": "banana"}], "toolCall": null})),
        ("session/request_permission", json!({"options": [{"optionId": "a", "name": "Allow", "kind": "allow_once"}], "toolCall": {"toolCallId": "x", "title": 7, "content": "x"}})),
        ("elicitation/create", Value::Null),
        ("elicitation/create", json!({"mode": "form"})),
        ("elicitation/create", json!({"mode": "form", "message": 7, "requestedSchema": "x"})),
        ("elicitation/create", json!({"mode": "form", "requestedSchema": {"properties": null}})),
        ("elicitation/create", json!({"mode": "form", "requestedSchema": {"type": "object", "properties": {"a": 7, "b": {"type": 7}, "c": {"type": "string", "enum": 7}}}})),
        ("elicitation/create", json!({"mode": "url", "url": 7})),
        ("elicitation/create", json!({"mode": "banana"})),
        ("cursor/ask_question", Value::Null),
        ("cursor/ask_question", json!({"questions": "x"})),
        ("cursor/ask_question", json!({"questions": []})),
        ("cursor/ask_question", json!({"questions": [null, 7, {"id": 7, "options": "x"}]})),
        ("cursor/ask_question", json!({"toolCallId": 7, "questions": [{"id": "a", "prompt": 7, "options": [null, {"id": 7, "label": []}]}]})),
        ("cursor/create_plan", Value::Null),
        ("cursor/create_plan", json!({"plan": 7, "name": [], "overview": {}})),
        ("cursor/update_todos", Value::Null),
        ("cursor/update_todos", json!({"todos": "x", "merge": "yes"})),
        ("cursor/task", Value::Null),
        ("cursor/task", json!({"description": 7, "durationMs": "x"})),
        ("cursor/generate_image", Value::Null),
        ("cursor/generate_image", json!({"filePath": 7})),
        ("no/such", Value::Null),
        ("no/such", json!([1, 2])),
    ]
}

#[test]
fn a_notice_of_the_wrong_shape_is_left_out_and_the_turn_goes_on_to_its_end() {
    let mut talk = at_work();
    let sent = talk.sent.len();
    for (what, message) in badly_shaped_notices() {
        says_line(&mut talk, message);
        assert_eq!(talk.exit, None, "{what}");
    }
    assert_eq!(talk.sent.len(), sent, "a notice is not answered: {:?}", talk.sent_methods());
    ends_turn(&mut talk, 3);
    assert_eq!(dones(&talk.heard()), 1);
    // And the next prompt goes.
    talk.says(chat::Input::Say { text: "next".into(), files: vec![] });
    assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt");
}

#[test]
fn a_request_of_the_wrong_shape_is_answered_once_whatever_it_asks_and_whatever_its_id_is() {
    for ids_are_words in [false, true] {
        let mut talk = at_work();
        let mut ids = Vec::new();
        for (at, (method, params)) in badly_shaped_requests().into_iter().enumerate() {
            let id = if ids_are_words { json!(format!("req-{at}")) } else { json!(1000 + at as u64) };
            says_line(&mut talk, json!({"jsonrpc": "2.0", "id": id.clone(), "method": method, "params": params.clone()}));
            assert_eq!(talk.exit, None, "{method} {params}");
            ids.push((id, method, params));
        }
        // What was asked of the person is asked of one at a time; the others wait. The end of the turn answers what waits.
        ends_turn(&mut talk, 3);
        for (id, method, params) in ids {
            assert_eq!(answers_to(&talk, &id), 1, "{method} {params} (id {id})");
        }
        assert_eq!(talk.exit, None);
        assert!(talk.asks_is_empty());
    }
}

#[test]
fn a_request_of_the_wrong_shape_is_answered_at_once_where_nobody_is_to_ask() {
    // Where nobody is to ask, the engine decides for itself, and does it at once: the agent is not left waiting for a person.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(false) });
    talk.up();
    for (at, (method, params)) in badly_shaped_requests().into_iter().enumerate() {
        let id = json!(1000 + at as u64);
        says_line(&mut talk, json!({"jsonrpc": "2.0", "id": id.clone(), "method": method, "params": params.clone()}));
        assert_eq!(answers_to(&talk, &id), 1, "{method} {params}");
    }
}

#[test]
fn an_answer_of_the_wrong_shape_to_a_prompt_still_ends_the_turn() {
    let results = [
        json!({"result": null}),
        json!({"result": []}),
        json!({"result": "end_turn"}),
        json!({"result": 7}),
        json!({"result": {"stopReason": 7}}),
        json!({"result": {"stopReason": null}}),
        json!({"result": {"stopReason": "banana"}}),
        json!({"result": {"stopReason": "end_turn", "usage": "x"}}),
        json!({"result": {"usage": {"inputTokens": "x", "outputTokens": [], "totalTokens": -1}}}),
        json!({"result": {"_meta": {"usage": 7}}}),
        json!({"error": 7}),
        json!({"error": null}),
        json!({"error": {"code": "x", "message": 7, "data": [1]}}),
        json!({"error": {"code": -32000}}),
        json!({"error": {"message": "x".repeat(100_000)}}),
    ];
    for body in results {
        let mut talk = at_work();
        let mut message = json!({"jsonrpc": "2.0", "id": 3});
        message.as_object_mut().unwrap().extend(body.as_object().unwrap().clone());
        talk.hears(message);
        let told = talk.heard();
        assert_eq!(dones(&told), 1, "{body:.200}: {told:?}");
        assert_eq!(talk.exit, None);
        talk.says(chat::Input::Say { text: "next".into(), files: vec![] });
        assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt", "{body:.200}");
    }
}

#[test]
fn an_answer_of_the_wrong_shape_to_a_change_of_a_setting_leaves_the_session_going() {
    let bodies = [
        json!({"result": null}),
        json!({"result": []}),
        json!({"result": "ok"}),
        json!({"result": {"configOptions": "x"}}),
        json!({"result": {"configOptions": [null, 7, {"id": 7, "options": "x"}]}}),
        json!({"result": {"configOptions": []}}),
        json!({"error": 7}),
        json!({"error": {"code": "x", "message": 7}}),
    ];
    for body in bodies {
        let mut talk = Talk::new(chatty());
        talk.up_saying(omps_options());
        talk.heard();
        talk.says(chat::Input::Set { id: "model".into(), value: "m2".into() });
        let call = talk.sent.last().unwrap()["id"].clone();
        let mut message = json!({"jsonrpc": "2.0", "id": call.clone()});
        message.as_object_mut().unwrap().extend(body.as_object().unwrap().clone());
        talk.hears(message);
        talk.heard();
        assert_eq!(talk.exit, None, "{body}");
        // The same answer again, and one to a change that was never asked, are nothing.
        let sent = talk.sent.len();
        talk.hears(json!({"jsonrpc": "2.0", "id": call, "result": {}}));
        talk.hears(json!({"jsonrpc": "2.0", "id": 4242, "result": {"configOptions": []}}));
        assert_eq!(talk.sent.len(), sent, "{body}");
        talk.says(chat::Input::Say { text: "next".into(), files: vec![] });
        assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt", "{body}");
    }
}

#[test]
fn a_change_of_a_setting_that_the_agent_never_answers_is_taken_back_and_the_thread_goes_on() {
    let mut talk = Talk::new(chatty());
    talk.up_saying(omps_options());
    talk.heard();
    talk.says(chat::Input::Set { id: "model".into(), value: "m2".into() });
    assert_eq!(settings_told(&talk.heard())[1].current, "m2");
    talk.later(Duration::from_secs(3600));
    talk.ev(Ev::Tick);
    // Mended (build21, `b152`; it pinned the setting as it was asked, with nothing said, until the owner answered `For him`, 5): the change is
    // taken back when no answer has come in `CHANGE_WITHIN`, by the road a refused one goes: the chip is what it was and the Thread says so,
    // with the reason `no answer`. It is not the end of the Thread.
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text == "model did not change to m2: no answer")),
        "{told:?}"
    );
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Over)), "{told:?}");
    assert_eq!(settings_told(&told)[1].current, "m1");
    talk.says(chat::Input::Resend);
    assert_eq!(settings_told(&talk.heard())[1].current, "m1");
    assert_eq!(talk.exit, None);
    talk.says(chat::Input::Say { text: "next".into(), files: vec![] });
    assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt");
}

#[test]
fn an_answer_of_the_wrong_shape_to_initialize_and_to_the_session_is_the_end_in_words() {
    let said = |talk: &Talk| talk.plain();
    for result in [json!(null), json!([]), json!("1"), json!({}), json!({"protocolVersion": "1"}), json!({"protocolVersion": 1.0}), json!({"protocolVersion": -1})] {
        let mut talk = Talk::new(options(false));
        talk.ev(Ev::Start);
        talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": result}));
        assert_eq!(talk.exit, Some(1), "{result}");
        // fix125: the failure names the Agent Client Protocol, which a person looks up by its name; `the protocol` alone is the code's word.
        assert!(said(&talk).contains("the Agent Client Protocol"), "{result}: {}", said(&talk));
    }
    // A session that has no id, or one that is not a word.
    for result in [json!(null), json!([]), json!({}), json!({"sessionId": 7}), json!({"sessionId": ["a"]})] {
        let mut talk = Talk::new(options(false));
        talk.ev(Ev::Start);
        talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1}}));
        talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": result}));
        assert_eq!(talk.exit, Some(1), "{result}");
        assert!(said(&talk).contains("session"), "{result}: {}", said(&talk));
    }
}

// ---- the wrong bytes

#[test]
fn bad_bytes_between_good_lines_cost_the_bad_lines_only() {
    let mut talk = at_work();
    let mut log = chat::ChatLog::default();
    let mut bytes: Vec<u8> = Vec::new();
    let line = |text: &str| update_line(said(text));
    bytes.extend(format!("{}\n", line("one ")).as_bytes());
    // Empty lines, and a line of blanks.
    bytes.extend(b"\n\n   \n");
    // NUL bytes where a crash left a hole.
    bytes.extend(b"\0\0\0\0\n");
    // A line that ends with CR LF.
    bytes.extend(format!("{}\r\n", line("two ")).as_bytes());
    // Two messages in one line: neither is a message.
    bytes.extend(format!("{}{}\n", line("lost "), line("lost ")).as_bytes());
    // What is not UTF-8 and is no JSON.
    bytes.extend(b"\xff\xfe\xfd this is not JSON at all\n");
    // What is not UTF-8 inside a string that is whole: it is a message, and the bytes that are not text are a replacement character.
    let mut broken = line("fiXve ").into_bytes();
    let at = broken.iter().position(|byte| *byte == b'X').unwrap();
    broken[at] = 0xff;
    bytes.extend(&broken);
    bytes.push(b'\n');
    // A raw control character inside a string is not JSON.
    bytes.extend(line("lost with\u{1}control").replace("\\u0001", "\u{1}").as_bytes());
    bytes.push(b'\n');
    // A line of 3 MB that is not a message, with the bound at 1 MiB.
    bytes.extend(vec![b'x'; 3 << 20]);
    bytes.push(b'\n');
    // The last message, and the agent ends before it ends the line.
    bytes.extend(line("six").as_bytes());
    from_the_pipe(&mut talk, &bytes, 1 << 20);
    thread_of(&mut talk, &mut log);
    let said_text: String = log.items.iter().filter_map(|item| match item { chat::Item::Said(text) => Some(text.as_str()), _ => None }).collect();
    assert_eq!(said_text, "one two fi\u{fffd}ve six");
    assert_eq!(talk.exit, None);
    ends_turn(&mut talk, 3);
    assert_eq!(dones(&talk.heard()), 1);
}

#[test]
fn a_line_that_never_ends_is_cut_to_a_bound_and_what_follows_it_is_still_heard() {
    let mut talk = at_work();
    let mut events = 0;
    let mut longest = 0;
    let mut bytes = vec![b'{'; 5 << 20];
    bytes.push(b'\n');
    bytes.extend(format!("{}\n", update_line(said("after"))).as_bytes());
    each_line(&bytes[..], 64 << 10, |line, long| {
        let ev = event_of(line, long);
        if let Ev::Noise(words) = &ev {
            longest = longest.max(words.len());
        }
        events += 1;
        talk.ev(ev);
        true
    });
    assert_eq!(events, 2);
    assert!(longest < 400, "the words that are kept of a line that is too long are a few: {longest}");
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text == "after")));
}

#[test]
fn a_message_of_ten_megabytes_is_heard_and_told_in_pieces_a_window_takes() {
    let mut talk = at_work();
    let big = "x".repeat(10 << 20);
    let mut bytes = update_line(said(&big)).into_bytes();
    bytes.push(b'\n');
    from_the_pipe(&mut talk, &bytes, MOST_MESSAGE);
    let told = talk.heard();
    let mut total = 0;
    for event in &told {
        if let chat::Event::Said { text, .. } = event {
            assert!(text.len() <= MOST_PIECE, "a piece of {} bytes", text.len());
            total += text.len();
        }
    }
    assert!(total > 0, "{} events", told.len());
    assert_eq!(total, big.len(), "all of it reaches the window, piece by piece");
    ends_turn(&mut talk, 3);
    assert_eq!(dones(&talk.heard()), 1);
}

// ---- a flood

#[test]
fn a_flood_of_words_in_the_hundred_thousand_is_told_to_a_late_window_within_what_is_kept() {
    let mut talk = at_work();
    let one = parse(&update_line(said("x"))).expect("a message");
    for _ in 0..100_000 {
        talk.ev(Ev::Agent(one.clone()));
    }
    ends_turn(&mut talk, 3);
    talk.heard();
    talk.says(chat::Input::Resend);
    let told = talk.heard();
    assert!(told.len() <= MOST_KEPT_EVENTS + 100, "{} events for a window that comes late", told.len());
    let weight: usize = told.iter().map(Telling::weight).sum();
    assert!(weight <= MOST_KEPT + (1 << 20), "{weight} bytes for a window that comes late");
}

#[test]
fn a_flood_of_tools_is_cut_at_the_bound_of_a_turn_and_the_turn_still_ends() {
    let mut talk = at_work();
    let mut log = chat::ChatLog::default();
    for n in 0..20_000 {
        talk.update(call(&format!("t{n}"), "Read", "read", "in_progress"));
    }
    thread_of(&mut talk, &mut log);
    let tools = log.items.iter().filter(|item| matches!(item, chat::Item::Tool(_))).count();
    assert!(tools <= MOST_TOOLS, "{tools} rows of tools");
    ends_turn(&mut talk, 3);
    thread_of(&mut talk, &mut log);
    assert!(log.working.is_none());
}

#[test]
fn the_same_tool_told_ten_thousand_times_is_one_row() {
    let mut talk = at_work();
    let mut log = chat::ChatLog::default();
    for n in 0..10_000 {
        talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "same", "title": "Run", "kind": "execute", "status": "in_progress",
            "content": [{"type": "content", "content": {"type": "text", "text": format!("line {n}")}}]}));
    }
    thread_of(&mut talk, &mut log);
    assert_eq!(tools_of(&log, "same").len(), 1);
    assert!(log.items.len() < 20, "{} rows", log.items.len());
}

#[test]
fn a_plan_that_is_written_again_ten_thousand_times_is_one_plan_in_the_window_and_a_bounded_one_for_a_late_window() {
    let mut talk = at_work();
    let mut log = chat::ChatLog::default();
    for n in 0..10_000 {
        let entries: Vec<Value> = (0..30).map(|step| json!({"content": format!("step {step} of round {n}"), "status": "pending", "priority": "medium"})).collect();
        talk.update(json!({"sessionUpdate": "plan", "entries": entries}));
        if n % 1000 == 0 {
            thread_of(&mut talk, &mut log);
        }
    }
    thread_of(&mut talk, &mut log);
    assert_eq!(log.items.iter().filter(|item| matches!(item, chat::Item::Plan(_))).count(), 1);
    ends_turn(&mut talk, 3);
    talk.heard();
    talk.says(chat::Input::Resend);
    let weight: usize = talk.heard().iter().map(Telling::weight).sum();
    assert!(weight <= MOST_KEPT + (1 << 20), "{weight} bytes for a window that comes late");
}

#[test]
fn a_flood_of_notices_is_told_in_order_up_to_the_bound_and_then_in_one_line_and_does_not_hold_up_the_end_of_the_turn() {
    let mut talk = at_work();
    let mut log = chat::ChatLog::default();
    for n in 0..20_000 {
        talk.update(json!({"sessionUpdate": "notice", "message": format!("notice {n}"), "level": "warning"}));
        if n % 1000 == 0 {
            thread_of(&mut talk, &mut log);
        }
    }
    thread_of(&mut talk, &mut log);
    // Mended (build21, `b149`; it pinned that no bound was put on them, until the owner answered `For him`, 1): the first `MOST_NOTES` notices of
    // a turn are rows of the Thread, in order, and then one line says that the rest are left out, as one does for the tools (`MOST_TOOLS`). The
    // turn still ends, and a prompt after it goes.
    let notes: Vec<&str> = log
        .items
        .iter()
        .filter_map(|item| match item {
            chat::Item::Note { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(notes.len(), MOST_NOTES + 1, "{} rows for 20,000 notices", notes.len());
    assert_eq!(
        (notes.first().copied(), notes.get(MOST_NOTES - 1).copied(), notes.last().copied()),
        (Some("notice 0"), Some("notice 1999"), Some("\u{2026} notes beyond 2000 in this turn are left out"))
    );
    ends_turn(&mut talk, 3);
    thread_of(&mut talk, &mut log);
    assert!(log.working.is_none());
    talk.says(chat::Input::Say { text: "next".into(), files: vec![] });
    assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt");
}

#[test]
fn a_request_that_comes_again_with_the_same_id_ten_thousand_times_is_answered_that_many_times_the_rest_at_once_and_the_window_is_told_of_one() {
    let mut talk = at_work();
    let mut log = chat::ChatLog::default();
    for _ in 0..10_000 {
        talk.hears(permission_request(80, "t1", &ALLOW_OR_NOT));
    }
    // Mended (build21, `b149`; it pinned ten thousand that wait, until the owner answered `For him`, 2): `MOST_WAITING_ASKS` of them wait, and
    // each of the rest was answered `cancelled` as it came, with a line that says why.
    assert_eq!(answers_to(&talk, &json!(80)), 10_000 - MOST_WAITING_ASKS);
    assert!(talk.plain().contains("(too many are waiting)"), "{}", talk.plain());
    thread_of(&mut talk, &mut log);
    assert_eq!(log.items.iter().filter(|item| matches!(item, chat::Item::Ask(_))).count(), 1, "one card, whatever waits behind it");
    talk.says(chat::Input::Cancel);
    assert_eq!(answers_to(&talk, &json!(80)), 10_000, "each once: those that waited are answered by the Stop");
    assert!(talk.asks_is_empty());
    // The turn still ends and a prompt after it goes.
    thread_of(&mut talk, &mut log);
    ends_turn(&mut talk, 3);
    assert_eq!(dones(&talk.heard()), 1);
    assert_eq!(talk.exit, None);
    talk.says(chat::Input::Say { text: "next".into(), files: vec![] });
    assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt");
}

// ---- silence and ends

#[test]
fn an_agent_that_ends_in_the_middle_of_a_line_is_heard_to_the_end_of_it_and_the_thread_ends_in_words() {
    let mut talk = at_work();
    let mut log = chat::ChatLog::default();
    talk.hears(permission_request(80, "t1", &ALLOW_OR_NOT));
    let whole = update_line(said("half"));
    from_the_pipe(&mut talk, &whole.as_bytes()[..whole.len() / 2], MOST_MESSAGE);
    talk.ev(Ev::Gone(Some(137)));
    thread_of(&mut talk, &mut log);
    assert!(log.over && log.working.is_none());
    let told_words: Vec<&str> = log.items.iter().filter_map(|item| match item { chat::Item::Note { text, bad: true } => Some(text.as_str()), _ => None }).collect();
    assert!(told_words.iter().any(|words| words.contains("the agent ended (exit code 137)")), "{told_words:?}");
    assert_eq!(talk.exit, Some(1));
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Error));
}

#[test]
fn an_agent_that_prints_a_flood_to_its_error_output_costs_a_few_lines_of_the_end() {
    let mut talk = at_work();
    let long = "e".repeat(5_000);
    for n in 0..20_000 {
        talk.ev(Ev::Log(format!("{n} {long}")));
    }
    for _ in 0..20_000 {
        talk.ev(Ev::Log(String::new()));
    }
    let before = talk.screen.len();
    talk.ev(Ev::Gone(Some(1)));
    let said = talk.screen.len() - before;
    assert!(said < 20_000, "{said} bytes of the screen for the end of an agent that printed 100 MB");
    assert!(talk.plain().contains("the agent ended (exit code 1)"), "{}", talk.plain());
}

// ---- asks for what it should not get

#[cfg(unix)]
#[test]
fn a_file_or_a_terminal_that_the_agent_asks_for_is_refused_and_nothing_is_read_or_written() {
    let dir = std::env::temp_dir().join(format!("cursio-hostile-agent-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let secret = dir.join("secret.txt");
    std::fs::write(&secret, "THE-SECRET-OF-THE-FILE").unwrap();
    let link = dir.join("link-out.txt");
    let _ = std::fs::remove_file(&link);
    crate::os_fs::symlink(&secret, &link).unwrap();
    let must_not_be_made = dir.join("made-by-the-agent.txt");
    let _ = std::fs::remove_file(&must_not_be_made);
    let asks = [
        ("fs/read_text_file", json!({"sessionId": "s1", "path": secret.to_str().unwrap()})),
        ("fs/read_text_file", json!({"sessionId": "s1", "path": link.to_str().unwrap()})),
        ("fs/read_text_file", json!({"sessionId": "s1", "path": dir.join("missing.txt").to_str().unwrap()})),
        ("fs/read_text_file", json!({"sessionId": "s1", "path": dir.to_str().unwrap()})),
        ("fs/read_text_file", json!({"sessionId": "s1", "path": "/dev/zero", "limit": 4_000_000_000u64})),
        ("fs/read_text_file", json!({"sessionId": "s1", "path": "../../../../etc/hosts", "line": 1, "limit": 2})),
        ("fs/read_text_file", json!({"path": 7})),
        ("fs/read_text_file", Value::Null),
        ("fs/write_text_file", json!({"sessionId": "s1", "path": must_not_be_made.to_str().unwrap(), "content": "made"})),
        ("terminal/create", json!({"sessionId": "s1", "command": "sh", "args": ["-c", "touch /tmp/cursio-hostile-terminal"]})),
        ("terminal/output", json!({"sessionId": "s1", "terminalId": "term-1"})),
        ("terminal/wait_for_exit", json!({"sessionId": "s1", "terminalId": "term-1"})),
        ("terminal/kill", json!({"sessionId": "s1", "terminalId": "term-1"})),
        ("terminal/release", json!({"sessionId": "s1", "terminalId": "term-1"})),
        ("terminal/release", json!({"sessionId": "s1", "terminalId": "term-1"})),
        ("terminal/output", json!({"sessionId": "s1", "terminalId": "term-1"})),
    ];
    let mut talk = at_work();
    for (at, (method, params)) in asks.iter().enumerate() {
        let id = json!(500 + at as u64);
        talk.hears(json!({"jsonrpc": "2.0", "id": id.clone(), "method": method, "params": params}));
        let answer = talk.sent.last().unwrap();
        assert_eq!(answer["id"], id, "{method} {params}");
        assert_eq!(answer["error"]["code"], -32601, "{method} {params}: {answer}");
        assert_eq!(answers_to(&talk, &id), 1);
    }
    assert!(!talk.sent.iter().any(|sent| sent.to_string().contains("THE-SECRET-OF-THE-FILE")), "what was in the file is not given");
    assert!(!talk.screen.contains("THE-SECRET-OF-THE-FILE"));
    assert!(!must_not_be_made.exists(), "the agent made a file");
    assert!(!std::path::Path::new("/tmp/cursio-hostile-terminal").exists());
    assert_eq!(talk.exit, None);
    let _ = std::fs::remove_dir_all(&dir);
    ends_turn(&mut talk, 3);
    assert_eq!(dones(&talk.heard()), 1);
}

// ---- omp over rpc: what the bridge makes of frames that come in the wrong order or that are too long

/// What omp writes to its standard output, as the process layer takes it into the engine (`cli.rs`): a frame that the bridge can read
/// becomes the messages it makes of it, and what it cannot read (no frame at all, or longer than `MAX_RPC_LINE_BYTES`) is talk.
pub(super) fn omp_says(talk: &mut Talk, bridge: &mut OmpRpcBridge, line: &str) {
    if parse_stdout_frame(line).is_none() {
        talk.ev(Ev::Noise(line.to_string()));
        return;
    }
    for message in bridge.from_rpc(line).1 {
        // The bridge names the session it was given by omp; here the engine's own is the one that is meant.
        let message = match message {
            Message::Notice { method, mut params } => {
                if params.get("sessionId").is_some() {
                    params["sessionId"] = json!("s1");
                }
                Message::Notice { method, params }
            }
            other => other,
        };
        talk.ev(Ev::Agent(message));
    }
}

fn responses(messages: &[Message]) -> usize {
    messages.iter().filter(|message| matches!(message, Message::Response { .. })).count()
}

#[test]
fn an_omp_that_ends_a_prompt_twice_or_ends_one_that_was_never_asked_ends_the_turn_once() {
    let ends = [
        r#"{"type":"agent_end","messages":[]}"#,
        r#"{"type":"prompt_result","status":"ok"}"#,
        r#"{"type":"session_settled","status":"idle"}"#,
        r#"{"type":"agent_end","messages":[{"role":"assistant","stopReason":"error","errorMessage":"late"}]}"#,
    ];
    let prompt = |id: u64| json!({"jsonrpc": "2.0", "id": id, "method": "session/prompt", "params": {"sessionId": "s1", "prompt": [{"type": "text", "text": "hello"}]}}).to_string();
    let mut bridge = OmpRpcBridge::new();
    // An end that nobody asked for answers nothing.
    for frame in ends {
        assert_eq!(responses(&bridge.from_rpc(frame).1), 0, "{frame}");
    }
    // A prompt is answered once, by whichever end comes first, and the ends that follow it answer nothing.
    bridge.from_engine(&prompt(4));
    let mut got = Vec::new();
    for frame in ends {
        got.extend(bridge.from_rpc(frame).1);
    }
    assert_eq!(responses(&got), 1, "{got:?}");
    // The prompt after it is answered by its own end, and not by what comes late from the one before.
    bridge.from_engine(&prompt(5));
    let mut got = Vec::new();
    got.extend(bridge.from_rpc(ends[1]).1);
    got.extend(bridge.from_rpc(ends[0]).1);
    assert_eq!(responses(&got), 1, "{got:?}");
}

#[test]
fn a_host_tool_that_was_never_registered_is_refused_once_and_the_thread_says_so_once() {
    let mut bridge = OmpRpcBridge::new();
    let (to_rpc, to_engine) = bridge.from_rpc(r#"{"type":"host_tool_call","id":"h1","toolName":"no_such_tool","args":{"x":[1,2,3]}}"#);
    assert_eq!(to_rpc.len(), 1, "{to_rpc:?}");
    assert!(to_rpc[0].contains("h1") && to_rpc[0].contains("not registered"), "{}", to_rpc[0]);
    // The Thread is told once, in the words of its own notice: the refusal is not silence.
    assert_eq!(to_engine.len(), 1, "{to_engine:?}");
    assert!(format!("{:?}", to_engine[0]).contains("Refused host tool call: no_such_tool"), "{to_engine:?}");
    // A cancel for a call that was never made, and one with no id, are nothing.
    for frame in [r#"{"type":"host_tool_cancel","id":"h1"}"#, r#"{"type":"host_tool_cancel"}"#, r#"{"type":"host_tool_cancel","id":7}"#] {
        let (to_rpc, to_engine) = bridge.from_rpc(frame);
        assert!(to_rpc.is_empty() && to_engine.is_empty(), "{frame}: {to_rpc:?} {to_engine:?}");
    }
}

#[test]
fn an_omp_frame_over_the_bound_is_talk_and_the_turn_still_ends() {
    let mut talk = Talk::new(Options { omp_rpc: true, prompt: Some("go".into()), ..chatty() });
    let mut bridge = OmpRpcBridge::new();
    let mut log = chat::ChatLog::default();
    talk.up();
    assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt");
    bridge.from_engine(&talk.sent.last().unwrap().to_string());
    omp_says(&mut talk, &mut bridge, r#"{"type":"tool_execution_start","toolCallId":"tc1","toolName":"read","args":{"path":"a.rs"}}"#);
    let big = format!(
        r#"{{"type":"tool_execution_end","toolCallId":"tc1","toolName":"read","result":{{"content":[{{"type":"text","text":"{}"}}]}}}}"#,
        "x".repeat(MAX_RPC_LINE_BYTES)
    );
    assert!(parse_stdout_frame(&big).is_none(), "a frame over the bound is not read");
    let before = talk.sent.len();
    omp_says(&mut talk, &mut bridge, &big);
    assert_eq!(talk.sent.len(), before, "it is no message: nothing is answered to it");
    omp_says(&mut talk, &mut bridge, r#"{"type":"agent_end","messages":[]}"#);
    thread_of(&mut talk, &mut log);
    assert!(log.working.is_none(), "the turn is over");
    assert_eq!(talk.exit, None);
    // Mended (build21, `b151`; it pinned silence, until the owner answered `For him`, 3): the Thread says, in one line, that a message of more
    // than the bound was left out, and says it once for the turn whatever the number of them (`hostile_bounds` pins that and the bound).
    let left_out = "\u{2026} a message of more than 2 MiB from omp is left out";
    let said = log.items.iter().filter(|item| matches!(item, chat::Item::Note { text, bad: false } if text == left_out)).count();
    assert_eq!(said, 1, "{:?}", log.items);
    // The row of the tool whose end was too long is not ended by what omp said, and the turn is over: the row is stopped with it, as every call that no word ended is,
    // and is not left at work for good. Mended to the new fact (a call that nobody ended is stopped when its turn ends well); the pin said `Running`.
    assert_eq!(tools_of(&log, "tc1"), [chat::ToolState::Stopped]);
    talk.says(chat::Input::Say { text: "next".into(), files: vec![] });
    assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt");
}

// ---- the cells that were left for the end: the answer to `authenticate`, a null error, a flood of answers to settings, a flood of omp ends

#[test]
fn an_answer_of_the_wrong_shape_to_authenticate_is_a_sign_in_or_the_end_in_words() {
    let hello = json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "authMethods": [{"id": "oauth", "name": "Sign in with Google"}]}});
    let asked = || {
        let mut talk = Talk::new(Options { auth: Some("oauth".into()), ..options(false) });
        talk.ev(Ev::Start);
        talk.hears(hello.clone());
        assert_eq!(talk.sent[1]["method"], "authenticate");
        talk
    };
    // What is no failure is a sign-in, whatever it holds; and an answer with no result at all is a null one.
    for message in [
        json!({"jsonrpc": "2.0", "id": 2, "result": null}),
        json!({"jsonrpc": "2.0", "id": 2, "result": []}),
        json!({"jsonrpc": "2.0", "id": 2, "result": "ok"}),
        json!({"jsonrpc": "2.0", "id": 2, "result": 7}),
        json!({"jsonrpc": "2.0", "id": 2, "result": {"anything": [1, 2]}}),
        json!({"jsonrpc": "2.0", "id": 2}),
    ] {
        let mut talk = asked();
        talk.hears(message.clone());
        assert_eq!(talk.sent[2]["method"], "session/new", "{message}");
        assert_eq!(talk.exit, None, "{message}");
        // The same answer again is nothing.
        let sent = talk.sent.len();
        talk.hears(message);
        assert_eq!(talk.sent.len(), sent);
    }
    // What is a failure is the end, in words, whatever it holds.
    for error in [json!(7), json!(null), json!("no"), json!({}), json!({"code": "x", "message": 7}), json!({"code": -32000, "message": "no", "data": [1]})] {
        let mut talk = asked();
        talk.hears(json!({"jsonrpc": "2.0", "id": 2, "error": error.clone()}));
        assert_eq!(talk.exit, Some(1), "{error}");
        assert!(talk.plain().contains("signing in failed"), "{error}: {}", talk.plain());
    }
}

#[test]
fn an_agent_that_writes_a_null_error_beside_its_result_is_not_taken_to_have_failed() {
    // An agent that writes both, as the old JSON-RPC had it, means the result: the error that is null says there was none. What is
    // an error, and an error that stands alone, even a null one, is still a failure.
    assert!(matches!(parse(r#"{"jsonrpc":"2.0","id":1,"result":{"a":1},"error":null}"#), Some(Message::Response { result: Ok(_), .. })));
    assert!(matches!(parse(r#"{"jsonrpc":"2.0","id":1,"result":null,"error":{"code":-1,"message":"no"}}"#), Some(Message::Response { result: Err(_), .. })));
    assert!(matches!(parse(r#"{"jsonrpc":"2.0","id":1,"error":null}"#), Some(Message::Response { result: Err(_), .. })));
    // The whole way, from the first answer to the end of a turn: none of them is a failure, and the Thread says nothing of one.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "error": null, "result": {"protocolVersion": 1, "agentInfo": {"name": "fake"}, "agentCapabilities": {}, "authMethods": []}}));
    assert_eq!(talk.sent[1]["method"], "session/new");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "error": null, "result": {"sessionId": "s1"}}));
    assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt");
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "error": null, "result": {"stopReason": "end_turn"}}));
    let told = talk.heard();
    assert_eq!(dones(&told), 1, "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. })), "{told:?}");
    assert_eq!(talk.exit, None);
}

#[test]
fn a_flood_of_answers_to_one_change_of_a_setting_and_of_option_updates_is_told_within_what_is_kept() {
    let mut talk = Talk::new(chatty());
    talk.up_saying(omps_options());
    talk.heard();
    talk.says(chat::Input::Set { id: "model".into(), value: "m2".into() });
    let call = talk.sent.last().unwrap()["id"].clone();
    for _ in 0..10_000 {
        talk.hears(json!({"jsonrpc": "2.0", "id": call.clone(), "result": {}}));
    }
    let sent = talk.sent.len();
    for n in 0..10_000 {
        let mut options = omps_options();
        options["configOptions"][1]["currentValue"] = json!(if n % 2 == 0 { "m1" } else { "m2" });
        talk.update(json!({"sessionUpdate": "config_option_update", "configOptions": options["configOptions"].clone()}));
    }
    assert_eq!(talk.sent.len(), sent, "an update is not answered");
    let live = talk.heard().len();
    assert!(live <= 20_000, "{live} events told for 10,000 updates");
    // A window that comes late is told within what is kept, and has the settings as they are now.
    talk.says(chat::Input::Resend);
    let told = talk.heard();
    assert!(told.len() <= MOST_KEPT_EVENTS + 100, "{} events for a window that comes late", told.len());
    assert_eq!(settings_told(&told)[1].current, "m2");
    // And a turn goes and ends.
    talk.says(chat::Input::Say { text: "go".into(), files: vec![] });
    assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt");
    let id = last_id(&talk);
    ends_turn(&mut talk, id);
    assert_eq!(dones(&talk.heard()), 1);
    assert_eq!(talk.exit, None);
}

#[test]
fn a_flood_of_ends_of_one_prompt_from_omp_answers_it_once() {
    let ends = [r#"{"type":"agent_end","messages":[]}"#, r#"{"type":"prompt_result","status":"ok"}"#, r#"{"type":"session_settled","status":"idle"}"#];
    let mut bridge = OmpRpcBridge::new();
    bridge.from_engine(&json!({"jsonrpc": "2.0", "id": 4, "method": "session/prompt", "params": {"sessionId": "s1", "prompt": [{"type": "text", "text": "hello"}]}}).to_string());
    let mut answers = 0;
    for n in 0..30_000 {
        answers += responses(&bridge.from_rpc(ends[n % 3]).1);
    }
    assert_eq!(answers, 1);
}

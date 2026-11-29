//! What a hostile agent leaves behind in the rail and the Thread, bounded or said (build21, the pack `b149` to `b152`): the rail after
//! a late ask, a change of a setting that is never answered, a message of omp that is left out, a flood of notes and of asks. Each
//! test holds to what `hostile.rs` holds to: the turn that is at work can still be ended, and a prompt after it goes.

use super::hostile::{answers_to, at_work, dones, ends_turn, omp_says, thread_of, tools_of};
use super::*;
use crate::acp::omp_rpc::{MAX_RPC_LINE_BYTES, OmpRpcBridge, parse_stdout_frame};

/// The state the rail was last told.
fn rail(talk: &Talk) -> Option<AgentState> {
    talk.told.last().and_then(|told| told.state)
}

fn elicits(id: u64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": {
        "mode": "form", "sessionId": "s1", "message": message,
        "requestedSchema": {"type": "object", "properties": {"value": {"type": "string", "enum": ["a", "b"]}}},
    }})
}

fn opens(id: u64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": {
        "mode": "url", "sessionId": "s1", "elicitationId": "e-1", "message": message, "url": "https://github.com/login/device?code=AB-12",
    }})
}

// ---- b150: the rail after a late ask

#[test]
fn an_ask_inside_a_turn_leaves_the_rail_working_until_the_turn_ends() {
    let mut talk = at_work();
    let mut log = chat::ChatLog::default();
    talk.hears(permission_request(81, "t1", &ALLOW_OR_NOT));
    let told = talk.heard();
    let (ask, ..) = ask_of(&told);
    for event in told {
        log.apply(event);
    }
    assert_eq!(rail(&talk), Some(AgentState::Waiting));
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    thread_of(&mut talk, &mut log);
    assert_eq!(answers_to(&talk, &json!(81)), 1);
    // The turn is open: what the rail says once the ask is answered is that it works, and only the end of the turn takes that away.
    assert!(log.working.is_some());
    assert_eq!(rail(&talk), Some(AgentState::Working));
    ends_turn(&mut talk, 3);
    thread_of(&mut talk, &mut log);
    assert!(log.working.is_none());
    assert_eq!(rail(&talk), Some(AgentState::Done));
}

#[test]
fn a_late_ask_while_omps_goal_goes_on_leaves_the_rail_working() {
    let mut talk = at_work();
    let mut log = chat::ChatLog::default();
    ends_turn(&mut talk, 3);
    // The goal is what omp goes on with when no turn is open: the agent is at work, and an ask in the middle of it is an ask inside work.
    talk.update(json!({"sessionUpdate": "goal_updated", "goal": {"id": "g1", "objective": "ship it", "status": "active"}}));
    thread_of(&mut talk, &mut log);
    assert_eq!(rail(&talk), Some(AgentState::Working));
    talk.hears(permission_request(81, "late", &ALLOW_OR_NOT));
    let (ask, ..) = ask_of(&talk.heard());
    assert_eq!(rail(&talk), Some(AgentState::Waiting));
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!(answers_to(&talk, &json!(81)), 1);
    assert_eq!(rail(&talk), Some(AgentState::Working), "the goal goes on");
}

#[test]
fn a_late_ask_that_held_back_a_report_leaves_the_rail_working_when_the_report_begins_a_turn() {
    let mut talk = at_work();
    ends_turn(&mut talk, 3);
    talk.heard();
    talk.hears(permission_request(81, "late", &ALLOW_OR_NOT));
    let (ask, ..) = ask_of(&talk.heard());
    // A child pane finishes while the question is open: its report is held, for a turn that began under the question would be answered by it.
    let report = "[cursio] pane 2 (alpha) finished in 1s. Its last answer: \"done a\"";
    talk.says(chat::Input::SubagentWake(crate::wire::SubagentWake {
        background: 0,
        parent_pane: 1,
        child_pane: 2,
        child_name: Some("alpha".into()),
        state: AgentState::Done,
        message: Some("done a".into()),
        ask: None,
        report: Some(report.into()),
        waited: false,
    }));
    assert_eq!(prompts_sent(&talk), ["go"], "held until the ask is answered");
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    // The answer lets the report go, it begins a turn, and a turn that is open is Working: the rail is not told Done under it.
    assert_eq!(prompts_sent(&talk), ["go", report]);
    assert_eq!(rail(&talk), Some(AgentState::Working));
    assert!(talk.told.iter().rev().take_while(|told| told.state != Some(AgentState::Waiting)).all(|told| told.state != Some(AgentState::Done)));
}

#[test]
fn a_late_ask_of_every_kind_that_is_answered_or_let_go_of_leaves_the_rail_done() {
    let kinds: [(&str, Value); 3] = [("a permission", permission_request(81, "late", &ALLOW_OR_NOT)), ("a form", elicits(82, "Pick one")), ("a link", opens(83, "Sign in"))];
    for (name, request) in kinds {
        for choice in [Some(0), None] {
            let mut talk = at_work();
            ends_turn(&mut talk, 3);
            talk.heard();
            talk.hears(request.clone());
            let (ask, ..) = ask_of(&talk.heard());
            assert_eq!(rail(&talk), Some(AgentState::Waiting), "{name}");
            talk.says(chat::Input::Answer { ask, choice });
            assert!(talk.asks_is_empty(), "{name}");
            assert_eq!(rail(&talk), Some(AgentState::Done), "{name} {choice:?}");
            // And a prompt after it goes, as any prompt does.
            talk.says(chat::Input::Say { text: "next".into(), files: vec![] });
            assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt", "{name}");
            let id = last_id(&talk);
            ends_turn(&mut talk, id);
            assert_eq!(dones(&talk.heard()), 1, "{name}");
        }
    }
}

// ---- b152: a change of a setting that the agent never answers is taken back

/// A Thread that is up with the settings of `omps_options`, whose person changed the model to m2: the Thread, and the id of the request.
fn changed_to_m2() -> (Talk, Value) {
    let mut talk = Talk::new(chatty());
    talk.up_saying(omps_options());
    talk.heard();
    talk.says(chat::Input::Set { id: "model".into(), value: "m2".into() });
    assert_eq!(talk.sent.last().unwrap()["method"], "session/set_config_option");
    assert_eq!(picked(&talk.heard(), "model"), "m2", "the window is told at once that it is so");
    let call = talk.sent.last().unwrap()["id"].clone();
    (talk, call)
}

/// A tick after so long: the clock of the engine is the test's, and time goes by only so.
fn tick_after(talk: &mut Talk, by: Duration) {
    talk.later(by);
    talk.ev(Ev::Tick);
}

/// The notes of the Thread that say a change did not happen.
fn refusals(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad: true } if text.contains("did not change") => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn has_note(told: &[chat::Event]) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::Note { .. }))
}

#[test]
fn a_change_that_the_agent_does_not_answer_is_taken_back_after_thirty_seconds_in_the_words_of_a_refused_one() {
    let (mut talk, _) = changed_to_m2();
    assert_eq!(CHANGE_WITHIN, Duration::from_secs(30));
    // The agent is given the time to answer, and not a moment less.
    tick_after(&mut talk, CHANGE_WITHIN - Duration::from_secs(2));
    assert!(!has_note(&talk.heard()));
    tick_after(&mut talk, Duration::from_secs(3));
    let told = talk.heard();
    assert_eq!(refusals(&told), ["model did not change to m2: no answer"], "{told:?}");
    assert_eq!(picked(&told, "model"), "m1", "the chip is what it was");
    assert!(talk.plain().contains("model did not change to m2: no answer"), "{}", talk.plain());
    // It is said once: the time that goes on says no more, and a window that comes later has the chip as it is.
    tick_after(&mut talk, Duration::from_secs(3600));
    assert!(!has_note(&talk.heard()));
    assert_eq!(picked_now(&mut talk, "model"), "m1");
    // And the Thread goes on: a turn begins and ends.
    talk.says(chat::Input::Say { text: "next".into(), files: vec![] });
    assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt");
    let id = last_id(&talk);
    ends_turn(&mut talk, id);
    assert_eq!(dones(&talk.heard()), 1);
    assert_eq!(talk.exit, None);
}

#[test]
fn the_older_ways_of_changing_a_mode_and_a_model_are_taken_back_the_same_way() {
    let mut talk = Talk::new(chatty());
    talk.up_saying(json!({
        "modes": {"currentModeId": "ask", "availableModes": [{"id": "ask", "name": "Ask"}, {"id": "code", "name": "Code"}]},
        "models": {"currentModelId": "a", "availableModels": [{"modelId": "a", "name": "A"}, {"modelId": "b", "name": "B"}]},
    }));
    talk.heard();
    talk.says(chat::Input::Set { id: "mode".into(), value: "code".into() });
    assert_eq!(talk.sent.last().unwrap()["method"], "session/set_mode");
    talk.says(chat::Input::Set { id: "model".into(), value: "b".into() });
    assert_eq!(talk.sent.last().unwrap()["method"], "session/set_model");
    talk.heard();
    tick_after(&mut talk, CHANGE_WITHIN + Duration::from_secs(1));
    let told = talk.heard();
    let mut said = refusals(&told);
    said.sort();
    assert_eq!(said, ["mode did not change to code: no answer", "model did not change to b: no answer"], "{told:?}");
    assert_eq!((picked_now(&mut talk, "mode"), picked_now(&mut talk, "model")), ("ask".to_string(), "a".to_string()));
}

#[test]
fn a_change_that_is_answered_is_never_taken_back() {
    // Answered, whether it was taken or refused, and however long the time that goes by after.
    let answers = [(json!({"result": {}}), "m2", 0), (json!({"error": {"code": -32602, "message": "no such model"}}), "m1", 1)];
    for (answer, chip, said) in answers {
        let (mut talk, call) = changed_to_m2();
        tick_after(&mut talk, Duration::from_secs(5));
        let mut message = json!({"jsonrpc": "2.0", "id": call});
        message.as_object_mut().unwrap().extend(answer.as_object().unwrap().clone());
        talk.hears(message);
        let told = talk.heard();
        assert_eq!(refusals(&told).len(), said, "{told:?}");
        tick_after(&mut talk, Duration::from_secs(3600));
        let told = talk.heard();
        assert!(!has_note(&told), "{answer}: nothing is said again: {told:?}");
        assert_eq!(picked_now(&mut talk, "model"), chip, "{answer}");
        assert!(talk.engine.changes.is_empty(), "{answer}: nothing of it is kept");
    }
}

#[test]
fn what_the_agent_changes_by_itself_is_never_taken_back() {
    let mut talk = Talk::new(chatty());
    talk.up_saying(omps_options());
    talk.heard();
    let mut options = omps_options();
    options["configOptions"][1]["currentValue"] = json!("m2");
    talk.update(json!({"sessionUpdate": "config_option_update", "configOptions": options["configOptions"].clone()}));
    assert_eq!(picked_now(&mut talk, "model"), "m2");
    tick_after(&mut talk, Duration::from_secs(3600));
    assert!(!has_note(&talk.heard()));
    assert_eq!(picked_now(&mut talk, "model"), "m2");
}

#[test]
fn an_answer_that_comes_after_the_take_back_is_the_agents_truth_and_makes_no_second_note() {
    // Ok: the setting is what was asked, and nothing is said of it.
    let (mut talk, call) = changed_to_m2();
    tick_after(&mut talk, CHANGE_WITHIN + Duration::from_secs(1));
    talk.heard();
    assert_eq!(picked_now(&mut talk, "model"), "m1");
    talk.hears(json!({"jsonrpc": "2.0", "id": call.clone(), "result": {}}));
    let told = talk.heard();
    assert!(!has_note(&told), "{told:?}");
    assert_eq!(picked(&told, "model"), "m2");
    // The same answer again is nothing, and the entry is gone.
    let sent = talk.sent.len();
    talk.hears(json!({"jsonrpc": "2.0", "id": call, "result": {}}));
    assert_eq!((talk.sent.len(), has_note(&talk.heard())), (sent, false));
    assert!(talk.engine.changes.is_empty());
    // Ok with the options as the agent has them: that is what the settings are, whatever was asked.
    let (mut talk, call) = changed_to_m2();
    tick_after(&mut talk, CHANGE_WITHIN + Duration::from_secs(1));
    talk.heard();
    let mut options = omps_options();
    options["configOptions"][1]["currentValue"] = json!("m1");
    talk.hears(json!({"jsonrpc": "2.0", "id": call, "result": {"configOptions": options["configOptions"].clone()}}));
    assert!(!has_note(&talk.heard()));
    assert_eq!(picked_now(&mut talk, "model"), "m1");
    // An error that comes late says nothing more: the Thread has said that the change did not happen.
    let (mut talk, call) = changed_to_m2();
    tick_after(&mut talk, CHANGE_WITHIN + Duration::from_secs(1));
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": call, "error": {"code": -32000, "message": "too late"}}));
    let told = talk.heard();
    assert!(!has_note(&told), "{told:?}");
    assert_eq!(picked_now(&mut talk, "model"), "m1");
    assert!(talk.engine.changes.is_empty());
}

#[test]
fn two_changes_of_one_setting_that_nobody_answers_go_back_to_what_the_agent_last_had() {
    let mut talk = Talk::new(chatty());
    talk.up_saying(json!({
        "models": {"currentModelId": "a", "availableModels": [{"modelId": "a", "name": "A"}, {"modelId": "b", "name": "B"}, {"modelId": "c", "name": "C"}]},
    }));
    talk.heard();
    talk.says(chat::Input::Set { id: "model".into(), value: "b".into() });
    tick_after(&mut talk, Duration::from_secs(10));
    talk.says(chat::Input::Set { id: "model".into(), value: "c".into() });
    assert_eq!(picked_now(&mut talk, "model"), "c");
    // The first is taken back when its time is out. The second was asked of what the agent was never told: it goes back to what the first
    // went back to, and not to `b`, which the agent never took.
    tick_after(&mut talk, CHANGE_WITHIN - Duration::from_secs(9));
    let told = talk.heard();
    assert_eq!(refusals(&told), ["model did not change to b: no answer"], "{told:?}");
    tick_after(&mut talk, Duration::from_secs(10));
    let told = talk.heard();
    assert_eq!(refusals(&told), ["model did not change to c: no answer"], "{told:?}");
    assert_eq!(picked_now(&mut talk, "model"), "a");
}

#[test]
fn a_change_of_a_session_that_was_left_is_not_taken_back() {
    let (mut talk, _) = changed_to_m2();
    // The one way a session is left is that omp's rpc ends before it answers and `omp acp` is run in its place: what was asked of the one
    // that is gone is not asked of the one that comes.
    for out in talk.engine.fallback_to_omp_acp(vec!["omp".into(), "acp".into()]) {
        if let Out::Agent(line) = out {
            talk.sent.push(serde_json::from_str(&line).expect("a line of JSON"));
        }
    }
    assert!(talk.engine.changes.is_empty());
    tick_after(&mut talk, CHANGE_WITHIN + Duration::from_secs(1));
    assert!(refusals(&talk.heard()).is_empty());
}

#[test]
fn a_flood_of_answers_and_of_changes_does_not_grow_what_is_kept_of_them() {
    let (mut talk, call) = changed_to_m2();
    for _ in 0..10_000 {
        talk.hears(json!({"jsonrpc": "2.0", "id": call.clone(), "result": {}}));
    }
    assert!(talk.engine.changes.is_empty());
    // A setting that is changed again and again to an agent that never answers is one entry for each request, and no more, before the take-back
    // and after it; and what is said of them is a line for each, as a refusal of each would be.
    for n in 0..500 {
        talk.says(chat::Input::Set { id: "model".into(), value: if n % 2 == 0 { "m1" } else { "m2" }.into() });
    }
    assert_eq!(talk.engine.changes.len(), 500);
    talk.heard();
    tick_after(&mut talk, CHANGE_WITHIN + Duration::from_secs(1));
    tick_after(&mut talk, Duration::from_secs(1));
    assert_eq!(refusals(&talk.heard()).len(), 500);
    assert_eq!(talk.engine.changes.len(), 500);
    assert_eq!(picked_now(&mut talk, "model"), "m2", "the agent had m2 when it was silent");
    // Their answers, late and many, are taken once each.
    let calls: Vec<Value> = talk.sent.iter().filter(|sent| sent["method"] == "session/set_config_option").map(|sent| sent["id"].clone()).collect();
    for call in &calls {
        for _ in 0..3 {
            talk.hears(json!({"jsonrpc": "2.0", "id": call.clone(), "result": {}}));
        }
    }
    assert!(talk.engine.changes.is_empty());
    assert!(!has_note(&talk.heard()));
    assert_eq!(picked_now(&mut talk, "model"), "m2", "the last that the agent took is what it has");
    talk.says(chat::Input::Say { text: "next".into(), files: vec![] });
    assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt");
}

// ---- b151: a message of omp over the bound is left out in words, once for a turn

/// What the Thread says of a message of omp that was longer than `MAX_RPC_LINE_BYTES` (2 MiB).
const FRAME_LEFT_OUT: &str = "\u{2026} a message of more than 2 MiB from omp is left out";

/// A whole end of a tool, as omp writes one, that is `len` bytes long (the bridge reads it where it is not over the bound).
fn tool_end_of(len: usize) -> String {
    let head = r#"{"type":"tool_execution_end","toolCallId":"tc1","toolName":"read","result":{"content":[{"type":"text","text":""#;
    let tail = r#""}]}}"#;
    format!("{head}{}{tail}", "x".repeat(len.saturating_sub(head.len() + tail.len())))
}

/// A Thread of omp over rpc whose first turn is at work, with the row of one tool that began, and the Thread's model.
fn omp_at_work() -> (Talk, OmpRpcBridge, chat::ChatLog) {
    let mut talk = Talk::new(Options { omp_rpc: true, prompt: Some("go".into()), ..chatty() });
    let mut bridge = OmpRpcBridge::new();
    talk.up();
    assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt");
    bridge.from_engine(&talk.sent.last().unwrap().to_string());
    omp_says(&mut talk, &mut bridge, r#"{"type":"tool_execution_start","toolCallId":"tc1","toolName":"read","args":{"path":"a.rs"}}"#);
    (talk, bridge, chat::ChatLog::default())
}

fn said_times(log: &chat::ChatLog, words: &str) -> usize {
    log.items.iter().filter(|item| matches!(item, chat::Item::Note { text, .. } if text == words)).count()
}

#[test]
fn a_message_of_omp_over_the_bound_is_left_out_in_one_line_for_the_turn_however_many_come() {
    let (mut talk, mut bridge, mut log) = omp_at_work();
    let over = tool_end_of(MAX_RPC_LINE_BYTES + 1);
    assert!(parse_stdout_frame(&over).is_none(), "a frame over the bound is not read");
    thread_of(&mut talk, &mut log);
    assert_eq!(said_times(&log, FRAME_LEFT_OUT), 0, "nothing is said before one is left out");
    let sent = talk.sent.len();
    for _ in 0..4 {
        omp_says(&mut talk, &mut bridge, &over);
    }
    thread_of(&mut talk, &mut log);
    assert_eq!(said_times(&log, FRAME_LEFT_OUT), 1, "{:?}", log.items);
    assert_eq!(talk.sent.len(), sent, "it is no message: nothing is answered to it");
    // What the tool's row shows is what it showed: the end that was left out is the end that it never had (the task leaves this as it is).
    assert_eq!(tools_of(&log, "tc1"), [chat::ToolState::Running]);
    // The turn ends, and the next turn is told its own: the count begins anew with a turn.
    omp_says(&mut talk, &mut bridge, r#"{"type":"agent_end","messages":[]}"#);
    thread_of(&mut talk, &mut log);
    assert!(log.working.is_none() && talk.exit.is_none());
    talk.says(chat::Input::Say { text: "next".into(), files: vec![] });
    assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt");
    bridge.from_engine(&talk.sent.last().unwrap().to_string());
    thread_of(&mut talk, &mut log);
    for _ in 0..2 {
        omp_says(&mut talk, &mut bridge, &over);
    }
    thread_of(&mut talk, &mut log);
    assert_eq!(said_times(&log, FRAME_LEFT_OUT), 2, "one for each turn");
    omp_says(&mut talk, &mut bridge, r#"{"type":"agent_end","messages":[]}"#);
    thread_of(&mut talk, &mut log);
    assert!(log.working.is_none());
}

#[test]
fn the_bound_is_the_same_two_mebibytes_and_what_is_not_omps_or_not_a_message_is_not_said_to_be_left_out() {
    // At the bound a frame is read, as it was: it is a message, and nothing is left out. (The end of the line is blank, which a parse skips
    // at once: a frame of 2 MiB of words would take a test build most of a minute to read three times.)
    let (mut talk, mut bridge, mut log) = omp_at_work();
    let end = r#"{"type":"agent_end","messages":[]}"#;
    let exact = format!("{end}{}", " ".repeat(MAX_RPC_LINE_BYTES - end.len()));
    assert_eq!(exact.len(), MAX_RPC_LINE_BYTES);
    assert!(parse_stdout_frame(&exact).is_some(), "a frame at the bound is read");
    omp_says(&mut talk, &mut bridge, &exact);
    thread_of(&mut talk, &mut log);
    assert!(log.working.is_none(), "it was read: it ended the turn");
    assert_eq!(said_times(&log, FRAME_LEFT_OUT), 0);
    // What omp prints to its error output is not a message, however long it is.
    let long = "x".repeat(MAX_RPC_LINE_BYTES + 1);
    talk.ev(Ev::Log(long.clone()));
    thread_of(&mut talk, &mut log);
    assert_eq!(said_times(&log, FRAME_LEFT_OUT), 0);
    // And an agent that is not omp over rpc has no such bound: a long line of its talk is no message of omp.
    let mut talk = at_work();
    let mut log = chat::ChatLog::default();
    talk.ev(Ev::Noise(long));
    thread_of(&mut talk, &mut log);
    assert_eq!(said_times(&log, FRAME_LEFT_OUT), 0);
    assert!(!log.items.iter().any(|item| matches!(item, chat::Item::Note { .. })), "{:?}", log.items);
}

// ---- b149: the notes of a turn are rows up to a bound, and then one line says that the rest are left out

/// What the Thread says once a turn has told `MOST_NOTES` notes of the agent's own and the agent goes on.
const NOTES_LEFT_OUT: &str = "\u{2026} notes beyond 2000 in this turn are left out";

fn notice(text: &str, level: &str) -> Value {
    json!({"sessionUpdate": "notice", "message": text, "level": level})
}

/// The notes of the Thread, in the order they were told, with whether each is red.
fn notes_of(log: &chat::ChatLog) -> Vec<(String, bool)> {
    log.items
        .iter()
        .filter_map(|item| match item {
            chat::Item::Note { text, bad } => Some((text.clone(), *bad)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_bound_is_two_thousand_notes_a_turn_and_the_line_that_says_the_rest_are_left_out_is_one() {
    assert_eq!(MOST_NOTES, 2000);
    assert_eq!(NOTES_LEFT_OUT, format!("\u{2026} notes beyond {MOST_NOTES} in this turn are left out"));
    let mut talk = at_work();
    let mut log = chat::ChatLog::default();
    for n in 0..MOST_NOTES {
        talk.update(notice(&format!("notice {n}"), "warning"));
    }
    thread_of(&mut talk, &mut log);
    let notes = notes_of(&log);
    assert_eq!(notes.len(), MOST_NOTES, "all of them are rows, and nothing is said of a bound that is not passed");
    assert_eq!((notes[0].0.as_str(), notes[MOST_NOTES - 1].0.as_str()), ("notice 0", "notice 1999"));
    // The next is the line, and then, however many come, nothing more.
    talk.update(notice("notice 2000", "warning"));
    thread_of(&mut talk, &mut log);
    let notes = notes_of(&log);
    assert_eq!(notes.len(), MOST_NOTES + 1);
    assert_eq!(notes.last().unwrap(), &(NOTES_LEFT_OUT.to_string(), false), "a quiet line");
    for n in 2001..4000 {
        talk.update(notice(&format!("notice {n}"), "warning"));
    }
    thread_of(&mut talk, &mut log);
    assert_eq!(notes_of(&log).len(), MOST_NOTES + 1, "the rest are left out");
    // The turn still ends, and a prompt after it goes.
    ends_turn(&mut talk, 3);
    thread_of(&mut talk, &mut log);
    assert!(log.working.is_none());
    talk.says(chat::Input::Say { text: "next".into(), files: vec![] });
    assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt");
}

#[test]
fn the_count_of_notes_begins_anew_with_each_turn_and_the_line_is_said_once_for_each() {
    let mut talk = at_work();
    let mut log = chat::ChatLog::default();
    for turn in 0..2 {
        for n in 0..MOST_NOTES + 50 {
            talk.update(notice(&format!("notice {turn}.{n}"), "info"));
        }
        thread_of(&mut talk, &mut log);
        let id = last_id(&talk);
        ends_turn(&mut talk, id);
        thread_of(&mut talk, &mut log);
        talk.says(chat::Input::Say { text: "next".into(), files: vec![] });
        assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt", "turn {turn}");
        thread_of(&mut talk, &mut log);
    }
    let notes = notes_of(&log);
    assert_eq!(notes.iter().filter(|(text, _)| text == NOTES_LEFT_OUT).count(), 2, "one line for each turn");
    assert_eq!(notes.len(), 2 * (MOST_NOTES + 1));
    // The second turn's first note is a row again, though the first turn's were left out past the bound.
    assert!(notes.iter().any(|(text, _)| text == "notice 1.0"));
    assert!(!notes.iter().any(|(text, _)| text == "notice 0.2000"));
}

#[test]
fn an_error_is_a_row_after_a_flood_of_quiet_notes_and_a_flood_of_errors_is_bounded_too() {
    let mut talk = at_work();
    let mut log = chat::ChatLog::default();
    for n in 0..MOST_NOTES + 10 {
        talk.update(notice(&format!("quiet {n}"), "info"));
    }
    talk.update(notice("the one error", "error"));
    thread_of(&mut talk, &mut log);
    let notes = notes_of(&log);
    assert!(notes.contains(&("the one error".to_string(), true)), "an error is never hidden by the quiet notes that came before it");
    assert_eq!(notes.iter().filter(|(text, _)| text == NOTES_LEFT_OUT).count(), 1);
    // Errors have a bound of their own, and the line that says so is the same one, said once for the turn.
    for n in 0..MOST_NOTES + 10 {
        talk.update(notice(&format!("error {n}"), "fatal"));
    }
    thread_of(&mut talk, &mut log);
    let notes = notes_of(&log);
    let red = notes.iter().filter(|(_, bad)| *bad).count();
    assert_eq!(red, MOST_NOTES, "{red} red rows");
    assert_eq!(notes.iter().filter(|(text, _)| text == NOTES_LEFT_OUT).count(), 1, "once for the turn, whichever kind passed its bound");
    ends_turn(&mut talk, 3);
    thread_of(&mut talk, &mut log);
    assert!(log.working.is_none());
}

#[test]
fn every_road_that_an_agent_makes_a_note_by_shares_the_bound() {
    let mut talk = at_work();
    let mut log = chat::ChatLog::default();
    let roads: [fn(usize) -> Value; 3] = [
        |n: usize| notice(&format!("notice {n}"), "info"),
        |n: usize| json!({"sessionUpdate": "open_url", "url": format!("https://example.org/{n}")}),
        |n: usize| json!({"sessionUpdate": "compaction_update", "status": "completed", "summary": format!("compacted {n}")}),
    ];
    for n in 0..MOST_NOTES + 30 {
        talk.update(roads[n % roads.len()](n));
    }
    thread_of(&mut talk, &mut log);
    let notes = notes_of(&log);
    assert_eq!(notes.len(), MOST_NOTES + 1, "the three roads add up to one bound");
    assert_eq!(notes.last().unwrap().0, NOTES_LEFT_OUT);
}

// ---- b149: at most MOST_WAITING_ASKS asks wait, and a request beyond them is answered `cancelled` at once

fn a_permission(id: u64) -> Value {
    permission_request(id, "t1", &ALLOW_OR_NOT)
}

fn some_questions(id: u64) -> Value {
    cursor_asks(id, two_questions())
}

fn a_plan(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "cursor/create_plan", "params": {
        "toolCallId": "p1", "name": "Tidy up", "overview": "Two small steps.", "plan": "1. Look\n2. Change",
    }})
}

fn a_form(id: u64) -> Value {
    elicits(id, "Which one?")
}

fn a_link(id: u64) -> Value {
    opens(id, "Sign in")
}

/// A kind of ask: what it is called, the request that makes one (by its id), and what the agent is answered when it is not put to the person.
type Kind = (&'static str, fn(u64) -> Value, Value);

#[test]
fn an_ask_beyond_the_bound_is_answered_cancelled_at_once_whatever_its_kind_and_the_bound_holds() {
    assert_eq!(MOST_WAITING_ASKS, 100);
    let cancelled = json!({"outcome": {"outcome": "cancelled"}});
    let kinds: [Kind; 5] = [
        ("a permission", a_permission, cancelled.clone()),
        ("questions", some_questions, cancelled.clone()),
        ("a plan", a_plan, cancelled),
        ("a form", a_form, json!({"action": "cancel"})),
        ("a link", a_link, json!({"action": "cancel"})),
    ];
    for (name, request, refused) in kinds {
        let mut talk = at_work();
        let mut log = chat::ChatLog::default();
        for n in 0..MOST_WAITING_ASKS as u64 {
            talk.hears(request(1000 + n));
        }
        assert_eq!(talk.engine.asks.len(), MOST_WAITING_ASKS, "{name}");
        assert!(talk.sent.iter().all(|sent| sent.get("method").is_some()), "{name}: none of those that wait is answered");
        // The next ones are answered at once, each once, and are not put to the person.
        for n in 0..40u64 {
            let before = talk.sent.len();
            talk.hears(request(2000 + n));
            assert_eq!(talk.sent.len(), before + 1, "{name}");
            let answer = talk.sent.last().unwrap();
            assert_eq!((&answer["id"], &answer["result"]), (&json!(2000 + n), &refused), "{name}: {answer}");
        }
        assert_eq!(talk.engine.asks.len(), MOST_WAITING_ASKS, "{name}: the bound holds");
        assert_eq!(talk.plain().matches("(too many are waiting)").count(), 40, "{name}: {}", talk.plain());
        assert!(talk.plain().contains("\u{b7} not asked: "), "{name}: {}", talk.plain());
        // The window has one card, whatever waits behind it, and the turn and the Thread are as they were.
        thread_of(&mut talk, &mut log);
        assert_eq!(log.items.iter().filter(|item| matches!(item, chat::Item::Ask(_))).count(), 1, "{name}");
        // Stop answers all that wait, once each, and the ones that were refused are not answered again.
        talk.says(chat::Input::Cancel);
        thread_of(&mut talk, &mut log);
        assert!(talk.asks_is_empty(), "{name}");
        for n in (0..MOST_WAITING_ASKS as u64).map(|n| 1000 + n).chain((0..40u64).map(|n| 2000 + n)) {
            assert_eq!(answers_to(&talk, &json!(n)), 1, "{name}: request {n}");
        }
        ends_turn(&mut talk, 3);
        thread_of(&mut talk, &mut log);
        assert!(log.working.is_none(), "{name}");
        talk.says(chat::Input::Say { text: "next".into(), files: vec![] });
        assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt", "{name}");
        assert_eq!(talk.exit, None, "{name}");
    }
}

#[test]
fn a_place_that_is_freed_is_given_to_the_next_ask_that_comes() {
    let mut talk = at_work();
    let mut log = chat::ChatLog::default();
    for n in 0..MOST_WAITING_ASKS as u64 {
        talk.hears(a_permission(1000 + n));
    }
    talk.hears(a_permission(2000));
    assert_eq!(answers_to(&talk, &json!(2000)), 1, "the 101st is answered at once");
    // The first is answered by the person (the second of the two offers, which refuses it): a place is free, and the next request waits.
    let told = talk.heard();
    let (first, ..) = ask_of(&told);
    talk.says(chat::Input::Answer { ask: first, choice: Some(1) });
    assert_eq!(answers_to(&talk, &json!(1000)), 1);
    assert_eq!(talk.engine.asks.len(), MOST_WAITING_ASKS - 1);
    talk.hears(a_permission(2001));
    assert_eq!(answers_to(&talk, &json!(2001)), 0, "it waits");
    assert_eq!(talk.engine.asks.len(), MOST_WAITING_ASKS);
    talk.hears(a_permission(2002));
    assert_eq!(answers_to(&talk, &json!(2002)), 1, "and the next after it is over the bound again");
    thread_of(&mut talk, &mut log);
}

#[test]
fn an_ask_that_nobody_is_there_to_answer_needs_no_place() {
    // Without anybody to ask a request is answered at once, as it was, and is never one of those that wait (so none is counted against the bound).
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(false) });
    talk.up();
    for n in 0..MOST_WAITING_ASKS as u64 + 20 {
        talk.hears(permission_request(1000 + n, "t1", &ALLOW_OR_NOT));
        assert_eq!(answers_to(&talk, &json!(1000 + n)), 1);
    }
    assert!(talk.asks_is_empty());
    assert!(!talk.plain().contains("too many are waiting"), "{}", talk.plain());
}

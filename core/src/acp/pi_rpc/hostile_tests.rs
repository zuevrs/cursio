//! What a pi that misbehaves, or a pipe that breaks, can do to the bridge: nothing that holds a turn for good, loses a message or puts a line that is no record to work.

use super::stand_in::*;
use super::*;
use crate::acp::tests::dones;
use crate::chat::{self, How};
use std::sync::atomic::AtomicBool;

/// The lines that the reader of pi's output makes of these bytes (the framer that every agent's output goes through).
fn lines_of(bytes: &[u8]) -> Vec<(String, bool)> {
    let holding = AtomicBool::new(false);
    let mut lines = Vec::new();
    crate::acp::cli::each_line_as(bytes, 1 << 20, &holding, |bytes| String::from_utf8_lossy(bytes).into_owned(), |line, long| {
        lines.push((line, long));
        true
    });
    lines
}

fn at_work() -> Wire {
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    wire.pi_says(agent_start());
    wire.take();
    wire
}

#[test]
fn a_record_with_the_two_separators_and_a_crlf_is_one_record() {
    // U+2028 and U+2029 are not line ends in pi's protocol: a reader that splits on them (a line reader of the language's own) would cut a record in two.
    let first = json!({"type": "message_update", "assistantMessageEvent": {"type": "text_delta", "delta": "one\u{2028}two\u{2029}three"}}).to_string();
    assert!(first.contains('\u{2028}') && first.contains('\u{2029}'), "the record carries them raw, as pi writes it");
    let bytes = format!("{first}\r\n{}\n", agent_settled()).into_bytes();
    let lines = lines_of(&bytes);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(!lines[0].0.ends_with('\r'), "the CR before the LF goes with it");
    let mut wire = at_work();
    for (line, long) in &lines {
        assert!(!long);
        assert!(wire.line(line), "{line:?}");
    }
    let updates = wire.updates();
    assert_eq!(updates[0]["content"]["text"], "one\u{2028}two\u{2029}three");
    assert_eq!(wire.answers(3), 1, "the second record was read as the second record: the run settled");
}

#[test]
fn a_record_that_is_cut_in_the_middle_is_noise_and_the_next_one_is_read() {
    // The end of the pipe comes in the middle of a record: what is left is a line that is no record.
    let bytes = format!("{}\n{{\"type\":\"agent_end\",\"mess", text_delta("kept")).into_bytes();
    let lines = lines_of(&bytes);
    assert_eq!(lines.len(), 2);
    let mut wire = at_work();
    assert!(wire.line(&lines[0].0));
    assert!(!wire.line(&lines[1].0), "a record that was cut is not a record");
    assert!(wire.bridge.turn.is_some(), "and it does not end the turn");
    assert_eq!(wire.updates().len(), 1);
}

#[test]
fn a_line_that_is_no_record_is_left_to_be_shown_and_changes_nothing() {
    let mut wire = at_work();
    for line in ["", "   ", "pi is starting...", "{", "{\"type\":", "[1,2,3]", "null", "42", "\"agent_settled\"", "{\"kind\":\"agent_settled\"}", "{\"type\":5}", "{\"type\":null}", "{\"type\":{\"a\":1}}"] {
        assert!(!wire.line(line), "{line:?} is no record");
    }
    assert!(wire.take().is_empty());
    assert!(wire.bridge.turn.is_some() && wire.bridge.streaming);
    assert_eq!(wire.answers(3), 0);
}

#[test]
fn a_line_that_is_no_record_through_the_engine_is_a_diagnostic_and_the_turn_goes_on() {
    let mut rig = Rig::new(Some("go"));
    rig.up();
    rig.play(&[agent_start()]);
    rig.talk.heard();
    rig.line("Warning: the extension guard.ts was loaded twice");
    rig.line("{\"type\":\"agent_end\",\"mess");
    assert!(rig.bridge.turn.is_some());
    rig.play(&a_run_saying("fine"));
    assert_eq!(dones(&rig.talk.heard()).iter().map(|(how, _)| *how).collect::<Vec<_>>(), [How::Fine]);
}

#[test]
fn an_answer_that_nobody_asked_for_is_nothing() {
    let mut wire = at_work();
    let state = json!({"sessionId": "zzz", "thinkingLevel": "high", "isStreaming": false, "model": {"provider": "x", "id": "y"}});
    for record in [
        json!({"type": "response", "command": "get_state", "success": true, "data": state, "id": "c99999"}),
        json!({"type": "response", "command": "get_state", "success": true, "data": state}),
        json!({"type": "response", "command": "get_state", "success": true, "data": state, "id": 7}),
        json!({"type": "response", "command": "get_state", "success": true, "data": state, "id": "x3"}),
        json!({"type": "response", "command": "get_state", "success": true, "data": state, "id": "cNaN"}),
        json!({"type": "response", "command": "set_model", "success": false, "error": "no such model", "id": "c99998"}),
        json!({"type": "response", "command": "steer", "success": false, "error": "no", "id": "c99997"}),
        json!({"type": "response"}),
    ] {
        assert!(wire.line(&record.to_string()));
    }
    assert!(wire.take().is_empty(), "no answer reaches the engine, and no chip changes");
    assert!(wire.bridge.turn.is_some());
    // The answer to the prompt, said a second time: what is answered is not answered again.
    let id = wire.commands_of("prompt")[0]["id"].clone();
    wire.pi_says(json!({"type": "response", "command": "prompt", "success": true, "data": {"disposition": "started"}, "id": id}));
    assert!(wire.take().is_empty());
    assert_eq!(wire.answers(3), 0);
}

#[test]
fn a_state_that_pi_gives_as_no_object_is_no_state_and_the_next_model_is_still_taken() {
    // `data` of `get_state` is a word, a list, a number or a flag (a pi of another build, or a program that is not pi): there is no state to keep, and a model that is set after it is taken
    // all the same. Writing the model into a state that is a word was a panic of the bridge, which ends the Thread's agent.
    for data in [json!("busy"), json!([1, 2]), json!(7), json!(true)] {
        let mut wire = Wire::open();
        wire.pi.ignores.insert("get_state".into());
        wire.asks(3, "session/set_config_option", json!({"sessionId": "s", "configId": "thinking", "value": "high"}));
        let ask = wire.commands_of("get_state").pop().expect("the state is asked again once the level is set");
        wire.pi_says(json!({"type": "response", "command": "get_state", "success": true, "data": data, "id": ask["id"]}));
        wire.pi.ignores.remove("get_state");
        wire.asks(4, "session/set_config_option", json!({"sessionId": "s", "configId": "model", "value": "openai/gpt-5.2"}));
        assert!(wire.answer(4).is_some_and(|result| result.is_ok()), "{data}: the model is set: {:?}", wire.kept);
        assert_eq!(wire.commands_of("set_model").len(), 1, "{data}");
    }
}

#[test]
fn a_command_that_pi_does_not_know_is_a_fact_about_that_pi_and_not_a_fault_of_the_thread() {
    // An older pi: no `get_commands`, no `get_session_stats`. The session opens all the same, with the slash list that the bridge answers itself.
    let mut wire = Wire::new();
    wire.pi.refuses.insert("get_commands".into(), "Unknown command: get_commands".into());
    wire.pi.refuses.insert("get_session_stats".into(), "Unknown command: get_session_stats".into());
    wire.asks(1, "initialize", json!({"protocolVersion": 1}));
    wire.asks(2, "session/new", json!({"cwd": "/work", "mcpServers": []}));
    assert!(wire.answer(2).is_some_and(|result| result.is_ok()), "{:?}", wire.kept);
    let updates = wire.updates();
    let commands = updates.iter().find(|update| update["sessionUpdate"] == "available_commands_update").expect("the list is told");
    let names: Vec<&str> = commands["availableCommands"].as_array().unwrap().iter().filter_map(|command| command["name"].as_str()).collect();
    // Mended to the new fact: the adapter's own commands are listed on this road too, so a pi that lists none still gives the Thread these five.
    assert_eq!(names, ["compact", "autocompact", "export", "session", "name"]);
    assert!(updates.iter().all(|update| update["sessionUpdate"] != "usage_update"));
    // A level that pi does not know how to set is refused with pi's own words, and the chip is left as it was.
    wire.pi.refuses.insert("set_thinking_level".into(), "Unknown command: set_thinking_level".into());
    wire.asks(3, "session/set_config_option", json!({"sessionId": "s", "configId": "thinking", "value": "high"}));
    assert_eq!(wire.answer(3).and_then(Result::err).map(|failure| failure.message), Some("Unknown command: set_thinking_level".to_string()));
}

#[test]
fn a_line_of_ours_that_pi_could_not_read_fails_the_prompt_that_waits_and_not_a_compaction() {
    let mut wire = at_work();
    wire.take();
    wire.pi_says(json!({"type": "response", "command": "parse", "success": false, "error": "Failed to parse command: Unexpected token"}));
    let said = wire.take();
    assert!(matches!(answer_to(&said, 3), Some(Err(_))), "the prompt that nobody can answer is given up: {said:?}");
    let updates = updates(&said);
    assert_eq!(updates[0]["level"], "error");
    assert!(updates[0]["message"].as_str().unwrap().contains("Failed to parse command"));
    // With nothing at work it is only said.
    wire.pi_says(json!({"type": "response", "command": "parse", "success": false, "error": "Failed to parse command: again"}));
    assert_eq!(kinds_of(&wire.updates()), ["notice"]);
    // And a compaction that waits for its answer is not given up for a line of that kind.
    let mut compacting = Wire::open();
    compacting.pi.ignores.insert("compact".into());
    compacting.prompts(3, "/compact");
    compacting.pi_says(json!({"type": "response", "command": "parse", "success": false, "error": "Failed to parse command"}));
    assert_eq!(compacting.answers(3), 0);
}

#[test]
fn a_prompt_that_pi_took_and_then_refused_fails_the_turn() {
    // An older pi answers `prompt` at once and says the refusal later, with the id of the command that was answered.
    let mut wire = at_work();
    let id = wire.commands_of("prompt")[0]["id"].clone();
    wire.pi_says(json!({"type": "response", "command": "prompt", "success": false, "error": "Model not found: x/y", "id": id}));
    assert_eq!(stop_words(wire.answer(3)), "failed(-32603): Model not found: x/y");
    assert_eq!(wire.answers(3), 1);
}

fn stop_words(result: Option<Result<Value, Failure>>) -> String {
    match result {
        Some(Ok(value)) => format!("ok: {value}"),
        Some(Err(failure)) => format!("failed({}): {}", failure.code, failure.message),
        None => "(not answered)".to_string(),
    }
}

#[test]
fn a_pi_that_answers_none_of_its_commands_costs_a_table_of_a_bounded_size() {
    let mut bridge = PiRpcBridge::new();
    let mut to = Outs::default();
    for _ in 0..(MOST_ASKED * 3) {
        bridge.ask(Asked::Quiet, json!({"type": "get_state"}), &mut to);
    }
    assert_eq!(bridge.asked.len(), MOST_ASKED);
    assert_eq!(to.pi.len(), MOST_ASKED * 3, "every command was written all the same");
}

#[test]
fn every_line_written_for_pi_is_one_line_of_json_with_an_id() {
    let mut wire = Wire::open();
    wire.asks(
        3,
        "session/prompt",
        json!({"sessionId": "s", "prompt": [{"type": "text", "text": "line one\nline two\r\nand \u{2028} and \u{2029} and \"quotes\" and \\"}]}),
    );
    wire.pi_says(agent_start());
    wire.asks(4, "_session/steering", json!({"sessionId": "s", "prompt": [{"type": "text", "text": "second\nmessage"}]}));
    wire.asks(5, "session/cancel", json!({"sessionId": "s"}));
    assert!(wire.wrote.len() >= 3);
    for command in &wire.wrote {
        let line = command.to_string();
        assert!(!line.contains('\n') && !line.contains('\r'), "a command is one line: {line:?}");
        assert!(command["type"].is_string() && command["id"].is_string(), "{line}");
    }
    assert_eq!(wire.commands_of("prompt")[0]["message"], "line one\nline two\r\nand \u{2028} and \u{2029} and \"quotes\" and \\", "and the words come back as they were");
    assert_eq!(wire.commands_of("steer")[0]["message"], "second\nmessage");
}

// ---- the program that ends, with the engine of a Thread at the other end

#[test]
fn a_pi_that_ends_in_the_middle_of_a_turn_ends_the_turn_with_a_failure() {
    let mut rig = Rig::new(Some("go"));
    rig.up();
    rig.talk.heard();
    rig.play(&[agent_start(), text_delta("half of it")]);
    rig.talk.ev(Ev::Gone(Some(1)));
    let told = rig.talk.heard();
    let ended = dones(&told);
    assert!(ended.iter().all(|(how, _)| *how == How::Failed), "{told:?}");
    assert!(!ended.is_empty() || told.iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. })), "the person is told: {told:?}");
}

#[test]
fn a_pi_that_ends_while_a_steered_message_waits_for_its_answer_does_not_lose_the_message() {
    let mut rig = Rig::new(Some("first"));
    rig.up();
    rig.talk.heard();
    rig.play(&[agent_start(), tool_start("t1", "read", json!({"path": "Cargo.lock"}))]);
    rig.pi.ignores.insert("steer".into());
    rig.talk.says(chat::Input::Say { text: "also check Cargo.toml".into(), files: vec![] });
    rig.serve();
    rig.talk.says(chat::Input::SendNow { at: 0, text: "also check Cargo.toml".into() });
    rig.serve();
    assert_eq!(rig.commands_of("steer").len(), 1, "the message was written for pi, and nobody answered");
    rig.talk.ev(Ev::Gone(Some(0)));
    let told = rig.talk.heard();
    let shown = format!("{told:?}");
    assert!(shown.contains("also check Cargo.toml"), "the message is still in the Thread: {shown}");
    assert!(dones(&told).iter().all(|(how, _)| *how != How::Fine), "{told:?}");
}

#[test]
fn what_pi_writes_on_its_error_output_is_a_diagnostic_and_never_a_record() {
    let mut rig = Rig::new(Some("go"));
    rig.up();
    rig.play(&[agent_start()]);
    rig.talk.heard();
    // A record that pi's error output happens to carry is a line of a log: it ends nothing and asks nothing.
    rig.talk.ev(Ev::Log(agent_settled().to_string()));
    rig.talk.ev(Ev::Log(json!({"type": "extension_ui_request", "id": "log1", "method": "confirm", "title": "Run it?"}).to_string()));
    rig.talk.ev(Ev::Log(json!({"type": "response", "command": "prompt", "success": false, "error": "from a log", "id": "c3"}).to_string()));
    assert!(rig.bridge.turn.is_some() && rig.bridge.streaming, "the turn is still open");
    let told = rig.talk.heard();
    assert!(told.iter().all(|event| !matches!(event, chat::Event::Ask { .. } | chat::Event::Done { .. })), "{told:?}");
    assert!(rig.commands_of("extension_ui_response").is_empty());
}

//! What `commands.rs` reads of what the server says of the modes and the commands, as plain functions: which messages are commands, the mode, the preset, the goal and the end of a command, each from the shapes that the
//! pages do not name and that are therefore read by their likely names, and what is made of a payload that has none of them. The real capture that is owed corrects the names; the tables here say what is read today.

use super::super::commands::Ended;
use super::*;

/// A message of the person's that is one block of words.
fn words(text: &str) -> Vec<Value> {
    vec![json!({"type": "text", "text": text})]
}

#[test]
fn a_message_is_a_command_only_when_it_is_one_block_that_begins_with_the_name_of_one() {
    let name = |text: &str| commands::typed(&words(text)).map(|typed| typed.name);
    assert_eq!(name("/compact"), Some("compact"));
    assert_eq!(name("/compact  keep the tests"), Some("compact"));
    assert_eq!(name("/compact\tkeep the tests"), Some("compact"));
    assert_eq!(name("/compact\nkeep the tests\nand the docs"), Some("compact"));
    assert_eq!(name("/goal"), Some("goal"));
    assert_eq!(name("/goal make the build green"), Some("goal"));
    assert_eq!(name("/permission strict"), Some("permission"));
    // `/plan` is the Mode control: the window sets it and says what follows as a message, so it is never a query of the bridge's own.
    for text in ["", "/", "//compact", "/ compact", " /compact", "please /compact", "compact", "/compaction", "/compact-now", "/Compact", "/COMPACT", "/goals", "/permissions", "/model", "/clear", "/plans", "/plan", "/plan write it down first"] {
        assert_eq!(name(text), None, "{text:?}");
    }
    // The line is what was typed, to the end of its last word.
    assert_eq!(commands::typed(&words("/compact keep the tests \n")), Some(commands::Typed { name: "compact", line: "/compact keep the tests".to_string() }));
    // Several blocks, a block that is not words, and none are not one command.
    assert_eq!(commands::typed(&[json!({"type": "text", "text": "/compact"}), json!({"type": "text", "text": "and this"})]), None);
    assert_eq!(commands::typed(&[json!({"type": "image", "data": "AAAA", "mimeType": "image/png"})]), None);
    assert_eq!(commands::typed(&[json!({"text": "/compact"})]), None);
    assert_eq!(commands::typed(&[]), None);
}

#[test]
fn the_two_modes_are_named_by_the_words_that_the_mode_control_uses_and_by_dsh_s_own_command() {
    assert_eq!(commands::plan_named("plan"), Some(true));
    assert_eq!(commands::plan_named("agent"), Some(false));
    for other in ["", "ask", "Plan", "default", "plan ", "code", "auto"] {
        assert_eq!(commands::plan_named(other), None, "{other:?}");
    }
    assert_eq!(commands::plan_line(true), "/plan");
    assert_eq!(commands::plan_line(false), "/plan off");
    assert!(commands::is_mode_option("mode") && !commands::is_mode_option("model") && !commands::is_mode_option(""));
}

#[test]
fn the_mode_that_a_plan_event_says_is_read_from_the_likely_fields_and_a_payload_that_says_none_says_nothing() {
    for (data, plan) in [
        (json!({"mode": "plan"}), Some(true)),
        (json!({"mode": "agent"}), Some(false)),
        (json!({"mode": " Plan "}), Some(true)),
        (json!({"to": "plan", "from": "agent"}), Some(true)),
        (json!({"next": "agent"}), Some(false)),
        (json!({"state": "off"}), Some(false)),
        (json!({"state": "on"}), Some(true)),
        (json!({"status": "exited"}), Some(false)),
        (json!({"enabled": true}), Some(true)),
        (json!({"active": false}), Some(false)),
        (json!({"planMode": true}), Some(true)),
        (json!({"plan": false}), Some(false)),
        (json!({"mode": "something else"}), None),
        (json!({"mode": "something else", "enabled": true}), None),
        (json!({"mode": 3}), None),
        (json!({"enabled": "yes"}), None),
        (json!({}), None),
        (json!(null), None),
        (json!([true]), None),
        (json!("plan"), None),
        (json!(true), None),
    ] {
        assert_eq!(commands::plan_of_event(&data), plan, "{data}");
    }
}

#[test]
fn the_preset_that_an_event_says_is_one_line_and_cut_and_an_event_that_names_none_says_nothing() {
    let preset = |data: Value| commands::preset_of_event(&data);
    assert_eq!(preset(json!({"preset": "strict"})), Some("strict".to_string()));
    assert_eq!(preset(json!({"name": "  read   only \n"})), Some("read only".to_string()));
    assert_eq!(preset(json!({"id": "a"})), Some("a".to_string()));
    assert_eq!(preset(json!({"value": "b"})), Some("b".to_string()));
    assert_eq!(preset(json!({"mode": "c"})), Some("c".to_string()));
    for data in [json!({"preset": ""}), json!({"preset": "  \n "}), json!({"preset": 3}), json!({"preset": null}), json!({}), json!(null), json!("strict"), json!(["strict"])] {
        assert_eq!(preset(data.clone()), None, "{data}");
    }
    let long = preset(json!({"preset": "x".repeat(500)})).expect("a long word is cut, not dropped");
    assert!(long.chars().count() <= 80, "{}", long.chars().count());
}

#[test]
fn the_goal_that_an_event_says_is_read_from_its_documented_fields_and_the_likely_ones_and_is_told_with_the_three_actions() {
    let goal = |id: &str, objective: &str, status: &str| Some(json!({"sessionUpdate": "goal_updated", "goal": {"id": id, "objective": objective, "status": status, "actions": ["pause", "resume", "clear"]}}));
    let gone = || Some(json!({"sessionUpdate": "goal_updated", "goal": null}));
    for (data, expected) in [
        // The documented shape: the operation that made the change, and the goal whole after it, its state in `phase`.
        (json!({"operation": "create", "goal": {"objective": "ship it", "phase": "active"}}), goal("goal", "ship it", "active")),
        (json!({"operation": "edit", "goal": {"objective": "ship it today", "phase": "active"}}), goal("goal", "ship it today", "active")),
        (json!({"operation": "pause", "goal": {"objective": "ship it", "phase": "paused"}}), goal("goal", "ship it", "paused")),
        (json!({"operation": "resume", "goal": {"objective": "ship it", "phase": "active"}}), goal("goal", "ship it", "active")),
        (json!({"operation": "block", "goal": {"objective": "ship it", "phase": "blocked", "blockedReason": {"message": "the key is missing"}}}), goal("goal", "ship it", "blocked")),
        (json!({"operation": "complete", "goal": {"objective": "ship it", "phase": "complete"}}), goal("goal", "ship it", "completed")),
        // The operation `clear` holds the goal that was cleared: it is the operation that says it is gone.
        (json!({"operation": "clear", "goal": {"objective": "ship it", "phase": "active"}}), gone()),
        (json!({"goal": {"id": "g1", "objective": "ship it", "status": "active"}}), goal("g1", "ship it", "active")),
        (json!({"objective": "ship it"}), goal("goal", "ship it", "active")),
        (json!({"goal": "ship it"}), goal("goal", "ship it", "active")),
        (json!({"text": "  ship\n it  ", "status": "running"}), goal("goal", "ship it", "active")),
        (json!({"title": "t", "state": "achieved"}), goal("goal", "t", "completed")),
        (json!({"goal": {"objective": "x", "status": "paused"}}), goal("goal", "x", "paused")),
        (json!({"goal": {"objective": "x", "status": "Complete"}}), goal("goal", "x", "completed")),
        (json!({"goal": null}), gone()),
        // The server's own record of a change names the operation and the phase of the goal whole after it; a clear still holds the goal that it cleared.
        (json!({"operation": "create", "goal": {"objective": "x", "phase": "active"}}), goal("goal", "x", "active")),
        (json!({"operation": "pause", "goal": {"objective": "x", "phase": "paused"}}), goal("goal", "x", "paused")),
        (json!({"operation": "block", "goal": {"objective": "x", "phase": "blocked"}}), goal("goal", "x", "blocked")),
        (json!({"operation": "complete", "goal": {"objective": "x", "phase": "complete"}}), goal("goal", "x", "completed")),
        (json!({"operation": "clear", "goal": {"objective": "x", "phase": "active"}}), gone()),
        (json!({"cleared": true}), gone()),
        (json!({"objective": "x", "status": "cleared"}), gone()),
        (json!({"objective": "x", "status": "Dropped"}), gone()),
        (json!({"objective": "x", "status": "canceled"}), gone()),
        (json!({}), None),
        (json!(null), None),
        (json!([1]), None),
        (json!("ship it"), None),
        (json!({"objective": ""}), None),
        (json!({"objective": "   "}), None),
        (json!({"objective": 5}), None),
        (json!({"goal": {}}), None),
    ] {
        assert_eq!(commands::goal_update(&data), expected, "{data}");
    }
    let long = commands::goal_update(&json!({"objective": "y".repeat(5000)})).expect("a long goal is cut, not dropped");
    assert!(long["goal"]["objective"].as_str().unwrap().chars().count() <= 600);
}

#[test]
fn how_a_command_ended_is_read_from_the_likely_shapes_and_nothing_else_is_a_failure() {
    let failed = |why: &str| Ended::Failed(why.to_string());
    let done = |words: Option<&str>| Ended::Done(words.map(str::to_string));
    for (data, expected) in [
        // The documented answer to a query for a command: how it came out is in `execution.result`; a result of kind `error` is the refusal, and the reason is its first line.
        (json!({"kind": "command", "execution": {"commandId": "c1", "result": {"kind": "text", "text": "compacted 40 messages"}}}), done(Some("compacted 40 messages"))),
        (json!({"kind": "command", "execution": {"commandId": "c1", "result": {"kind": "success"}}}), done(None)),
        (json!({"kind": "command", "execution": {"commandId": "c1", "result": {"kind": "error", "text": "no such preset\nthe presets are a and b"}}}), failed("no such preset")),
        (json!({"kind": "command", "execution": {"commandId": "c1", "result": {"kind": "error"}}}), failed("")),
        (json!({"kind": "prompt", "messageId": "m1"}), done(None)),
        // The notice that the activity of a query is over: the reason it finished, and the response.
        (json!({"sessionId": "s", "commandId": "c1", "finalResponse": "all kept", "finishReason": "completed"}), done(Some("all kept"))),
        (json!({"sessionId": "s", "commandId": "c1", "finalResponse": "the model failed", "finishReason": "error"}), failed("the model failed")),
        (json!({"finishReason": "failed"}), failed("")),
        (json!({}), done(None)),
        (json!(null), done(None)),
        (json!([]), done(None)),
        (json!({"stopReason": "end_turn"}), done(None)),
        (json!({"ok": true}), done(None)),
        (json!({"success": true, "message": "compacted"}), done(Some("compacted"))),
        (json!({"status": "ok", "output": "  strict  "}), done(Some("strict"))),
        (json!({"status": "completed"}), done(None)),
        (json!({"error": null}), done(None)),
        (json!("it is done"), done(Some("it is done"))),
        (json!({"error": "no such preset"}), failed("no such preset")),
        (json!({"error": {"message": "no such preset", "code": 3}}), failed("no such preset")),
        (json!({"error": {"code": 3}}), failed("")),
        (json!({"error": "   "}), failed("")),
        (json!({"ok": false}), failed("")),
        (json!({"ok": false, "message": "refused"}), failed("refused")),
        (json!({"success": false, "text": "refused"}), failed("refused")),
        (json!({"isError": true, "output": "refused"}), failed("refused")),
        (json!({"status": "error", "message": "refused"}), failed("refused")),
        (json!({"status": "failed"}), failed("")),
        (json!({"status": "failure", "error": "x"}), failed("x")),
    ] {
        assert_eq!(commands::ended(&data), expected, "{data}");
    }
    let long = commands::words_of(&json!({"output": "z".repeat(5000)})).expect("a long output is cut, not dropped");
    assert!(long.chars().count() <= 600);
    assert_eq!(commands::words_of(&json!({"output": "   "})), None);
    assert_eq!(commands::words_of(&json!({"finalResponse": " the whole answer "})), Some("the whole answer".to_string()));
    // A reason that a refusal gives is its first line, kept short.
    let reason = match commands::ended(&json!({"execution": {"result": {"kind": "error", "text": "q".repeat(5000)}}})) {
        Ended::Failed(reason) => reason,
        other => panic!("a result of kind error is a failure: {other:?}"),
    };
    assert!(!reason.is_empty() && reason.chars().count() <= 300, "{}", reason.chars().count());
}

#[test]
fn only_the_commands_that_have_no_row_of_their_own_say_what_they_printed() {
    assert!(commands::says_words("permission") && commands::says_words("goal"));
    assert!(!commands::says_words("compact") && !commands::says_words("plan") && !commands::says_words("anything"));
}

#[test]
fn a_command_that_dsh_did_not_take_is_said_with_its_name_and_the_reason_where_there_is_one() {
    let with = commands::refused_words("compact", "method not found");
    assert!(with.contains("/compact") && with.contains("method not found"), "{with}");
    let without = commands::refused_words("goal", "");
    assert!(without.contains("/goal") && !without.contains(": "), "{without}");
}

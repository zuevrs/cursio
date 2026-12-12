//! What Grok's card reads of a fire of its schedule. The frames are the real ones: Grok Build 1.0.89 told each fire of `/loop 1m say ok` with the notice `_x.ai/scheduled_task_fired` and, right after it,
//! spawned the helper that runs the fire with `subagent_spawned`, whose `description` begins `loop: `. The whole wire (cut to its first fire) is `traces/grok/grok_loop.jsonl`, which `acp::trace_tests`
//! replays; the rest are the shapes that look like it and are not read.

use super::cursor::kind::{ProgramKind, forced};
use super::{VendorId, VendorRpcAction};
use serde_json::{Value, json};

const FIRE: &str = "_x.ai/scheduled_task_fired";

fn read(method: &str, id: Option<&Value>, params: &Value) -> Option<VendorRpcAction> {
    VendorId::Grok.spec().acp_quirks.handle_custom_rpc(method, id, params)
}

fn is_turn(card: VendorId, description: &str) -> bool {
    card.spec().acp_quirks.is_scheduled_turn(description)
}

/// The params of the real notice (ids as the trace has them).
fn real_fire() -> Value {
    json!({
        "sessionId": "grok-sess-1",
        "update": {
            "sessionUpdate": "scheduled_task_fired",
            "task_id": "task-1",
            "prompt": "Say ok. Report exactly one line: ok. Do no checks, run no commands, poll nothing. Stop immediately after reporting.",
            "human_schedule": "every 1 minute",
            "next_fire_at": "2026-12-06T00:48:50.822305+00:00",
            "subagent_id": "grok-sess-2"
        },
        "_meta": {"eventId": "grok-sess-1-3681", "agentTimestampMs": 1796518070822_u64, "x.ai/schedulerGeneration": "id-4", "x.ai/schedulerRevision": 2}
    })
}

#[test]
fn the_real_notice_of_a_fire_tells_the_session_that_it_came_on_and_nothing_else() {
    assert_eq!(read(FIRE, None, &real_fire()), Some(VendorRpcAction::TaskFired { session: "grok-sess-1".into() }));
}

#[test]
fn a_fire_in_any_other_shape_is_not_read() {
    let with = |key: &str, value: Value| {
        let mut params = real_fire();
        params[key] = value;
        params
    };
    let without = |key: &str| {
        let mut params = real_fire();
        params.as_object_mut().expect("an object").remove(key);
        params
    };
    let update_with = |key: &str, value: Value| {
        let mut params = real_fire();
        params["update"][key] = value;
        params
    };
    let cases = [
        ("no session", without("sessionId")),
        ("an empty session", with("sessionId", json!(""))),
        ("a blank session", with("sessionId", json!("  \t"))),
        ("a session that is a number", with("sessionId", json!(7))),
        ("a session that is a list", with("sessionId", json!(["grok-sess-1"]))),
        ("no update", without("update")),
        ("an update that is no object", with("update", json!("scheduled_task_fired"))),
        ("an update of another kind", update_with("sessionUpdate", json!("scheduled_task_created"))),
        ("an update with no kind", update_with("sessionUpdate", Value::Null)),
        ("an update whose kind is no word", update_with("sessionUpdate", json!(["scheduled_task_fired"]))),
        ("a kind in other letters", update_with("sessionUpdate", json!("Scheduled_Task_Fired"))),
    ];
    for (name, params) in cases {
        assert_eq!(read(FIRE, None, &params), None, "{name}");
    }
    assert_eq!(read(FIRE, None, &Value::Null), None, "params that are nothing");
    assert_eq!(read(FIRE, None, &json!([real_fire()])), None, "params that are a list");
}

#[test]
fn only_the_notice_of_that_name_is_a_fire() {
    // A request of that name has somebody to answer it, which no fire has: it is not read, and the engine refuses it as it refuses any method that it does not do.
    assert_eq!(read(FIRE, Some(&json!(7)), &real_fire()), None);
    assert_eq!(read(FIRE, Some(&json!("r-1")), &real_fire()), None);
    for method in ["x.ai/scheduled_task_fired", "_x.ai/scheduled_task_fire", "_x.ai/scheduled_task_fired ", "_X.AI/SCHEDULED_TASK_FIRED", "scheduled_task_fired", "session/update", "_x.ai/session_notification", ""] {
        assert_eq!(read(method, None, &real_fire()), None, "{method:?}");
    }
}

#[test]
fn the_questions_of_grok_are_read_as_before() {
    let question = json!({"sessionId": "grok-sess-1", "questions": [{"question": "Which one?", "options": [{"label": "A"}, {"label": "B"}]}]});
    assert!(matches!(read("_x.ai/ask_user_question", Some(&json!(3)), &question), Some(VendorRpcAction::Form { card: VendorId::Grok, .. })));
    assert_eq!(read("_x.ai/ask_user_question", None, &question), None, "a notice of that name has nobody to answer");
}

#[test]
fn the_helper_that_runs_a_fire_is_known_by_the_words_that_its_description_begins_with() {
    // The description of the real helper: `loop: `, the first words of the task as far as the program cut them (with the ellipsis it puts), and how often it runs.
    assert!(is_turn(VendorId::Grok, "loop: Say ok. Report exactly one line: ok. Do no checks, run no co\u{2026} (every 1 minute)"));
    assert!(is_turn(VendorId::Grok, "loop: x"));
    assert!(is_turn(VendorId::Grok, "loop: "));
}

#[test]
fn words_that_only_look_like_the_words_of_a_fire_are_the_words_of_an_ordinary_helper() {
    for description in [
        "",
        "loop:",
        "loop:x",
        "Loop: x",
        "LOOP: x",
        " loop: x",
        "\tloop: x",
        "a loop: x",
        "the loop: x",
        "loops: x",
        "loop : x",
        "loop; x",
        "goal p\u{2026}",
        "general-purpose",
        "Explore the repository and say how the loop: works",
    ] {
        assert!(!is_turn(VendorId::Grok, description), "{description:?}");
    }
}

// Mended to the new fact: Cursor Agent's card says it too where its program is the unified one, which is Grok's own (the next tests); no other agent does, and Cursor Agent does not where its program is not known.
#[test]
fn no_other_agent_has_such_a_turn_and_cursor_agent_has_it_only_on_the_program_that_is_groks() {
    for card in VendorId::ALL {
        if card != VendorId::Grok {
            assert!(!is_turn(card, "loop: Say ok. (every 1 minute)"), "{card:?}");
        }
    }
    for kind in [ProgramKind::Legacy, ProgramKind::Unknown] {
        let _is = forced(kind);
        assert!(!is_turn(VendorId::Cursor, "loop: Say ok. (every 1 minute)"), "{kind:?}");
    }
}

#[test]
fn the_helper_that_runs_a_fire_is_the_loops_turn_for_cursor_agent_where_its_program_is_the_unified_one() {
    let _is = forced(ProgramKind::Unified);
    assert!(is_turn(VendorId::Cursor, "loop: Say ok. Report exactly one line: ok. Do no checks, run no co\u{2026} (every 1 minute)"));
    assert!(is_turn(VendorId::Cursor, "loop: x"));
    for description in ["", "loop:", "Loop: x", " loop: x", "a loop: x", "general-purpose"] {
        assert!(!is_turn(VendorId::Cursor, description), "{description:?}");
    }
}

#[test]
fn cursor_agents_card_reads_the_real_notice_of_a_fire_as_grok_reads_it_and_no_other_shape() {
    let by = |card: VendorId, method: &str, id: Option<&Value>, params: &Value| card.spec().acp_quirks.handle_custom_rpc(method, id, params);
    assert_eq!(by(VendorId::Cursor, FIRE, None, &real_fire()), Some(VendorRpcAction::TaskFired { session: "grok-sess-1".into() }));
    let cut = json!({"sessionId": "grok-sess-1", "update": {"sessionUpdate": "scheduled_task_created"}});
    let no_session = json!({"update": {"sessionUpdate": "scheduled_task_fired"}});
    for (method, id, params) in [
        (FIRE, Some(json!(7)), real_fire()),
        ("x.ai/scheduled_task_fired", None, real_fire()),
        (FIRE, None, cut),
        (FIRE, None, no_session),
    ] {
        assert_eq!(by(VendorId::Cursor, method, id.as_ref(), &params), by(VendorId::Grok, method, id.as_ref(), &params), "{method:?} {params}");
        assert_eq!(by(VendorId::Cursor, method, id.as_ref(), &params), None, "{method:?} {params}");
    }
}

//! An update of a kind that nothing in the program has a name for was dropped with no sign. It is counted by name now (`engine/unheard.rs`; the window's log says it
//! the first time and at each power of ten), and nothing that is drawn is changed by it.

use super::*;

#[test]
fn an_update_of_a_kind_that_nothing_reads_is_counted_by_name_and_draws_nothing() {
    let mut talk = thread();
    for number in 0..3 {
        talk.update(json!({"sessionUpdate": "helper_settled", "helperId": format!("h{number}")}));
    }
    talk.update(json!({"sessionUpdate": "loop_woke", "reason": "a timer"}));
    let told = talk.heard();
    assert_eq!(talk.engine.unheard_kinds(), [("helper_settled".to_string(), 3), ("loop_woke".to_string(), 1)]);
    assert!(
        !told.iter().any(|event| matches!(event, chat::Event::Note { .. } | chat::Event::Subagents { .. })),
        "an update that nothing reads is no row and no note: {told:?}"
    );
}

#[test]
fn the_kinds_that_the_engine_reads_and_that_real_agents_send_are_not_counted() {
    let mut talk = thread();
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Reading it now."}}));
    talk.update(json!({"sessionUpdate": "usage_update", "used": 1200, "size": 200000}));
    talk.update(json!({"sessionUpdate": "available_commands_update", "availableCommands": []}));
    // Grok's bookkeeping of a turn and of a question: seen in the real runs, drawn as no row.
    for kind in ["turn_completed", "response_completed", "pending_interaction", "interaction_resolved", "session_summary_generated", "tool_call_delta_chunk"] {
        talk.update(json!({"sessionUpdate": kind}));
    }
    talk.heard();
    let counted = talk.engine.unheard_kinds();
    assert!(counted.is_empty(), "a kind that is read, or that real agents send, was counted as new: {counted:?}");
}

#[test]
fn an_update_with_no_kind_and_an_update_with_an_odd_name_are_told_as_what_they_are() {
    let mut talk = thread();
    talk.update(json!({"content": {"type": "text", "text": "no kind here"}}));
    talk.update(json!({"sessionUpdate": "/Users/someone/private path"}));
    talk.update(json!({"sessionUpdate": "x.ai/loop"}));
    talk.heard();
    assert_eq!(talk.engine.unheard_kinds(), [("(an odd name)".to_string(), 2)], "no kind is no kind to count, and a name that is no word is never said as it is");
}

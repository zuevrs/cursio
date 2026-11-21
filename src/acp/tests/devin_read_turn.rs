//! A turn of the real Devin CLI that read a file over ACP (3000.14.30821, 2026-11-21, through a local router, no account of anybody's): the call was a `tool_call` of kind `read` titled `Read file`,
//! then three `tool_call_update`, and the run asked for no permission. The frames of that run are not kept where this repository can read them, so the lines below are the SHAPE that was told,
//! built by hand: every field beyond the kind, the title, the three updates and the missing ask (the id, the statuses, the path, the words of the content) is an assumption. What the test pins is
//! what the card says in `acp_quirks`: nothing in such a turn needs a quirk, so the engine tells the call as it tells any agent's, one row that began as a read and ended well, and no question for the
//! person. How Devin words a COMMAND's result was not in that turn, and nothing here says it.

use super::*;

fn devin_command() -> Vec<String> {
    crate::vendors::VendorId::Devin.spec().default_acp_command.expect("a card with a command to start it").split_whitespace().map(str::to_string).collect()
}

#[test]
fn the_card_keeps_the_default_wording_of_tool_results_because_the_read_that_was_seen_needed_no_quirk() {
    assert!(
        std::ptr::addr_eq(crate::vendors::VendorId::Devin.spec().acp_quirks, &crate::vendors::NO_QUIRKS as &dyn crate::vendors::VendorAcpQuirks),
        "a quirk is added when a turn shows a wording that the default cannot read, and the one turn seen showed none"
    );
}

#[test]
fn a_read_in_the_shape_that_the_real_devin_made_is_told_as_one_row_that_began_and_ended_well_and_asks_nothing() {
    let mut talk = Talk::new(Options { command: devin_command(), ..chatty() });
    talk.up();
    talk.says(chat::Input::Say { text: "read notes.txt".into(), files: Vec::new() });
    talk.heard();
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "call-1", "title": "Read file", "kind": "read", "status": "pending",
        "locations": [{"path": "/tmp/devin-project/notes.txt"}], "rawInput": {"file_path": "/tmp/devin-project/notes.txt"}
    }));
    let mut told = talk.heard();
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "call-1", "status": "in_progress"}));
    talk.update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "call-1", "status": "in_progress",
        "content": [{"type": "content", "content": {"type": "text", "text": "hello"}}]
    }));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "call-1", "status": "completed"}));
    told.extend(talk.heard());
    let began: Vec<(String, String)> = told
        .iter()
        .filter_map(|event| match event {
            chat::Event::ToolBegan { title, kind, .. } => Some((title.clone(), kind.clone())),
            _ => None,
        })
        .collect();
    let ended: Vec<bool> = told
        .iter()
        .filter_map(|event| match event {
            chat::Event::ToolEnded { ok, .. } => Some(*ok),
            _ => None,
        })
        .collect();
    assert_eq!(began.len(), 1, "one row begins: {told:?}");
    assert_eq!(began[0].1, "read", "it is a read: {began:?}");
    assert_eq!(ended, [true], "and it ends well, once, whatever the three updates were: {told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "a read that Devin made asked nothing, and nothing asks the person: {told:?}");
}

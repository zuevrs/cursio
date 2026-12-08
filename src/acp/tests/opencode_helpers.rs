//! The helpers of OpenCode 2 (2.4.4, its `subagent` tool; the frames below are the ones of a real run, with the paths shortened).
//!
//! The call that starts a helper begins with no input, goes on with the input (`agent`, `description`, `prompt`) and ends at once, with the helper's session in `rawOutput.metadata.sessionID`
//! and none of the input: the helper runs on, and what it does is told as updates of the SESSION OF THE TURN, each marked in `_meta` with the helper's session (`opencode/child-session`) and,
//! for a call, named `ses_X:call_Y`. The Thread has to say which helper the row is (the agent and what it was sent to do), put each step under that row, and keep the helper's own words from being the agent's
//! (they are rows of the card: `helper_words_opencode`).

use super::*;

const OPENCODE: [&str; 2] = ["opencode", "acp"];
pub(super) const HELPER: &str = "ses_dbed34b32ffe43XSRhZgcHluc6";
pub(super) const CALL: &str = "call_b7c84e37b7ef4766826f684d";
const STEP: &str = "ses_dbed34b32ffe43XSRhZgcHluc6:call_cc55f011fe8f47be81c28b2c";

/// A Thread of OpenCode, up and at work on one message.
pub(super) fn at_work() -> Talk {
    let mut talk = Talk::new(Options { command: OPENCODE.iter().map(|word| word.to_string()).collect(), ..chatty() });
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "start a helper that reads notes.txt".into(), files: vec![] });
    talk.heard();
    talk
}

/// What the helper's updates carry besides: the helper's session, the session that began it, how deep it is and what it is called.
pub(super) fn marked(mut update: Value) -> Value {
    update["_meta"] = json!({"opencode/child-session": {"id": HELPER, "parentID": "ses_dbed3abc3ffeXI91svV33Tfol9", "depth": 1, "title": "Read first line of notes.txt"}});
    update
}

/// The call that starts a helper, as the three updates of the real run said it, and what the window was told of them.
pub(super) fn starts_a_helper(talk: &mut Talk) -> Vec<chat::Event> {
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": CALL, "name": "subagent", "title": "subagent", "kind": "think", "status": "pending", "locations": [], "rawInput": {}}));
    let mut told = talk.heard();
    talk.update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": CALL, "status": "in_progress", "kind": "think", "title": "subagent", "locations": [],
        "rawInput": {"agent": "explore", "description": "Read first line of notes.txt", "prompt": "Read the file notes.txt in the directory /work and report its first line exactly as it appears."},
    }));
    told.extend(talk.heard());
    talk.update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": CALL, "status": "completed", "locations": [],
        "content": [{"type": "content", "content": {"type": "text", "text": "The subagent is working in the background."}}],
        "rawOutput": {"metadata": {"sessionID": HELPER, "status": "running", "truncated": false}},
    }));
    told.extend(talk.heard());
    told
}

/// The three updates of a read that the helper makes, each marked as its own.
fn reads_in_the_helper(talk: &mut Talk, id: &str, marks: bool) -> Vec<chat::Event> {
    let wrap = |update: Value| if marks { marked(update) } else { update };
    talk.update(wrap(json!({"sessionUpdate": "tool_call", "toolCallId": id, "name": "read", "title": "Read first line of notes.txt: read", "kind": "read", "status": "pending", "locations": [], "rawInput": {}})));
    talk.update(wrap(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": id, "status": "in_progress", "kind": "read", "title": "Read first line of notes.txt: read",
        "locations": [{"path": "/work/notes.txt"}], "rawInput": {"path": "/work/notes.txt", "limit": 5},
    })));
    talk.update(wrap(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed", "locations": [{"path": "/work/notes.txt"}],
        "content": [{"type": "content", "content": {"type": "text", "text": "Read file /work/notes.txt, lines 1-3\n1: alpha one\n2: beta two\n3: gamma three"}}],
        "rawOutput": {"metadata": {"truncated": false}},
    })));
    talk.heard()
}

/// How the window was last told that the call `id` began: its title, kind, parent and agent.
pub(super) fn last_began(told: &[chat::Event], id: &str) -> Option<(String, String, Option<String>, Option<String>)> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::ToolBegan { id: said, title, kind, parent, agent, .. } if said == id => Some((title.clone(), kind.clone(), parent.clone(), agent.clone())),
        _ => None,
    })
}

fn ended_ok(told: &[chat::Event], id: &str) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::ToolEnded { id: said, ok: true, .. } if said == id))
}

fn words_of_the_agent(told: &[chat::Event]) -> Vec<&chat::Event> {
    told.iter().filter(|event| matches!(event, chat::Event::Thought { .. } | chat::Event::Said { .. })).collect()
}

#[test]
fn the_call_that_starts_a_helper_of_opencode_2_is_a_helper_row_with_its_agent_and_what_it_was_sent_to_do() {
    let mut talk = at_work();
    let told = starts_a_helper(&mut talk);
    assert_eq!(
        last_began(&told, CALL),
        Some(("Read first line of notes.txt".to_string(), "subagent".to_string(), None, Some("explore".to_string()))),
        "the first update has no input, so the row learns its agent from the second and is named by what the helper was sent to do: {told:?}"
    );
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Assigned { id, text } if id == CALL && text.contains("notes.txt"))),
        "the card that rests on its row holds what the helper was sent to do: {told:?}"
    );
    // Mended to the new fact (the real wire says `running` in the result of the call): the call is answered at once but the helper is at work, so the call does not end and the launch note is no output of the row.
    assert!(!told.iter().any(|event| matches!(event, chat::Event::ToolEnded { id, .. } if id == CALL)), "the call is the helper at work, not its end: {told:?}");
    assert!(!format!("{told:?}").contains("working in the background"), "the launch note is no output of the row: {told:?}");
    // The helper is in the roster by its own session, with the agent that its input named, though the update that says the session has no input.
    let roster = told.iter().rev().find_map(|event| match event {
        chat::Event::Subagents { items } => Some(items.clone()),
        _ => None,
    });
    let roster = roster.unwrap_or_else(|| panic!("the window was told the helpers: {told:?}"));
    let helper = roster.iter().find(|item| item.id == HELPER).unwrap_or_else(|| panic!("the helper's session is its id: {roster:?}"));
    assert_eq!(helper.agent, "explore", "{helper:?}");
    assert_eq!(helper.description, "Read first line of notes.txt", "{helper:?}");
    assert_eq!(helper.parent_call.as_deref(), Some(CALL), "{helper:?}");
    assert!(helper.detached && helper.status == plan::AgentStatus::Running, "the helper runs apart from the turn and is at work: {helper:?}");
}

#[test]
fn the_steps_that_a_helper_of_opencode_2_takes_sit_under_the_call_that_started_it_and_its_own_words_are_not_the_agents() {
    let mut talk = at_work();
    starts_a_helper(&mut talk);
    talk.update(marked(json!({
        "sessionUpdate": "agent_thought_chunk", "messageId": "msg_2412cb5310010U7fJHy3QEuCpX:reasoning:0",
        "content": {"type": "text", "text": "The user wants me to read notes.txt in /work and report its first line exactly."},
    })));
    talk.update(marked(json!({"sessionUpdate": "agent_message_chunk", "messageId": "msg_2412cb5310010U7fJHy3QEuCpX", "content": {"type": "text", "text": "alpha one"}})));
    let told = reads_in_the_helper(&mut talk, STEP, true);
    assert!(words_of_the_agent(&told).is_empty(), "the helper's thoughts and words are its own and are not the agent's: {told:?}");
    let (_, kind, parent, agent) = last_began(&told, STEP).unwrap_or_else(|| panic!("the step is a row: {told:?}"));
    assert_eq!(parent.as_deref(), Some(CALL), "the step is a step of the call that started its helper: {told:?}");
    assert_eq!((kind.as_str(), agent), ("read", None), "a step is the call that it is, and no helper: {told:?}");
    assert!(ended_ok(&told, STEP), "{told:?}");
    // What the agent itself says and does afterwards is not the helper's: no mark, no parent, and its words are its own.
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "messageId": "msg_2412cb501001LNnOJck1Dt75Ry", "content": {"type": "text", "text": "The subagent is launched in the background."}}));
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "call_f9c51bec36aa4799a847f4d3", "name": "shell", "title": "shell", "kind": "execute", "status": "pending", "locations": [], "rawInput": {}}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text.contains("launched in the background"))), "{told:?}");
    let (_, kind, parent, _) = last_began(&told, "call_f9c51bec36aa4799a847f4d3").unwrap_or_else(|| panic!("the agent's own call is a row: {told:?}"));
    assert_eq!((kind.as_str(), parent), ("execute", None), "{told:?}");
}

#[test]
fn a_step_that_says_its_helper_only_in_its_id_is_a_step_of_that_helper_too() {
    // Hostile: the mark may be left off an update that the id names; and an id that is not a session's before a colon names no helper.
    let mut talk = at_work();
    starts_a_helper(&mut talk);
    let told = reads_in_the_helper(&mut talk, STEP, false);
    let (_, _, parent, _) = last_began(&told, STEP).unwrap_or_else(|| panic!("the step is a row: {told:?}"));
    assert_eq!(parent.as_deref(), Some(CALL), "{told:?}");
    let told = reads_in_the_helper(&mut talk, "shell:call_1", false);
    let (_, _, parent, _) = last_began(&told, "shell:call_1").unwrap_or_else(|| panic!("a row: {told:?}"));
    assert_eq!(parent, None, "a colon in an id is no helper: {told:?}");
}

#[test]
fn a_step_of_a_helper_that_no_call_here_started_is_a_row_of_its_own_and_nothing_breaks() {
    // The call that started the helper came in a turn that this window did not see (a session that was gone back to, a helper of an earlier run): the step is still said, as a plain row.
    let mut talk = at_work();
    let told = reads_in_the_helper(&mut talk, STEP, true);
    let (_, kind, parent, _) = last_began(&told, STEP).unwrap_or_else(|| panic!("the step is a row: {told:?}"));
    assert_eq!((kind.as_str(), parent), ("read", None), "{told:?}");
    assert!(ended_ok(&told, STEP), "{told:?}");
}

#[test]
fn the_call_of_a_helper_that_has_no_session_to_say_is_the_row_it_was_and_its_end_has_no_input_to_put_back() {
    // Hostile: a call that ends with no `metadata.sessionID` (the helper could not start) and no input before it is no helper in the roster, and nothing is put into it.
    let mut talk = at_work();
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": CALL, "name": "subagent", "title": "subagent", "kind": "think", "status": "pending", "rawInput": {}}));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": CALL, "status": "failed", "content": [{"type": "content", "content": {"type": "text", "text": "No such agent: explore"}}], "rawOutput": {"metadata": {}, "error": "No such agent: explore"}}));
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Subagents { items } if !items.is_empty())), "no helper started, so none is listed: {told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::ToolEnded { id, ok: false, .. } if id == CALL)), "{told:?}");
}

#[test]
fn the_1_line_says_its_helper_as_it_did_and_the_2_line_in_its_own_spelling_and_only_where_the_input_names_an_agent() {
    // The 1 line: `subagent_type` in the input, `sessionId` in the result.
    let one = json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "call_1", "status": "completed",
        "rawInput": {"subagent_type": "general", "description": "Count the files", "prompt": "Count the files."},
        "rawOutput": {"metadata": {"sessionId": "ses_old1", "truncated": false}},
    });
    let found = crate::vendors::extract_task_subagent(&one, one.get("rawOutput")).expect("the 1 line's helper");
    assert_eq!((found[0].id.as_str(), found[0].agent.as_str(), found[0].description.as_str()), ("ses_old1", "general", "Count the files"));
    // The 2 line: `agent` in the input, `sessionID` in the result, and the helper's own `status` is `running` while the call is over.
    let two = json!({
        "sessionUpdate": "tool_call_update", "toolCallId": CALL, "status": "completed",
        "rawInput": {"agent": "explore", "description": "Read first line of notes.txt", "prompt": "Read it."},
        "rawOutput": {"metadata": {"sessionID": HELPER, "status": "running", "truncated": false}},
    });
    let found = crate::vendors::extract_task_subagent(&two, two.get("rawOutput")).expect("the 2 line's helper");
    assert_eq!((found[0].id.as_str(), found[0].agent.as_str(), found[0].parent_call.as_deref()), (HELPER, "explore", Some(CALL)));
    // Mended to the new fact: the result's own `status` is `running`, so the helper is at work and runs apart from the turn though the call is over (the row used to follow the call and said Completed).
    assert_eq!((found[0].status, found[0].detached), (plan::AgentStatus::Running, true), "the helper is at work: nothing says when it ends");
    // Hostile: a `sessionID` in the result of a call that names no agent is some other tool's, and no helper.
    let other = json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "call_2", "status": "completed",
        "rawInput": {"command": "ls"}, "rawOutput": {"metadata": {"sessionID": "ses_other", "truncated": false}},
    });
    assert!(crate::vendors::extract_task_subagent(&other, other.get("rawOutput")).is_none());
    let bare = json!({"sessionUpdate": "tool_call_update", "toolCallId": "call_3", "status": "completed", "rawOutput": {"metadata": {"sessionID": "ses_other"}}});
    assert!(crate::vendors::extract_task_subagent(&bare, bare.get("rawOutput")).is_none());
}

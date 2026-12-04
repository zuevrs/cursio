//! b1518: a helper of Codex, told in the standard form of subagent sessions. Codex's adapter (`codex-acp` 2.6.0) announces each child session with `subagent_update`
//! on the session of its parent before a word of the child comes, and says where the child is the same way. The frames below are the ones that its `index.js` builds
//! (`ensureAnnounced`, `publishCancellation`, `updateSubagentState`; a child's session is `ROOT:subagent:THREAD` whoever its parent is). A real Codex 0.166 had the
//! child's own calls read all along (they come on the child's session and the Thread puts each under the id of that session), so the Thread drew a helper's commands
//! among the parent's rows with no card, no name and no place in the roster or the rail; the announcement is what makes the card now. No real agent runs.

use super::*;

const CHILD: &str = "s1:subagent:019a1b2c-7d3e";
const GRANDCHILD: &str = "s1:subagent:019a1b2d-0001";

fn codex() -> Vec<String> {
    vec!["npx".into(), "-y".into(), "@agentclientprotocol/codex-acp".into()]
}

/// A Codex Thread whose turn is at work (its prompt is the first thing sent), and the log of what a window was told of it.
fn at_work() -> (Talk, chat::ChatLog) {
    let mut talk = Talk::new(Options { command: codex(), prompt: Some("look at the tests with a helper".into()), ..chatty() });
    talk.up();
    let mut log = chat::ChatLog::default();
    for event in talk.heard() {
        log.apply(event);
    }
    (talk, log)
}

/// What the window was told since, kept in its log and returned.
fn news(talk: &mut Talk, log: &mut chat::ChatLog) -> Vec<chat::Event> {
    let told = talk.heard();
    for event in &told {
        log.apply(event.clone());
    }
    told
}

/// `ensureAnnounced`: the first word of a child, on the session of its parent: a name that the adapter takes from the agent's path and the role.
fn announced(child: &str, name: &str, role: &str) -> Value {
    json!({"sessionUpdate": "subagent_update", "sessionId": child, "capabilities": {}, "title": name, "description": role})
}

/// `updateSubagentState`: where a child is.
fn standing(child: &str, state: Value) -> Value {
    json!({"sessionUpdate": "subagent_update", "sessionId": child, "state": state})
}

fn finished(id: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed"})
}

fn tool<'a>(log: &'a chat::ChatLog, id: &str) -> &'a chat::Tool {
    log.items
        .iter()
        .find_map(|item| match item {
            chat::Item::Tool(tool) if tool.id == id => Some(tool),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the log has no call {id}: {:?}", log.items))
}

fn cards(told: &[chat::Event]) -> Vec<&chat::Event> {
    told.iter().filter(|event| matches!(event, chat::Event::ToolBegan { kind, .. } if kind == "subagent")).collect()
}

#[test]
fn a_helper_that_codex_announces_is_a_card_with_its_name_and_its_kind_and_a_place_in_the_roster() {
    let (mut talk, mut log) = at_work();
    news(&mut talk, &mut log);
    talk.update(announced(CHILD, "hubble", "explorer"));
    // `publishCancellation` says that the child can be cancelled, and `updateSubagentState` that it works: neither makes a second card.
    talk.update(json!({"sessionUpdate": "subagent_update", "sessionId": CHILD, "capabilities": {"cancel": {}}}));
    talk.update(standing(CHILD, json!({"state": "running"})));
    let told = news(&mut talk, &mut log);
    let made = cards(&told);
    assert_eq!(made.len(), 1, "one card for the child, made by its announcement: {told:?}");
    match made[0] {
        chat::Event::ToolBegan { id, title, parent, agent, .. } => {
            assert_eq!((id.as_str(), title.as_str(), agent.as_deref()), (CHILD, "hubble", Some("explorer")));
            assert_eq!(parent, &None, "the Thread's own session said it");
        }
        other => panic!("a card: {other:?}"),
    }
    assert!(tool(&log, CHILD).starts_child(), "a call that starts a child is what its steps nest under");
    assert_eq!(tool(&log, CHILD).state, chat::ToolState::Running);
    let roster: Vec<(&str, &str, &str, plan::AgentStatus)> =
        log.subagents.iter().map(|sub| (sub.id.as_str(), sub.agent.as_str(), sub.description.as_str(), sub.status)).collect();
    assert_eq!(roster, [(CHILD, "explorer", "hubble", plan::AgentStatus::Running)]);
    // The rail is told of it as it is told of any helper, once for the announcement and once for the state.
    let notes: Vec<_> = talk.told.iter().filter_map(|told| told.subagent.as_ref()).collect();
    assert!(notes.iter().all(|note| note.id == CHILD && note.name.as_deref() == Some("explorer") && !note.done), "{notes:?}");
    assert!(!notes.is_empty(), "{:?}", talk.told);
}

#[test]
fn the_calls_of_the_helper_are_steps_of_its_card_and_its_idle_state_ends_the_card() {
    let (mut talk, mut log) = at_work();
    news(&mut talk, &mut log);
    talk.update(announced(CHILD, "hubble", "explorer"));
    talk.update(standing(CHILD, json!({"state": "running"})));
    in_session(&mut talk, CHILD, call("c1", "Run find . -name '*.rs'", "execute", "in_progress"));
    in_session(&mut talk, CHILD, finished("c1"));
    news(&mut talk, &mut log);
    assert_eq!(tool(&log, "c1").parent.as_deref(), Some(CHILD), "the helper's command is a step of its card");
    assert_eq!(tool(&log, CHILD).state, chat::ToolState::Running, "it has not said that it is done");
    talk.update(standing(CHILD, json!({"state": "idle", "stopReason": "end_turn"})));
    // The adapter says it again as the state is read again: the card is closed once.
    talk.update(standing(CHILD, json!({"state": "idle", "stopReason": "end_turn"})));
    let told = news(&mut talk, &mut log);
    assert_eq!(tool(&log, CHILD).state, chat::ToolState::Done);
    assert_eq!(told.iter().filter(|event| matches!(event, chat::Event::ToolEnded { id, .. } if id == CHILD)).count(), 1, "{told:?}");
    assert_eq!(log.subagents.iter().map(|sub| sub.status).collect::<Vec<_>>(), [plan::AgentStatus::Completed]);
    assert!(talk.told.iter().filter_map(|told| told.subagent.as_ref()).next_back().is_some_and(|note| note.done), "{:?}", talk.told);
}

/// b2664: a helper that Codex sets to work again (`running` after `idle`: its parent sent it more to do) is at work in its card again. The roster said so
/// already, and the card, which the first `idle` had closed, stayed done: a call that has ended is not begun again by being told of (`Event::ToolBegan`
/// leaves its state alone), and the one thing that sets a card to work again is the roster (`Event::Subagents`), which keyed the Codex form's card by
/// nothing.
#[test]
fn a_helper_that_codex_sets_to_work_again_is_at_work_in_its_card_again() {
    let (mut talk, mut log) = at_work();
    news(&mut talk, &mut log);
    talk.update(announced(CHILD, "hubble", "explorer"));
    talk.update(standing(CHILD, json!({"state": "idle", "stopReason": "end_turn"})));
    news(&mut talk, &mut log);
    assert_eq!(tool(&log, CHILD).state, chat::ToolState::Done, "its first piece of work is over");
    // The parent sends it more, in the same turn: the adapter says that it works.
    talk.update(standing(CHILD, json!({"state": "running"})));
    news(&mut talk, &mut log);
    assert_eq!(log.subagents.iter().map(|sub| sub.status).collect::<Vec<_>>(), [plan::AgentStatus::Running], "the roster has it at work");
    assert_eq!(tool(&log, CHILD).state, chat::ToolState::Running, "and so has its card");
    // It ends again: the card is closed again, once, and no second card was made for it.
    talk.update(standing(CHILD, json!({"state": "idle", "stopReason": "end_turn"})));
    let told = news(&mut talk, &mut log);
    assert_eq!(tool(&log, CHILD).state, chat::ToolState::Done);
    assert_eq!(told.iter().filter(|event| matches!(event, chat::Event::ToolEnded { id, .. } if id == CHILD)).count(), 1, "{told:?}");
    assert_eq!(log.items.iter().filter(|item| matches!(item, chat::Item::Tool(tool) if tool.id == CHILD)).count(), 1, "one card for the helper in the turn");
}

/// b2664: a helper that is set to work in a LATER turn has a card in that turn, with its steps under it. The card of the turn before is no card of this one
/// (`ChatLog::tool_mut` looks in the turn that goes on), so a card that is not made again leaves the helper's commands among the rows of its parent with no
/// card, which is what a Thread drew before the announcement of b1518 made one.
#[test]
fn a_helper_that_codex_sets_to_work_in_a_later_turn_has_a_card_in_that_turn() {
    let (mut talk, mut log) = at_work();
    news(&mut talk, &mut log);
    talk.update(announced(CHILD, "hubble", "explorer"));
    talk.update(standing(CHILD, json!({"state": "idle", "stopReason": "end_turn"})));
    prompt_ends(&mut talk);
    news(&mut talk, &mut log);
    // The person asks for more of it, and the adapter says that the helper works and what it runs.
    talk.says(chat::Input::Say { text: "ask hubble again".into(), files: vec![] });
    talk.update(standing(CHILD, json!({"state": "running"})));
    in_session(&mut talk, CHILD, call("c2", "Run ls", "execute", "in_progress"));
    news(&mut talk, &mut log);
    let said_at = log.items.iter().rposition(|item| matches!(item, chat::Item::User { .. })).expect("the second message is in the Thread");
    let card_at = log.items.iter().rposition(|item| matches!(item, chat::Item::Tool(tool) if tool.id == CHILD)).expect("the helper has a card");
    assert!(card_at > said_at, "the card is in the turn that the helper works in, under the message that asked for it: {:?}", log.items);
    let Some(chat::Item::Tool(card)) = log.items.get(card_at) else { panic!("a card") };
    assert_eq!((card.state, card.starts_child()), (chat::ToolState::Running, true));
    assert_eq!(tool(&log, "c2").parent.as_deref(), Some(CHILD), "its command is a step of that card");
}

#[test]
fn a_helper_that_stops_for_a_fault_is_a_card_that_failed() {
    let (mut talk, mut log) = at_work();
    news(&mut talk, &mut log);
    talk.update(announced(CHILD, "hubble", "worker"));
    talk.update(standing(CHILD, json!({"state": "idle", "stopReason": "refusal"})));
    news(&mut talk, &mut log);
    assert_eq!(tool(&log, CHILD).state, chat::ToolState::Failed);
    assert_eq!(log.subagents.iter().map(|sub| sub.status).collect::<Vec<_>>(), [plan::AgentStatus::Failed]);
}

/// What the card of a helper that was told `state` ended with: whether it went well, and the lines it says.
fn ended_with(state: Value) -> (bool, Vec<crate::acp::Detail>) {
    let (mut talk, mut log) = at_work();
    news(&mut talk, &mut log);
    talk.update(announced(CHILD, "hubble", "worker"));
    talk.update(standing(CHILD, state));
    news(&mut talk, &mut log)
        .into_iter()
        .find_map(|event| match event {
            chat::Event::ToolEnded { id, ok, details, .. } if id == CHILD => Some((ok, details)),
            _ => None,
        })
        .expect("the card of the helper ended")
}

/// SDK 2.12.0 (`ErrorStopReason`): a helper that stops on a fault may say what failed, as a JSON-RPC error in its `state`. The card that failed said nothing of it; it says the
/// agent's words now, as the row of any call that failed does: a line each, plain and short.
#[test]
fn a_helper_that_stops_on_an_error_says_what_failed_in_its_card() {
    let fault = |error: Value| json!({"state": "idle", "stopReason": "error", "error": error});
    let said = |words: &str| vec![crate::acp::Detail::Output(words.to_string())];
    assert_eq!(ended_with(fault(json!({"code": -32603, "message": "the model gave up"}))), (false, said("the model gave up")));
    // The words are the agent's: a break in them is a line of its own, a mark that turns a line round is left out, and a line is cut to what a card has room for.
    let (ok, lines) = ended_with(fault(json!({"code": -32603, "message": format!("rate limit\nretry in 30 s\u{202e}\n\n{}", "x".repeat(400))})));
    let texts: Vec<&str> = lines.iter().filter_map(|line| if let crate::acp::Detail::Output(words) = line { Some(words.as_str()) } else { None }).collect();
    assert!(!ok && texts.len() == 3, "{lines:?}");
    assert_eq!(texts[..2], ["rate limit", "retry in 30 s"]);
    assert!(texts[2].chars().count() == 160 && texts[2].ends_with('\u{2026}'), "{:?}", texts[2]);
    // An error that is left out, is null or has no words says nothing: the card failed all the same, as it did before.
    for odd in [json!(null), json!({"code": 1}), json!({"code": 1, "message": "  "}), json!({"message": 7}), json!("boom")] {
        assert_eq!(ended_with(fault(odd.clone())), (false, Vec::new()), "{odd}");
    }
    assert_eq!(ended_with(json!({"state": "idle", "stopReason": "error"})), (false, Vec::new()));
    // A stop that is not an error has no error to say, though the frame has one.
    assert_eq!(ended_with(json!({"state": "idle", "stopReason": "refusal", "error": {"message": "no"}})), (false, Vec::new()));
}

/// SDK 2.12.0 gives a parent the messages it sends a helper (`session_message` and its pieces) and a call the session it started (a block of `ToolCallContent` of the kind `session`).
/// The Thread has no row for either yet: the messages are left out, and a call that points at a session is the call it was, with no line made of the block.
#[test]
fn the_messages_between_a_parent_and_its_helper_and_a_call_that_points_at_a_session_are_left_out_and_break_nothing() {
    let (mut talk, mut log) = at_work();
    news(&mut talk, &mut log);
    talk.update(announced(CHILD, "hubble", "explorer"));
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": "Ask hubble", "kind": "other", "status": "in_progress", "content": [{"type": "session", "sessionId": CHILD}]}));
    talk.update(json!({"sessionUpdate": "session_message", "messageId": "m1", "senderSessionId": "s1", "recipientSessionId": CHILD, "content": [{"type": "text", "text": "look at the tests"}]}));
    talk.update(json!({"sessionUpdate": "session_message_chunk", "messageId": "m2", "content": {"type": "text", "text": "and at the docs"}}));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed", "content": [{"type": "session", "sessionId": CHILD}]}));
    let told = news(&mut talk, &mut log);
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Said { .. } | chat::Event::Thought { .. })), "a message between sessions is not the agent's own words: {told:?}");
    let call = tool(&log, "c1");
    assert_eq!((call.state, call.title.as_str(), call.details.is_empty()), (chat::ToolState::Done, "Ask hubble", true), "{call:?}");
    assert_eq!(tool(&log, CHILD).state, chat::ToolState::Running, "the card of the helper is as it was");
}

#[test]
fn a_helper_of_a_helper_is_a_card_in_the_card_of_the_helper_that_made_it() {
    let (mut talk, mut log) = at_work();
    news(&mut talk, &mut log);
    talk.update(announced(CHILD, "hubble", "explorer"));
    // The adapter says a grandchild on the session of the child that made it, and the grandchild's calls on the grandchild's own.
    in_session(&mut talk, CHILD, announced(GRANDCHILD, "ada", "worker"));
    in_session(&mut talk, GRANDCHILD, call("g1", "Read src/main.rs", "read", "completed"));
    news(&mut talk, &mut log);
    assert_eq!(tool(&log, GRANDCHILD).parent.as_deref(), Some(CHILD));
    assert_eq!(tool(&log, "g1").parent.as_deref(), Some(GRANDCHILD));
    assert_eq!(log.subagents.iter().map(|sub| sub.id.as_str()).collect::<Vec<_>>(), [CHILD, GRANDCHILD]);
}

#[cfg(feature = "gui")]
#[test]
fn the_window_nests_the_calls_of_a_helper_under_its_card() {
    let (mut talk, mut log) = at_work();
    news(&mut talk, &mut log);
    talk.update(announced(CHILD, "hubble", "explorer"));
    in_session(&mut talk, CHILD, call("c1", "Run ls", "execute", "completed"));
    news(&mut talk, &mut log);
    let at = |id: &str| log.items.iter().position(|item| matches!(item, chat::Item::Tool(tool) if tool.id == id)).unwrap_or_else(|| panic!("no call {id}"));
    let tree = crate::chat_tools::Tree::of(&log.items);
    assert_eq!(tree.steps(at(CHILD)), [at("c1")]);
}

#[test]
fn what_a_session_says_of_its_helpers_when_it_is_read_back_is_history_and_tells_the_rail_nothing() {
    let mut talk = Talk::new(Options { command: codex(), resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    let child = "sess-9:subagent:019a1b2c-7d3e";
    in_session(&mut talk, "sess-9", user_said("m1", "look at the tests with a helper"));
    in_session(&mut talk, "sess-9", announced(child, "hubble", "explorer"));
    in_session(&mut talk, child, call("c1", "Run ls", "execute", "completed"));
    in_session(&mut talk, "sess-9", standing(child, json!({"state": "idle", "stopReason": "end_turn"})));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    let told = talk.heard();
    assert_eq!(cards(&told).len(), 1, "the card is a row of what was done: {told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::ToolEnded { id, ok: true, .. } if id == child)), "{told:?}");
    assert!(talk.told.iter().all(|told| told.subagent.is_none()), "nothing that was done long ago is news to the rail: {:?}", talk.told);
}

#[test]
fn updates_that_name_no_child_or_the_session_itself_change_nothing() {
    let (mut talk, mut log) = at_work();
    news(&mut talk, &mut log);
    for odd in [
        json!({"sessionUpdate": "subagent_update"}),
        json!({"sessionUpdate": "subagent_update", "sessionId": ""}),
        json!({"sessionUpdate": "subagent_update", "sessionId": "s1", "title": "itself"}),
        json!({"sessionUpdate": "subagent_update", "sessionId": 7}),
    ] {
        talk.update(odd.clone());
        let told = news(&mut talk, &mut log);
        assert!(cards(&told).is_empty() && log.subagents.is_empty(), "{odd}: {told:?}");
    }
    // A state with nothing in it that is known leaves the card as it is.
    talk.update(announced(CHILD, "hubble", "explorer"));
    for odd in [json!({"state": "unknown"}), json!({"state": "something_new"}), json!(null)] {
        talk.update(standing(CHILD, odd));
    }
    news(&mut talk, &mut log);
    assert_eq!(tool(&log, CHILD).state, chat::ToolState::Running);
    assert_eq!(log.subagents.iter().map(|sub| sub.status).collect::<Vec<_>>(), [plan::AgentStatus::Running]);
}

#[test]
fn a_frame_on_a_session_that_nobody_announced_is_still_left_out() {
    let (mut talk, mut log) = at_work();
    news(&mut talk, &mut log);
    in_session(&mut talk, "elsewhere", announced(GRANDCHILD, "ada", "worker"));
    in_session(&mut talk, "elsewhere", call("x1", "Run ls", "execute", "completed"));
    let told = news(&mut talk, &mut log);
    assert!(told.is_empty() && log.subagents.is_empty(), "{told:?}");
}

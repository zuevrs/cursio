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

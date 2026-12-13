//! What the Thread says of a call of Claude Code that its adapter has no words for. The adapter titles such a tool by its own name and by nothing else, with the input in `rawInput` and the name in
//! `_meta.claudeCode.toolName` (`ToolSearch`, `Monitor`, `SendMessage`, `ScheduleWakeup`). The Thread told the title alone, so the person read `Called ToolSearch` and not what was searched, which the agent's own
//! screen says. The shapes are those of the adapter's own report of a call (`AcpToolCallRenderer.toolCall`); no recorded wire holds one of these tools, and no agent runs here.

use super::*;

/// The first telling of a call, as the adapter makes it for a client that is not AIR: the name as the title, the kind `other`, and the input as it stands.
fn told_first(id: &str, name: &str, input: Value) -> Value {
    json!({
        "sessionUpdate": "tool_call", "toolCallId": id, "name": name, "title": name, "kind": "other", "status": "pending",
        "rawInput": input, "content": [], "_meta": {"claudeCode": {"toolName": name}},
    })
}

/// What the Thread was told of its calls since it last asked: the title, the kind and the words of what the call was given, for each telling.
fn told_of(talk: &mut Talk) -> Vec<(String, String, Option<String>)> {
    talk.heard().into_iter().filter_map(|event| if let chat::Event::ToolBegan { title, kind, args, .. } = event { Some((title, kind, args)) } else { None }).collect()
}

fn row(title: &str, args: Option<&str>) -> (String, String, Option<String>) {
    (title.to_string(), "other".to_string(), args.map(str::to_string))
}

#[test]
fn a_tool_that_the_adapter_has_no_words_for_is_told_with_what_it_was_given() {
    let mut talk = thread();
    talk.update(told_first("toolu_01", "ToolSearch", json!({"query": "select:TodoWrite,WebFetch", "max_results": 2})));
    assert_eq!(told_of(&mut talk), [row("ToolSearch", Some("query: select:TodoWrite,WebFetch, max_results: 2"))]);

    talk.update(told_first("toolu_02", "Monitor", json!({"command": "tail -f build.log", "description": "Watch the build log", "timeout_ms": 600000, "persistent": true})));
    assert_eq!(
        told_of(&mut talk),
        [row("Monitor", Some("command: tail -f build.log, description: Watch the build log, timeout_ms: 600000, +1 more"))],
        "three of what it was given, and the count of the rest"
    );
}

#[test]
fn what_such_a_tool_was_given_is_told_when_it_comes_after_the_first_telling() {
    let mut talk = thread();
    // The adapter reports the input as it stands, and at the start of the stream that is nothing.
    talk.update(told_first("toolu_01", "SendMessage", json!({})));
    assert_eq!(told_of(&mut talk), [row("SendMessage", None)]);

    let mut complete = told_first("toolu_01", "SendMessage", json!({"to": "reviewer", "message": "The tests are green."}));
    complete["sessionUpdate"] = json!("tool_call_update");
    talk.update(complete);
    assert_eq!(told_of(&mut talk), [row("SendMessage", Some("to: reviewer, message: The tests are green."))]);
}

#[test]
fn a_tool_that_the_thread_words_itself_and_a_tool_of_another_agent_are_told_no_more_than_they_were() {
    let mut talk = thread();
    // The hand-over of a helper's report: the report ends the helper's card.
    talk.update(told_first("toolu_01", "SubagentHandback", json!({"message": "Counted 12 files in src."})));
    // A call that the Thread says in words of its own.
    talk.update(told_first("toolu_02", "ListAgents", json!({"filter": "all"})));
    talk.update(told_first("toolu_03", "ReadMcpResourceTool", json!({"server": "docs", "uri": "file:///guide.md"})));
    // Another agent that titles a call by its name: nothing says that its adapter has no words for the tool.
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "z1", "name": "zork", "title": "zork", "kind": "other", "rawInput": {"flux": 3}}));
    assert_eq!(
        told_of(&mut talk),
        [row("SubagentHandback", None), row("ListAgents", None), row("ReadMcpResourceTool", None), row("zork", None)]
    );
}

/// The names that are kept out are the table's: where the Thread words a call itself, what the call was given is no line for its row.
#[cfg(feature = "gui")]
#[test]
fn the_claude_tools_kept_out_are_calls_of_the_thread_s_own_table() {
    let call = |title: &str| chat::Tool {
        id: "c1".into(),
        title: title.into(),
        kind: "other".into(),
        state: chat::ToolState::Done,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    };
    for name in ["ListAgents", "ListMcpResourcesTool", "ReadMcpResourceTool"] {
        assert!(crate::chat_tools::is_named_call(&call(name)), "{name} is said in words of the Thread's own");
    }
}

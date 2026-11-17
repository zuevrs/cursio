//! Cursor Agent's `Task` call is a helper (b821, `fix195` t1: the real Cursor Agent 2026.10.22 with a prompt that hands a piece of work to a helper).
//!
//! The frames of that run, with the ids shortened: the call begins as `tool_call` titled `Task: Count current folder files`, kind `other`, with no `_meta`,
//! and says what it is only in its input (`rawInput._toolName: "task"`, with the `prompt` and the `description`); it goes `in_progress`; the helper's own
//! command comes as a `session/request_permission` of ANOTHER call, with no `_meta` and no parent; and the Task call ends `completed` with `rawOutput`
//! `{durationMs, isBackground}`. Every other agent names the tool in `_meta` or on the call, so `child::name_of` never looked in the input and the call was an
//! ordinary row, with no card that holds what the helper was sent to do. The name is now read from the input too, last of the places that it was read from.

use super::*;

const CURSOR: [&str; 2] = ["cursor-agent", "acp"];

/// What Cursor Agent was asked of the helper, as the real call carried it (cut at the end, as the frame was kept).
const PROMPT: &str = "List the files in the current working directory (/private/tmp/live/work-cursor-helper) using your own tools (e.g. find) and tell me how many there are.";

/// A Thread of the agent that `command` starts, up and at work on one message.
fn at_work(command: &[&str]) -> Talk {
    let mut talk = Talk::new(Options { command: command.iter().map(|word| word.to_string()).collect(), ..chatty() });
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "ask a helper to count the files".into(), files: vec![] });
    talk.heard();
    talk
}

/// The first frame of the run: the Task call, with its name only in its input.
fn begins(input: Value) -> Value {
    json!({
        "sessionUpdate": "tool_call", "toolCallId": "task-1", "title": "Task: Count current folder files", "kind": "other", "status": "pending",
        "rawInput": input,
    })
}

fn task_input(name: &str) -> Value {
    json!({"_toolName": name, "prompt": PROMPT, "description": "Count current folder files"})
}

/// What the window was told of the call `id` as it began: its title, its kind and its agent (none for a helper whose kind is not said).
fn began(told: &[chat::Event], id: &str) -> Option<(String, String, Option<String>)> {
    told.iter().find_map(|event| match event {
        chat::Event::ToolBegan { id: said, title, kind, agent, .. } if said == id => Some((title.clone(), kind.clone(), agent.clone())),
        _ => None,
    })
}

fn assigned(told: &[chat::Event], id: &str) -> Option<String> {
    told.iter().find_map(|event| match event {
        chat::Event::Assigned { id: said, text } if said == id => Some(text.clone()),
        _ => None,
    })
}

fn ended(told: &[chat::Event], id: &str) -> Option<(String, bool)> {
    told.iter().find_map(|event| match event {
        chat::Event::ToolEnded { id: said, title, ok, .. } if said == id => Some((title.clone(), *ok)),
        _ => None,
    })
}

/// The command of the helper, asked about as a permission of a call of its own (frame 3 of the run).
fn helpers_command_asks(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "session/request_permission", "params": {
        "sessionId": "s1",
        "toolCall": {
            "toolCallId": "shell-1",
            "title": "`find /private/tmp/live/work-cursor-helper -maxdepth 1 -type f | wc -l | tr -d ' '`",
            "kind": "execute", "status": "pending",
            "content": [{"type": "content", "content": {"type": "text", "text": "Not in allowlist: find, tr, wc"}}],
        },
        "options": [
            {"optionId": "allow-once", "name": "Allow", "kind": "allow_once"},
            {"optionId": "allow-always", "name": "Allow always", "kind": "allow_always"},
            {"optionId": "reject-once", "name": "Reject", "kind": "reject_once"},
        ],
    }})
}

#[test]
fn the_task_call_of_cursor_agent_is_a_helper_with_what_it_was_sent_to_do_and_it_ends_when_the_call_completes() {
    let mut talk = at_work(&CURSOR);
    // 1. The call begins with its name in its input only.
    talk.update(begins(task_input("task")));
    let told = talk.heard();
    assert_eq!(
        began(&told, "task-1"),
        Some(("Task: Count current folder files".to_string(), "subagent".to_string(), None)),
        "a helper row of the kind that says it, with the title that the agent gave it: {told:?}"
    );
    assert_eq!(assigned(&told, "task-1").as_deref(), Some(PROMPT), "the card that rests on its row holds what it was sent to do: {told:?}");
    // 2. It goes on.
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "task-1", "status": "in_progress"}));
    let told = talk.heard();
    assert!(ended(&told, "task-1").is_none(), "it goes on: {told:?}");
    // 3. The helper's own command asks for leave, as a call of its own: an ordinary card of the Thread, which the person answers.
    talk.hears(helpers_command_asks(41));
    let told = talk.heard();
    let (_, _, title, offers) = ask_of(&told);
    assert!(title.contains("find /private/tmp/live/work-cursor-helper"), "{title}");
    assert_eq!(offers.len(), 3, "{offers:?}");
    assert!(
        !talk.sent.iter().any(|line| line["id"] == json!(41) && line.get("method").is_none()),
        "nothing answered it: the person does, and no setting or engine does it for the helper: {:?}",
        talk.sent.last()
    );
    // 4. The call ends, and the helper's row with it.
    talk.update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "task-1", "status": "completed",
        "rawOutput": {"durationMs": 5282, "isBackground": false},
    }));
    let told = talk.heard();
    assert_eq!(ended(&told, "task-1"), Some(("Task: Count current folder files".to_string(), true)), "{told:?}");
}

#[test]
fn the_end_of_the_helpers_call_that_says_its_title_with_a_word_that_names_no_kind_keeps_the_title_the_row_began_with() {
    // It stands with fix185's rule (`kindless_title_words`, b782): the helper's row is the better row, and the last update does not take its title.
    let mut talk = at_work(&CURSOR);
    talk.update(begins(task_input("task")));
    talk.heard();
    talk.update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "task-1", "title": "unspecified: Count current folder files", "status": "completed",
        "rawOutput": {"durationMs": 5282, "isBackground": false},
    }));
    let told = talk.heard();
    assert_eq!(ended(&told, "task-1"), Some(("Task: Count current folder files".to_string(), true)), "{told:?}");
    assert!(
        !told.iter().any(|event| matches!(event, chat::Event::ToolBegan { kind, .. } if kind != "subagent")),
        "the end does not turn the helper into another kind of row: {told:?}"
    );
}

#[test]
fn a_tool_that_is_named_in_the_input_and_is_not_a_helpers_is_not_a_helper() {
    // Hostile: the name is read from the input of every call, and only the tools that start a child make a helper of it.
    for (name, kind, title, then, purpose) in [
        ("read", "read", "Read lib.rs", "read", None),
        // Mended to the new fact (b2311): a command that carries a `description` is told what it is for, in the event that a helper's card is told in, and only the live line
        // says it; the row stays no helper's (its agent is none, checked below). It is the command's own words and no card of what a helper was sent to do.
        ("shell", "execute", "`ls`", "execute", Some("Count current folder files")),
        ("grep", "search", "Grep TODO", "search", None),
        // The tool of the old test of this folder, whose name is no canonical one at all.
        ("diagnosticsToolCall", "read", "Diagnostics src/lib.rs", "read", None),
    ] {
        let mut talk = at_work(&CURSOR);
        talk.update(json!({
            "sessionUpdate": "tool_call", "toolCallId": "call-1", "title": title, "kind": kind, "status": "pending",
            "rawInput": {"_toolName": name, "path": "src/lib.rs", "prompt": PROMPT, "description": "Count current folder files"},
        }));
        let told = talk.heard();
        let (_, shown, agent) = began(&told, "call-1").unwrap_or_else(|| panic!("{name}: no row in {told:?}"));
        assert_eq!((shown.as_str(), agent), (then, None), "{name}: the kind that the agent said is the kind");
        assert_eq!(assigned(&told, "call-1").as_deref(), purpose, "{name}: no card of what a helper was sent to do; only a command says what it is for: {told:?}");
    }
    // The same with the kind that Cursor Agent gave the Task call, `other`: a name that is not a child's does not make one.
    for name in ["read", "shell", "todo", "diagnosticsToolCall", ""] {
        let mut talk = at_work(&CURSOR);
        talk.update(begins(task_input(name)));
        let told = talk.heard();
        let (_, shown, agent) = began(&told, "task-1").unwrap_or_else(|| panic!("{name:?}: no row in {told:?}"));
        assert_ne!(shown, "subagent", "{name:?}: not a helper");
        assert_eq!(agent, None, "{name:?}");
        // Mended to the new fact (b2311), as the loop above: `shell` is a command (the engine tells the call as one of the kind `execute`), so its `description` is what it is for;
        // no other name has an `Assigned` at all.
        let purpose = (name == "shell").then_some("Count current folder files");
        assert_eq!(assigned(&told, "task-1").as_deref(), purpose, "{name:?}: {told:?}");
    }
}

#[test]
fn a_title_that_begins_with_task_and_has_no_such_name_is_the_row_that_it_was() {
    // Hostile: no `_toolName` (or one that is not a text, or is empty) and no `_meta`: today's row, a plain one of the kind that the agent said.
    for input in [
        json!({"prompt": PROMPT, "description": "Count current folder files"}),
        json!({"_toolName": 7, "prompt": PROMPT}),
        json!({"_toolName": null, "prompt": PROMPT}),
        json!({"_toolName": "   ", "prompt": PROMPT}),
        json!("a text where the input should be an object"),
        json!([1, 2, 3]),
    ] {
        let mut talk = at_work(&CURSOR);
        talk.update(begins(input.clone()));
        let told = talk.heard();
        assert_eq!(
            began(&told, "task-1"),
            Some(("Task: Count current folder files".to_string(), "other".to_string(), None)),
            "{input}: {told:?}"
        );
        assert!(assigned(&told, "task-1").is_none(), "{input}: {told:?}");
    }
}

#[test]
fn the_name_in_the_input_is_the_last_place_that_a_name_is_read_from_so_what_was_said_before_it_wins() {
    // The order of the places is kept: `_meta` first, then the name on the call, then the input. A call that is named `Read` in `_meta` is a read
    // whatever its input says, and a name on the call itself is read before the input's.
    let mut talk = at_work(&CURSOR);
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "task-1", "title": "Read lib.rs", "kind": "read", "status": "pending",
        "rawInput": task_input("task"), "_meta": {"claudeCode": {"toolName": "Read"}},
    }));
    let told = talk.heard();
    assert_eq!(began(&told, "task-1").map(|(_, kind, _)| kind).as_deref(), Some("read"), "{told:?}");
    assert!(assigned(&told, "task-1").is_none(), "{told:?}");
    let mut talk = at_work(&CURSOR);
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "task-2", "title": "Read lib.rs", "kind": "read", "status": "pending",
        "rawInput": task_input("task"), "toolName": "Read",
    }));
    let told = talk.heard();
    assert_eq!(began(&told, "task-2").map(|(_, kind, _)| kind).as_deref(), Some("read"), "{told:?}");
    // The other way: a name in `_meta` that is a helper's wins over an input that names a read.
    let mut talk = at_work(&CURSOR);
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "task-3", "title": "Count files", "kind": "other", "status": "pending",
        "rawInput": {"_toolName": "read", "prompt": PROMPT}, "_meta": {"claudeCode": {"toolName": "Task"}},
    }));
    let told = talk.heard();
    assert_eq!(began(&told, "task-3").map(|(_, kind, _)| kind).as_deref(), Some("subagent"), "{told:?}");
}

#[test]
fn the_name_is_read_by_what_is_in_the_call_and_not_by_who_sent_it_and_a_case_of_letters_does_not_matter() {
    // `child.rs` reads every shape by what is in it: another agent that names its tool in its input is read the same way.
    for command in [&CURSOR[..], &["/opt/fake/agent", "--acp"][..], &["codex-acp"][..]] {
        for name in ["task", "Task", "TASK"] {
            let mut talk = at_work(command);
            talk.update(begins(task_input(name)));
            let told = talk.heard();
            assert_eq!(began(&told, "task-1").map(|(_, kind, _)| kind).as_deref(), Some("subagent"), "{command:?} {name}: {told:?}");
            assert_eq!(assigned(&told, "task-1").as_deref(), Some(PROMPT), "{command:?} {name}");
        }
    }
}

#[test]
fn the_permission_of_the_helpers_command_cannot_be_told_from_the_wire_to_belong_to_the_helper() {
    // The FACT that the report owes. Frame 3 of the run has another call id than the Task's, no `_meta` and no parent: nothing that `child::parent_of`
    // reads, and nothing that the window is told with the card (`Event::Ask` has no call and no parent). So it is an ordinary card of the Thread. Nothing
    // here makes a way to allow it: a helper's ask is never allowed by a setting or by the engine.
    let frame = helpers_command_asks(41);
    let call = &frame["params"]["toolCall"];
    assert_eq!(call["toolCallId"], json!("shell-1"), "not the id of the Task call");
    assert!(call.get("_meta").is_none() && frame["params"].get("_meta").is_none() && frame.get("_meta").is_none());
    assert_eq!(crate::acp::child::parent_of(call), None);
    assert_eq!(crate::acp::child::parent_of(&frame["params"]), None);
    // And the engine, given the whole run, draws it as one card whose offers are what the agent gave: nothing in it names the Task.
    let mut talk = at_work(&CURSOR);
    talk.update(begins(task_input("task")));
    talk.heard();
    talk.hears(helpers_command_asks(41));
    let told = talk.heard();
    let asked = told
        .iter()
        .find_map(|event| match event {
            chat::Event::Ask { id, title, details, offers, .. } => Some((*id, title.clone(), details.clone(), offers.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a card in {told:?}"));
    let said = format!("{asked:?}");
    assert!(!said.contains("task-1") && !said.contains("Count current folder files"), "the card says nothing of the helper: {said}");
}

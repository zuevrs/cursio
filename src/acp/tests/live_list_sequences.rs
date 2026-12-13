//! What a Thread shows of what an agent lists or names (the `/` menu, the plan, the title of the session) while the agent says it empty after a whole one, twice, or in a call that is not its
//! own. Each sequence is data: what the agent said, in order, and what a window that came then would be told.

use super::*;
use crate::vendors::VendorId;

fn commands(names: &[&str]) -> Value {
    Value::Array(names.iter().map(|name| json!({"name": name, "description": format!("Does {name}")})).collect())
}

/// The menu that a window which came now would be told, by the names of its commands.
fn menu_now(talk: &mut Talk) -> Vec<String> {
    talk.heard();
    talk.says(chat::Input::Resend);
    commands_told(&talk.heard()).map(|items| items.into_iter().map(|command| command.name).collect()).unwrap_or_default()
}

#[test]
fn an_empty_list_of_commands_over_a_whole_one_is_believed_when_it_is_said_twice_in_a_row() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    // (what the agent says, what the menu is after it)
    let run: [(&[&str], &[&str]); 7] = [
        (&["compact", "review"], &["compact", "review"]),
        (&[], &["compact", "review"]),
        (&["compact", "review"], &["compact", "review"]),
        (&[], &["compact", "review"]),
        (&["compact"], &["compact"]),
        (&[], &["compact"]),
        (&[], &[]),
    ];
    for (step, (said, menu)) in run.iter().enumerate() {
        talk.update(json!({"sessionUpdate": "available_commands_update", "availableCommands": commands(said)}));
        assert_eq!(menu_now(&mut talk), *menu, "step {step}: after {said:?}");
    }
}

#[test]
fn the_same_list_of_commands_said_again_is_told_once_and_an_empty_one_in_between_is_told_not_at_all() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.update(json!({"sessionUpdate": "available_commands_update", "availableCommands": commands(&["compact", "review"])}));
    assert!(commands_told(&talk.heard()).is_some(), "the first list is told");
    for said in [&["compact", "review"][..], &[][..], &["compact", "review"][..]] {
        talk.update(json!({"sessionUpdate": "available_commands_update", "availableCommands": commands(said)}));
        assert!(commands_told(&talk.heard()).is_none(), "{said:?} changes nothing, so nothing is told");
    }
}

/// The lists of to-dos that a window was told, as the words of their tasks.
fn todos_told(told: &[chat::Event]) -> Vec<Vec<String>> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Todos { phases } => Some(phases.iter().flat_map(|phase| phase.tasks.iter().map(|task| task.content.clone())).collect()),
            _ => None,
        })
        .collect()
}

/// A call of the agent that writes its list of to-dos, as Cursor Agent says it (a recording of the corpus: `cursor/cursor_read`).
fn writes(call: &str, items: &[(&str, &str)]) -> Value {
    let todos: Vec<Value> = items.iter().enumerate().map(|(at, (what, status))| json!({"id": (at + 1).to_string(), "content": what, "status": status})).collect();
    json!({"sessionUpdate": "tool_call_update", "toolCallId": call, "status": "completed", "_meta": {"cursor": {"toolName": "todo_write"}}, "rawInput": {"todos": todos}})
}

fn plans_told(told: &[chat::Event]) -> usize {
    told.iter().filter(|event| matches!(event, chat::Event::Plan { .. })).count()
}

#[test]
fn a_checklist_that_a_helper_keeps_is_not_the_list_of_the_thread_and_the_agents_own_goes_on() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.update(writes("t1", &[("Read the parser", "completed"), ("Fix the parser", "in_progress"), ("Run the tests", "pending")]));
    assert_eq!(todos_told(&talk.heard()), [["Read the parser", "Fix the parser", "Run the tests"]], "the agent's own list is the Thread's");
    // A helper in a session of its own writes the list of its work: the card of the helper may say it; the plan of the Thread does not.
    in_session(&mut talk, "s1:subagent:a", writes("c1", &[("Open the file", "in_progress")]));
    let told = talk.heard();
    assert!(todos_told(&told).is_empty() && plans_told(&told) == 0, "nothing of the helper's list is the Thread's: {told:?}");
    // And the same list written as a step of a call of the agent's own (Claude Code marks them with the call that began the helper).
    let mut step = writes("c2", &[("Open the file", "in_progress")]);
    step["_meta"]["claudeCode"] = json!({"parentToolUseId": "task-1", "toolName": "TodoWrite"});
    talk.update(step);
    let told = talk.heard();
    assert!(todos_told(&told).is_empty() && plans_told(&told) == 0, "nor is a step of another call: {told:?}");
    // The agent's own next list is still the list.
    talk.update(writes("t2", &[("Read the parser", "completed"), ("Fix the parser", "completed"), ("Run the tests", "in_progress")]));
    assert_eq!(todos_told(&talk.heard()), [["Read the parser", "Fix the parser", "Run the tests"]]);
}

/// A Thread of Hermes Agent as a Thread starts it.
fn hermes() -> Talk {
    let mut talk = Talk::new(Options { command: vec!["hermes".into(), "acp".into()], ..chatty() });
    talk.up();
    talk.heard();
    talk
}

fn titles_told(told: &[chat::Event]) -> Vec<Option<String>> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Titled { title } => Some(title.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_command_in_brackets_is_no_name_for_a_thread_and_the_name_that_comes_after_it_is_told() {
    let mut talk = hermes();
    // What it called two real sessions whose turn began with a command (`/plan`, `/init`), and the label of a wakeup.
    for label in ["[/plan \u{2014} plan mode]", "[/init] The user wants you to generate an\u{2026}", "[/loop wakeup #2, every 1m]", "Session title request"] {
        talk.update(titled(json!(label)));
        assert!(titles_told(&talk.heard()).is_empty(), "{label:?} names no work");
    }
    assert!(titles_of(&talk.screen).is_empty(), "nor does the pane take it for its name: {:?}", titles_of(&talk.screen));
    talk.update(titled(json!("Generate AGENTS.md for project")));
    assert_eq!(titles_told(&talk.heard()), [Some("Generate AGENTS.md for project".to_string())], "the name of the work is told");
    // A name that is said again is told once.
    talk.update(titled(json!("Generate AGENTS.md for project")));
    assert!(titles_told(&talk.heard()).is_empty());
}

#[test]
fn only_a_command_that_stands_alone_in_brackets_is_a_label_and_only_for_the_agent_that_writes_them_so() {
    let hermes = VendorId::Hermes.spec().acp_quirks;
    for label in ["[/plan \u{2014} plan mode]", "[/init] The user wants", "  [/init]  ", "[/loop wakeup #1, every 1m]", "[/init", "[/review-pr] x", "[/mcp:list] x", "Session title request"] {
        assert!(hermes.is_wakeup_label(label), "{label:?} names no work");
    }
    // Hostile: a path, a bracket that holds no command, a command that is not at the start, and what is not text at all are names, or no names.
    for name in ["[/tmp/x] fix the parser", "[/etc/hosts] check", "[WIP] fix the parser", "[/] odd", "[/ init] odd", "[ /init] x", "Fix [/init] handling", "[", "[/", "", "Generate AGENTS.md for project"] {
        assert!(!hermes.is_wakeup_label(name), "{name:?} is a name");
    }
    for other in [VendorId::Grok, VendorId::Claude, VendorId::Devin] {
        assert!(!other.spec().acp_quirks.is_wakeup_label("[/plan \u{2014} plan mode]"), "only Hermes Agent writes it so");
    }
}

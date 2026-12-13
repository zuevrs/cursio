//! What the verb of a call says when it did not come to anything: `attempted` for the kinds of call that Cursor says it for, and the verb that a call always had for the others. A call that failed
//! and was told it had `Searched`, `Fetched`, `Deleted`, `Moved` or `Called` said what was not so. The table is the data (a kind of call, a title that an agent words it with, and its verb in
//! three of its ends); the code that words the row (`said`, `words`), the one table of the failed verbs (`attempted_words`) and the verb of a tool of a server (`server_call_verb`) are held to it.

use super::*;

fn call(kind: &str, title: &str) -> Tool {
    Tool {
        id: "1-call".into(),
        title: title.into(),
        kind: kind.into(),
        state: ToolState::Done,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    }
}

/// The kind of call, the title that an agent words it with, and its verb while it goes, when it was done and when it failed.
const CALLS: &[(&str, &str, &str, &str, &str)] = &[
    ("read", "Read src/main.rs", "Reading", "Read", "Read attempted"),
    ("edit", "Edit src/main.rs", "Editing", "Edited", "Edit attempted"),
    ("write", "Write notes.md", "Writing", "Wrote", "Edit attempted"),
    ("search", "Search TODO in src", "Searching", "Searched", "Search attempted"),
    ("fetch", "Fetch https://example.com", "Fetching", "Fetched", "Fetch attempted"),
    ("delete", "Delete old.txt", "Deleting", "Deleted", "Delete attempted"),
    ("move", "Move a.txt to b.txt", "Moving", "Moved", "Move attempted"),
    (WEB_SEARCH, "rust gpui", "Searching the web", "Searched the web", "Search the web attempted"),
    ("call", "Call something", "Calling", "Called", "Call attempted"),
    ("other", "some_tool_of_its_own", "Calling", "Called", "Call attempted"),
    // A command that failed ran, and its code is in its box; the word is the one of a command that ended.
    ("execute", "cargo test", "Running", "Ran", "Ran"),
];

#[test]
fn a_call_that_failed_says_it_was_attempted_where_cursor_says_it_and_every_other_end_keeps_its_verb() {
    for (kind, title, going, done, failed) in CALLS {
        let tool = call(kind, title);
        for (state, verb) in [(ToolState::Running, going), (ToolState::Done, done), (ToolState::Failed, failed)] {
            assert_eq!(said(&tool, state).verb, *verb, "{kind} {state:?}: the row says it");
            assert_eq!(words(&tool, state).0, *verb, "{kind} {state:?}: the words are what the row says");
        }
        // The one table has words where, and only where, a call that failed is said otherwise than one that was done (a call of the kind `other` that is worded as a call is a `call`).
        let in_table = if *kind == "other" { "call" } else { *kind };
        assert_eq!(attempted_words(in_table, ToolState::Failed).is_some(), failed != done, "{kind}");
        for state in [ToolState::Running, ToolState::Done, ToolState::Stopped] {
            assert_eq!(attempted_words(in_table, state), None, "{kind} {state:?}: only a call that failed says it was attempted");
        }
        assert_ne!(said(&tool, ToolState::Stopped).verb, *failed, "{kind}: a call that was stopped is not one that failed");
    }
}

#[test]
fn a_call_of_a_tool_of_a_server_that_failed_says_it_was_attempted_and_a_command_that_failed_does_not() {
    assert_eq!(server_call_verb(ToolState::Failed), "Run attempted");
    for state in [ToolState::Running, ToolState::Done, ToolState::Stopped] {
        assert_eq!(server_call_verb(state), command_verb(state), "{state:?}: the others are worded as a command is");
    }
    assert_eq!(command_verb(ToolState::Failed), command_verb(ToolState::Done), "a command that failed ran");
}

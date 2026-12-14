//! A call of a tool of the agent's own that its title words as `Run NAME` (Antigravity's `Run schedule`) is the row of a call of the tool NAME: the name once, the verb that every call of a tool has, and
//! no `Run` of the agent's in front of it. The title itself is left as the agent sent it, for the question that asks leave for the call is worded by it. A title with more words after `Run`, or none,
//! says what the call is as it always did. The words are the window's and are not pinned: the rows are held against the row of the same call named by the tool alone. That agent tells no input of
//! such a call in words (`args` is none), as in its recording, so the table holds the call with and without it.

use super::*;

fn call(title: &str, kind: &str, args: Option<&str>) -> Tool {
    Tool {
        id: "T2".into(),
        title: title.into(),
        kind: kind.into(),
        state: ToolState::Running,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: args.map(str::to_string),
        purpose: None,
    }
}

const STATES: [ToolState; 4] = [ToolState::Running, ToolState::Done, ToolState::Failed, ToolState::Stopped];

#[test]
fn a_title_of_run_and_the_name_of_a_tool_is_said_as_a_call_of_that_tool_in_every_state() {
    for (title, name) in [
        ("Run schedule", "schedule"),
        ("run schedule", "schedule"),
        ("RUN schedule", "schedule"),
        ("  Run   schedule  ", "schedule"),
        ("Run mcp_github_search_issues", "mcp_github_search_issues"),
    ] {
        for args in [Some("CronExpression: */15 * * * *, IsDaemon: true"), Some("Prompt: tick"), None] {
            for state in STATES {
                assert_eq!(said(&call(title, "other", args), state), said(&call(name, "other", args), state), "{title:?} ({state:?}) is the call of the tool {name}");
            }
        }
        // The tool is named once: nothing of the agent's `Run` is left in the words.
        for args in [Some("Prompt: tick"), None] {
            let row = said(&call(title, "other", args), ToolState::Done);
            assert_eq!(row.object, name, "{title:?} with {args:?}");
            assert!(!row.verb.trim().is_empty(), "{title:?} with {args:?}: the row has the verb of a call");
        }
    }
}

#[test]
fn a_title_that_says_more_than_run_and_a_name_is_left_as_it_came() {
    for title in ["Run the tests", "Run schedule now", "Run", "Run ", "Run: schedule", "Rerun schedule", "Running schedule", "Ran schedule", "Prun schedule"] {
        for (state, args) in STATES.into_iter().flat_map(|state| [(state, Some("Prompt: tick")), (state, None)]) {
            let row = said(&call(title, "other", args), state);
            assert!(row.object.trim().eq_ignore_ascii_case(title.trim()), "{title:?} ({state:?}, {args:?}) says {:?}: its words are not cut", row.object);
        }
    }
}

#[test]
fn only_a_call_of_the_kind_other_is_read_as_a_call_of_a_tool_by_its_run() {
    // A command that is titled so is a command and is said as the command that ran, never as the call of a tool.
    for state in [ToolState::Done, ToolState::Failed] {
        let row = said(&call("Run schedule", "execute", None), state);
        assert_eq!(row.verb, said(&call("Run other_name", "execute", None), state).verb, "{state:?}: a command, whatever its name is");
        for args in [Some("Prompt: tick"), None] {
            assert_ne!(row.verb, said(&call("Run schedule", "other", args), state).verb, "{state:?}: and not the verb of a call ({args:?})");
        }
    }
}

#[test]
fn run_named_is_the_one_name_after_run_and_nothing_else() {
    assert_eq!(run_named("Run schedule"), Some("schedule"));
    assert_eq!(run_named("  run   a_b-c.d  "), Some("a_b-c.d"));
    for title in ["", "Run", "Run ", "schedule", "Run two words", "Rerun schedule", "Run: schedule", "Running schedule"] {
        assert_eq!(run_named(title), None, "{title:?}");
    }
}

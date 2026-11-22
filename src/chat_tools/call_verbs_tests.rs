//! A call that the agent names by a tool of its own, and that the row said by that name (`Calling agent_start`), is said as what it does, in words of our own (`Starting a helper`). Only the calls that a
//! stand-in or a recorded trace sends under such a name have their words here: omp's write to the device `xd://agent_start` (`acp/tests/device_rows.rs` and `omp_host_tools.rs`) is a call of the kind
//! `other` whose title is the name of the tool and whose arguments are what omp said it was for. A call of another name keeps the words that it had.

use super::*;

fn call(title: &str, kind: &str, args: Option<&str>) -> Tool {
    Tool {
        id: "2-write_xd_1".into(),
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

/// What a call is said as while it goes, when it did, when it did not go well, and when it was stopped before it did: the verb and what it was done to.
type Words = [(&'static str, &'static str); 4];

/// The calls that a trace sends under the raw name of a tool: the title, the kind and the arguments as the trace has them, and what each is said as. A call that did not go well is said as the
/// one that did, as every row of the Thread says it (`Ran` for a command that failed): the row says that it failed in its own mark.
const TRACED: &[(&str, &str, &str, Words)] = &[(
    "agent_start",
    "other",
    "Starting first omp agent",
    [("Starting", "a helper"), ("Started", "a helper"), ("Started", "a helper"), ("Start", "a helper")],
)];

const STATES: [ToolState; 4] = [ToolState::Running, ToolState::Done, ToolState::Failed, ToolState::Stopped];

#[test]
fn a_call_that_a_trace_sends_by_the_raw_name_of_a_tool_is_said_as_what_it_does_while_it_goes_when_it_did_and_when_it_did_not() {
    for (title, kind, args, said_as) in TRACED {
        let tool = call(title, kind, Some(args));
        for (state, (verb, object)) in STATES.into_iter().zip(said_as) {
            let row = said(&tool, state);
            assert_eq!((row.verb.as_str(), row.object.as_str()), (*verb, *object), "{title} ({state:?}): the row says what the call does");
            assert_eq!((row.looks, row.raw), (None, None), "{title} ({state:?}): it is no command, and the row has no other words for a card");
            assert_eq!(words(&tool, state), (verb.to_string(), object.to_string()), "{title} ({state:?}): the words are what the row says");
            assert!(!row.verb.contains(title) && !row.object.contains(title), "{title} ({state:?}): the name of the tool is not said");
        }
        // The name is the same whatever its case, its underscores and its spaces (the way that the live line reads a name).
        for name in ["Agent_Start", "agent start", "agentStart"] {
            assert_eq!(said(&call(name, kind, Some(args)), ToolState::Running), said(&tool, ToolState::Running), "{name}");
        }
        // And what it was given makes no difference to the words: a trace that sends the call with none says the same.
        assert_eq!(said(&call(title, kind, None), ToolState::Done), said(&tool, ToolState::Done), "{title}: given nothing");
    }
}

#[test]
fn a_call_of_another_name_keeps_its_words() {
    // The words that these calls had before, for the names of tools that no trace sends a title for: left as they are.
    for (title, kind, args) in [
        ("agent_stop", "other", Some("Stopping the helper")),
        ("agent_list", "other", None),
        ("todo_read", "other", Some("Reading the to-dos")),
        ("list_mcp_resources", "other", None),
        ("write_stdin", "other", Some("Typing into the shell")),
    ] {
        let tool = call(title, kind, args);
        assert_eq!(words(&tool, ToolState::Running), ("Calling".to_string(), title.to_string()), "{title}");
        assert_eq!(words(&tool, ToolState::Done), ("Called".to_string(), title.to_string()), "{title}");
    }
    // Only a call of the kind `other` is a call by the name of a tool: a read, or a command, that has the same name is said as it was.
    assert_eq!(words(&call("agent_start", "read", None), ToolState::Done), ("Read".to_string(), "agent_start".to_string()), "a read is a read whatever it is named");
    assert_eq!(words(&call("agent_start", "execute", None), ToolState::Done).1, "agent_start", "a command is said as its command");
}

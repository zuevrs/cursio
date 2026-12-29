//! A call that the agent names by a tool of its own, and that the row said by that name (`Calling agent_start`), is said as what it does, in words of our own (`Starting a worker`): the call that
//! starts a worker, which omp writes to the device `xd://agent_start` (`acp/tests/device_rows.rs` and `omp_host_tools.rs`, a call of the kind `other` whose title is the name of the tool and whose
//! arguments are what omp said it was for), and the seven that Cursor words by a verb of its own (the todos, the workers, a transcript, the resources, the input of a shell). The tests here are
//! of what the table does (which names it takes, in which kind, that none says the name of the tool); the words themselves are the window's and are not pinned. A call of another name keeps the words
//! that it had.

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
    [("Starting", "a worker"), ("Started", "a worker"), ("Started", "a worker"), ("Start", "a worker")],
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
    // The names of tools of the agents that are not in the table are left as they were said: the name of the tool after the verb of a call.
    for (title, kind, args) in [
        ("list_mcp_resource_templates", "other", None),
        ("send_input", "other", Some("Sending it to the worker")),
        ("interrupt_agent", "other", None),
        ("some_tool_of_its_own", "other", Some("Doing what it does")),
    ] {
        let tool = call(title, kind, args);
        assert_eq!(words(&tool, ToolState::Running), ("Calling".to_string(), title.to_string()), "{title}");
        assert_eq!(words(&tool, ToolState::Done), ("Called".to_string(), title.to_string()), "{title}");
    }
    // Only a call of the kind `other` is a call by the name of a tool: a read, or a command, that has the same name is said as it was.
    assert_eq!(words(&call("agent_start", "read", None), ToolState::Done), ("Read".to_string(), "agent_start".to_string()), "a read is a read whatever it is named");
    assert_eq!(words(&call("agent_start", "execute", None), ToolState::Done).1, "agent_start", "a command is said as its command");
    assert_eq!(words(&call("agent_stop", "execute", None), ToolState::Done).1, "agent_stop", "and so is a command that is named like a call of the table, but the writer to a shell's input");
}

/// Every call of the table with one of the names it goes by, in the kind that the agents send it with.
fn named_calls() -> impl Iterator<Item = (Named, &'static str, Tool)> {
    NAMED_CALLS.iter().flat_map(|(named, names)| {
        names.iter().map(move |name| (*named, *name, call(name, if *named == Named::WriteToShell { "execute" } else { "other" }, None)))
    })
}

#[test]
fn every_name_of_the_table_is_said_as_what_the_call_does_and_never_as_the_name_of_the_tool() {
    let mut seen = 0;
    for (named, name, tool) in named_calls() {
        seen += 1;
        // The table keeps the names as they are matched: letters and digits, lower case.
        assert!(name.chars().all(|c| c.is_alphanumeric() && !c.is_uppercase()), "{name}: a name of the table is lower case, with no underscore or space");
        assert_eq!(named_call(&tool), Some(named), "{name}");
        let [going, done, failed, stopped] = [ToolState::Running, ToolState::Done, ToolState::Failed, ToolState::Stopped].map(|state| said(&tool, state));
        for (state, row) in [("going", &going), ("done", &done), ("failed", &failed), ("stopped", &stopped)] {
            assert!(!row.verb.is_empty() && !row.object.is_empty(), "{name} ({state}): a verb and what it was done to");
            assert!(!row.verb.to_lowercase().contains(name) && !row.object.to_lowercase().contains(name), "{name} ({state}): the name of the tool is not said");
            assert_eq!((row.looks, row.raw.as_deref()), (None, None), "{name} ({state}): it is no command, and the row has no other words for a card");
        }
        assert_eq!(failed, done, "{name}: a call that did not go well is said as the one that did; the row marks the fault in its own way");
        assert_ne!(going.verb, done.verb, "{name}: the verb of a call that goes on is not that of a call that is done");
        assert_ne!(going.verb, stopped.verb, "{name}: nor that of a call that was stopped");
    }
    assert_eq!(seen, NAMED_CALLS.iter().map(|(_, names)| names.len()).sum::<usize>());
}

#[test]
fn the_seven_calls_and_the_one_that_starts_a_worker_each_have_a_name_in_the_table_and_no_name_is_in_two() {
    for named in [
        Named::StartWorker,
        Named::ReadTodos,
        Named::CheckWorkers,
        Named::StopWorker,
        Named::ReadTranscript,
        Named::ListResources,
        Named::ReadResource,
        Named::WriteToShell,
        // The one that tells a worker (`agent_prompt`), the tool of Cursio's own server that sends a prompt to the agent in a pane.
        Named::TellWorker,
    ] {
        assert!(NAMED_CALLS.iter().any(|(listed, names)| *listed == named && !names.is_empty()), "{named:?} has no name");
    }
    let mut all: Vec<&str> = NAMED_CALLS.iter().flat_map(|(_, names)| names.iter().copied()).collect();
    let count = all.len();
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), count, "a name that two calls go by would be said as the first of them");
}

#[test]
fn the_name_of_a_call_is_read_without_its_case_its_underscores_and_its_spaces() {
    for (named, name, tool) in named_calls() {
        let kind = tool.kind.as_str();
        // `list_agents` as `ListAgents`, `list agents` and `LIST_AGENTS`: the same call, the same words.
        let spelled = |title: String| said(&call(&title, kind, None), ToolState::Running);
        let upper = name.to_uppercase();
        let spaced: String = name.chars().enumerate().map(|(at, c)| if at % 4 == 3 { format!("{c} ") } else { c.to_string() }).collect();
        let underscored: String = name.chars().enumerate().map(|(at, c)| if at % 5 == 4 { format!("{c}_") } else { c.to_string() }).collect();
        for title in [upper, spaced, underscored] {
            assert_eq!(spelled(title.clone()), said(&tool, ToolState::Running), "{title} is the call {named:?}");
        }
    }
}

#[test]
fn the_writer_to_a_shells_input_is_a_call_of_the_table_even_where_the_dialect_makes_it_a_command_and_no_other_command_is() {
    // The dialect puts `write_stdin` with the commands (`acp/dialect.rs`), so the call comes as an `execute`.
    for name in ["write_stdin", "WriteStdin"] {
        for kind in ["execute", "other"] {
            let row = said(&call(name, kind, None), ToolState::Done);
            assert_eq!((row.looks, row.raw.as_deref()), (None, None), "{name} as {kind} is no command line");
            assert_ne!(row.verb, command_verb(ToolState::Done), "{name} as {kind} is not said as a command that ran");
            assert!(!row.object.contains("stdin"), "{name} as {kind}: the name of the tool is not said");
            // The row of a command draws its object as code; this one is words, so the window asks the table before it does.
            assert!(is_named_call(&call(name, kind, None)), "{name} as {kind} is a call of the table");
        }
    }
    assert!(!is_named_call(&call("exec_command", "execute", None)), "a command of another name is drawn as a command");
    // A command of another name is a command: `exec_command` is said as the command it ran, and the others of the table are said as their title when they come as commands.
    assert_eq!(said(&call("exec_command", "execute", None), ToolState::Done).verb, command_verb(ToolState::Done));
    assert_eq!(said(&call("list_agents", "execute", None), ToolState::Done).verb, command_verb(ToolState::Done));
}

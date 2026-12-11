//! The row of a command that the person's Stop met says it was stopped. Its verb was the plain `Run`, which stands beside `Ran` and read as a command that had finished, and nothing in the
//! Thread said the turn was stopped. What is held here is how the three states of a command differ and what stays when it is stopped, not the words.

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

#[test]
fn a_command_that_was_stopped_is_not_worded_as_one_that_ran_or_one_that_goes_and_keeps_its_command() {
    let tool = call("execute", "cargo test --release");
    let (going, stopped, ran) = (said(&tool, ToolState::Running), said(&tool, ToolState::Stopped), said(&tool, ToolState::Done));
    assert!(stopped.verb != going.verb && stopped.verb != ran.verb && going.verb != ran.verb, "each state of a command has a verb of its own: {going:?} {stopped:?} {ran:?}");
    assert_eq!(stopped.verb, tr!("Stopped"), "the word is the one that the end of the turn uses for a stop");
    assert_eq!((stopped.object.as_str(), stopped.raw.as_deref()), (going.object.as_str(), going.raw.as_deref()), "what was stopped is told whole, as when it went");
    assert_eq!(stopped.object, ran.object, "and as when it ended");
}

#[test]
fn a_call_of_a_tool_of_a_server_that_was_stopped_is_worded_as_a_command_that_was() {
    assert_eq!(server_call_verb(ToolState::Stopped), command_verb(ToolState::Stopped));
    assert_ne!(server_call_verb(ToolState::Stopped), server_call_verb(ToolState::Done), "it is not worded as a call that ended");
}

#[test]
fn a_call_of_another_kind_that_was_stopped_keeps_the_verb_it_was_to_do() {
    // Only a command was taken for one that had finished; the others say what they were to do, and the row says the rest in its own way.
    for (kind, title) in [("edit", "Edit src/main.rs"), ("fetch", "Fetch https://a.io"), ("search", "Search the tests")] {
        assert_ne!(said(&call(kind, title), ToolState::Stopped).verb, tr!("Stopped"), "{kind}");
    }
}

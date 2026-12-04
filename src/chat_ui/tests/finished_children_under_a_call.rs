//! The line under the answer of a turn counts the child agents that it started and saw through (`cursor::finished_children`). A helper that an agent's roster lists is told as a row of its own
//! under the call that began it (`acp::transcript::sync_subagents`: a kind of child, with that call for its parent), and the head of the run says `Started 1 agent` for the two rows: the line
//! counted both and said `2 complete` for one helper (seen on the unified `cursor-agent`'s helper turn, 2026-12-05).

use super::*;

fn user() -> Item {
    Item::User { text: "go".into(), queued: false, files: Vec::new() }
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: "done".into(), secs: 7 }
}

fn row(id: &str, kind: &str, agent: Option<&str>, parent: Option<&str>, state: ToolState) -> Item {
    Item::Tool(Tool {
        id: id.into(),
        title: format!("Row {id}"),
        kind: kind.into(),
        state,
        details: Vec::new(),
        whole: Vec::new(),
        parent: parent.map(str::to_string),
        agent: agent.map(str::to_string),
        args: None,
        purpose: None,
    })
}

#[test]
fn a_helper_that_is_listed_under_the_call_that_began_it_is_one_helper() {
    let items = vec![
        user(),
        row("call", chat_tools::SUBAGENT, None, None, ToolState::Done),
        row("call:helper", chat_tools::SUBAGENT, Some("general-purpose"), Some("call"), ToolState::Done),
        footer(),
    ];
    assert_eq!(cursor::finished_children(&items, 0, 3), 1, "the call and its helper are one task, as the head of the run counts them");
}

#[test]
fn every_call_that_began_a_helper_counts_and_so_does_a_helper_under_a_call_that_began_none() {
    // Two calls, each with its helper listed under it: two tasks.
    let two = vec![
        user(),
        row("a", chat_tools::SUBAGENT, None, None, ToolState::Done),
        row("b", chat_tools::SUBAGENT, None, None, ToolState::Done),
        row("a:one", chat_tools::SUBAGENT, Some("explore"), Some("a"), ToolState::Done),
        row("b:two", chat_tools::SUBAGENT, Some("explore"), Some("b"), ToolState::Done),
        footer(),
    ];
    assert_eq!(cursor::finished_children(&two, 0, 5), 2);
    // A call that the Thread has no reason to take for the start of a child (a tool the card does not know) has helpers listed under it: they are the tasks, as they were counted before.
    let unknown = vec![
        user(),
        row("tool", "other", None, None, ToolState::Done),
        row("tool:one", chat_tools::SUBAGENT, Some("explore"), Some("tool"), ToolState::Done),
        row("tool:two", chat_tools::SUBAGENT, Some("explore"), Some("tool"), ToolState::Done),
        footer(),
    ];
    assert_eq!(cursor::finished_children(&unknown, 0, 4), 2, "two helpers under a call that is no helper's");
}

#[test]
fn what_a_helper_is_still_at_or_failed_is_not_a_task_that_was_seen_through_and_the_turns_are_apart() {
    let items = vec![
        user(),
        row("call", chat_tools::SUBAGENT, None, None, ToolState::Done),
        row("call:helper", chat_tools::SUBAGENT, Some("explore"), Some("call"), ToolState::Running),
        row("other", chat_tools::SUBAGENT, None, None, ToolState::Failed),
        footer(),
        user(),
        row("next", chat_tools::SUBAGENT, None, None, ToolState::Done),
        row("next:helper", chat_tools::SUBAGENT, Some("explore"), Some("next"), ToolState::Done),
        footer(),
    ];
    assert_eq!(cursor::finished_children(&items, 0, 4), 1, "the call that ended counts, its helper that is at work and the call that failed do not");
    assert_eq!(cursor::finished_children(&items, 0, 8), 1, "the second turn has its one task, and not the first turn's");
}

#[test]
fn a_call_that_names_itself_as_its_parent_is_no_helper_under_itself() {
    let items = vec![user(), row("loop", chat_tools::SUBAGENT, Some("explore"), Some("loop"), ToolState::Done), footer()];
    assert_eq!(cursor::finished_children(&items, 0, 2), 1);
}

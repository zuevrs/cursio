//! A subagent under a call that failed or was cut short is over with it, whatever its own row went on saying: OpenCode's roster never hears how a `task` call failed, and its child stayed at
//! work for ever, counted by the pill of the Thread. One under a call that ended well is as it was said (it may have been started in the background). Pure: the items and the tree they make,
//! no window and no agent.

use super::*;

fn row(id: &str, parent: Option<&str>, state: ToolState) -> Item {
    Item::Tool(Tool {
        id: id.into(),
        title: format!("Row {id}"),
        kind: chat_tools::SUBAGENT.into(),
        state,
        details: Vec::new(),
        whole: Vec::new(),
        parent: parent.map(str::to_string),
        agent: Some("explore".into()),
        args: None,
        purpose: None,
    })
}

fn user() -> Item {
    Item::User { text: "go".into(), queued: false, files: Vec::new() }
}

/// How the child at the end of `items` stands, as a card and the list say it.
fn child_stands(items: &[Item]) -> ToolState {
    let tree = chat_tools::Tree::of(items);
    let at = items.len() - 1;
    subagent_card::lifecycle_state(items, &tree, at, tree.state(items, at))
}

#[test]
fn a_subagent_under_a_call_that_failed_or_was_stopped_is_over_with_it() {
    let failed = [user(), row("call", None, ToolState::Failed), row("call:child", Some("call"), ToolState::Running)];
    assert_eq!(child_stands(&failed), ToolState::Failed, "the call failed and nothing said how its child came out");
    let stopped = [user(), row("call", None, ToolState::Stopped), row("call:child", Some("call"), ToolState::Running)];
    assert_eq!(child_stands(&stopped), ToolState::Stopped);
}

#[test]
fn a_subagent_under_a_call_that_ended_well_or_under_none_is_as_it_was_said() {
    let done = [user(), row("call", None, ToolState::Done), row("call:child", Some("call"), ToolState::Running)];
    assert_eq!(child_stands(&done), ToolState::Running, "a subagent started in the background goes on after its call ended");
    let alone = [user(), row("child", None, ToolState::Running)];
    assert_eq!(child_stands(&alone), ToolState::Running, "a call of its own has no call over it");
    let over = [user(), row("call", None, ToolState::Failed), row("call:child", Some("call"), ToolState::Done)];
    assert_eq!(child_stands(&over), ToolState::Done, "what ended is not changed by the call that began it");
}

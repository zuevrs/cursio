//! What the row of a subagent in the roster says (`build159_one_agent_row`, item 4): what it was asked is its name (the handle, `explore#a0`, is in its tip),
//! how it stands is one of the window's words with how long it has worked, and a count that is zero is not said (`0 tools · 0 tokens` said nothing and took
//! the room of the row). Pure: no window and no agent.

use super::*;
use crate::acp::plan::{AgentStatus, Glance, Subagent};
use crate::agent_row::lines;

fn sub(status: AgentStatus, glance: Option<Glance>) -> Subagent {
    Subagent { id: "a0".into(), agent: "explore".into(), description: "Find where the rail card is drawn".into(), status, glance, ..Subagent::default() }
}

fn glance(tool_count: u64, tokens: u64, millis: u64) -> Option<Glance> {
    Some(Glance { tool_count, tokens, millis, tool: None, intent: None, ..Default::default() })
}

#[test]
fn a_subagent_row_has_no_zero_counts() {
    // Nothing is known of what it has done, or what is known is nothing: no counts.
    assert_eq!(rich::subagent_metrics(&sub(AgentStatus::Running, None)), None);
    assert_eq!(rich::subagent_metrics(&sub(AgentStatus::Running, glance(0, 0, 90_000))), None, "`0 tools \u{b7} 0 tokens` says nothing");
    // One that has counted something says both, as it always did.
    assert_eq!(rich::subagent_metrics(&sub(AgentStatus::Running, glance(3, 0, 0))).as_deref(), Some("3 tools \u{b7} 0 tokens"));
    assert_eq!(rich::subagent_metrics(&sub(AgentStatus::Running, glance(12, 3_400, 0))).as_deref(), Some("12 tools \u{b7} 3,400 tokens"));

    // What it was asked is its name, and it stands in one of the five words with how long it has worked, from a minute.
    let working = rich::subagent_row(&sub(AgentStatus::Running, glance(3, 1_200, 4 * 60_000)));
    assert_eq!(lines(&working, 260.0).text(), "Find where the rail card is drawn  Working \u{b7} 4m");
    assert_eq!(lines(&rich::subagent_row(&sub(AgentStatus::Pending, None)), 260.0).text(), "Find where the rail card is drawn  Working");
    assert_eq!(lines(&rich::subagent_row(&sub(AgentStatus::Running, glance(1, 1, 40_000))), 260.0).text(), "Find where the rail card is drawn  Working", "under a minute is no news");
    // One that is over has no clock: how long it ran is not how long ago it ended.
    for (status, word) in [(AgentStatus::Completed, "Done"), (AgentStatus::Failed, "Failed"), (AgentStatus::Aborted, "Stopped")] {
        let over = rich::subagent_row(&sub(status, glance(5, 900, 5 * 60_000)));
        assert_eq!(lines(&over, 260.0).text(), format!("Find where the rail card is drawn  {word}"), "{status:?}");
    }

    // The handle is in the tip, and not in the name; a subagent that was told nothing of what it is for is called by its handle.
    assert_eq!(rich::subagent_handle(&sub(AgentStatus::Running, None)), "explore#a0");
    let unnamed = Subagent { description: String::new(), ..sub(AgentStatus::Running, None) };
    assert_eq!(rich::subagent_row(&unnamed).name, "explore#a0");
    let tasked = Subagent { description: String::new(), task: "Map the rail".into(), assignment: "Read src/rail.rs".into(), ..sub(AgentStatus::Running, None) };
    assert_eq!(rich::subagent_row(&tasked).name, "Map the rail", "the name of its task before the first of what it was told");
}

/// b989: the zero-count rule is ONE rule (`Glance::counted`). The row that the window draws (`subagent_metrics`) and the line that a script reads
/// (`describe_agents`) tell counts for the same glances, and tell the same words: the row writes the middle dot where the line writes a comma.
#[test]
fn the_row_and_the_line_of_a_script_tell_the_counts_of_a_subagent_by_the_same_rule_and_in_the_same_words() {
    for (tools, tokens) in [(0, 0), (0, 700), (4, 0), (12, 3_400), (1_200, 1_234_567)] {
        let agent = sub(AgentStatus::Running, glance(tools, tokens, 0));
        let line = crate::acp::plan::describe_agents(std::slice::from_ref(&agent)).pop().expect("a line for the subagent");
        match rich::subagent_metrics(&agent) {
            None => assert!(!line.contains(" tools,") && !line.contains(" tokens"), "({tools}, {tokens}): the row says nothing and the line says {line:?}"),
            Some(row) => assert!(line.contains(&row.replace(" \u{b7} ", ", ")), "({tools}, {tokens}): the row says {row:?} and the line says {line:?}"),
        }
        assert_eq!(rich::subagent_metrics(&agent).is_some(), tools > 0 || tokens > 0, "({tools}, {tokens}): only both zero is nothing");
    }
}

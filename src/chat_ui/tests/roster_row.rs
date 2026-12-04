//! What the counts of a subagent say (`build159_one_agent_row`, item 4): a count that is zero is not said (`0 tools · 0 tokens` said nothing and took the room of the row). Pure: no window
//! and no agent. The old row of the roster (its name, its word and its clock) went with the list of helpers that replaced it (`subagent_list`): the pins of its words and widths are gone with it.

use super::*;
use crate::acp::plan::{AgentStatus, Glance, Subagent};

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

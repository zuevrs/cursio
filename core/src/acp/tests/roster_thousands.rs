//! The line that tells a test or a script what an omp subagent has done writes a count with its commas (`fix98`, p2, backlog b339). `describe_agents`
//! took each number as it came, `1200 tokens`, while the row that a person reads says `1,200 tokens`, and `diff::thousands` is the one way the program
//! writes a count (b340). The line stays what a script reads: the same words in the same order, and only a number from a thousand up set apart.

use crate::acp::plan::{describe_agents, AgentStatus, Glance, Subagent};

/// A subagent of omp that is at work, with the numbers of its progress record.
fn at_work(tools: u64, tokens: u64, tool: Option<&str>) -> Subagent {
    Subagent {
        id: "a".into(),
        agent: "explore".into(),
        description: "Find the loader".into(),
        status: AgentStatus::Running,
        glance: Some(Glance { tool_count: tools, tokens, millis: 2500, tool: tool.map(str::to_string), intent: None, ..Default::default() }),
        ..Subagent::default()
    }
}

/// The line of the one subagent, after the line that counts how many run.
fn line_of(subagent: Subagent) -> String {
    let mut lines = describe_agents(&[subagent]);
    assert_eq!(lines.len(), 2, "{lines:?}");
    lines.remove(1)
}

#[test]
fn a_count_from_a_thousand_up_takes_its_commas_in_the_line_of_a_subagent_and_one_under_it_is_as_it_was() {
    for (tools, tokens, said) in [
        (3, 1200, "(3 tools, 1,200 tokens, at grep)"),
        (2, 3100, "(2 tools, 3,100 tokens, at grep)"),
        (3, 999, "(3 tools, 999 tokens, at grep)"),
        (3, 1000, "(3 tools, 1,000 tokens, at grep)"),
        (1000, 3100, "(1,000 tools, 3,100 tokens, at grep)"),
        // MENDED to the new fact by b941: this said `(0 tools, 0 tokens, at grep)`. The row of the window has told no counts where both are zero since build159
        // item 4 (`rich::subagent_metrics`), and the line says the same words: the tool that is at work is all there is to tell.
        (0, 0, "(at grep)"),
        (12, 1_234_567, "(12 tools, 1,234,567 tokens, at grep)"),
    ] {
        assert_eq!(line_of(at_work(tools, tokens, Some("grep"))), format!("subagent running explore#0: Find the loader {said}"), "{tools} {tokens}");
    }
}

/// b941: the row of the window says the counts of a subagent's work only where one of the two is more than zero, and then both (`3 tools \u{b7} 0 tokens`);
/// the line that a script reads says the same words and no more: a subagent that has counted nothing has no `0 tools, 0 tokens` in its line.
#[test]
fn the_line_of_a_subagent_tells_no_counts_where_both_are_zero_as_the_row_of_the_window_does() {
    assert_eq!(line_of(at_work(0, 0, Some("grep"))), "subagent running explore#0: Find the loader (at grep)");
    assert_eq!(line_of(at_work(0, 0, None)), "subagent running explore#0: Find the loader");
    // One that has counted something says both, as the row does.
    assert_eq!(line_of(at_work(3, 0, None)), "subagent running explore#0: Find the loader (3 tools, 0 tokens)");
    assert_eq!(line_of(at_work(0, 1200, Some("grep"))), "subagent running explore#0: Find the loader (0 tools, 1,200 tokens, at grep)");
}

#[test]
fn the_line_is_the_same_but_for_the_number_when_no_tool_is_at_work_and_has_no_numbers_when_there_is_no_record() {
    assert_eq!(line_of(at_work(2, 3100, None)), "subagent running explore#0: Find the loader (2 tools, 3,100 tokens)");
    let mut quiet = at_work(0, 0, None);
    quiet.glance = None;
    assert_eq!(line_of(quiet), "subagent running explore#0: Find the loader");
}

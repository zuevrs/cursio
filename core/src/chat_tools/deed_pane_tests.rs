//! The pane that a call to start an agent made, read from what the call printed (`deed_of`): the number alone on the first line, or, for a start that waited for the agent and that the door held
//! (`mcp::hold::PRINTED_SO_FAR`), after the words that say what it had printed. The pane is what the row of the call opens.

use super::*;

fn started(printed: &[&str]) -> Tool {
    Tool {
        id: "1".into(),
        title: "mcp__cursio__agent_start".into(),
        kind: "other".into(),
        state: ToolState::Done,
        details: printed.iter().map(|line| Detail::Output(line.to_string())).collect(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: Some("name: Ada".into()),
        purpose: None,
    }
}

#[test]
fn the_pane_of_a_start_is_the_number_that_it_printed_alone_or_after_the_words_of_a_hold() {
    let held = crate::mcp::hold::PRINTED_SO_FAR;
    let cases: &[(&[&str], Option<u32>)] = &[
        (&["12"], Some(12)),
        (&["12", "More work for it: agent_prompt"], Some(12)),
        // A start that waited for the agent and was held says its own words first, and the pane's number after the line that tells what it had printed.
        (&["It is still at work.", held, "12"], Some(12)),
        (&[held, "12"], Some(12)),
        // A number in the words of a hold is no pane, a line that is more than a number is none, and a start that printed no number has no pane to open.
        (&["It is still at work (3 minutes)", "7"], None),
        (&["It is still at work.", held, "pane 12"], None),
        (&[held], None),
        (&["could not start"], None),
        (&[], None),
    ];
    for (printed, pane) in cases {
        assert_eq!(deed_of(&started(printed)).pane, *pane, "{printed:?}");
    }
}

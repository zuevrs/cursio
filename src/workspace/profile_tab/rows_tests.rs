//! The profiles that a person made in Settings, Agents are lines of the menu of the `+`, and the palette lists them too: by its name each is found among the agents that can be started, and a press does
//! what the line of the menu does. What a profile cannot start from here (its agent is not installed, or has no Thread here) has no row: a press would only say so, and the menu and the page say why.

use super::*;

fn line(name: &str, detail: &str, grey: bool) -> ProfileLine {
    ProfileLine { name: name.to_string(), detail: detail.to_string(), grey }
}

#[test]
fn a_profile_that_can_start_has_a_row_by_its_name_and_one_that_cannot_has_none() {
    let lines = [
        line("Review", "Claude Code \u{b7} opus \u{b7} high", false),
        line("Plan", "Codex is not installed here", true),
        line("Quick", "Gemini CLI", false),
    ];
    let rows = rows(&lines);
    let named: Vec<(&str, &Choice)> = rows.iter().map(|row| (row.title.as_str(), &row.choice)).collect();
    assert_eq!(named, [("Review", &Choice::Profile("Review".into())), ("Quick", &Choice::Profile("Quick".into()))], "in the order of the file, a grey one left out");
    assert_eq!(rows[0].detail.as_deref(), Some("Claude Code \u{b7} opus \u{b7} high"), "what it starts is the line under its name, as in the menu");
}

#[test]
fn no_profile_is_no_row() {
    assert!(rows(&[]).is_empty());
    assert!(rows(&[line("Plan", "Codex is not installed here", true)]).is_empty());
}

//! b4946: what a short window holds with agents that are only found: the note of the found agents in a roomy window and not in a short one. (Where the switch, What exactly? and Continue stand in the first
//! view of a small window was pinned here by points and is no longer: the card holds more now and scrolls, and a position is a look.)

use super::*;

/// An agent that is here and that nothing says anything of: found.
fn found(agent: Agent) -> Row {
    row(agent, true, None)
}

/// `count` of Gemini CLI, pi and omp, which are here and only found, and Claude Code, which is ready: the first screen of a person whose agents say nothing of being signed in.
fn found_beside_one_that_is_ready(count: usize) -> Vec<Row> {
    let mut rows = vec![ready(Agent::Claude)];
    rows.extend([Agent::Gemini, Agent::Pi, Agent::Omp].into_iter().take(count).map(found));
    rows
}

#[gpui_kit::test]
fn the_note_of_the_found_agents_is_in_the_body_of_a_roomy_window_and_not_of_a_short_one(cx: &mut TestAppContext) {
    let rows = found_beside_one_that_is_ready(2);
    let (_guard, _handle, wide) = welcome_window(cx, rows.clone(), None, WIDE);
    let said = describe(cx, &wide);
    assert!(said.lines().any(|line| line.starts_with("  note: ")), "a roomy window says why the agents are only found, once: {said}");
    drop(wide);
    let (_handle, low) = open_welcome_window(cx, rows, None, LOW);
    let said = describe(cx, &low);
    assert!(!said.lines().any(|line| line.starts_with("  note: ")), "a short window has no line to spare for it, and the marks say it when pointed at: {said}");
    // The agents are as found as before: each has its row and its step.
    assert!(said.contains("  line: Gemini CLI is found [Sign in]\n") && said.contains("  line: pi is found [Sign in]\n"), "{said}");
}

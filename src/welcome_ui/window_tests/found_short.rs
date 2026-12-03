//! b4946: what a short window holds with agents that are only found: the switch, What exactly? and Continue in the first view with one and two of them, and the note of the found agents in a roomy window and not in a short one.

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
fn in_a_small_window_the_switch_what_exactly_and_continue_are_in_the_first_view_with_one_and_two_agents_that_are_only_found(cx: &mut TestAppContext) {
    for size in SMALL_SIZES {
        for count in [1, 2] {
            let rows = found_beside_one_that_is_ready(count);
            let (_guard, handle, view) = welcome_window(cx, rows, None, size);
            let at_rest = spots(cx, handle);
            let (top, bottom) = seen_through(cx, &view);
            for name in ["welcome-switch", "welcome-switch-words", "welcome-exactly"] {
                let [_, y, _, h] = *at_rest.get(name).unwrap_or_else(|| panic!("{name} is not drawn: {:?}", at_rest.keys()));
                assert!(y >= top - 1.0 && y + h <= bottom + 1.0, "{count} found agent(s), {size:?}: {name} is at {y} high {h} and the body shows {top}..{bottom}");
            }
            let said = describe(cx, &view);
            assert!(!said.contains("  scroll:"), "{count} found agent(s), {size:?}: nothing is under the fold, so no fade says so: {said}");
            let [_, next_y, _, next_h] = at_rest["welcome-next"];
            assert!(next_y + next_h <= size.1 && next_y >= bottom - 1.0, "{count}, {size:?}: Continue is {:?} under a body to {bottom}", at_rest["welcome-next"]);
        }
    }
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

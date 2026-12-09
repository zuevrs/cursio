//! What the first screen says about its dots and about what went wrong: one dim line names the colours that stand, the agents that failed for one reason are one red line, and the one
//! line under the marks says where to go next. Which colours are named, in what order, and how many lines there are is what these check; the words are the ones of `Stand` and are not pinned.

use super::*;

#[gpui_kit::test]
fn the_dots_are_named_once_in_one_line_in_the_order_of_their_colours_and_only_after_the_programs_have_answered(cx: &mut TestAppContext) {
    let rows = vec![ready(Agent::Claude), signed_out(Agent::Codex), away(Agent::Cursor), away(Agent::Gemini)];
    let (_guard, handle, view) = welcome_window(cx, rows, None, WIDE);
    let said = describe(cx, &view);
    let legend = format!(
        "  legend: green {} | amber {} | grey {}\n",
        crate::welcome::stand::Stand::Ready.word(),
        crate::welcome::stand::Stand::SignIn.word(),
        crate::welcome::stand::Stand::NotInstalled.word()
    );
    assert!(said.contains(&legend), "each colour once, green first, grey after amber: {said}");
    assert_eq!(said.matches("  legend: ").count(), 1, "{said}");
    assert!(is_drawn(cx, handle, "welcome-legend"));

    // While the programs are still being asked no dot is lit, so there is nothing to name.
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.asking = true;
            cx.notify();
        })
    });
    let asking = describe(cx, &view);
    assert!(!asking.contains("  legend: "), "{asking}");
    assert!(!is_drawn(cx, handle, "welcome-legend"));
}

#[gpui_kit::test]
fn a_colour_that_no_mark_has_is_not_named(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], None, WIDE);
    let said = describe(cx, &view);
    let line = said.lines().find(|line| line.starts_with("  legend: ")).unwrap_or_else(|| panic!("{said}"));
    assert!(line.starts_with("  legend: green ") && !line.contains('|'), "only the green stands: {line}");
    assert!(is_drawn(cx, handle, "welcome-legend"));
}

#[gpui_kit::test]
fn the_agents_that_failed_for_one_reason_are_one_red_line_and_the_dots_of_all_of_them_are_red(cx: &mut TestAppContext) {
    let rows = vec![ready(Agent::Claude), ready(Agent::Codex), ready(Agent::Pi), ready(Agent::Cursor)];
    let (_guard, handle, view) = welcome_window(cx, rows, None, WIDE);
    let shared = "cannot write the settings: Permission denied";
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.failed = vec![
                (Agent::Claude, shared.to_string()),
                (Agent::Codex, shared.to_string()),
                (Agent::Pi, "cannot link the skill: File exists".to_string()),
            ];
            cx.notify();
        })
    });
    let said = describe(cx, &view);
    let failed: Vec<&str> = said.lines().filter(|line| line.starts_with("  failed: ")).collect();
    assert_eq!(failed.len(), 2, "a line for each reason and not for each agent: {said}");
    assert!(failed[0].contains(Agent::Claude.title()) && failed[0].contains(Agent::Codex.title()) && failed[0].contains(shared), "{failed:?}");
    assert!(failed[1].contains(Agent::Pi.title()) && !failed[1].contains(Agent::Claude.title()), "{failed:?}");
    let lines = drawn(cx, handle).into_iter().filter(|name| name.starts_with("welcome-failed-")).count();
    assert_eq!(lines, 2, "and the screen draws as many");
    // Each of the three is red in the marks, and the legend names the red once.
    for agent in [Agent::Claude, Agent::Codex, Agent::Pi] {
        assert!(said.contains(&format!("  {}: could not be set up\n", agent.title())), "{said}");
    }
    assert!(said.contains(&format!("red {}", tr!("Setup failed"))), "{said}");
    assert!(said.contains(&format!("green {}", crate::welcome::stand::Stand::Ready.word())), "Cursor, which did not fail, is still green: {said}");
}

#[gpui_kit::test]
fn two_agents_that_have_to_sign_in_have_the_line_that_names_both_where_none_is_ready(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, vec![signed_out(Agent::Claude), signed_out(Agent::Codex), away(Agent::Cursor)], None, WIDE);
    let said = describe(cx, &view);
    let line = said.lines().find(|line| line.starts_with("  line: ")).unwrap_or_else(|| panic!("no line under the marks: {said}"));
    assert!(line.contains(Agent::Claude.title()) && line.contains(Agent::Codex.title()), "{line}");
    assert!(!said.contains("  switch:") && !is_drawn(cx, handle, "welcome-switch"), "no agent is there to set up: {said}");

    // Where another is ready the switch has the place and the dots say the rest: no second line.
    drop(view);
    let (_handle, view) = open_welcome_window(cx, vec![ready(Agent::Pi), signed_out(Agent::Claude), signed_out(Agent::Codex)], None, WIDE);
    let said = describe(cx, &view);
    assert!(!said.contains("  line: ") && said.contains("  switch: on"), "{said}");
}

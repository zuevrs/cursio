//! b4742: with some agents here and some not, one quiet line under the rows names the ones that are not, and has `Install…`, which shows how each of those is installed
//! (the lines and the control of the first screen with no agent found, for these agents only).

use super::*;

/// Every agent of the card: those of `here` as they are given, and the rest away.
fn most_away(here: &[Row]) -> Vec<Row> {
    let mut rows: Vec<Row> = here.to_vec();
    rows.extend(Agent::all().iter().filter(|agent| !here.iter().any(|row| row.agent == **agent)).map(|agent| away(*agent)));
    rows
}

/// Every agent of the card here and signed in, except those of `away_for`.
fn most_here(away_for: &[Agent]) -> Vec<Row> {
    Agent::all().iter().map(|agent| if away_for.contains(agent) { away(*agent) } else { ready(*agent) }).collect()
}

/// The name that the control of an agent's install line has (the slug of the agent's name, as the Agents page names it). `click` wants a name that lives as long as the test binary.
fn control_of(agent: Agent) -> &'static str {
    Box::leak(format!("agent-install-terminal-{}", probe::slug(agent.title(), String::new)).into_boxed_str())
}

/// What the line says, from the description: the text between its label and the action.
fn not_here_of(said: &str) -> Option<&str> {
    said.lines().find_map(|line| line.strip_prefix("  not here: ")?.strip_suffix(" [Install…]"))
}

#[gpui_kit::test]
fn with_one_agent_here_one_line_names_the_twelve_that_are_not_and_install_shows_their_lines_and_no_other(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, most_away(&[ready(Agent::Claude)]), None, WIDE);
    let said = describe(cx, &view);
    let names = not_here_of(&said).unwrap_or_else(|| panic!("the line is there: {said}"));
    assert!(!names.contains("Claude Code"), "an agent that is here is not said to be missing: {names}");
    for agent in Agent::all().iter().filter(|agent| **agent != Agent::Claude) {
        assert!(names.contains(agent.title()), "{agent:?} is not here, so the line names it: {names}");
    }
    assert!(is_drawn(cx, handle, "welcome-not-here") && is_drawn(cx, handle, "welcome-install-more"), "{:?}", drawn(cx, handle));
    // The way to install them waits for the press, as the lines do where no agent was found.
    assert!(!said.contains("    install:") && !is_drawn(cx, handle, "welcome-install-back"), "{said}");
    for (agent, _) in crate::testkit::firstrun::install_lines() {
        assert!(!is_drawn(cx, handle, control_of(agent)), "{agent:?}");
    }

    click(cx, handle, &view, "welcome-install-more");
    let said = describe(cx, &view);
    for (agent, line) in crate::testkit::firstrun::install_lines().into_iter().filter(|(agent, _)| *agent != Agent::Claude) {
        assert!(is_drawn(cx, handle, control_of(agent)), "{agent:?}: {:?}", drawn(cx, handle));
        assert!(said.contains(&format!("    install: {}: {line} [Install in a terminal]\n", agent.title())), "{agent:?}: {said}");
    }
    assert!(!is_drawn(cx, handle, control_of(Agent::Claude)) && !said.contains("    install: Claude Code"), "the agent that is here has no line: {said}");
    assert!(is_drawn(cx, handle, "welcome-install-back") && said.contains("    install back: "), "the card says once where it comes back from: {said}");

    // A press on a line asks for that line, and names the agent, so that the window can bring the card back when the program that is run there ends.
    let (heard, _listening) = listen(cx, &view);
    let (agent, line) = crate::testkit::firstrun::install_lines().into_iter().find(|(agent, _)| *agent == Agent::Codex).expect("Codex has a line");
    click(cx, handle, &view, control_of(agent));
    assert_eq!(*heard.borrow(), [Heard::Install(Agent::Codex, line.to_string())]);
}

#[gpui_kit::test]
fn with_all_but_one_here_the_line_names_that_one_and_with_all_here_or_none_here_there_is_no_such_line(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, most_here(&[Agent::Dsh]), None, WIDE);
    let said = describe(cx, &view);
    let names = not_here_of(&said).unwrap_or_else(|| panic!("the line is there: {said}"));
    assert!(names.contains(Agent::Dsh.title()) && Agent::all().iter().filter(|agent| **agent != Agent::Dsh).all(|agent| !names.contains(agent.title())), "only dsh is named: {said}");
    assert!(is_drawn(cx, handle, "welcome-install-more"));
    click(cx, handle, &view, "welcome-install-more");
    let said = describe(cx, &view);
    assert_eq!(said.matches("    install: ").count(), 1, "one line, for the one that is not here: {said}");
    assert!(said.contains("    install: dsh: npm install -g @deepseek-ai/dsh [Install in a terminal]\n"), "{said}");
    drop(view);

    // Every agent here: nothing is missing, so nothing is said of it.
    let (handle, all) = open_welcome_window(cx, most_here(&[]), None, WIDE);
    let said = describe(cx, &all);
    assert!(not_here_of(&said).is_none() && !said.contains("  not here:") && !is_drawn(cx, handle, "welcome-install-more") && !is_drawn(cx, handle, "welcome-not-here"), "{said}");
    drop(all);

    // No agent here: the one action that shows how to install every agent is the card's, and the line is not.
    let (handle, none) = open_welcome_window(cx, most_away(&[]), None, WIDE);
    let said = describe(cx, &none);
    assert!(!said.contains("  not here:") && !is_drawn(cx, handle, "welcome-install-more") && is_drawn(cx, handle, "first-tab-install"), "{said}");
}

#[gpui_kit::test]
fn the_line_is_not_said_while_the_programs_are_still_asked_and_an_agent_that_has_to_sign_in_is_here_and_not_missing(cx: &mut TestAppContext) {
    // Codex says it is signed out: it is here, so it is not one of the missing, and a row of its own carries its step.
    let (_guard, _handle, view) = welcome_window(cx, most_away(&[signed_out(Agent::Codex)]), None, WIDE);
    let said = describe(cx, &view);
    let names = not_here_of(&said).unwrap_or_else(|| panic!("{said}"));
    assert!(!names.contains("Codex") && names.contains("Claude Code"), "{names}");
    cx.update(|cx| view.update(cx, |view, _| view.asking = true));
    let said = describe(cx, &view);
    assert!(!said.contains("  not here:"), "nothing is said of how the agents stand until the programs have answered: {said}");
}

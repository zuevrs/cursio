//! b4945: the line of the agents that are not here is in every window, and it is the last of the body: the choice above it (the switch, What exactly?, Continue) is what the first view is for.

use super::*;

/// An agent that is here and that nothing says anything of: found.
fn found(agent: Agent) -> Row {
    row(agent, true, None)
}

/// Every agent of the card: those of `here` as they are given, and the rest away.
fn with_the_rest_away(here: &[Row]) -> Vec<Row> {
    let mut rows: Vec<Row> = here.to_vec();
    rows.extend(Agent::all().iter().filter(|agent| !here.iter().any(|row| row.agent == **agent)).map(|agent| away(*agent)));
    rows
}

#[gpui_kit::test]
fn the_line_of_the_agents_that_are_not_here_is_in_every_window_and_stands_after_what_exactly(cx: &mut TestAppContext) {
    let rows = with_the_rest_away(&[ready(Agent::Claude), found(Agent::Pi)]);
    let (_guard, handle, view) = welcome_window(cx, rows.clone(), None, WIDE);
    let mut views = vec![(WIDE, handle, view)];
    for size in [LOW, (700.0, 540.0)] {
        let (handle, view) = open_welcome_window(cx, rows.clone(), None, size);
        views.push((size, handle, view));
    }
    for (size, handle, view) in views {
        let said = describe(cx, &view);
        // It was left out of a window lower than 600 so as not to push the choice down; it is under the choice now, so no window leaves it out.
        assert!(said.contains("  not here: "), "{size:?}: {said}");
        assert!(
            said.find("  exactly:").unwrap() < said.find("  not here:").unwrap(),
            "{size:?}: the description says them in the order they are drawn: {said}"
        );
        let at = spots(cx, handle);
        let [_, exactly_y, _, _] = at["welcome-exactly"];
        let [_, not_here_y, _, _] = at["welcome-not-here"];
        let [_, install_y, _, _] = at["welcome-install-more"];
        assert!(not_here_y > exactly_y && install_y > not_here_y, "{size:?}: What exactly? at {exactly_y}, the line at {not_here_y}, its action at {install_y}");
        // A window that cannot hold it shows it under the fade, and takes it into view when the body is taken to its end.
        scroll_to(cx, handle, &view, 10_000.0);
        let (top, bottom) = seen_through(cx, &view);
        let [_, y, _, h] = spots(cx, handle)["welcome-install-more"];
        assert!(y >= top - 1.0 && y + h <= bottom + 1.0, "{size:?}: the action is at {y} high {h} and the end of the body shows {top}..{bottom}");
    }
}


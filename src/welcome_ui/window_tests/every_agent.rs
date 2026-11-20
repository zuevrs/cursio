//! The first screen with every agent of the registry in its row of marks, and not the handful that the other tests give it: with thirteen
//! agents the row went on to a second line, which is 46 points of the first view, and the least windows lost what `fix14_welcome_small`
//! promised them (the switch, "What exactly?" and Continue, with one or two agents to sign in).

use super::*;

/// Every agent of the registry as the first run finds them: `count` of Claude Code, Cursor Agent and Gemini CLI have to sign in, Codex is ready,
/// and the rest are not on this Mac.
fn every_agent(count: usize) -> Vec<Row> {
    let signing: Vec<Agent> = [Agent::Claude, Agent::Cursor, Agent::Gemini].into_iter().take(count).collect();
    Agent::all()
        .iter()
        .copied()
        .map(|agent| if signing.contains(&agent) { signed_out(agent) } else if agent == Agent::Codex { ready(agent) } else { away(agent) })
        .collect()
}

#[test]
fn the_marks_keep_their_size_while_they_fit_in_a_row_and_shrink_to_one_row_where_they_would_not() {
    // Nine agents and eleven stand in a row of the card as they always did.
    let usual = (MARK, controls::SM + 2.0);
    assert_eq!(marks_fit(9, 560.0), usual);
    assert_eq!(marks_fit(11, 560.0), usual);
    // Twelve do not at the usual gap, and the registry has thirteen today: the gap is the least and the marks are as big as the row allows.
    assert_eq!(marks_fit(12, 560.0), (MARK, MARK_GAP));
    for card in [526.4, 560.0] {
        let (size, gap) = marks_fit(13, card);
        let room = card - 2.0 * controls::XL;
        assert!((MARK_LEAST..MARK).contains(&size) && gap == MARK_GAP, "{size} and {gap} in a card of {card}");
        assert!(13.0 * size + 12.0 * gap <= room, "13 marks of {size}, {gap} apart, are {} in {room}", 13.0 * size + 12.0 * gap);
    }
    // A card too narrow for the least mark keeps the least, and the row goes on to a second line there.
    assert_eq!(marks_fit(13, 300.0), (MARK_LEAST, MARK_GAP));
    // No agent at all is no division by nothing.
    assert_eq!(marks_fit(0, 560.0), usual);
}

#[gpui_kit::test]
fn with_every_agent_of_the_registry_the_marks_are_one_row_and_the_small_windows_hold_the_first_view(cx: &mut TestAppContext) {
    for size in SMALL_SIZES {
        for count in [1, 2] {
            let rows = every_agent(count);
            let (_guard, handle, view) = welcome_window(cx, rows.clone(), None, size);
            let at_rest = spots(cx, handle);
            // The marks are all in one row: a second row is a mark and a gap taken from the first view.
            let marks: Vec<[f32; 4]> = at_rest.iter().filter(|(name, _)| name.starts_with("welcome-mark-")).map(|(_, spot)| *spot).collect();
            assert_eq!(marks.len(), Agent::all().len(), "{count} to sign in, {size:?}: {:?}", at_rest.keys());
            assert!(marks.iter().all(|mark| (mark[1] - marks[0][1]).abs() < 0.5), "{count} to sign in, {size:?}: the marks stand in more than one row: {marks:?}");
            // What is pressed in the body is wholly in what the body shows, before anything is scrolled, and nothing says that there is more.
            let (top, bottom) = seen_through(cx, &view);
            let mut pressed = vec!["welcome-switch".to_string(), "welcome-switch-words".to_string(), "welcome-exactly".to_string()];
            pressed.extend(sign_in_names(&rows));
            for name in &pressed {
                let [_, y, _, h] = *at_rest.get(name).unwrap_or_else(|| panic!("{name} is not drawn: {:?}", at_rest.keys()));
                assert!(y >= top - 1.0 && y + h <= bottom + 1.0, "{count} to sign in, {size:?}: {name} is at {y} high {h} and the body shows {top}..{bottom}");
            }
            let said = describe(cx, &view);
            assert!(!said.contains("  scroll:"), "{count} to sign in, {size:?}: {said}");
            let [_, next_y, _, next_h] = at_rest["welcome-next"];
            assert!(next_y + next_h <= size.1 && next_y >= bottom - 1.0, "{count} to sign in, {size:?}: Continue is {:?} under a body to {bottom}", at_rest["welcome-next"]);
        }
    }
}

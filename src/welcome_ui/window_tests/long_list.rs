//! b4943: a list of agents so long that the box of the switch would not keep the update line in the first view (`LONG_LIST`): the line stands in the foot beside Continue, as in a short window, and the switch and What exactly? are in the first view.

use super::*;

/// A window 900 high, the height at which the card is as high as it gets.
const TALL: (f32, f32) = (1200.0, 900.0);

/// Claude Code, which is ready, and `count` more agents that are here and that nothing says anything of: found.
fn found_beside_one_that_is_ready(count: usize) -> Vec<Row> {
    let mut rows = vec![ready(Agent::Claude)];
    rows.extend(Agent::all().iter().copied().filter(|agent| *agent != Agent::Claude).take(count).map(|agent| row(agent, true, None)));
    rows
}

#[gpui_kit::test]
fn the_update_line_is_in_the_box_up_to_a_long_list_and_in_the_foot_from_it(cx: &mut TestAppContext) {
    for (count, in_the_box) in [(LONG_LIST - 1, true), (LONG_LIST, false)] {
        let (_guard, handle, view) = welcome_window(cx, found_beside_one_that_is_ready(count), None, TALL);
        let all = spots(cx, handle);
        let (line, next, exactly) = (all["welcome-update-line"], all["welcome-next"], all["welcome-exactly"]);
        assert_eq!(line[1] + line[3] <= exactly[1], in_the_box, "{count} found agents: the line is {line:?}, What exactly? {exactly:?}, Continue {next:?}");
        if !in_the_box {
            assert!(line[0] + line[2] <= next[0], "beside Continue and not over it: {line:?} {next:?}");
        }
        assert_eq!(describe(cx, &view).matches("  update line:").count(), 1, "{count}: said once");
        drop(view);
    }
}

#[gpui_kit::test]
fn with_every_agent_here_what_exactly_is_in_the_first_view_beside_the_line_in_the_foot(cx: &mut TestAppContext) {
    // The person who has all thirteen: two of them say that they are signed out and eleven are only found. The box of the switch with the line at its foot went 33 points under the fold.
    let rows: Vec<Row> =
        Agent::all().iter().copied().map(|agent| if matches!(agent, Agent::Claude | Agent::Codex) { signed_out(agent) } else { row(agent, true, None) }).collect();
    let (_guard, handle, view) = welcome_window(cx, rows, None, TALL);
    let all = spots(cx, handle);
    let (_, bottom) = seen_through(cx, &view);
    for name in ["welcome-switch", "welcome-switch-words", "welcome-exactly"] {
        let [_, y, _, h] = *all.get(name).unwrap_or_else(|| panic!("{name} is not drawn: {:?}", all.keys()));
        assert!(y + h <= bottom + 1.0, "{name} is at {y} high {h} and the body shows to {bottom}");
    }
    let (line, next) = (all["welcome-update-line"], all["welcome-next"]);
    assert!(line[0] + line[2] <= next[0], "the line is in the foot, left of Continue: {line:?} {next:?}");
}

#[gpui_kit::test]
fn a_third_row_that_carries_a_step_in_a_low_roomy_card_has_the_line_in_the_foot_and_the_choice_in_the_first_view(cx: &mut TestAppContext) {
    // 700 x 540 is the lowest window that is not short: its card is 486 high. Two rows that are only found hold the line in the box; the third took What exactly? under the fold.
    for (count, in_the_box) in [(2, true), (3, false)] {
        let (_guard, handle, view) = welcome_window(cx, found_beside_one_that_is_ready(count), None, (700.0, SHORT));
        let all = spots(cx, handle);
        let (_, bottom) = seen_through(cx, &view);
        let (line, next, exactly) = (all["welcome-update-line"], all["welcome-next"], all["welcome-exactly"]);
        assert_eq!(line[1] + line[3] <= exactly[1], in_the_box, "{count} found agents: the line is {line:?}, What exactly? {exactly:?}, Continue {next:?}");
        assert!(exactly[1] + exactly[3] <= bottom + 1.0, "{count} found agents: What exactly? is at {} high {} and the body shows to {bottom}", exactly[1], exactly[3]);
        drop(view);
    }
}

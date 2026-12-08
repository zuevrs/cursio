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
fn a_third_row_that_carries_a_step_in_a_low_roomy_card_has_the_line_in_the_foot(cx: &mut TestAppContext) {
    // 700 x 540 is the lowest window that is not short: its card is 486 high. Two rows that are only found hold the line in the box; from the third the line is in the foot.
    for (count, in_the_box) in [(2, true), (3, false)] {
        let (_guard, handle, view) = welcome_window(cx, found_beside_one_that_is_ready(count), None, (700.0, SHORT));
        let all = spots(cx, handle);
        let (line, next, exactly) = (all["welcome-update-line"], all["welcome-next"], all["welcome-exactly"]);
        assert_eq!(line[1] + line[3] <= exactly[1], in_the_box, "{count} found agents: the line is {line:?}, What exactly? {exactly:?}, Continue {next:?}");
        drop(view);
    }
}

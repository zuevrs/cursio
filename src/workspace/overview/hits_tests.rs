//! What the person presses in the Grid is found in 24 points, whatever it is drawn at (a card's close mark is 18). The windows are of GPUI's
//! test platform, with plain panes that say how they stand (no program starts).

use super::trays::names_tests::{Opened, attach_tab, open, pane_info, quiet_workspace, status_of};
use super::*;
use crate::controls::HIT;
use crate::wire::AgentState;
use crate::workspace::popover_kit;
use gpui_kit::TestAppContext;
use std::collections::BTreeMap;

/// Four tabs: an agent at work, two that ask (one a Claude's, one a Codex's) and one that is done.
fn window_of_four(cx: &mut TestAppContext) -> Opened {
    popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        let tabs = [
            ("claude", AgentState::Working, "Working", "Draft the migration", "Writer"),
            ("codex", AgentState::Waiting, "Question: run the migration?", "Check the schema", "Reviewer"),
            ("claude", AgentState::Waiting, "Permission: write src/lib.rs?", "Add the tests", "Tester"),
            ("codex", AgentState::Done, "Done", "Audit the routes", "Auditor"),
        ];
        for (n, (process, state, message, task, name)) in tabs.into_iter().enumerate() {
            let info = pane_info(n as u32 + 1, process, Some(status_of(state, message, task, 1)));
            attach_tab(&mut ws, &info, Some(name), window, cx);
        }
        ws.active = 0;
        ws
    })
}

fn boxes_of(cx: &mut TestAppContext, (_, handle, _): &Opened, prefix: &str) -> BTreeMap<String, [f32; 4]> {
    popover_kit::spots(cx, *handle, prefix)
}

/// The controls of `boxes` whose names begin with one of `prefixes`, each as large as `HIT` both ways; how many there were.
fn found_in_24(boxes: &BTreeMap<String, [f32; 4]>, prefixes: &[&str], what: &str) -> usize {
    let pressed: Vec<(&String, &[f32; 4])> = boxes.iter().filter(|(name, _)| prefixes.iter().any(|prefix| name.starts_with(prefix))).collect();
    for (name, [_, _, w, h]) in &pressed {
        assert!(*w >= HIT - 0.5 && *h >= HIT - 0.5, "{what}: {name} is found in {w} x {h} points, and less than {HIT} is too little to hit");
    }
    pressed.len()
}

#[gpui_kit::test]
fn the_close_mark_of_a_card_of_the_grid_is_24_points_to_hit(cx: &mut TestAppContext) {
    let opened = window_of_four(cx);
    open(cx, &opened, ViewMode::Grid);
    let boxes = boxes_of(cx, &opened, "overview-close-");
    assert_eq!(found_in_24(&boxes, &["overview-close-"], "the Grid"), 4, "a close mark for each of the four cards: {boxes:?}");
}

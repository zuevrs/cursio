//! What the person presses in the Grid and in the Timeline is found in 24 points, whatever it is drawn at (a card's close mark is 18, a
//! chip is 20 or 23, the Answer button of a pill is 20), and the Timeline's page is its card and no paragraph of help under it. The windows
//! are of GPUI's test platform, with plain panes that say how they stand (no program starts).

use super::trays::names_tests::{Opened, attach_tab, open, pane_info, quiet_workspace, status_of};
use super::*;
use crate::controls::HIT;
use crate::wire::AgentState;
use crate::workspace::popover_kit;
use gpui_kit::TestAppContext;
use std::collections::BTreeMap;

/// Four tabs: an agent at work, two that ask (one a Claude's, one a Codex's: the Timeline puts an Answer button on each of their pills and
/// a chip on each of their lanes) and one that is done.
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
fn every_pressable_control_of_the_timeline_is_24_points_to_hit(cx: &mut TestAppContext) {
    let opened = window_of_four(cx);
    open(cx, &opened, ViewMode::Timeline);
    let boxes = boxes_of(cx, &opened, "timeline-");
    // The chip over the lanes, the chip of each lane that asks, the Answer button of each pill that asks, and the pills themselves.
    for family in ["timeline-needs", "timeline-needs-", "timeline-answer-", "timeline-pill-"] {
        let there = boxes.keys().filter(|name| name.starts_with(family) && (family != "timeline-needs" || *name == "timeline-needs")).count();
        assert!(there > 0, "no {family}... is drawn; what is: {:?}", boxes.keys().collect::<Vec<_>>());
    }
    let count = found_in_24(&boxes, &["timeline-needs", "timeline-answer-", "timeline-pill-"], "the Timeline");
    assert!(count >= 6, "the chip, two chips, two buttons and the pills: {count}");
}

#[gpui_kit::test]
fn the_close_mark_of_a_card_of_the_grid_is_24_points_to_hit(cx: &mut TestAppContext) {
    let opened = window_of_four(cx);
    open(cx, &opened, ViewMode::Grid);
    let boxes = boxes_of(cx, &opened, "overview-close-");
    assert_eq!(found_in_24(&boxes, &["overview-close-"], "the Grid"), 4, "a close mark for each of the four cards: {boxes:?}");
}

#[gpui_kit::test]
fn the_timeline_has_no_paragraph_under_its_card(cx: &mut TestAppContext) {
    let opened = window_of_four(cx);
    open(cx, &opened, ViewMode::Timeline);
    let boxes = boxes_of(cx, &opened, "timeline-");
    let (card, page) = (boxes["timeline-card"], boxes["timeline-page"]);
    assert!(card[3] > 100.0, "the card of the lanes is drawn: {card:?}");
    // The page is its card with a hair of room over it and the margin of the panel under it, and nothing else: the two sentences that said
    // what a pill is stood under the card and made it some forty points higher.
    let more = page[3] - card[3];
    assert!(more <= design::XS + PANEL_PAD + 1.0, "the page is {more} points higher than its card, and the room that is its own is {}", design::XS + PANEL_PAD);
}

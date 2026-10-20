//! The Board in a window too narrow for its three lanes: the row begins at the left margin so that the first lane, the one that calls the
//! person, is whole, the Board goes sideways for the rest (and its heads with it), and the keys that walk onto a card in a lane out of
//! sight bring that lane in. In a window that holds the three lanes nothing is different from what it always was. The windows are of
//! GPUI's test platform, each made the size it is asked (the platform keeps the size a window began with). Three lanes (build6_board_lanes)
//! fit a window of 732 points at their least, where four trays fitted one of 828, so the narrow windows here are 600 wide.

use super::names_tests::{Opened, attach_seen_tab, attach_tab, open, pane_info, quiet_workspace, status_of};
use super::*;
use crate::wire::AgentState;
use crate::workspace::popover_kit;
use gpui_kit::TestAppContext;

/// A window `width` by `height` points with two tabs: an agent that asks, which the first tray holds, and an agent that finished and was
/// seen, which the last holds (its folder has no changes, so it is not for review). It was a plain shell until a shell had no card (S3-12).
fn window_of_two(cx: &mut TestAppContext, (width, height): (f32, f32)) -> Opened {
    let guard = crate::probe::lock_window();
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height)),
        ))),
        ..Default::default()
    };
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                let asking = pane_info(1, "claude", Some(status_of(AgentState::Waiting, "Needs approval: Run cargo test", "Draft the migration", 1)));
                attach_tab(&mut ws, &asking, Some("Migration"), window, cx);
                let finished = pane_info(2, "claude", Some(status_of(AgentState::Done, "Done", "Ship the migration", 2)));
                attach_seen_tab(&mut ws, &finished, Some("Finished"), window, cx);
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    (guard, handle, view)
}

/// What the overview's controls are named and where each is drawn: left and top edge, width and height.
fn boxes(cx: &mut TestAppContext, (_, handle, _): &Opened) -> std::collections::BTreeMap<String, [f32; 4]> {
    popover_kit::spots(cx, *handle, "overview-")
}

/// The Board taken `by` points from its left end, as a swipe of the trackpad would.
fn scroll_sideways(cx: &mut TestAppContext, (_, handle, workspace): &Opened, by: f32) {
    handle
        .update(cx, |_, _, cx| {
            workspace.update(cx, |ws, cx| {
                let overview = ws.overview.as_ref().expect("the overview is open");
                overview.scroll.set_offset(gpui_kit::point(gpui_kit::px(-by), gpui_kit::px(0.0)));
                cx.notify();
            })
        })
        .expect("the window is open");
}

/// How far the Board is taken from its left end, in points.
fn seen_sideways(cx: &mut TestAppContext, (_, handle, workspace): &Opened) -> f32 {
    handle.update(cx, |_, _, cx| workspace.read(cx).overview.as_ref().map_or(0.0, |overview| -f32::from(overview.scroll.offset().x))).expect("the window is open")
}

/// A key of the overview, as the keyboard says it.
fn press(cx: &mut TestAppContext, (_, handle, workspace): &Opened, key: &str) {
    let event = gpui_kit::KeyDownEvent { keystroke: gpui_kit::Keystroke::parse(key).expect("a key"), is_held: false, prefer_character_input: false };
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.overview_key(&event, window, cx))).expect("the window is open");
}

/// What is the head and the lane of each column: the Board's heads are over their lanes, at the same left edge and as wide.
fn assert_the_heads_are_over_their_trays(boxes: &std::collections::BTreeMap<String, [f32; 4]>, what: &str) {
    for column in (0..LANES).map(lane_column) {
        let (head, tray) = (boxes[column.head_name()], boxes[column.probe_name()]);
        assert!((head[0] - tray[0]).abs() < 0.5 && (head[2] - tray[2]).abs() < 0.5, "{what}: the head of {} is {head:?} and its tray {tray:?}", column.label());
    }
}

#[gpui_kit::test]
fn the_first_column_of_the_board_is_whole_in_a_narrow_window(cx: &mut TestAppContext) {
    // three lanes (build6_board_lanes): 600, where it was 700 with four trays.
    let width = 600.0;
    let opened = window_of_two(cx, (width, 700.0));
    open(cx, &opened, ViewMode::Board);
    let at_rest = boxes(cx, &opened);
    let first = Column::NeedsInput;
    // The row begins at the left margin, and what calls the person is in the window with its head, its count and its card.
    for name in [first.probe_name().to_string(), first.head_name().to_string(), "overview-card-0".to_string(), "overview-count-needs-input".to_string()] {
        let at = at_rest[&name];
        assert!(at[0] >= 0.0 && at[0] + at[2] <= width, "{name} is {at:?} in a window {width} wide: it is cut");
    }
    let tray = at_rest[first.probe_name()];
    assert!((tray[0] - PANEL_PAD).abs() < 0.5, "the first tray begins at the left margin, at {}", tray[0]);
    assert!((tray[2] - TRAY_MIN).abs() < 0.5, "and it is as wide as a tray is at the least: {}", tray[2]);
    assert_the_heads_are_over_their_trays(&at_rest, "at rest");
    // The last tray is not in the window: the Board goes sideways to it, and a bar says it can.
    let last = at_rest[Column::IdleDone.probe_name()];
    assert!(last[0] + last[2] > width, "the last tray ends at {} in a window {width} wide: the rest is reached by scrolling", last[0] + last[2]);
    let most = most_sideways(width);
    assert!(most > 100.0, "the Board can go {most} points sideways in a window {width} wide");

    // At its end the last tray is whole, with the margin that the first had, and the heads went along with the trays.
    scroll_sideways(cx, &opened, most);
    let at_end = boxes(cx, &opened);
    let last = at_end[Column::IdleDone.probe_name()];
    assert!(last[0] >= 0.0 && (width - (last[0] + last[2]) - PANEL_PAD).abs() < 0.5, "the last tray is whole at the end: {last:?}");
    assert_the_heads_are_over_their_trays(&at_end, "at its end");
    assert!((seen_sideways(cx, &opened) - most).abs() < 0.5, "a swipe past the end stops at it");
    scroll_sideways(cx, &opened, most + 400.0);
    let past = boxes(cx, &opened);
    assert_eq!(past[Column::IdleDone.probe_name()], at_end[Column::IdleDone.probe_name()], "a swipe past the end does not take it further");
    assert_the_heads_are_over_their_trays(&past, "past its end");
}

#[gpui_kit::test]
fn a_window_that_holds_the_three_lanes_has_the_board_as_it_always_was(cx: &mut TestAppContext) {
    // three lanes (build6_board_lanes): the test was `a_window_that_holds_the_four_trays...`, with four trays of a window of 1320.
    let width = 1320.0;
    let opened = window_of_two(cx, (width, 836.0));
    open(cx, &opened, ViewMode::Board);
    let at_rest = boxes(cx, &opened);
    // The three lanes, their two gaps and the margin at each end are the window, exactly: there is nowhere to go sideways.
    let tray_w = (width - 2.0 * PANEL_PAD - 2.0 * TRAY_GAP) / 3.0;
    assert!(TRAY_MIN < tray_w && tray_w < TRAY_MAX, "the lanes are between the least and the most: {tray_w}");
    assert_eq!(most_sideways(width), 0.0, "three lanes and their margins are the window");
    for (slot, column) in (0..LANES).map(lane_column).enumerate() {
        let tray = at_rest[column.probe_name()];
        let (x, w) = (PANEL_PAD + slot as f32 * (tray_w + TRAY_GAP), tray_w);
        assert!((tray[0] - x).abs() < 0.5 && (tray[2] - w).abs() < 0.5, "{} is at {tray:?}, where it always was: {x} and {w} wide", column.label());
    }
    assert_the_heads_are_over_their_trays(&at_rest, "at rest");
    // There is nowhere to go sideways, and a swipe that tries moves nothing.
    scroll_sideways(cx, &opened, 150.0);
    let swiped = boxes(cx, &opened);
    assert_eq!(swiped, at_rest, "a swipe in a window that shows the whole Board moves nothing");
    assert_eq!(seen_sideways(cx, &opened), 0.0);
}

#[gpui_kit::test]
fn the_keys_that_walk_onto_a_card_in_a_tray_out_of_sight_bring_that_tray_in(cx: &mut TestAppContext) {
    // three lanes (build6_board_lanes): 600, where it was 700 with four trays.
    let width = 600.0;
    let opened = window_of_two(cx, (width, 700.0));
    open(cx, &opened, ViewMode::Board);
    let at_rest = boxes(cx, &opened);
    assert!(at_rest[Column::IdleDone.probe_name()][0] + TRAY_MIN > width, "the last tray is out of sight");
    // Right goes from the card that asks (tab 0) to the agent that finished, in the last tray.
    press(cx, &opened, "right");
    let there = boxes(cx, &opened);
    let (tray, card) = (there[Column::IdleDone.probe_name()], there["overview-card-1"]);
    assert!(tray[0] >= 0.0 && tray[0] + tray[2] <= width, "the tray the keys went to is whole in the window: {tray:?}");
    assert!(card[0] >= 0.0 && card[0] + card[2] <= width, "and so is the card the keys are on: {card:?}");
    assert!((seen_sideways(cx, &opened) - most_sideways(width)).abs() < 0.5, "the Board went as far as its end");
    // Left goes back to the card that asks, and the Board with it: the first tray is whole at the margin again.
    press(cx, &opened, "left");
    let back = boxes(cx, &opened);
    let first = back[Column::NeedsInput.probe_name()];
    assert!((first[0] - PANEL_PAD).abs() < 0.5, "the first tray is back at the margin: {first:?}");
    assert_eq!(seen_sideways(cx, &opened), 0.0);
}

#[test]
fn the_tray_the_keys_come_to_is_in_sight_with_a_margin_and_what_was_in_sight_stays() {
    // three lanes (build6_board_lanes): the row of three lanes at their least, with a margin at each end, is as wide as this; a window of
    // 600 shows 600 of it (it was four trays and a window of 700).
    let board = 3.0 * TRAY_MIN + 2.0 * TRAY_GAP + 2.0 * PANEL_PAD;
    let width = 600.0;
    let step = TRAY_MIN + TRAY_GAP;
    assert_eq!(most_sideways(width), board - width);
    // The first lane is at the left end and the last at the right end, whatever the Board was at.
    assert_eq!(seen_with_tray(width, 0, 0.0), 0.0);
    assert_eq!(seen_with_tray(width, 0, board - width), 0.0);
    assert_eq!(seen_with_tray(width, 2, 0.0), board - width);
    assert_eq!(seen_with_tray(width, 2, board - width), board - width);
    // A lane that is in sight with its margins is left where it is: the second, from either end, is whole with a margin on both sides.
    assert_eq!(seen_with_tray(width, 1, board - width), board - width);
    assert_eq!(seen_with_tray(width, 1, 0.0), 0.0, "the second lane and its margin end at {}, inside the window", PANEL_PAD + step + TRAY_MIN + PANEL_PAD);
    // And one that is not is brought in by the shortest way: in a window of 500 the third lane, from the left end, with a margin of 24
    // points on its right.
    assert_eq!(most_sideways(500.0), board - 500.0);
    assert_eq!(seen_with_tray(500.0, 2, 0.0), PANEL_PAD + 2.0 * step + TRAY_MIN + PANEL_PAD - 500.0);
    // Where the window cannot show a lane and its margins at all, its left edge wins.
    assert_eq!(seen_with_tray(240.0, 2, 0.0), PANEL_PAD + 2.0 * step - PANEL_PAD);
    // A window that holds the three lanes has nowhere to go.
    for slot in 0..LANES {
        assert_eq!(seen_with_tray(1320.0, slot, 0.0), 0.0);
    }
}

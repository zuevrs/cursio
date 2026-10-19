//! No line of a lane's label or of the head is cut without its whole text in a tooltip. The four lanes of the story (Researcher, Writer,
//! Reviewer, Ops) are tabs of a window of GPUI's test platform, drawn at the widths of a window and at 100 and 140 per cent; what each
//! lane's label drew is read from the boxes of its controls and from `describe`, and where it is not the whole of the line the lane's
//! tooltip is rested on, as a hand rests on it. The text system of the test platform sets a letter at 0.6 of its size, wider than the
//! face of the app, so the lanes that are cut here are cut for a reason that holds in the app too (a line of a task, a long name); that
//! the longest chip and the longest name of an agent fit the column in the face of the app is for `timeline_cuts_gui.sh`.

use super::super::fit;
use super::super::trays::names_tests::{Opened, attach_tab, open, pane_info, quiet_workspace};
use super::*;
use crate::config::{Density, UiScale};
use crate::wire::{AgentState, PaneStatus};
use crate::workspace::popover_kit;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, FontWeight, TestAppContext};
use std::time::Duration;

/// The scale of this test's thread goes back to 100 per cent whatever happens in the test (`scale.rs` keeps it for each thread in a test).
struct Whole;

impl Drop for Whole {
    fn drop(&mut self) {
        crate::scale::set(UiScale(100), Density::Comfortable);
    }
}

/// The four lanes of the story, as tabs: the name of the tab, the program in its pane, how the agent stands (none: it says nothing, which
/// is idle) and what the agent is called.
const STORY: [(&str, &str, Option<AgentState>, &str); 4] = [
    ("Researcher", "claude", Some(AgentState::Working), "Claude Code"),
    ("Writer", "codex", None, "Codex"),
    ("Reviewer", "cursor-agent", Some(AgentState::Waiting), "Cursor Agent"),
    ("Ops", "opencode", Some(AgentState::Error), "OpenCode"),
];

fn status_of(state: AgentState, agent: &str) -> PaneStatus {
    PaneStatus {
        state,
        message: Some("At it".to_string()),
        serial: 1,
        task: Some("Approve public API changes?".to_string()),
        activity: None,
        agent: Some(agent.to_string()),
        subagents: Vec::new(),
        session: Some("sess-1".to_string()),
        doing: None,
    }
}

/// A window `width` by `height` real points, drawn at `percent` per cent, with one tab for each of the lanes that are given.
fn window_of(cx: &mut TestAppContext, (width, height): (f32, f32), percent: u32, lanes: &[(&str, &str, Option<AgentState>, &str)]) -> Opened {
    let guard = crate::probe::lock_window();
    let lanes: Vec<(String, String, Option<AgentState>, String)> = lanes.iter().map(|(name, process, state, agent)| (name.to_string(), process.to_string(), *state, agent.to_string())).collect();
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
            crate::scale::set(UiScale(percent), Density::Comfortable);
            crate::scale::apply(window);
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                for (n, (name, process, state, agent)) in lanes.iter().enumerate() {
                    let status = state.map(|state| status_of(state, agent));
                    attach_tab(&mut ws, &pane_info(n as u32 + 1, process, status), Some(name), window, cx);
                }
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    (guard, handle, view)
}

/// What one lane's label says whole (`timeline label`) and what it drew (`timeline shown`).
#[derive(Debug)]
struct Drawn {
    name: String,
    line: String,
    shown_name: String,
    shown_line: String,
    tip: String,
}

/// The lanes as the last frame drew them, in the order of the lanes.
fn lanes_drawn(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> Vec<Drawn> {
    let text = workspace.update(cx, |ws, cx| {
        let mut out = String::new();
        ws.overview_describe(&mut out, cx);
        out
    });
    let after = |prefix: &str| -> Vec<String> { text.lines().filter_map(|line| line.strip_prefix(prefix)).filter_map(|rest| rest.split_once(": ").map(|(_, words)| words.to_string())).collect() };
    let (said, drew) = (after("timeline label "), after("timeline shown "));
    assert_eq!(said.len(), drew.len(), "every lane says what it drew:\n{text}");
    said.iter()
        .zip(&drew)
        .map(|(said, drew)| {
            let said: Vec<&str> = said.split(" | ").collect();
            let (names, rest) = drew.split_once(" | line ").unwrap_or_else(|| panic!("a shown line has a line: {drew}"));
            let (line, tip) = rest.split_once(" | tip ").unwrap_or_else(|| panic!("a shown line has a tip: {drew}"));
            let name = names.strip_prefix("name ").unwrap_or_else(|| panic!("a shown line has a name: {drew}"));
            Drawn { name: said[0].to_string(), line: said[2].to_string(), shown_name: name.to_string(), shown_line: line.to_string(), tip: tip.to_string() }
        })
        .collect()
}

/// How wide `text` is when it is set as the lane's name (13 points, medium) or its line (11.5 points) is, in real points.
fn set_widths(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str, line: &str) -> (f32, f32) {
    handle
        .update(cx, |_, window, _| (fit::width(window, name, 13.0, FontWeight::MEDIUM), fit::width(window, line, 11.5, FontWeight::NORMAL)))
        .expect("the window is open")
}

/// The pointer, put on this point of the window.
fn point_to(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        window.dispatch_event(gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// Whether a tooltip comes up when the pointer rests on the middle of the control of this name, as a hand rests: past the half second that
/// GPUI keeps before it builds a tooltip and the tenth of one that the window adds, and past the time that the tooltip is kept out of sight
/// by the clock of the window's motion (`widgets::now`), which is not the test's. The pointer goes away again before this returns.
fn tooltip_on(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> bool {
    popover_kit::spots(cx, handle, "timeline-");
    let at = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn"));
    point_to(cx, handle, at);
    let time = Duration::from_millis(1500);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    let up = cx
        .update_window(handle, |_, window, cx| {
            crate::probe::forget_named("tooltip");
            window.render_frame(cx);
            crate::probe::centre("tooltip").is_some()
        })
        .expect("the window is open");
    point_to(cx, handle, (1.0, 1.0));
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        crate::probe::forget_named("tooltip");
        window.render_frame(cx);
    })
    .expect("the window is open");
    up
}

/// What is said of a lane that is cut, checked for the lane as the last frame drew it (`at` says where, for a failure): a line that is
/// not whole is the beginning of the whole one and an ellipsis, with the whole of both in the tooltip, never wider than the box that it is
/// set in (the layout would cut it again); one that is whole has no tooltip to say it with.
fn assert_lane_is_not_cut_without_its_tooltip(cx: &mut TestAppContext, handle: AnyWindowHandle, boxes: &std::collections::BTreeMap<String, [f32; 4]>, n: usize, lane: &Drawn, at: &str) {
    let (name_w, line_w) = set_widths(cx, handle, &lane.shown_name, &lane.shown_line);
    for (what, wide, box_name) in [("name", name_w, format!("timeline-name-{n}")), ("line", line_w, format!("timeline-line-{n}"))] {
        let room = boxes.get(&box_name).unwrap_or_else(|| panic!("{at}: lane {n} has no {box_name}: {:?}", boxes.keys().collect::<Vec<_>>()))[2];
        // A box is told to a whole point, so a point is the least that tells a cut from a fit.
        assert!(wide <= room + 1.0, "{at}: lane {n}: the {what} is drawn {wide} points wide in a box {room} wide, so the layout cuts it: {lane:?}");
    }
    let whole_tip = format!("{} / {}", lane.name, lane.line);
    for (what, whole, shown) in [("name", &lane.name, &lane.shown_name), ("line", &lane.line, &lane.shown_line)] {
        if shown == whole {
            continue;
        }
        let kept = shown.strip_suffix('\u{2026}').unwrap_or_else(|| panic!("{at}: lane {n}: the {what} {shown:?} is not the whole {whole:?} and does not say it is cut: {lane:?}"));
        assert!(whole.starts_with(kept) && !kept.ends_with(' ') && !kept.is_empty(), "{at}: lane {n}: {shown:?} is not the beginning of the {what} {whole:?}");
        assert_eq!(lane.tip, whole_tip, "{at}: lane {n}: the {what} is cut and the tooltip holds not the whole of it");
    }
    if lane.shown_name == lane.name && lane.shown_line == lane.line {
        assert_eq!(lane.tip, "-", "{at}: lane {n}: nothing is cut and there is a tooltip");
    }
}

#[gpui_kit::test]
fn a_lane_whose_line_is_longer_than_the_room_under_its_chip_is_cut_at_a_word_and_holds_all_of_it_in_its_tooltip(cx: &mut TestAppContext) {
    let _whole = Whole;
    let mut cut_somewhere = false;
    // The widths where the label has room for words: 960 and 720 at 100 per cent, and the least that 140 per cent has them at.
    for (percent, width) in [(100u32, 960.0f32), (100, 720.0), (140, 1100.0)] {
        let at = format!("{percent}% at {width}");
        let opened = window_of(cx, (width, 700.0), percent, &STORY);
        open(cx, &opened, ViewMode::Timeline);
        let boxes = popover_kit::spots(cx, opened.1, "timeline-");
        let lanes = lanes_drawn(cx, &opened);
        assert_eq!(lanes.len(), 4, "{at}: a lane for each tab: {lanes:?}");
        assert_eq!(lanes.iter().map(|lane| lane.name.as_str()).collect::<Vec<_>>(), ["Researcher", "Writer", "Reviewer", "Ops"], "{at}");
        for (ix, lane) in lanes.iter().enumerate() {
            assert_lane_is_not_cut_without_its_tooltip(cx, opened.1, &boxes, ix + 1, lane, &at);
            cut_somewhere |= lane.shown_line != lane.line;
            // The tooltip is where it is said to be: the line of a lane that is cut has one under the pointer, and one that is whole has none.
            for (what, whole, shown) in [("name", &lane.name, &lane.shown_name), ("line", &lane.line, &lane.shown_line)] {
                let up = tooltip_on(cx, opened.1, &format!("timeline-{what}-{}", ix + 1));
                assert_eq!(up, shown != whole, "{at}: lane {}: a tooltip is up over the {what} when it is cut and not when it is whole: {lane:?}", ix + 1);
            }
        }
        opened.1.update(cx, |_, window, _| window.remove_window()).expect("the window is open");
    }
    assert!(cut_somewhere, "the test is no test unless a line of the story is cut in the face of the test platform (it is the Reviewer's, under its chip)");
}

#[gpui_kit::test]
fn a_name_longer_than_the_column_is_cut_at_a_word_and_holds_all_of_itself_in_the_tooltip(cx: &mut TestAppContext) {
    let _whole = Whole;
    let lanes = [
        ("Refactor the settings page and the sessions panel", "claude", Some(AgentState::Working), "Claude Code"),
        ("Unbroken_name_of_one_word_that_has_no_place_to_cut", "codex", Some(AgentState::Waiting), "Codex"),
        ("Short", "opencode", None, "OpenCode"),
    ];
    let opened = window_of(cx, (960.0, 700.0), 100, &lanes);
    open(cx, &opened, ViewMode::Timeline);
    let boxes = popover_kit::spots(cx, opened.1, "timeline-");
    let drawn = lanes_drawn(cx, &opened);
    assert_eq!(drawn.len(), 3, "{drawn:?}");
    for (ix, lane) in drawn.iter().enumerate() {
        assert_lane_is_not_cut_without_its_tooltip(cx, opened.1, &boxes, ix + 1, lane, "a long name");
    }
    assert!(drawn[0].shown_name.ends_with('\u{2026}') && drawn[0].shown_name.contains("Refactor the"), "a name of many words is cut at a whole one: {:?}", drawn[0]);
    assert!(drawn[1].shown_name.ends_with('\u{2026}') && drawn[1].shown_name.starts_with("Unbroken_name"), "a name of one long word is cut to the letters that fit: {:?}", drawn[1]);
    assert_eq!(drawn[2].shown_name, "Short", "a name that fits is as it is");
    assert_eq!(drawn[2].tip, "-");
    for ix in 0..2 {
        assert!(tooltip_on(cx, opened.1, &format!("timeline-name-{}", ix + 1)), "the name of lane {} is cut and says all of itself when rested on", ix + 1);
    }
    assert!(!tooltip_on(cx, opened.1, "timeline-name-3"), "a name that is whole has no tooltip");
}

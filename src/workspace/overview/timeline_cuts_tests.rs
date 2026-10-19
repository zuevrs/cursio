//! No line of a lane's label or of the head is cut without its whole text in a tooltip. The lanes are tabs of a window of GPUI's test
//! platform, drawn at the widths of a window and at 100 and 140 per cent. What each lane's label drew is read from `describe` (`timeline
//! shown`) and from the boxes of its controls; where a line is not the whole of what it says it ends in an ellipsis, the lane's tooltip holds
//! all of it, and that tooltip is raised when the pointer rests on the line, as a hand rests on it. The head's hint is a sentence in two forms
//! (`fit::Forms`): what it drew is read from `Inbox::hint`, and it is the first of its forms that fitted the room that the layout gave it, or
//! it is not drawn at all; it is never a cut. The text system of the test platform sets a letter at 0.6 of its size, wider than the face of
//! the app, so what is cut here is cut for a reason that holds in the app too; that the longest chip and the longest name of an agent fit the
//! column in the app's own face is for `timeline_cuts_gui.sh`.

use super::super::fit;
use super::super::trays::names_tests::{Opened, attach_tab, open, pane_info, quiet_workspace};
use super::*;
use crate::config::{Density, UiScale};
use crate::wire::{AgentState, PaneStatus};
use crate::workspace::popover_kit;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, FontWeight, TestAppContext};
use std::collections::BTreeMap;
use std::time::Duration;

/// The scale of this test's thread goes back to 100 per cent whatever happens in the test (`scale.rs` keeps it for each thread in a test).
struct Whole;

impl Drop for Whole {
    fn drop(&mut self) {
        crate::scale::set(UiScale(100), Density::Comfortable);
    }
}

/// A lane as a tab: the name of the tab, the program in its pane, how the agent stands (none: it says nothing) and what the agent is called.
type Lane = (&'static str, &'static str, Option<AgentState>, &'static str);

/// The four lanes of the story: one asks, one failed, one is at work, one is idle. The head says that something waits for the person.
const STORY: [Lane; 4] = [
    ("Researcher", "claude", Some(AgentState::Working), "Claude Code"),
    ("Writer", "codex", None, "Codex"),
    ("Reviewer", "cursor-agent", Some(AgentState::Waiting), "Cursor Agent"),
    ("Ops", "opencode", Some(AgentState::Error), "OpenCode"),
];

/// The same four with nobody asking: the head says that nothing waits for the person.
const CALM: [Lane; 4] = [
    ("Researcher", "claude", Some(AgentState::Working), "Claude Code"),
    ("Writer", "codex", None, "Codex"),
    ("Reviewer", "cursor-agent", Some(AgentState::Working), "Cursor Agent"),
    ("Ops", "opencode", None, "OpenCode"),
];

/// Names that are longer than the column of a label in any face: one of many words and one of a single long word, beside a name that fits.
const LONG: [Lane; 4] = [
    ("Refactor the settings page and the sessions panel", "claude", Some(AgentState::Working), "Claude Code"),
    ("Unbroken_name_of_one_word_that_has_no_place_to_cut", "codex", Some(AgentState::Waiting), "Codex"),
    ("Short", "opencode", None, "OpenCode"),
    ("Ops", "cursor-agent", Some(AgentState::Error), "Cursor Agent"),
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

/// A window `width` by `height` real points, drawn at `percent` per cent, with one tab for each of the lanes that are given. The kit is
/// started with the first window of a test only.
fn window_of(cx: &mut TestAppContext, (width, height): (f32, f32), percent: u32, lanes: &[Lane], first: bool) -> Opened {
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
        if first {
            gpui_kit::init(cx);
        }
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

/// What one lane's label says whole (`timeline label`) and what it drew (`timeline shown`): a name and a line, `-` where the label is the
/// tile alone, and the tooltip that holds `NAME / LINE` when either was cut (`-` for none).
#[derive(Debug)]
struct Drawn {
    name: String,
    line: String,
    shown_name: String,
    shown_line: String,
    tip: String,
}

impl Drawn {
    fn is_tile(&self) -> bool {
        self.shown_name == "-" && self.shown_line == "-"
    }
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

/// What the head's hint drew in the last frame.
fn hint_drawn(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> fit::Shown {
    workspace.update(cx, |ws, _| ws.overview.as_ref().expect("the overview is open").inbox.hint.borrow().clone())
}

/// How wide `text` is when it is set at this size and weight in the window, in real points.
fn set_width(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str, size: f32, weight: FontWeight) -> f32 {
    handle.update(cx, |_, window, _| fit::width(window, text, size, weight)).expect("the window is open")
}

/// The pointer, put on this point of the window, and the frame drawn for it.
fn point_to(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        window.dispatch_event(gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// Whether a tooltip comes up when the pointer rests on the middle of the control of this name, as a hand rests: past the half second that
/// GPUI keeps before it builds a tooltip and past the time that the window's own clock of motion keeps it out of sight. The pointer goes away
/// again before this returns.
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
            window.render_frame(cx);
            crate::probe::forget();
            window.render_frame(cx);
            crate::probe::centre("tooltip").is_some()
        })
        .expect("the window is open");
    point_to(cx, handle, (1.0, 1.0));
    cx.run_until_parked();
    up
}

/// What is said of a lane, checked for the lane as the last frame drew it (`at` says where, for a failure). A label that is the tile alone
/// holds the whole of the name and of the line in the tooltip of the tile. Else a line that is not whole is the beginning of the whole one and
/// an ellipsis, never wider than the box that it is set in (the layout would cut it again), and the tooltip of the lane holds the whole of
/// both, and comes up on the line; a line that is whole has no tooltip to say it with. Gives whether any line was cut.
fn assert_lane_is_not_cut_without_its_tooltip(cx: &mut TestAppContext, handle: AnyWindowHandle, boxes: &BTreeMap<String, [f32; 4]>, n: usize, lane: &Drawn, at: &str) -> bool {
    let whole_tip = format!("{} / {}", lane.name, lane.line);
    if lane.is_tile() {
        assert_eq!(lane.tip, whole_tip, "{at}: lane {n}: the label is the tile alone and its tooltip holds not the whole of it: {lane:?}");
        return false;
    }
    let mut cut = false;
    for (what, whole, shown, size, weight) in [("name", &lane.name, &lane.shown_name, 13.0, FontWeight::MEDIUM), ("line", &lane.line, &lane.shown_line, 11.5, FontWeight::NORMAL)] {
        let box_name = format!("timeline-{what}-{n}");
        let room = boxes.get(&box_name).unwrap_or_else(|| panic!("{at}: lane {n} has no {box_name}: {:?}", boxes.keys().collect::<Vec<_>>()))[2];
        let wide = set_width(cx, handle, shown, size, weight);
        // A box is told to a whole point, so a point is the least that tells a cut from a fit.
        assert!(wide <= room + 1.0, "{at}: lane {n}: the {what} {shown:?} is drawn {wide} points wide in a box {room} wide, so the layout cuts it: {lane:?}");
        if shown != whole {
            let kept = shown.strip_suffix('\u{2026}').unwrap_or_else(|| panic!("{at}: lane {n}: the {what} {shown:?} is not the whole {whole:?} and does not say it is cut: {lane:?}"));
            assert!(whole.starts_with(kept) && !kept.ends_with(' ') && !kept.is_empty(), "{at}: lane {n}: {shown:?} is not the beginning of the {what} {whole:?}");
            assert_eq!(lane.tip, whole_tip, "{at}: lane {n}: the {what} is cut and the tooltip holds not the whole of it");
            cut = true;
        }
        assert_eq!(tooltip_on(cx, handle, &box_name), shown != whole, "{at}: lane {n}: a tooltip comes up over the {what} when it is cut and not when it is whole: {lane:?}");
    }
    if !cut {
        assert_eq!(lane.tip, "-", "{at}: lane {n}: nothing is cut and there is a tooltip: {lane:?}");
    }
    cut
}

/// What is said of the hint, checked for what the last frame drew: it is one of its forms, whole, the first of them that fits the room that the
/// layout gave it, and when no form fits it is not drawn at all. Never a form that is cut. The box of the hint is that room, between the button
/// that makes a task and the switch of the views.
fn assert_the_hint_is_whole_or_not_there(cx: &mut TestAppContext, opened: &Opened, at: &str) -> Option<usize> {
    let shown = hint_drawn(cx, opened);
    assert!(shown.widths.len() >= 2, "{at}: a hint has a short form besides the long one: {shown:?}");
    let boxes = popover_kit::spots(cx, opened.1, "overview-");
    let hint = boxes.get("overview-hint").unwrap_or_else(|| panic!("{at}: no overview-hint in {:?}", boxes.keys().collect::<Vec<_>>()));
    assert!((hint[2] - shown.room).abs() <= 1.0, "{at}: the room that the hint measured ({}) is not the box that it has ({}): {shown:?}", shown.room, hint[2]);
    if let Some(board) = boxes.get("overview-board") {
        assert!(hint[0] + hint[2] <= board[0] + 1.0, "{at}: the hint {hint:?} runs under the switch {board:?}");
    }
    if let Some(new_task) = boxes.get("overview-new-task") {
        assert!(new_task[0] + new_task[2] <= hint[0] + 1.0, "{at}: the hint {hint:?} runs under the button {new_task:?}");
    }
    match &shown.form {
        Some((ix, words)) => {
            assert!(!words.contains('\u{2026}') && !words.contains("..."), "{at}: a hint is whole or it is not drawn, never an ellipsis: {words:?}");
            assert!(words.chars().any(char::is_alphabetic), "{at}: a hint is words, not a bare number: {words:?}");
            assert!(shown.width <= shown.room + 0.5, "{at}: the hint {words:?} is {} wide in {} of room, so the layout cuts it: {shown:?}", shown.width, shown.room);
            assert!(shown.widths[..*ix].iter().all(|wide| *wide > shown.room + 0.5), "{at}: a longer form fits the room and is not the one drawn: {shown:?}");
            Some(*ix)
        }
        None => {
            assert!(shown.widths.iter().all(|wide| *wide > shown.room + 0.5), "{at}: a form fits the room and the hint is not drawn: {shown:?}");
            None
        }
    }
}

#[gpui_kit::test]
fn no_line_of_a_lanes_label_or_of_the_head_is_cut_without_its_whole_text_in_a_tooltip(cx: &mut TestAppContext) {
    let _whole = Whole;
    let mut first = true;
    let (mut cut_somewhere, mut hint_forms) = (false, std::collections::BTreeSet::new());
    for (story, lanes) in [("a lane asks", &STORY), ("nobody asks", &CALM), ("long names", &LONG)] {
        // The four widths of the task, and the two scales of its cases: 140 per cent is a window that is 1.4 times narrower to the chrome.
        for percent in [100u32, 140] {
            for width in [960.0f32, 720.0, 640.0, 520.0] {
                let at = format!("{story}, {percent}% at {width}");
                let opened = window_of(cx, (width, 700.0), percent, lanes, first);
                first = false;
                open(cx, &opened, ViewMode::Timeline);
                let boxes = popover_kit::spots(cx, opened.1, "timeline-");
                let drawn = lanes_drawn(cx, &opened);
                let mut names: Vec<&str> = drawn.iter().map(|lane| lane.name.as_str()).collect();
                let mut told: Vec<&str> = lanes.iter().map(|lane| lane.0).collect();
                names.sort_unstable();
                told.sort_unstable();
                assert_eq!(names, told, "{at}: a lane for each tab: {drawn:?}");
                for (ix, lane) in drawn.iter().enumerate() {
                    cut_somewhere |= assert_lane_is_not_cut_without_its_tooltip(cx, opened.1, &boxes, ix + 1, lane, &at);
                }
                hint_forms.insert(assert_the_hint_is_whole_or_not_there(cx, &opened, &at));
                opened.1.update(cx, |_, window, _| window.remove_window()).expect("the window is open");
            }
        }
    }
    assert!(cut_somewhere, "the test is no test unless a line is cut in the face of the test platform (the long names are)");
    assert!(hint_forms.contains(&Some(0)), "the long form of the hint is drawn where there is room for it: {hint_forms:?}");
}

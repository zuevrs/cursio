//! What a lane that asks says (the question under its name, whole while its track beside it is empty) and what the head of the card counts
//! (the bar's number). The windows are of GPUI's test platform, with plain panes that say how they stand (no program starts). The test
//! platform sets a letter at 0.6 of its size, wider than the face of the app, so a line that fits here fits in the app too.

use super::super::fit;
use super::super::trays::names_tests::{Opened, attach_tab, open, pane_info, quiet_workspace, status_of};
use super::*;
use crate::config::{Density, UiScale};
use crate::wire::AgentState;
use crate::workspace::popover_kit;
use gpui_kit::{FontWeight, TestAppContext};

/// What a Thread asks, as an agent words it.
const QUESTION: &str = "Needs approval: Run cargo test --locked --release";

/// A tab of one pane: the program in it, how its agent stands, what the agent says of it, and the name the person gave the tab (none: the
/// tab is called after its agent, and the lane's second line is what it asks).
struct Spec {
    process: &'static str,
    state: AgentState,
    says: &'static str,
    name: Option<&'static str>,
}

/// A window `width` by 700 real points at 100 per cent, with one tab for each of the specs. The kit is started with the first window of a test.
fn window_of(cx: &mut TestAppContext, width: f32, specs: &[Spec], first: bool) -> Opened {
    let guard = crate::probe::lock_window();
    let tabs: Vec<(&'static str, AgentState, &'static str, Option<&'static str>)> = specs.iter().map(|spec| (spec.process, spec.state, spec.says, spec.name)).collect();
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let (handle, view) = cx.update(|cx| {
        if first {
            gpui_kit::init(cx);
        }
        gpui_kit::open_window(options, cx, |window, cx| {
            crate::scale::set(UiScale(100), Density::Comfortable);
            crate::scale::apply(window);
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                for (n, (process, state, says, name)) in tabs.iter().enumerate() {
                    let status = status_of(*state, says, "Run the checks", 1);
                    attach_tab(&mut ws, &pane_info(n as u32 + 1, process, Some(status)), *name, window, cx);
                }
                // A pane of a test window has rung while nobody looked, and the bar counts a pane that rang as one that wants a look: the
                // window starts calm, and a test that wants a bell on a pane puts it there.
                for pane in ws.panes.values_mut() {
                    pane.attention = false;
                }
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    (guard, handle, view)
}

/// The dump of the overview as the last frame left it.
fn dump(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> String {
    workspace.update(cx, |ws, cx| {
        let mut out = String::new();
        ws.overview_describe(&mut out, cx);
        out
    })
}

/// What lane `n` (from 1) says whole (`timeline label`), what its label drew (`timeline shown`) and the tooltip that holds both when a line
/// was cut (`-` for none): the name, the line, the line as drawn and the tip.
struct Lane1 {
    name: String,
    line: String,
    shown_line: String,
    tip: String,
}

fn lane(dump: &str, n: usize) -> Lane1 {
    let after = |prefix: &str| -> String {
        let at = format!("{prefix}{n}: ");
        dump.lines().find_map(|line| line.strip_prefix(at.as_str())).unwrap_or_else(|| panic!("no `{at}` in:\n{dump}")).to_string()
    };
    let said = after("timeline label ");
    let said: Vec<&str> = said.split(" | ").collect();
    let drew = after("timeline shown ");
    let (_, rest) = drew.split_once(" | line ").unwrap_or_else(|| panic!("a shown line has a line: {drew}"));
    let (shown_line, tip) = rest.split_once(" | tip ").unwrap_or_else(|| panic!("a shown line has a tip: {drew}"));
    Lane1 { name: said[0].to_string(), line: said[2].to_string(), shown_line: shown_line.to_string(), tip: tip.to_string() }
}

/// How wide `text` is when it is set as the second line of a label is, in real points.
fn line_width(cx: &mut TestAppContext, opened: &Opened, text: &str) -> f32 {
    opened.1.update(cx, |_, window, _| fit::width(window, text, 11.5, FontWeight::NORMAL)).expect("the window is open")
}

const ASKS: [Spec; 1] = [Spec { process: "claude", state: AgentState::Waiting, says: QUESTION, name: None }];

#[gpui_kit::test]
fn a_question_that_waits_is_read_whole_under_the_name_where_the_lane_has_room(cx: &mut TestAppContext) {
    let mut first = true;
    // The widths where a lane's label has words (a card of 640 and more, and a window is 48 wider than its card): 960 is the task's, and 720
    // and 688 are where the track is shorter and the question has less to run on over.
    for width in [960.0f32, 720.0, 688.0] {
        let opened = window_of(cx, width, &ASKS, first);
        first = false;
        open(cx, &opened, ViewMode::Timeline);
        let boxes = popover_kit::spots(cx, opened.1, "timeline-");
        let lane = lane(&dump(cx, &opened), 1);
        assert!(lane.line.contains("Run cargo test --locked --release"), "{width}: the lane's second line is what it asks: {:?}", lane.line);
        assert_eq!(lane.shown_line, lane.line, "{width}: the whole question is drawn, not its beginning and an ellipsis");
        assert_eq!(lane.tip, "-", "{width}: a line that is whole has no tooltip to hold the rest");
        let (name, chip, line, pill) = (boxes["timeline-name-1"], boxes["timeline-needs-1"], boxes["timeline-line-1"], boxes["timeline-pill-1-1"]);
        // It is drawn in a box as wide as its words, which reaches past the column that the label has (the tile, the gap and 144) and stops
        // short of the pill that asks.
        let wide = line_width(cx, &opened, &lane.line);
        assert!(wide <= line[2] + 1.0, "{width}: the question is {wide} points wide and its box {line:?} is narrower, so the layout cuts it");
        assert!(line[0] + line[2] <= pill[0] - 1.0, "{width}: the line {line:?} runs under the pill {pill:?}");
        let column_end = name[0] + 144.0;
        assert!(line[0] + line[2] > column_end, "{width}: the line {line:?} stays in the label's column ({column_end}) and is cut by it");
        // The chip stays where it was: at the start of the line under the name, and the words follow it on the same line.
        assert!(chip[1] >= name[1] + name[3] - 1.0, "{width}: the chip {chip:?} stands under the name {name:?}");
        assert!((chip[0] - name[0]).abs() < 1.5, "{width}: the chip {chip:?} begins where the name {name:?} does");
        assert!(line[0] >= chip[0] + chip[2] - 1.0, "{width}: the line {line:?} begins before the chip {chip:?} ends");
        opened.1.update(cx, |_, window, _| window.remove_window()).expect("the window is open");
    }
}

#[gpui_kit::test]
fn a_question_that_does_not_fit_even_the_free_track_is_cut_and_the_tooltip_holds_all_of_it(cx: &mut TestAppContext) {
    const LONG: [Spec; 1] = [Spec {
        process: "claude",
        state: AgentState::Waiting,
        says: "Needs approval: Run cargo test --locked --release --workspace --all-features and after it the whole of the end to end suite of the sessions panel and the board",
        name: None,
    }];
    let opened = window_of(cx, 960.0, &LONG, true);
    open(cx, &opened, ViewMode::Timeline);
    let boxes = popover_kit::spots(cx, opened.1, "timeline-");
    let lane = lane(&dump(cx, &opened), 1);
    let kept = lane.shown_line.strip_suffix('\u{2026}').unwrap_or_else(|| panic!("a line that is cut says so with an ellipsis: {:?}", lane.shown_line));
    assert!(lane.line.starts_with(kept) && kept.len() > 40, "the beginning of the question is kept, more of it than the column held: {:?}", lane.shown_line);
    assert_eq!(lane.tip, format!("{} / {}", lane.name, lane.line), "the tooltip holds the whole of what the label says");
    let (line, pill) = (boxes["timeline-line-1"], boxes["timeline-pill-1-1"]);
    assert!(line[0] + line[2] <= pill[0] - 1.0, "the line {line:?} runs under the pill {pill:?}");
    let wide = line_width(cx, &opened, &lane.shown_line);
    assert!(wide <= line[2] + 1.0, "what is drawn, {wide} points, is wider than its box {line:?}");
}

#[gpui_kit::test]
fn a_narrow_window_keeps_the_question_in_the_tooltip_of_the_tile(cx: &mut TestAppContext) {
    // At 520 the label is the tile alone: there is no line to run on, and the tile says the name and the question when it is rested on.
    let opened = window_of(cx, 520.0, &ASKS, true);
    open(cx, &opened, ViewMode::Timeline);
    let text = dump(cx, &opened);
    let lane = lane(&text, 1);
    assert_eq!(lane.shown_line, "-", "the label of a narrow window draws no line: {text}");
    assert_eq!(lane.tip, format!("{} / {}", lane.name, lane.line), "the tile's tooltip holds the name and the whole question");
    assert!(lane.tip.ends_with(QUESTION), "{:?}", lane.tip);
}

/// How a window of tabs that each need the person in another way is made: two ask, one failed, one ended and was not looked at, and one is
/// at work (which needs nobody).
fn tabs_that_need_the_person(cx: &mut TestAppContext, width: f32) -> Opened {
    const TABS: [Spec; 5] = [
        Spec { process: "claude", state: AgentState::Waiting, says: "Needs approval: Run cargo test", name: Some("Writer") },
        Spec { process: "codex", state: AgentState::Waiting, says: "Which config key names the default agent?", name: Some("Reviewer") },
        Spec { process: "opencode", state: AgentState::Error, says: "The build failed", name: Some("Ops") },
        Spec { process: "cursor-agent", state: AgentState::Done, says: "Finished the migration", name: Some("Builder") },
        Spec { process: "pi", state: AgentState::Working, says: "Reading files", name: Some("Researcher") },
    ];
    let opened = window_of(cx, width, &TABS, true);
    // The third agent failed and the fourth ended while nobody looked: those are tabs that want a look, as the bar counts them (a failure
    // that was seen is over, as far as a tab goes, so the failed one needs its bell as well).
    opened.2.update(cx, |ws, _| {
        for id in [3, 4] {
            ws.panes.get_mut(&id).expect("a pane of the tab").attention = true;
        }
    });
    opened
}

#[gpui_kit::test]
fn the_head_of_the_timeline_counts_the_tabs_that_the_bar_counts(cx: &mut TestAppContext) {
    let opened = tabs_that_need_the_person(cx, 960.0);
    open(cx, &opened, ViewMode::Timeline);
    let text = dump(cx, &opened);
    // The bar's set (the Board's button, the line over the trays): the two that ask, the one that failed and the one that ended unseen.
    let (bar, model_asking) = opened.2.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let (model, story) = ws.timeline_model(&agents, 30, cx);
        assert!(!story, "the lanes are the tabs");
        (ws.board_alerts(&agents, cx), model.counts.asking)
    });
    assert_eq!(bar.asking, 4, "the bar counts what asks, failed or ended unseen: {bar:?}\n{text}");
    assert_eq!(model_asking, 2, "the lanes that ask are two, which is what the head used to say");
    assert!(text.contains("timeline needs: 4\n"), "the head says the bar's number:\n{text}");
    assert!(text.contains("timeline head: 1 working, 4 need you\n"), "the head says it in the words of every other count:\n{text}");
    // The line over the trays says the same number, in its own words.
    let hint = opened.2.update(cx, |ws, _| ws.overview.as_ref().expect("the overview is open").inbox.hint.borrow().clone());
    let words = hint.form.as_ref().map(|(_, words)| words.clone()).unwrap_or_default();
    assert!(words.starts_with("4 "), "the hint over the card says 4 as well: {words:?}");
    // And the chip is a button that goes to one of them: the head's tooltip says where it goes.
    let boxes = popover_kit::spots(cx, opened.1, "timeline-");
    assert!(boxes.contains_key("timeline-needs"), "the chip of the head is drawn: {:?}", boxes.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_head_with_nothing_for_the_person_says_what_is_at_work(cx: &mut TestAppContext) {
    const CALM: [Spec; 2] = [
        Spec { process: "claude", state: AgentState::Working, says: "Reading files", name: Some("Researcher") },
        Spec { process: "codex", state: AgentState::Working, says: "Writing the guide", name: Some("Writer") },
    ];
    let opened = window_of(cx, 960.0, &CALM, true);
    open(cx, &opened, ViewMode::Timeline);
    let text = dump(cx, &opened);
    assert!(text.contains("timeline needs: 0\n"), "{text}");
    assert!(text.contains("timeline head: 2 working\n"), "{text}");
    let boxes = popover_kit::spots(cx, opened.1, "timeline-");
    assert!(!boxes.contains_key("timeline-needs"), "no chip when nobody is needed: {:?}", boxes.keys().collect::<Vec<_>>());
}

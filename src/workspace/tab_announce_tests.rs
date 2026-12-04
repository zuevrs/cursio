//! The tab's own line (`tab_announce`, b3318), in a window: off until asked for, a tab behind says the line its agent waits with in the place of its title for five seconds and then has its title back,
//! the tab in front and a window the person is not in say nothing, the same record is told once, and turning the switch off takes the line away. The rules of the record as numbers are `tab_announce.rs`.
//! A window of GPUI's test platform with stand-in panes whose agents are set as the server tells them. What the scene keeps (`open`, `open_with`, `says`, `pass`) is the one the tests of the words on a tab and of the beat of its icon (`tab_bounce_tests`) use too.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use crate::config::TabsLayout;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

// Numbers that no other test gives a pane.
pub(super) const FIRST: PaneId = 9860;

/// The window counts as the one the person is in while this lives.
pub(super) struct Active;

impl Active {
    fn new() -> Active {
        crate::notify::pretend_active(Some(true));
        Active
    }
}

impl Drop for Active {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

pub(super) struct Scene {
    _active: Active,
    _guard: crate::probe::WindowGuard,
    _clock: crate::widgets::TestStepClockGuard,
    pub(super) handle: AnyWindowHandle,
    pub(super) view: Entity<Workspace>,
}

/// A window with `count` tabs along the top (the first in front), the switch as asked, at rest.
pub(super) fn open(cx: &mut TestAppContext, on: bool, count: PaneId) -> Scene {
    open_with(cx, count, TabsLayout::Horizontal, move |config| config.tab_words = Some(on))
}

/// A window with `count` tabs (the first in front) in `layout`, at rest, with `set` given the config to turn on what the test is about (the words of a tab, the beat of its icon).
pub(super) fn open_with(cx: &mut TestAppContext, count: PaneId, layout: TabsLayout, set: impl FnOnce(&mut crate::config::Config) + 'static) -> Scene {
    let active = Active::new();
    let clock = crate::widgets::step_clock_in_test();
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for n in 0..count {
            tab_of(&mut ws, &[FIRST + n], &format!("tab {n}"), window, cx);
        }
        ws.active = 0;
        ws.config.tabs = layout;
        set(&mut ws.config);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1400.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    let scene = Scene { _active: active, _guard: guard, _clock: clock, handle, view };
    pass(cx, &scene, 600);
    scene
}

/// What an agent in `state` that says `message` tells the server.
pub(super) fn status(state: AgentState, message: Option<&str>) -> PaneStatus {
    PaneStatus {
        state,
        message: message.map(str::to_string),
        serial: 1,
        task: None,
        activity: None,
        agent: Some("claude".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

/// The agent in pane `pane` says it is in `state`, with `message`, as the server tells the window (`status_changed`, which the pane's event calls).
pub(super) fn says(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, was: AgentState, state: AgentState, message: Option<&str>) {
    cx.update_window(scene.handle, |_, window, cx| {
        scene.view.update(cx, |ws, cx| {
            let terminal = ws.panes[&pane].terminal.clone();
            let said = status(state, message);
            terminal.update(cx, |terminal, _| terminal.status = Some(said));
            ws.status_changed(pane, Some(was), window, cx);
        })
    })
    .expect("the window is open");
}

/// The agent in `pane` asks: `message` is what it waits with.
pub(super) fn asks(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, message: &str) {
    says(cx, scene, pane, AgentState::Working, AgentState::Waiting, Some(message));
}

/// Time passes (the clock of the window's moves, and the executor's, which the end of a line is told by) and frames are drawn with what came of it.
pub(super) fn pass(cx: &mut TestAppContext, scene: &Scene, millis: u64) {
    let time = Duration::from_millis(millis);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    for _ in 0..2 {
        spots(cx, scene.handle, "tab-disc-");
    }
}

/// What the tab at `ix` says now, as the window has it.
fn said_by(cx: &mut TestAppContext, scene: &Scene, ix: usize) -> Option<String> {
    cx.update(|cx| {
        let ws = scene.view.read(cx);
        ws.tab_announcement(ws.tabs[ix].id).map(|told| told.line)
    })
}

/// Which of the tabs' titles are drawn as a title, and which as a line that the tab says (`tabs-title-name-IX` and `tabs-said-name-IX`).
fn drawn_titles(cx: &mut TestAppContext, scene: &Scene) -> (Vec<String>, Vec<String>) {
    let titles = spots(cx, scene.handle, "tabs-title-name-").into_keys().collect();
    let said = spots(cx, scene.handle, "tabs-said-name-").into_keys().collect();
    (titles, said)
}

#[gpui_kit::test]
fn the_line_is_off_in_a_window_that_a_script_drives_and_with_the_switch_off_no_tab_says_anything(cx: &mut TestAppContext) {
    // Mended to the new fact (b3914): a key that the file does not say is on in a person's own window and off in a window that a script drives, which is what a unit test is.
    assert!(!crate::config::Config::default().tab_words(), "a window that a script drives has no lines on its tabs");
    assert!(
        {
            let _own = crate::testkit::config::OwnWindow::now();
            crate::config::Config::default().tab_words()
        },
        "a person's own window has them"
    );
    let scene = open(cx, false, 3);
    asks(cx, &scene, FIRST + 1, "Allow Bash(git push)?");
    pass(cx, &scene, 100);
    assert_eq!(said_by(cx, &scene, 1), None, "the switch is off");
    assert!(drawn_titles(cx, &scene).1.is_empty(), "and every tab has its title");
}

#[gpui_kit::test]
fn a_tab_behind_says_the_line_its_agent_waits_with_where_its_title_stands_for_five_seconds_and_then_has_its_title_back(cx: &mut TestAppContext) {
    let scene = open(cx, true, 3);
    let (titles, said) = drawn_titles(cx, &scene);
    assert_eq!((titles.len(), said.len()), (3, 0), "at rest every tab has its title: {titles:?}");
    asks(cx, &scene, FIRST + 1, "Allow Bash(git push)?");
    pass(cx, &scene, 50);
    let line = said_by(cx, &scene, 1).expect("the tab behind says a line");
    assert!(line.contains("Allow Bash(git push)?"), "it is what the agent waits with: {line}");
    let (titles, said) = drawn_titles(cx, &scene);
    assert_eq!(said, ["tabs-said-name-1"], "the line stands in the place of that title only");
    assert_eq!(titles, ["tabs-title-name-0", "tabs-title-name-2"], "the other tabs keep theirs");
    pass(cx, &scene, 4000);
    assert!(said_by(cx, &scene, 1).is_some(), "four seconds on it is still said");
    pass(cx, &scene, 1500);
    assert_eq!(said_by(cx, &scene, 1), None, "after five seconds it is over");
    let (titles, said) = drawn_titles(cx, &scene);
    assert_eq!((titles.len(), said.len()), (3, 0), "and the tab has its title back: {titles:?}");
}

#[gpui_kit::test]
fn the_tab_in_front_and_a_window_the_person_is_not_in_say_nothing(cx: &mut TestAppContext) {
    let scene = open(cx, true, 3);
    asks(cx, &scene, FIRST, "Allow Bash(git push)?");
    pass(cx, &scene, 50);
    assert_eq!(said_by(cx, &scene, 0), None, "the tab in front is being looked at");
    crate::notify::pretend_active(Some(false));
    asks(cx, &scene, FIRST + 2, "Which branch?");
    crate::notify::pretend_active(Some(true));
    pass(cx, &scene, 50);
    assert_eq!(said_by(cx, &scene, 2), None, "nobody saw it, so nothing is said when they come back");
    assert!(drawn_titles(cx, &scene).1.is_empty());
}

#[gpui_kit::test]
fn a_record_that_is_said_again_is_told_once_and_another_line_is_another_record(cx: &mut TestAppContext) {
    let scene = open(cx, true, 3);
    asks(cx, &scene, FIRST + 1, "Which branch?");
    let first = cx.update(|cx| scene.view.read(cx).announcing.of(scene.view.read(cx).tabs[1].id).map(|told| told.which));
    pass(cx, &scene, 1000);
    asks(cx, &scene, FIRST + 1, "Which branch?");
    let again = cx.update(|cx| scene.view.read(cx).announcing.of(scene.view.read(cx).tabs[1].id).map(|told| told.which));
    assert_eq!(first, again, "the same words from the same pane a second later are not a second record");
    asks(cx, &scene, FIRST + 1, "Run the tests?");
    assert_eq!(said_by(cx, &scene, 1).as_deref().map(|line| line.contains("Run the tests?")), Some(true), "other words are another record, and take the place of the first");
}

#[gpui_kit::test]
fn turning_the_switch_off_in_the_middle_of_a_line_takes_it_off_the_tab_at_once(cx: &mut TestAppContext) {
    let scene = open(cx, true, 3);
    asks(cx, &scene, FIRST + 1, "Allow Bash(git push)?");
    pass(cx, &scene, 100);
    assert!(said_by(cx, &scene, 1).is_some() && !drawn_titles(cx, &scene).1.is_empty());
    cx.update(|cx| {
        scene.view.update(cx, |ws, cx| {
            let off = crate::config::Config { tab_words: Some(false), ..ws.config.clone() };
            ws.apply_config(&off, cx);
        })
    });
    pass(cx, &scene, 10);
    assert_eq!(said_by(cx, &scene, 1), None, "the switch is off");
    assert!(drawn_titles(cx, &scene).1.is_empty(), "and the tab has its title");
    pass(cx, &scene, 6000);
    assert_eq!(said_by(cx, &scene, 1), None, "the end of the line that was up finds nothing to end");
}

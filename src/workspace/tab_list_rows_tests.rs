//! The rows of the one list of tabs (`build130_tab_list_one_list`, groups 1 to 3, his A555 «формат скрытий и отображения не как рекс»): every row is ONE line
//! at rest whatever the tab is (an agent with a Thread's title, an agent with none, a plain Terminal), the one height of the table's `Tab` row, with nothing at its
//! right; the close is built only under the pointer; the tab in front is one flat step of the ground and the tab pointed at the lighter one; and the eye's row is
//! two lines, a name over how its agent stands and the age at the end of that line. A window of GPUI's test platform with stand-in panes whose agents are set as the
//! server tells them.

use super::door_tests::{pane_info, quiet_workspace, tab_of};
use super::popover_kit::{click_at, spots, window};
use super::sidebar::{row_height, title_ink};
use super::*;
use crate::scale::{self, Row as ScaleRow};
use crate::sidebar as model;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Modifiers, MouseMoveEvent, PlatformInput, TestAppContext};

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const AGENT_WITH_TITLE: PaneId = 9201;
const AGENT_BARE: PaneId = 9202;
const TERMINAL: PaneId = 9203;
const BUSY: PaneId = 9204;
const WAITS: PaneId = 9205;

pub(super) type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, crate::widgets::TestStepClockGuard);

/// A window of 1000 x 700 with the vertical list, one tab for each of `tabs` (the first in front) named as given, and the eye as asked.
pub(super) fn open(cx: &mut TestAppContext, tabs: &[(PaneId, &str)], eye: bool) -> Opened {
    let clock = crate::widgets::step_clock_in_test();
    let tabs: Vec<(PaneId, String)> = tabs.iter().map(|(id, name)| (*id, name.to_string())).collect();
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (id, name) in &tabs {
            tab_of(&mut ws, &[*id], name, window, cx);
        }
        ws.active = 0;
        ws.config.tabs = crate::config::TabsLayout::Vertical;
        ws.sidebar.activity = eye;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, view, clock)
}

pub(super) fn agent(state: AgentState, message: Option<&str>) -> PaneStatus {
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

/// What the server says of a pane: an agent in it that is at this.
pub(super) fn set(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, status: PaneStatus) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.status = Some(status));
        workspace.update(cx, |_, cx| cx.notify());
    });
}

/// The pointer moves to this point of the window, and a frame is drawn (twice: what the pointer changed is drawn by the second).
pub(super) fn point_at(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: None, modifiers: Modifiers::none() }), cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The middle of a control of the list, from a frame drawn now.
pub(super) fn middle_of(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> (f32, f32) {
    spots(cx, handle, "side-");
    crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn; seen:\n{}", crate::probe::all()))
}

/// The names of the close buttons that a frame drew.
fn closes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    spots(cx, handle, "side-close-").into_keys().collect()
}

#[gpui_kit::test]
fn no_row_of_the_list_has_an_x_at_rest_not_even_the_tab_in_front_and_one_is_built_under_the_pointer(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _clock) = open(cx, &[(AGENT_WITH_TITLE, "tab a"), (AGENT_BARE, "tab b"), (TERMINAL, "tab c")], false);
    assert_eq!(closes(cx, handle), Vec::<String>::new(), "at rest no row has an x, the tab in front included");
    let (x, y) = middle_of(cx, handle, "side-tab-1");
    point_at(cx, handle, x, y);
    assert_eq!(closes(cx, handle), vec!["side-close-1".to_string()], "the row that the pointer is on has its x, and no other row");
    let (x, y) = middle_of(cx, handle, "side-tab-0");
    point_at(cx, handle, x, y);
    assert_eq!(closes(cx, handle), vec!["side-close-0".to_string()], "the tab in front has its x under the pointer too");
    // The pointer goes over the panes: the x goes with it.
    point_at(cx, handle, 900.0, 600.0);
    assert_eq!(closes(cx, handle), Vec::<String>::new(), "the pointer is away and so is the x");
}

#[gpui_kit::test]
fn the_x_of_a_row_of_one_line_is_found_as_high_as_the_row_and_the_x_of_a_row_with_a_second_line_stays_on_the_first(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(TERMINAL, "zsh"), (AGENT_WITH_TITLE, "Fix the build")], false);
    set(cx, &view, AGENT_WITH_TITLE, agent(AgentState::Working, Some("Fix the build")));
    let (x, y) = middle_of(cx, handle, "side-tab-0");
    point_at(cx, handle, x, y);
    let boxes = spots(cx, handle, "side-");
    let (row, close) = (boxes["side-tab-0"], boxes["side-close-0"]);
    assert!((close[1] - row[1]).abs() <= 0.5 && (close[3] - row[3]).abs() <= 0.5, "a row of one line has an x as high as it is: row {row:?}, x {close:?}");
    // A click a point inside the lower edge of the box, where the face that is drawn does not reach, closes the row.
    click_at(cx, handle, close[0] + close[2] / 2.0, close[1] + close[3] - 1.0);
    cx.update(|cx| assert_eq!(view.read(cx).tabs.len(), 1, "a press at the foot of the box closed the row"));
    // The row that is left is the agent's, and the eye's list gives it a second line: its x stands on the first line, in the box of its own, and does not reach over the row above
    // or under the line below it.
    cx.update(|cx| view.update(cx, |ws, cx| ws.toggle_activity(cx)));
    let (x, y) = middle_of(cx, handle, "side-tab-0");
    point_at(cx, handle, x, y);
    let boxes = spots(cx, handle, "side-");
    assert!(boxes.contains_key("side-second-0"), "the premise: the row has a second line; seen {:?}", boxes.keys().collect::<Vec<_>>());
    assert_eq!(boxes["side-close-0"][3], controls::ICON_BUTTON, "a row with a second line keeps the box that the x always had: {:?}", boxes["side-close-0"]);
}

#[gpui_kit::test]
fn the_x_under_the_pointer_closes_its_row_and_the_name_has_the_whole_width_at_rest(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(AGENT_WITH_TITLE, "a long name that wants all the room the row has to give it"), (AGENT_BARE, "tab b")], false);
    let before = spots(cx, handle, "side-title-")["side-title-name-0"];
    let (x, y) = middle_of(cx, handle, "side-tab-0");
    point_at(cx, handle, x, y);
    let under = spots(cx, handle, "side-title-")["side-title-name-0"];
    assert!(under[2] < before[2], "under the pointer the box of the x is laid out and the name gives way: {} against {} wide", under[2], before[2]);
    let (cx_, cy) = middle_of(cx, handle, "side-close-0");
    click_at(cx, handle, cx_, cy);
    cx.update(|cx| assert_eq!(view.read(cx).tabs.len(), 1, "the x closed the row it is in"));
}

/// The heights of the rows of the list at rest, in the order of the tabs.
fn heights(cx: &mut TestAppContext, handle: AnyWindowHandle, count: usize) -> Vec<f32> {
    let boxes = spots(cx, handle, "side-tab-");
    (0..count).map(|ix| boxes[&format!("side-tab-{ix}")][3]).collect()
}

#[gpui_kit::test]
fn every_row_of_the_fixture_has_one_height_at_rest_an_agent_with_a_title_one_without_and_a_plain_terminal(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(AGENT_WITH_TITLE, "Fix the build"), (AGENT_BARE, "claude"), (TERMINAL, "zsh")], false);
    set(cx, &view, AGENT_WITH_TITLE, agent(AgentState::Working, Some("Fix the build")));
    set(cx, &view, AGENT_BARE, agent(AgentState::Done, None));
    let rows = heights(cx, handle, 3);
    let one_line = scale::row_height(ScaleRow::Tab);
    assert_eq!(rows, vec![one_line; 3], "an agent with a Thread's title, one with none and a plain Terminal are one line of {one_line} each at rest");
    // No row says anything at its right at rest: no x, and no age (the age is the eye's).
    assert!(spots(cx, handle, "side-age-").is_empty(), "no age at the end of a row at rest, outside the eye's list");
}

#[gpui_kit::test]
fn a_terminal_and_an_agent_differ_in_the_ink_of_their_names_and_in_nothing_else(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(AGENT_WITH_TITLE, "Fix the build"), (AGENT_BARE, "claude"), (TERMINAL, "zsh")], false);
    set(cx, &view, AGENT_WITH_TITLE, agent(AgentState::Working, Some("Fix the build")));
    set(cx, &view, AGENT_BARE, agent(AgentState::Done, None));
    // The same box for each row: one height, one left edge, one width.
    let boxes = spots(cx, handle, "side-tab-");
    let shape = |ix: usize| {
        let [x, _, width, height] = boxes[&format!("side-tab-{ix}")];
        (x, width, height)
    };
    assert_eq!((shape(0), shape(1)), (shape(2), shape(2)), "the rows of an agent and of a Terminal are one shape");
    let (theme, rows) = cx.update(|cx| (view.read(cx).theme, view.read(cx).sidebar_rows(cx)));
    let ink = |ix: usize| title_ink(&rows[ix], false, theme);
    assert_eq!(ink(0), theme.text_dim, "the name of an agent is quiet");
    assert_eq!(ink(1), theme.text_dim, "also one that has said nothing");
    assert_eq!(ink(2), theme.text_faint, "the name of a plain Terminal is quieter");
    assert_eq!(title_ink(&rows[2], true, theme), theme.text, "the tab in front is read, whichever it is");
    // The status is the tile's dot and nothing else: a name does not turn brighter for working.
    assert_eq!(ink(0), ink(1));
}

#[gpui_kit::test]
fn a_tab_with_facts_is_one_line_unless_the_file_names_tab_facts_and_then_it_is_the_two_lines_it_was(cx: &mut TestAppContext) {
    // Twenty shells with a port each: a fact of the tab, with every fact on.
    let build = |named: bool| {
        move |window: &mut Window, cx: &mut Context<Workspace>| {
            let mut ws = quiet_workspace(window, cx);
            ws.config.tabs = crate::config::TabsLayout::Vertical;
            ws.config.tab_facts = crate::facts::Shown::all();
            ws.config.tab_facts_named = named;
            for n in 1..=4u32 {
                let mut info = pane_info(9300 + n);
                info.ports = vec![3000 + n as u16];
                let id = ws.attach_pane(&info, window, cx);
                ws.session.unregister(id);
                let tab = ws.next_tab;
                ws.next_tab += 1;
                ws.tabs.push(Tab { id: tab, root: Node::Leaf(id), focused: id, name: Some(format!("tab {n}")), kept_with: None, pinned: false, zoomed: None });
            }
            ws.active = 0;
            ws
        }
    };
    for (named, want) in [(false, scale::row_height(ScaleRow::Tab)), (true, scale::row_height(ScaleRow::Two))] {
        let (_guard, handle, _view) = window(cx, build(named));
        cx.update_window(handle, |_, window, _| window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)))).unwrap();
        let boxes = spots(cx, handle, "side-tab-");
        for ix in 0..4 {
            assert_eq!(boxes[&format!("side-tab-{ix}")][3], want, "tab_facts named: {named}: tab {ix} is {want} high");
        }
        drop(_guard);
    }
}

#[gpui_kit::test]
fn the_eye_has_rows_of_two_lines_a_name_over_its_state_and_the_age_at_the_end_of_that_line(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(BUSY, "Fix the build"), (WAITS, "Write the docs")], true);
    set(cx, &view, BUSY, agent(AgentState::Working, Some("Fix the build")));
    set(cx, &view, WAITS, agent(AgentState::Done, None));
    let boxes = spots(cx, handle, "side-");
    let tall = scale::row_height(ScaleRow::Agent);
    for ix in 0..2 {
        assert_eq!(boxes[&format!("side-tab-{ix}")][3], tall, "row {ix} of the eye is {tall} high: {boxes:?}");
        assert!(boxes.contains_key(&format!("side-age-{ix}")), "row {ix} has its age at the end of the second line, always: {:?}", boxes.keys().collect::<Vec<_>>());
        let (row, age) = (boxes[&format!("side-tab-{ix}")], boxes[&format!("side-age-{ix}")]);
        assert!(age[0] + age[2] <= row[0] + row[2] - controls::SM + 0.5, "the age stands inside the row's padding");
        assert!(age[1] > row[1] + row[3] / 2.0, "the age is on the second line, under the middle of the row");
    }
}

#[test]
fn the_rows_say_their_height_by_what_they_are_and_the_pins_are_mended_to_the_one_list() {
    assert_eq!(row_height(false, false), scale::row_height(ScaleRow::Tab), "one line");
    assert_eq!(row_height(false, true), scale::row_height(ScaleRow::Two), "a person who named tab_facts keeps the two lines");
    assert_eq!(row_height(true, false), scale::row_height(ScaleRow::Agent), "the eye's row");
    assert_eq!(row_height(true, true), scale::row_height(ScaleRow::Agent), "the eye's row has no facts under it: they are in the card");
}

#[test]
fn the_age_is_a_minute_at_a_time_and_never_finer() {
    assert_eq!(model::age(0), "<1m");
    assert_eq!(model::age(59), "<1m");
    assert_eq!(model::age(60), "1m");
    assert_eq!(model::age(5 * 60 + 30), "5m");
    assert_eq!(model::age(2 * 3600), "2h");
}

#[test]
fn a_row_is_lit_by_one_flat_step_and_nothing_else_in_every_scheme() {
    use crate::design::{self, Tone};
    use crate::theme::contrast;
    for scheme in crate::theme::schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let ground = design::fill(&theme, Tone::Ground);
        let (selected, pointed) = (design::selected(&theme, Tone::Ground), design::hover(&theme, Tone::Ground));
        assert!(contrast(selected, ground) > contrast(pointed, ground), "{}: the tab in front is further from the list than a tab pointed at", scheme.name);
        assert!(contrast(pointed, ground) > 1.0, "{}: a tab pointed at is seen", scheme.name);
        assert_eq!(crate::theme::SELECTED_STEP, 0.10, "the selected row of a dark look is a tenth of the ink (a light look is picked by `SELECTED_STEP_LIGHT`, one point over a card, which the contrast line above still holds)");
        assert_eq!(crate::theme::HOVER_STEP, 0.06, "the row pointed at is six hundredths of it");
    }
}

/// The program text of the file that draws the rows of the list: what is left when the tests are taken out.
fn the_rows_program() -> String {
    let text = include_str!("sidebar.rs");
    text.split("\n#[cfg(test)]").next().expect("the program comes first").to_string()
}

#[test]
fn no_row_of_the_list_wears_the_pill_the_strip_has() {
    let program = the_rows_program();
    assert!(!program.contains("picked_pill"), "a row of the list is lit by `design::selected` and `lit_on` alone: `picked_pill` (a gradient and a shadow) is the strip's");
}

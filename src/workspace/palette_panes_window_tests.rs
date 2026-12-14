//! The panes of a tab that has several, as rows of the one search (`palette_panes`), through the real keys: off, the palette lists tabs only; on, each pane of a tab of two or more has a row that is
//! called by what the head of the pane says, and a tab of one pane has none (its own row is the way to it). Picking the row of a pane brings its tab to the front with that pane focused.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::palette::goto::Kind;
use crate::palette::Choice;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use crate::testkit::steps::{press_keys as press, settle};

/// A window with the tabs `tabs`, each of the panes it lists in a row, the first tab in front; the pane 3 is called `quokka` by its person.
fn open(cx: &mut TestAppContext, config: &str, tabs: &[&'static [PaneId]]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let config = Config::parse(config).expect("a config");
    let tabs = tabs.to_vec();
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.config = config;
        for (at, ids) in tabs.iter().enumerate() {
            tab_of(&mut ws, ids, &format!("tab {at}"), window, cx);
        }
        ws.active = 0;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            if ws.panes.contains_key(&3) {
                ws.set_given_name(3, "quokka", cx);
            }
            ws.focus_current(window, cx);
        })
    })
    .expect("the window is open");
    settle(cx, handle);
    (guard, handle, view)
}

/// The panes that have a row in the one search, and the titles of those rows.
fn pane_rows(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<(PaneId, String)> {
    cx.update(|cx| {
        let entries = view.read(cx).palette_entries(cx);
        entries.into_iter().filter_map(|entry| if let Choice::Pane(id) = entry.choice { Some((id, entry.title)) } else { None }).collect()
    })
}

fn tab_rows(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    cx.update(|cx| view.read(cx).palette_entries(cx).iter().filter(|entry| matches!(entry.choice, Choice::Tab(_))).count())
}

fn in_front(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (usize, PaneId) {
    cx.update(|cx| {
        let ws = view.read(cx);
        (ws.active, ws.tabs[ws.active].focused)
    })
}

#[gpui_kit::test]
fn off_no_pane_has_a_row(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = open(cx, "", &[&[1], &[2, 3, 4]]);
    assert!(pane_rows(cx, &view).is_empty(), "off, no pane has a row");
    assert_eq!(tab_rows(cx, &view), 2, "the tabs are listed as they always were");
}

#[gpui_kit::test]
fn on_each_pane_of_a_tab_of_several_has_a_row_and_a_tab_of_one_pane_has_none(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = open(cx, "palette_panes = true\n", &[&[1], &[2, 3, 4]]);
    let rows = pane_rows(cx, &view);
    let mut ids: Vec<PaneId> = rows.iter().map(|(id, _)| *id).collect();
    ids.sort_unstable();
    assert_eq!(ids, [2, 3, 4], "the panes of the tab of three, and not the one pane of the other tab: {rows:?}");
    assert!(rows.contains(&(3, "quokka".to_string())), "a pane is called by the name its person gave it: {rows:?}");
    assert_eq!(tab_rows(cx, &view), 2, "the tabs keep their rows");
}

#[gpui_kit::test]
fn a_window_with_one_tab_of_several_panes_lists_its_panes_though_it_lists_no_tab(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = open(cx, "palette_panes = true\n", &[&[2, 3, 4]]);
    assert_eq!(pane_rows(cx, &view).len(), 3);
    assert_eq!(tab_rows(cx, &view), 0, "one tab is not a list to go through");
}

#[gpui_kit::test]
fn picking_the_row_of_a_pane_brings_its_tab_to_the_front_with_that_pane_focused(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "palette_panes = true\n", &[&[1], &[2, 3, 4]]);
    assert_eq!(in_front(cx, &view), (0, 1));
    press(cx, handle, "cmd-p");
    let palette = view.read_with(cx, |ws, _| ws.palette.clone()).expect("the palette is open");
    palette.update(cx, |_, cx| cx.emit(PaletteEvent::Run { choice: Choice::Pane(3), alternate: false, other: false }));
    settle(cx, handle);
    assert_eq!(in_front(cx, &view), (1, 3), "the tab of the pane is in front and the pane has the focus");
    assert!(cx.update(|cx| view.read(cx).palette.is_none()), "the palette is put away");
}

#[gpui_kit::test]
fn a_pane_that_a_person_named_is_found_by_its_name_in_the_group_of_panes_and_listed_under_the_tabs_prefix(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "palette_panes = true\n", &[&[1], &[2, 3, 4]]);
    let group = format!("== {}", Kind::Pane.heading());
    press(cx, handle, "cmd-p q u o k k a");
    let said = cx.update(|cx| view.read(cx).palette.as_ref().map(|palette| palette.read(cx).describe(cx))).unwrap_or_default();
    assert!(said.contains(&group), "the pane has its own group: {said}");
    assert!(said.contains("quokka  ["), "and its row, with the tab it is in under it: {said}");
    press(cx, handle, "escape");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_narrowed(crate::palette::goto::Narrow::Tabs, window, cx))).expect("the window is open");
    settle(cx, handle);
    let said = cx.update(|cx| view.read(cx).palette.as_ref().map(|palette| palette.read(cx).describe(cx))).unwrap_or_default();
    assert!(said.contains("quokka  ["), "# lists the panes with the tabs: {said}");
}

// A press on `Next waiting pane` with no pane that waits goes nowhere, so the row stands only while one does.
#[gpui_kit::test]
fn the_row_for_the_next_waiting_pane_stands_only_where_a_pane_waits(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = open(cx, "", &[&[1], &[2, 3, 4]]);
    let listed = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(Command::NextAttention)));
    assert!(!listed(cx), "no pane has anything to say");
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let finished = ws.panes[&3].terminal.clone();
            finished.update(cx, |terminal, _| {
                terminal.status = Some(crate::wire::PaneStatus {
                    state: crate::wire::AgentState::Done,
                    message: None,
                    serial: 1,
                    task: None,
                    activity: None,
                    agent: Some("claude".to_string()),
                    subagents: Vec::new(),
                    session: None,
                    doing: None,
                });
            });
            ws.panes.get_mut(&3).expect("the pane is there").attention = true;
        })
    });
    assert!(listed(cx), "a pane whose agent finished unseen is one to go to");
}

//! `Go to a pane` (`Command::GoToPane`) in a window of GPUI's test platform: it opens the navigator of the panes, which lists the tabs and the panes of each tab that has several whatever `palette_panes`
//! says, with the light on the pane in front; a computer whose link is not well has a `Reconnect` row, and the row asks for what the menu of its heading asks for; the same command closes the navigator.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::machines::{MachinesEvent, Status};
use crate::palette::Choice;
use crate::testkit::steps::settle;
use crate::workspace::sidebar::computers_tests::add;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

/// A window with the tabs `tabs`, the first in front; the pane 3 is called `quokka` by its person.
fn open(cx: &mut TestAppContext, tabs: &[&'static [PaneId]]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let tabs = tabs.to_vec();
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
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

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, command: Command) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(command, window, cx))).expect("the window is open");
    settle(cx, handle);
}

/// What the open palette says of itself, or `none`.
fn said(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| view.read(cx).palette.as_ref().map_or("none".to_string(), |palette| palette.read(cx).describe(cx)))
}

/// The rows of the open palette, each with the number of the spaces it is indented by under its light.
fn rows(said: &str) -> Vec<(usize, String)> {
    said.lines()
        .filter(|line| line.starts_with("  ") && line.len() > 4 && matches!(line.as_bytes()[2], b'>' | b' '))
        .map(|line| {
            let row = &line[4..];
            (row.len() - row.trim_start().len(), line[2..3].to_string() + row.trim_start())
        })
        .collect()
}

#[gpui_kit::test]
fn go_to_a_pane_lists_the_panes_of_a_tab_though_the_setting_for_them_is_off_and_the_same_command_closes_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1], &[2, 3, 4]]);
    assert!(!cx.update(|cx| view.read(cx).config.palette_panes), "the one search lists no pane of a tab: the setting is off");
    run(cx, handle, &view, Command::GoToPane);
    let text = said(cx, &view);
    assert!(text.starts_with("palette: panes"), "it is the navigator of the panes: {text}");
    let rows = rows(&text);
    let tab = rows.iter().position(|(_, row)| row.contains("tab 1")).unwrap_or_else(|| panic!("the tab of three panes is listed: {rows:?}"));
    let pane = rows.iter().position(|(_, row)| row.contains("quokka")).unwrap_or_else(|| panic!("its panes are listed, named as their person named them: {rows:?}"));
    assert!(pane > tab && rows[pane].0 > rows[tab].0, "a pane stands under its tab and further in: {rows:?}");
    assert!(rows.iter().filter(|(_, row)| row.contains("tab 0")).all(|(depth, _)| *depth <= rows[tab].0), "the tab of one pane has no row under it: {rows:?}");
    assert!(rows.last().is_some_and(|(_, row)| row.contains("New tab")), "`New tab` stands at the foot: {rows:?}");
    run(cx, handle, &view, Command::GoToPane);
    assert_eq!(said(cx, &view), "none", "the command that opened it closes it");
}

#[gpui_kit::test]
fn the_navigator_opens_with_the_light_on_the_pane_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1], &[2, 3, 4]]);
    let front = cx.update_window(handle, |_, _, cx| {
        view.update(cx, |ws, cx| {
            ws.active = 1;
            let focused = ws.tabs[1].focused;
            (ws.head_title(focused, cx).to_string(), focused)
        })
    })
    .expect("the window is open");
    run(cx, handle, &view, Command::GoToPane);
    let text = said(cx, &view);
    let lit: Vec<String> = rows(&text).into_iter().filter(|(_, row)| row.starts_with('>')).map(|(_, row)| row).collect();
    assert_eq!(lit.len(), 1, "one row is lit: {text}");
    assert!(lit[0].contains(&front.0), "and it is the pane in front, {} ({}): {text}", front.0, front.1);
}

#[gpui_kit::test]
fn new_tab_at_the_foot_is_found_by_the_words_new_session_too(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = open(cx, &[&[1], &[2, 3]]);
    let (entries, _) = cx.update(|cx| view.read(cx).navigator_rows(cx));
    let new_tab = entries.iter().find(|entry| entry.choice == Choice::Command(Command::NewTab)).expect("the page has `New tab` to pin");
    assert!(new_tab.keywords.contains("new session"), "{:?}", new_tab.keywords);
}

#[gpui_kit::test]
fn a_computer_that_does_not_answer_has_a_reconnect_row_and_picking_it_tries_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1], &[2, 3]]);
    add(cx, &view, "studio", Status::Ready, vec![]);
    add(cx, &view, "gone", Status::Failed, vec![]);
    add(cx, &view, "kept", Status::Reconnecting(2), vec![]);
    let asked: Rc<RefCell<Vec<usize>>> = Rc::default();
    let seen = asked.clone();
    let machines = cx.update(|cx| view.read(cx).machines.clone());
    let _sub = cx.update(|cx| {
        cx.subscribe(&machines, move |_, event: &MachinesEvent, _| {
            if let MachinesEvent::Reconnect(ix) = event {
                seen.borrow_mut().push(*ix);
            }
        })
    });
    run(cx, handle, &view, Command::GoToPane);
    let text = said(cx, &view);
    assert!(text.contains("Reconnect gone"), "a computer that could not be reached has the row: {text}");
    assert!(text.contains("Reconnect kept  [Reconnecting (try 2)]"), "and says how it stands, in the words of its heading: {text}");
    assert!(!text.contains("Reconnect studio"), "a computer that answers has none: {text}");
    let at = cx.update(|cx| machines.read(cx).chips.iter().position(|chip| chip.name.as_ref() == "gone")).expect("the computer is in the list");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.run_choice(Choice::Reconnect("gone".to_string()), false, false, window, cx))).expect("the window is open");
    assert_eq!(*asked.borrow(), [at], "the row asks for the try that the menu of the computer's heading asks for");
}

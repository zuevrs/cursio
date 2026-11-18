//! The page of the window with no tab aims at a Computer as the page of a tab does (`page_pickers`: a press on a Computer in the list under the chip of the place only AIMS the page, and a
//! cell that is chosen on it is started on that Computer). No agent runs: the panes are stand-ins whose session is closed, and the catalogue is the config's own (`own_catalogue`).

use super::agent_switch_tests::own_catalogue;
use super::door_tests::{quiet_workspace, tab_of};
use super::page_pickers::{FolderLine, PlaceLine};
use super::popover_kit::{arrived, click, window};
use super::sidebar::computers_tests::{add, told};
use super::*;
use crate::machines::Status;
use crate::rail::Look;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

fn tabs(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> usize {
    cx.update(|cx| ws.read(cx).tabs.len())
}

fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// A window with one tab, the catalogue of `own_catalogue` and the key map of the app, whose last tab is then closed as the window closes it: the window with no tab.
fn emptied(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, ws) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        own_catalogue(&mut ws);
        ws.config.new_tab = Some(crate::config::NewTabOpens::Thread);
        ws.projects.agents = Default::default();
        tab_of(&mut ws, &[1], "only", window, cx);
        ws.active = 0;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        ws.update(cx, |ws, cx| {
            ws.close_tab_at(0, window, cx);
            ws.rest_empty(window, cx);
        })
    })
    .expect("the window is open");
    cx.executor().advance_clock(Duration::from_millis(600));
    crate::widgets::advance_clock(Duration::from_millis(600));
    frames(cx, handle);
    (guard, handle, ws)
}

/// What the window told while a test ran: `open NAME` for a place that was gone to, `start NAME CELL FOLDER` for a cell that was started on a Computer, `tell WORDS` for its own line.
fn watch(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> (Rc<RefCell<Vec<String>>>, gpui_kit::Subscription) {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let kept = seen.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(ws, move |_, event: &WorkspaceEvent, _| match event {
            WorkspaceEvent::OpenMachine(name) => kept.borrow_mut().push(format!("open {name}")),
            WorkspaceEvent::StartOnComputer { computer, id, folder, words } => {
                kept.borrow_mut().push(format!("start {computer} {id} {}{}", folder.as_deref().map(|dir| dir.display().to_string()).unwrap_or_default(), if words.is_empty() { String::new() } else { format!(" said {words}") }))
            }
            WorkspaceEvent::Tell(words) => kept.borrow_mut().push(format!("tell {words}")),
            _ => {}
        })
    });
    (seen, listening)
}

/// What the page of the window with no tab says of where its first tab will run, as it draws its two chips.
fn chips(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> crate::chat_ui::start_page::Chips {
    cx.update(|cx| ws.read(cx).empty_chips())
}

fn machine_of(line: &PlaceLine) -> Option<String> {
    match line {
        PlaceLine::Machine { name, .. } => Some(name.clone()),
        _ => None,
    }
}

fn folders_of(lines: &[FolderLine]) -> Vec<(PathBuf, bool)> {
    lines
        .iter()
        .filter_map(|line| match line {
            FolderLine::Folder { dir, ticked, .. } => Some((dir.clone(), *ticked)),
            _ => None,
        })
        .collect()
}

#[gpui_kit::test]
fn a_computer_pressed_on_the_page_of_a_window_with_no_tab_only_aims_the_page_and_a_cell_chosen_on_it_starts_on_that_computer(cx: &mut TestAppContext) {
    let _drafts = crate::scrollsave::use_test_draft_dir("aim-empty");
    let (_guard, handle, ws) = emptied(cx);
    // A Computer that is open, as the list of tabs has it from its window: two tabs, in two folders of its own.
    add(
        cx,
        &ws,
        "build-box",
        Status::Ready,
        vec![told("build-box", 1, "api", Look::Idle, Some("/srv/api")), told("build-box", 2, "web", Look::Idle, Some("/srv/web"))],
    );
    frames(cx, handle);
    let (seen, _listening) = watch(cx, &ws);
    assert_eq!(tabs(cx, &ws), 0, "the window has no tab");
    assert_eq!(chips(cx, &ws).computer, None, "while the page is for this Mac the chip says this Mac");

    // A press on the Computer in the list of places AIMS the page: the window does not go to the Computer, and no tab is made.
    click(cx, handle, "chat-new-", "chat-new-where");
    arrived(cx, handle, "chat-new-where");
    let lines = cx.update(|cx| ws.read(cx).place_plan(None, cx));
    let target = lines.iter().filter_map(machine_of).position(|name| name == "build-box").expect("the Computer is listed");
    click(cx, handle, "chat-new-where", &format!("chat-new-where-row-{target}"));
    cx.run_until_parked();
    frames(cx, handle);
    assert!(seen.borrow().is_empty(), "the window stays where it is: {:?}", seen.borrow());
    assert_eq!(tabs(cx, &ws), 0, "and still has no tab");

    // The chip says that Computer and its folder (`~`: where its shell begins, until one is chosen), the list of places ticks it, and the folders are its own.
    let chip = chips(cx, &ws);
    assert_eq!((chip.computer.as_deref(), chip.folder.as_str(), chip.branch), (Some("build-box"), "~", None));
    let lines = cx.update(|cx| ws.read(cx).place_plan(None, cx));
    let ticked: Vec<String> = lines.iter().filter(|line| matches!(line, PlaceLine::Machine { ticked: true, .. })).filter_map(machine_of).collect();
    assert_eq!(ticked, ["build-box"], "where the work will run is the one that is ticked: {lines:?}");
    let lines = cx.update(|cx| ws.read(cx).folder_plan(None, cx));
    assert_eq!(folders_of(&lines), [(PathBuf::from("/srv/api"), false), (PathBuf::from("/srv/web"), false)], "{lines:?}");
    assert!(!lines.contains(&FolderLine::Choose), "no chooser of this Mac's: {lines:?}");
    click(cx, handle, "chat-new-", "chat-new-folder");
    arrived(cx, handle, "chat-new-folder");
    click(cx, handle, "chat-new-folder", "chat-new-folder-row-1");
    cx.run_until_parked();
    frames(cx, handle);
    assert_eq!(chips(cx, &ws).folder, "web", "the folder chip says the folder that was chosen there");
    assert_eq!(tabs(cx, &ws), 0, "a folder of the Computer makes no tab here");
    assert!(seen.borrow().is_empty(), "and goes nowhere: {:?}", seen.borrow());

    // The Terminal, started from the page, goes to that Computer, in that folder; this window is still the one with no tab.
    click(cx, handle, "chat-start-", "chat-start-tile-terminal");
    cx.run_until_parked();
    frames(cx, handle);
    assert_eq!(*seen.borrow(), ["start build-box terminal /srv/web"]);
    assert_eq!(tabs(cx, &ws), 0, "no tab is made here for it");

    // A press on This Mac aims the page at this Mac again.
    click(cx, handle, "chat-new-", "chat-new-where");
    arrived(cx, handle, "chat-new-where");
    click(cx, handle, "chat-new-where", "chat-new-where-row-0");
    cx.run_until_parked();
    frames(cx, handle);
    assert_eq!(chips(cx, &ws).computer, None, "the chip says this Mac again");
    assert_eq!(seen.borrow().len(), 1, "and nothing else was told: {:?}", seen.borrow());
}

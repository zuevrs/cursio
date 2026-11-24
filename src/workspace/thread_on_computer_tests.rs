//! `New Thread on computer...` (b3539, Rex Beta's `session.new.on_host`, Option-Shift-Command-N): the list of the computers that a Thread can be started on, what a pick of one asks of the
//! shell, the cell that the window of that computer answers by starting its own New Thread, and the key, which the window with no tab hears as it hears New Thread. The window is GPUI's test
//! platform and the panes are stand-ins; the shell is not there, so what a pick asks of it is read from the event that the window sends (`WorkspaceEvent::StartOnComputer`).
use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::chat_ui::agent_list;
use crate::config::AcpAgentConfig;
use crate::machines::{Chip, Known, Status};
use crate::palette::{Choice, Command, PaletteEvent};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What the window asked its shell to start, as words: the computer, the cell, the folder and the words typed.
type Starts = Rc<RefCell<Vec<String>>>;

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// What a window is given: the person's own order, which may name none, and the chip that is in front. The config knows three computers in the order of the file, `alpha`, `beta` and
/// `gamma`, and `gamma` is open (the chip after this Mac's).
fn given(order: &[&str], in_front: usize) -> impl FnOnce(&mut Window, &mut Context<Workspace>) -> Workspace {
    let order: Vec<String> = order.iter().map(|name| name.to_string()).collect();
    move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.machine_order = order;
        let known = ["alpha", "beta", "gamma"].map(|name| Known { name: name.into(), host: format!("me@{name}").into() });
        ws.machines.update(cx, |machines, cx| {
            machines.set_known(known.to_vec(), cx);
            machines.chips.push(Chip { name: "gamma".into(), host: Some("me@gamma".into()), status: Status::Ready, attention: 0 });
            machines.active = in_front;
        });
        ws
    }
}

/// The window of the Workspace alone, with the app's own keys and menus, one tab of one stand-in pane, drawn once. The only agent is a stand-in under a made-up name and it is the default:
/// nothing real is started (the session is closed).
fn open(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        crate::app::set_menus(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.config.builtin_agents = Some(false);
        ws.config.own_acp = vec![AcpAgentConfig { name: "Stand In".into(), command: crate::testkit::PROGRAM_HERE.into(), ..Default::default() }];
        ws.config.default_chat_agent = Some("Stand In".into());
        tab_of(&mut ws, &[1], "only", window, cx);
        ws.active = 0;
        // The folder of the pane is one that is there, as a person's is.
        let (terminal, folder) = (ws.panes[&1].terminal.clone(), std::env::temp_dir());
        terminal.update(cx, |terminal, _| terminal.cwd = Some(folder));
        ws
    });
    settle(cx, handle);
    (guard, handle, view)
}

/// What the window tells its shell to start from now on.
fn watch(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Starts {
    let starts: Starts = Rc::default();
    let log = starts.clone();
    cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::StartOnComputer { computer, id, folder, words } = event {
                log.borrow_mut().push(format!("{computer} | {id} | {folder:?} | {words:?}"));
            }
        })
        .detach();
    });
    starts
}

/// What the row of a computer says.
fn on(computer: &str) -> String {
    format!("New Thread on {computer}")
}

/// The rows of the list, as `(what the row says, the computer it names)`.
fn listed(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<(String, String)> {
    cx.update(|cx| workspace.read(cx).thread_host_entries(cx))
        .into_iter()
        .map(|entry| match entry.choice {
            Choice::ThreadOn(name) => (entry.title, name),
            other => panic!("a row of the list names a computer to start on, not {other:?}"),
        })
        .collect()
}

/// The command is run, as the key and the menu's line run it: the list opens.
fn open_list(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::NewThreadOnComputer, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// A pick of `computer` in the list that is open: what Return on its row does.
fn pick(cx: &mut TestAppContext, workspace: &Entity<Workspace>, computer: &str) {
    let palette = workspace.read_with(cx, |ws, _| ws.palette.clone()).expect("a list is open");
    palette.update(cx, |_, cx| cx.emit(PaletteEvent::Run { choice: Choice::ThreadOn(computer.to_string()), alternate: false, other: false }));
    cx.run_until_parked();
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    settle(cx, handle);
}

fn tabs(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    cx.update(|cx| view.read(cx).tabs.len())
}

fn list_is_open(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).palette.is_some())
}

#[test]
fn the_command_is_a_list_with_its_key_and_the_words_that_find_it() {
    let command = Command::NewThreadOnComputer;
    assert_eq!(command.title(), "New Thread on computer...");
    assert!(command.opens_a_list(), "its row ends in a chevron: a press shows the computers to pick from");
    assert_eq!(command.key_id(), Some("new-thread-on-computer"), "its keys are the row of the table of keys");
    assert!(Command::ALL.contains(&command), "the palette lists it");
    assert!(command.keywords().contains("computer") && command.keywords().contains("thread"), "it is found by what it is for");
}

#[gpui_kit::test]
fn the_list_stands_the_computer_in_front_first_then_this_mac_and_the_others_in_the_order_of_the_person(cx: &mut TestAppContext) {
    // `gamma` is in front (the chip after this Mac's): its row is first, then this Mac's, then the ones that are only known, in the order the person left them.
    let (_guard, _handle, workspace) = window(cx, given(&["beta", "alpha"], 1));
    let this_mac = workspace.read_with(cx, |ws, _| ws.this_mac_label());
    let rows = listed(cx, &workspace);
    let said: Vec<String> = rows.iter().map(|(title, _)| title.clone()).collect();
    assert_eq!(said, ["gamma", this_mac.as_str(), "beta", "alpha"].map(on));
    // A row is found by the computer's own name and picks by it: this Mac's is the name that the system gives the machine, which `Shell` keeps its first window under.
    assert_eq!(rows[0].1, "gamma");
    assert_eq!(rows[2].1, "beta");
    assert_ne!(rows[1].1, "gamma", "the second row is this Mac's");
}

#[gpui_kit::test]
fn with_this_mac_in_front_it_is_first_and_the_open_computer_stands_among_the_others_in_the_order_of_the_person(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, given(&["beta", "gamma", "alpha"], 0));
    let this_mac = workspace.read_with(cx, |ws, _| ws.this_mac_label());
    let said: Vec<String> = listed(cx, &workspace).into_iter().map(|(title, _)| title).collect();
    assert_eq!(said, [this_mac.as_str(), "beta", "gamma", "alpha"].map(on));
}

#[gpui_kit::test]
fn a_pick_asks_the_shell_to_start_the_thread_of_a_new_thread_on_that_computer_and_the_list_goes(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, given(&[], 0));
    let starts = watch(cx, &workspace);
    open_list(cx, handle, &workspace);
    assert!(list_is_open(cx, &workspace), "the command opens the list");
    pick(cx, &workspace, "alpha");
    assert_eq!(*starts.borrow(), ["alpha | new-thread | None | \"\""], "the cell is no agent's: the window of that computer starts the Thread that its New Thread starts");
    assert!(!list_is_open(cx, &workspace), "and the list is put away");
}

#[gpui_kit::test]
fn the_window_that_is_asked_for_that_cell_makes_a_tab_with_the_agent_that_a_new_thread_takes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    let before = tabs(cx, &view);
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.start_choice(agent_list::NEW_THREAD, None, "", window, cx))).expect("the window is open");
    settle(cx, handle);
    assert_eq!(tabs(cx, &view), before + 1, "a Thread was started");
    let typed = cx.update(|cx| {
        let ws = view.read(cx);
        ws.focused_pane().and_then(|pane| pane.terminal.read(cx).initial_command().map(str::to_string))
    });
    assert!(typed.as_deref().is_some_and(|line| line.contains("acp") && line.contains("Stand In")), "the Thread is the default agent's: {typed:?}");
}

#[gpui_kit::test]
fn option_shift_command_n_opens_the_list_in_a_window_with_tabs_and_in_the_window_with_none(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    // The keyboard is in the pane, as it is in use, so that the key goes by the pane's path to the window's actions.
    super::split_best_fit_tests::give_the_keyboard(cx, handle, &view, 1);
    press(cx, handle, "cmd-alt-shift-n");
    assert!(list_is_open(cx, &view), "the key opens the list in a window with a tab");
    assert_eq!(listed(cx, &view).len(), 1, "one computer is known, this Mac");
    press(cx, handle, "escape");
    assert!(!list_is_open(cx, &view), "Escape puts it away");
    // The window that stays when the last tab is closed hears it too (`empty_window.rs`).
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.close_tab_at(0, window, cx);
            ws.rest_empty(window, cx);
        })
    })
    .expect("the window is open");
    settle(cx, handle);
    assert!(cx.update(|cx| view.read(cx).is_empty_window()), "no tab is left");
    press(cx, handle, "cmd-alt-shift-n");
    assert!(list_is_open(cx, &view), "the window with no tab hears the key as it hears New Thread");
    assert_eq!(listed(cx, &view).len(), 1);
}

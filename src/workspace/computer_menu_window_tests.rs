//! The menu of a computer's heading in the list (`b3339`, his A1065a) in a window of GPUI's test platform: a right press on the heading of a computer opens it with the rows that
//! fit how the computer stands, This Mac's own heading has none, and each row asks for what the window already knows how to ask for (the chip's try again, the typed ssh line of the
//! Computers page, its line opened in the Settings, the forgetting that the page's button does). The other computers are what the shared `Machines` is told, by hand, as
//! `sidebar_computers_tests.rs` tells them; which rows there are for each state, with no window, is `computer_menu_tests.rs`.

use super::computer_menu::ComputerRow;
use super::*;
use crate::config::MachineConfig;
use crate::config_edit::Pick;
use crate::machines::{MachinesEvent, Status};
use crate::rail::Look;
use crate::workspace::popover_kit::{click, spots};
use crate::workspace::sidebar::computers_tests::{add, told};
use crate::workspace::sidebar_hide_tests::settle;
use crate::workspace::tab_list_rows_tests::open;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

// A number that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const FRONT: PaneId = 9991;

/// Beside This Mac, in the order they were opened: `studio` (1) is connected and has a tab, `gone` (2) could not be reached, `kept` (3) dropped and is picked up again.
fn three_computers(cx: &mut TestAppContext, view: &Entity<Workspace>) {
    add(cx, view, "studio", Status::Ready, vec![told("studio", 0, "api", Look::Working, None)]);
    add(cx, view, "gone", Status::Failed, vec![]);
    add(cx, view, "kept", Status::Reconnecting(2), vec![told("kept", 0, "web", Look::Waiting, None)]);
}

/// A right press on the control of this name, as the mouse makes it.
fn right_press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    let mut at = None;
    for _ in 0..6 {
        spots(cx, handle, "side-machine-");
        at = crate::probe::centre(name);
        if at.is_some() {
            break;
        }
    }
    let (x, y) = at.unwrap_or_else(|| panic!("{name} is not drawn"));
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    cx.update_window(handle, |_, window, cx| {
        let down = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Right, position, modifiers: Default::default(), click_count: 1, first_mouse: false };
        let _ = window.dispatch_event(down.to_platform_input(), cx);
        let up = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Right, position, modifiers: Default::default(), click_count: 1 };
        let _ = window.dispatch_event(up.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx);
}

fn menu_layer(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<&'static str> {
    cx.update(|cx| view.read(cx).sidebar.menu.as_ref().map(|menu| menu.layer))
}

fn close_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.close_tab_menu(window, cx))).expect("the window is open");
    settle(cx);
}

/// The rows of the open menu, top to bottom, by the names that a script presses them by (the menu itself is `computer-menu`, with no row's name after it). The reason that stands on top of
/// the menu of a computer in trouble (`computer-menu-why`, with its title and its body) is no row to press and is left out here; `the_menu_of_a_computer_in_trouble_says_why_on_top_of_its_rows` reads it.
fn rows_drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    let seen = spots(cx, handle, "computer-menu-");
    let mut rows: Vec<(f32, String)> = seen.into_iter().filter(|(name, _)| !name.starts_with("computer-menu-why")).map(|(name, at)| (at[1], name)).collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter().map(|(_, name)| name).collect()
}

/// What the rows ask for, in order, of the shared `Machines` and of the window itself.
type Asked = Rc<RefCell<Vec<String>>>;

fn listen(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (Asked, [gpui_kit::Subscription; 2]) {
    let asked: Asked = Rc::default();
    let machines = cx.update(|cx| view.read(cx).machines.clone());
    let (from_machines, from_window) = (asked.clone(), asked.clone());
    let subs = cx.update(|cx| {
        [
            cx.subscribe(&machines, move |_, event: &MachinesEvent, _| {
                let said = match event {
                    MachinesEvent::Closed(ix) => format!("closed {ix}"),
                    MachinesEvent::Reconnect(ix) => format!("reconnect {ix}"),
                    MachinesEvent::SetUp(ix) => format!("set up {ix}"),
                    MachinesEvent::Answer(ix) => format!("answer {ix}"),
                    _ => return,
                };
                from_machines.borrow_mut().push(said);
            }),
            cx.subscribe(view, move |_, event: &WorkspaceEvent, _| match event {
                WorkspaceEvent::ComputerDo(name, what) => from_window.borrow_mut().push(format!("settings {name} {what:?}")),
                WorkspaceEvent::Setting(Pick::ForgetMachine(name)) => from_window.borrow_mut().push(format!("forget {name}")),
                WorkspaceEvent::Setting(Pick::ComputersDisconnected(names)) => from_window.borrow_mut().push(format!("disconnect {names:?}")),
                _ => {}
            }),
        ]
    });
    (asked, subs)
}

#[gpui_kit::test]
fn a_right_press_on_the_heading_of_a_computer_opens_its_menu_with_the_rows_that_fit_how_it_stands(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    three_computers(cx, &view);
    assert_eq!(menu_layer(cx, &view), None, "no menu is open to begin with");

    // `studio` answers: nothing to try again, and no ssh question; its line in the Settings, and Remove, last.
    right_press(cx, handle, "side-machine-1");
    assert_eq!(menu_layer(cx, &view), Some("computer-menu"));
    assert_eq!(rows_drawn(cx, handle), ["computer-menu-edit", "computer-menu-disconnect", "computer-menu-remove"]);
    close_menu(cx, handle, &view);

    // `gone` could not be reached, and nothing says that ssh has to ask a person: the try again comes first.
    right_press(cx, handle, "side-machine-2");
    assert_eq!(rows_drawn(cx, handle), ["computer-menu-again", "computer-menu-edit", "computer-menu-disconnect", "computer-menu-remove"]);
    close_menu(cx, handle, &view);

    // `kept` dropped and is picked up again: the chip's own button is the first row.
    right_press(cx, handle, "side-machine-3");
    assert_eq!(rows_drawn(cx, handle), ["computer-menu-again", "computer-menu-edit", "computer-menu-disconnect", "computer-menu-remove"]);
    close_menu(cx, handle, &view);

    // This Mac is no computer to reach, edit or remove: its heading takes the right press and opens nothing.
    right_press(cx, handle, "side-machine-0");
    assert_eq!(menu_layer(cx, &view), None, "This Mac's heading has no menu");
    assert!(rows_drawn(cx, handle).is_empty());
}

#[gpui_kit::test]
fn the_ssh_row_is_there_for_a_computer_that_ssh_has_to_ask_and_that_has_a_line_to_type(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    three_computers(cx, &view);
    let machines = cx.update(|cx| view.read(cx).machines.clone());
    let rows = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).computer_menu_rows(2, cx));
    let entry = |host: &str| MachineConfig { name: "gone".to_string(), host: host.to_string(), command: None, ssh_args: Vec::new(), watch: false };

    // The shell says that ssh has to ask, but the file has no entry of that name: there is no line to type, so there is no row.
    cx.update(|cx| machines.update(cx, |machines, cx| machines.set_by_hand("gone", true, cx)));
    assert_eq!(rows(cx), [ComputerRow::Again, ComputerRow::Edit, ComputerRow::Disconnect, ComputerRow::Remove]);

    // With its entry in the file there is the line, after the try again and before the Settings.
    cx.update(|cx| view.update(cx, |ws, _| ws.config.machines.push(entry("me@gone.example.org"))));
    assert_eq!(rows(cx), [ComputerRow::Again, ComputerRow::SetUp, ComputerRow::Edit, ComputerRow::Disconnect, ComputerRow::Remove]);

    // The row is drawn, and is the third of the menu from the top.
    right_press(cx, handle, "side-machine-2");
    assert_eq!(rows_drawn(cx, handle), ["computer-menu-again", "computer-menu-set-up", "computer-menu-edit", "computer-menu-disconnect", "computer-menu-remove"]);
    close_menu(cx, handle, &view);

    // A place that ssh would read as an option has no line (`remote::setup_line`), and so no row.
    cx.update(|cx| view.update(cx, |ws, _| ws.config.machines[0] = entry("-oProxyCommand=x")));
    assert_eq!(rows(cx), [ComputerRow::Again, ComputerRow::Edit, ComputerRow::Disconnect, ComputerRow::Remove]);

    // And a computer that was reached since has nothing to be asked: the shell takes the word back.
    cx.update(|cx| view.update(cx, |ws, _| ws.config.machines[0] = entry("me@gone.example.org")));
    cx.update(|cx| machines.update(cx, |machines, cx| machines.set_by_hand("gone", false, cx)));
    assert_eq!(rows(cx), [ComputerRow::Again, ComputerRow::Edit, ComputerRow::Disconnect, ComputerRow::Remove]);

    // A link that waits for a person says why in the words of its chip, and needs no word from the shell.
    cx.update(|cx| machines.update(cx, |machines, cx| machines.set_status("gone", Status::Stuck("needs a login"), cx)));
    assert_eq!(rows(cx), [ComputerRow::Again, ComputerRow::SetUp, ComputerRow::Edit, ComputerRow::Disconnect, ComputerRow::Remove]);
    cx.update(|cx| machines.update(cx, |machines, cx| machines.set_status("gone", Status::Stuck("host key changed"), cx)));
    assert_eq!(rows(cx), [ComputerRow::Again, ComputerRow::Edit, ComputerRow::Disconnect, ComputerRow::Remove], "a key that changed is looked into first, not answered with a yes");
}

#[gpui_kit::test]
fn each_row_asks_for_what_the_window_already_knows_how_to_ask_for_and_the_menu_goes(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    three_computers(cx, &view);
    cx.update(|cx| view.update(cx, |ws, _| ws.config.machines.push(MachineConfig { name: "gone".to_string(), host: "me@gone.example.org".to_string(), command: None, ssh_args: Vec::new(), watch: false })));
    let machines = cx.update(|cx| view.read(cx).machines.clone());
    cx.update(|cx| machines.update(cx, |machines, cx| machines.set_by_hand("gone", true, cx)));
    let (asked, _subs) = listen(cx, &view);
    let press = |cx: &mut TestAppContext, name: &str| {
        right_press(cx, handle, "side-machine-2");
        assert_eq!(menu_layer(cx, &view), Some("computer-menu"));
        click(cx, handle, "computer-menu", name);
        settle(cx);
        assert_eq!(menu_layer(cx, &view), None, "{name} closes the menu");
    };

    press(cx, "computer-menu-again");
    assert_eq!(asked.take(), ["reconnect 2"], "the try again is the chip's own");
    // MENDED to the new fact (`show_a_retry`): for `RETRY_SHOWN` after the button the row says that a new try is being made and the menu offers no line to type while it does, so the time of
    // that try goes by before the next press, as it does for a person.
    crate::testkit::steps::wait(cx, crate::machines::RETRY_SHOWN);
    press(cx, "computer-menu-set-up");
    assert_eq!(asked.take(), ["set up 2"], "the line is typed where the shell opens the Terminal tab");
    press(cx, "computer-menu-edit");
    assert_eq!(asked.take(), ["settings gone Show"], "its line, open, in the Computers page");
    press(cx, "computer-menu-disconnect");
    assert_eq!(asked.take(), ["disconnect [\"gone\"]"], "the list of the disconnected with its name on it: the shell lets the computer go when it takes the file up, and the entry stays");
    // The file is written first and the connection ended after: when the window is the computer's own, ending it takes the window's subscription away.
    press(cx, "computer-menu-remove");
    assert_eq!(asked.take(), ["forget gone", "closed 2"]);
}

#[gpui_kit::test]
fn the_answer_row_is_there_while_ssh_waits_for_an_answer_and_asks_the_shell_to_bring_the_card_back(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    three_computers(cx, &view);
    let machines = cx.update(|cx| view.read(cx).machines.clone());
    let rows = |cx: &mut TestAppContext, ix: usize| cx.update(|cx| view.read(cx).computer_menu_rows(ix, cx));
    assert!(!rows(cx, 3).contains(&ComputerRow::Answer), "nothing waits for an answer: no row");

    cx.update(|cx| machines.update(cx, |machines, cx| machines.set_asking(&["kept".to_string()], cx)));
    assert_eq!(rows(cx, 3), [ComputerRow::Again, ComputerRow::Answer, ComputerRow::Edit, ComputerRow::Disconnect, ComputerRow::Remove]);
    assert!(!rows(cx, 2).contains(&ComputerRow::Answer), "the menu of another computer is not changed by it");

    let (asked, _subs) = listen(cx, &view);
    right_press(cx, handle, "side-machine-3");
    assert_eq!(rows_drawn(cx, handle), ["computer-menu-again", "computer-menu-answer", "computer-menu-edit", "computer-menu-disconnect", "computer-menu-remove"]);
    click(cx, handle, "computer-menu", "computer-menu-answer");
    settle(cx);
    assert_eq!(asked.take(), ["answer 3"], "the shell is asked for the card of that computer's question");
    assert_eq!(menu_layer(cx, &view), None, "the row closes the menu");

    // ssh gave up, or was answered: the row goes with the question.
    cx.update(|cx| machines.update(cx, |machines, cx| machines.set_asking(&[], cx)));
    assert!(!rows(cx, 3).contains(&ComputerRow::Answer));
}

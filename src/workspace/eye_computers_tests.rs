//! The block `Computers` of the funnel's menu (the hosts of Rex's funnel, `computers_shown` and `computers_only_online`): under `Group by`, once a computer over ssh is open, a
//! line `All computers`, a line `Only online` and one for each computer, the ones that are ticked leaving the others out of the list of the tabs. What each line writes is the
//! pure rule of `sidebar_computers.rs` and is tested without a window; the window tests open the menu with a right press on the funnel, press its lines and read what the shell is
//! asked to write and what the list draws once the file says it. A window of GPUI's test platform with the tabs down the side; the computers are what the shared `Machines` is told,
//! by hand (`sidebar_computers_tests.rs`).

use super::*;
use crate::config::{Config, TabsLayout};
use crate::config_edit::Pick;
use crate::machines::Status;
use crate::rail::Look;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::plus_door_tests::{right_press, top_of};
use crate::workspace::popover_kit::{click, drawn, spots, window};
use crate::workspace::sidebar::computers_tests::{add, told};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

// A number that no other test gives a pane.
const FIRST: PaneId = 9915;

fn names(of: &[&str]) -> Vec<String> {
    of.iter().map(|name| name.to_string()).collect()
}

fn ticked(lines: &[ComputerLine]) -> Vec<&str> {
    lines.iter().filter(|line| line.ticked).map(|line| line.key.as_str()).collect()
}

#[test]
fn there_are_no_lines_without_a_computer_over_ssh_and_with_one_the_lines_tick_what_is_in_force() {
    assert!(computer_lines(&[], &[], false).is_empty(), "This Mac alone has nothing to filter");
    assert!(computer_lines(&[], &names(&["studio"]), true).is_empty(), "and what the file keeps of a computer that is gone changes nothing");
    let open = names(&["studio", "lab"]);
    let keys = |lines: &[ComputerLine]| lines.iter().map(|line| line.key.clone()).collect::<Vec<_>>();
    assert_eq!(keys(&computer_lines(&open, &[], false)), ["eye-menu-computers-all", "eye-menu-computers-online", "eye-menu-computer-studio", "eye-menu-computer-lab"]);
    assert_eq!(ticked(&computer_lines(&open, &[], false)), ["eye-menu-computers-all"], "nothing named and no switch: every computer");
    assert_eq!(ticked(&computer_lines(&open, &[], true)), ["eye-menu-computers-online"], "the switch is on: only the connected ones");
    assert_eq!(ticked(&computer_lines(&open, &names(&["lab"]), false)), ["eye-menu-computer-lab"], "a computer named is ticked and `All computers` is not");
    assert_eq!(
        ticked(&computer_lines(&open, &names(&["Studio ", "lab"]), true)),
        ["eye-menu-computers-online", "eye-menu-computer-studio", "eye-menu-computer-lab"],
        "the two filters hold together, and a name is found as the config finds a computer"
    );
}

#[test]
fn a_computer_that_the_ticked_names_do_not_have_is_unticked_and_with_none_named_every_computer_is_listed() {
    assert!(!is_unticked(&[], "studio"));
    assert!(!is_unticked(&names(&["studio"]), "studio"));
    assert!(!is_unticked(&names(&[" STUDIO"]), "studio"), "the capitals and the blanks do not tell two computers apart");
    assert!(is_unticked(&names(&["studio"]), "lab"));
    assert!(is_unticked(&names(&["studio"]), "studio2"));
}

#[test]
fn each_line_writes_its_own_keys_and_ticking_every_computer_is_the_same_as_ticking_none() {
    let open = names(&["studio", "lab"]);
    let press = |press: ComputerPress, shown: &[&str], only_online: bool| computer_picks(&press, &open, &names(shown), only_online);
    assert_eq!(press(ComputerPress::Online, &[], false), [Pick::ComputersOnlyOnline(true)]);
    assert_eq!(press(ComputerPress::Online, &["lab"], true), [Pick::ComputersOnlyOnline(false)], "the line flips the switch and leaves the ticked names");
    assert_eq!(press(ComputerPress::One("studio".into()), &[], false), [Pick::ComputersShown(names(&["studio"]))]);
    assert_eq!(press(ComputerPress::One("lab".into()), &["studio"], false), [Pick::ComputersShown(Vec::new())], "the last one ticked makes it every computer, which is the empty list");
    assert_eq!(press(ComputerPress::One("studio".into()), &["studio", "lab"], false), [Pick::ComputersShown(names(&["lab"]))], "a line that is ticked takes the computer off");
    assert_eq!(press(ComputerPress::One("studio".into()), &["studio"], true), [Pick::ComputersShown(Vec::new())], "taking off the only one is every computer, and the switch stays as it was");
    assert_eq!(press(ComputerPress::All, &[], false), Vec::<Pick>::new(), "`All computers` while it is in force writes nothing");
    assert_eq!(press(ComputerPress::All, &["lab"], false), [Pick::ComputersShown(Vec::new())]);
    assert_eq!(press(ComputerPress::All, &[], true), [Pick::ComputersOnlyOnline(false)]);
    assert_eq!(press(ComputerPress::All, &["lab"], true), [Pick::ComputersShown(Vec::new()), Pick::ComputersOnlyOnline(false)], "both are put back");
}

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with the tabs down the side and, beside This Mac, three computers over ssh: `studio` and `lab` are connected and have a tab, `gone` could not be reached.
fn open(cx: &mut TestAppContext, with_computers: bool) -> Opened {
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = TabsLayout::Vertical;
        for n in 0..2 as PaneId {
            tab_of(&mut ws, &[FIRST + n], &format!("tab {n}"), window, cx);
        }
        ws.active = 0;
        ws.sidebar.activity = true;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    if with_computers {
        add(cx, &workspace, "studio", Status::Ready, vec![told("studio", 0, "api", Look::Working, None)]);
        add(cx, &workspace, "lab", Status::Ready, vec![told("lab", 0, "web", Look::Idle, None)]);
        add(cx, &workspace, "gone", Status::Failed, vec![]);
    }
    (guard, handle, workspace)
}

type Writes = Rc<RefCell<Vec<Pick>>>;

fn listen(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (Writes, gpui_kit::Subscription) {
    let writes: Writes = Rc::default();
    let seen = writes.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) = event {
                seen.borrow_mut().push(pick.clone());
            }
        })
    });
    (writes, listening)
}

/// The window takes the file as the shell hands it back after a pick was written.
fn as_the_file_says(cx: &mut TestAppContext, workspace: &Entity<Workspace>, shown: &[&str], only_online: bool) {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let config = Config { computers_shown: names(shown), computers_only_online: only_online, ..ws.config.clone() };
            ws.apply_config(&config, cx);
        })
    });
    cx.run_until_parked();
}

/// Whether anything of the computer at `ix` of the list is drawn: its heading, its sign, its dot or its quiet line (every one of them ends in the number).
fn heading_drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, ix: usize) -> bool {
    spots(cx, handle, "side-").keys().any(|name| name.starts_with("side-machine-") && name.ends_with(&format!("-{ix}")))
}

#[gpui_kit::test]
fn this_mac_alone_has_no_block_in_the_menu_of_the_funnel(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, false);
    right_press(cx, handle, "side-eye");
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == "eye-menu")), "the right press opens the menu of the funnel");
    assert!(drawn(cx, handle, "eye-menu-computer").is_empty(), "nothing to filter with one computer: {:?}", drawn(cx, handle, "eye-menu"));
}

#[gpui_kit::test]
fn the_block_stands_under_group_by_once_a_computer_over_ssh_is_open_each_line_under_the_one_before(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, true);
    right_press(cx, handle, "side-eye");
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == "eye-menu")), "the right press opens the menu of the funnel");
    let order = [
        "eye-menu-needs-you",
        "eye-menu-computers-heading",
        "eye-menu-computers-all",
        "eye-menu-computers-online",
        "eye-menu-computer-studio",
        "eye-menu-computer-lab",
        "eye-menu-computer-gone",
    ];
    for pair in order.windows(2) {
        assert!(top_of(pair[0]) < top_of(pair[1]), "{} stands over {}", pair[0], pair[1]);
    }
}

#[gpui_kit::test]
fn a_press_on_a_computer_writes_the_list_closes_the_menu_and_the_list_of_the_tabs_leaves_the_others_out(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, true);
    let (writes, _listening) = listen(cx, &workspace);
    // The chips of the list: This Mac is 0, `studio` 1, `lab` 2 and `gone` 3.
    for ix in 1..=3 {
        assert!(heading_drawn(cx, handle, ix), "every computer is listed to begin with: {ix}");
    }
    right_press(cx, handle, "side-eye");
    click(cx, handle, "eye-menu", "eye-menu-computer-studio");
    cx.run_until_parked();
    assert_eq!(*writes.borrow(), [Pick::ComputersShown(names(&["studio"]))], "the line writes the list and nothing else");
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.menu.is_none()), "and the menu goes, as it does with every line");

    as_the_file_says(cx, &workspace, &["studio"], false);
    assert!(heading_drawn(cx, handle, 1), "the computer that is ticked stays in the list");
    assert!(!heading_drawn(cx, handle, 2) && !heading_drawn(cx, handle, 3), "the ones that are not ticked have no heading and no rows");
    assert!(spots(cx, handle, "side-").contains_key("side-computers-hidden"), "and the quiet line says how many are left out");

    // The menu says what is in force: `All computers` is no longer ticked and the computer is.
    right_press(cx, handle, "side-eye");
    click(cx, handle, "eye-menu", "eye-menu-computers-all");
    cx.run_until_parked();
    assert_eq!(writes.borrow().last(), Some(&Pick::ComputersShown(Vec::new())), "`All computers` puts the list back to nothing named");
    as_the_file_says(cx, &workspace, &[], false);
    for ix in 1..=3 {
        assert!(heading_drawn(cx, handle, ix), "every computer is listed again: {ix}");
    }
}

#[gpui_kit::test]
fn a_computer_that_is_not_ticked_is_left_out_even_with_rows_and_this_mac_has_no_line_to_untick(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, true);
    as_the_file_says(cx, &workspace, &["lab"], false);
    // `studio` is not ticked, and has a tab in this window's list, and is left out all the same: a person who took it off meant that. This Mac has no line to untick.
    assert!(!heading_drawn(cx, handle, 1), "an unticked computer is left out even with rows");
    assert!(heading_drawn(cx, handle, 2), "the ticked one is listed");
    right_press(cx, handle, "side-eye");
    assert!(drawn(cx, handle, "eye-menu-computer-").iter().all(|name| name != "eye-menu-computer-here"), "no line for This Mac: it is always listed");
}

#[gpui_kit::test]
fn the_line_only_online_flips_the_switch_the_computers_page_has_and_leaves_the_ticked_names(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, true);
    let (writes, _listening) = listen(cx, &workspace);
    right_press(cx, handle, "side-eye");
    click(cx, handle, "eye-menu", "eye-menu-computers-online");
    cx.run_until_parked();
    assert_eq!(*writes.borrow(), [Pick::ComputersOnlyOnline(true)]);
    as_the_file_says(cx, &workspace, &[], true);
    assert!(heading_drawn(cx, handle, 1) && heading_drawn(cx, handle, 2), "the computers that are connected are listed");
    assert!(!heading_drawn(cx, handle, 3), "the one that could not be reached is left out");
}

//! The section `Disconnected` at the foot of the list of the tabs (`computers_disconnected`, b4147): it is drawn while the file names a computer that the window does not hold, shut until it is pressed, each
//! computer in it has a `Connect` that asks the shell for it, the list counts it in how long it is, and it is gone with the last one. A window of GPUI's test platform with stand-in panes for this Mac's own tabs;
//! the other computers are what the shared `Machines` is told, by hand, as `sidebar_computers_tests.rs` tells them.

use super::*;
use crate::config::{Config, MachineConfig};
use crate::machines::Status;
use crate::rail::Look;
use crate::workspace::popover_kit::{click, spots};
use crate::workspace::sidebar::computers_tests::{add, told};
use crate::workspace::sidebar_hide_tests::settle;
use crate::workspace::tab_list_rows_tests::open;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

// A number that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const FRONT: PaneId = 9961;

fn entry(name: &str) -> MachineConfig {
    MachineConfig { name: name.to_string(), host: format!("me@{name}.example.org"), command: None, ssh_args: Vec::new(), watch: false }
}

/// The file is told as `apply_config` is when the shell has saved a pick: the three computers of the test, these of them disconnected.
fn file(cx: &mut TestAppContext, view: &Entity<Workspace>, disconnected: &[&str]) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let config = Config {
                machines: ["studio", "vault", "attic"].map(entry).to_vec(),
                computers_disconnected: disconnected.iter().map(|name| name.to_string()).collect(),
                ..ws.config.clone()
            };
            ws.apply_config(&config, cx);
        })
    });
    settle(cx);
}

/// How long the list is as the last frame left it: the second number of the line `list: scrolled X of Y` of the dump.
fn length(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> f32 {
    spots(cx, handle, "side-");
    let text = cx.update(|cx| view.read(cx).describe_sidebar(cx));
    let line = text.lines().find(|line| line.trim_start().starts_with("list: scrolled")).expect("the list says how far it is scrolled");
    line.rsplit(" of ").next().and_then(|number| number.trim().parse().ok()).expect("a number of points")
}

/// What the rows ask of the window, in order: the computers that were asked for.
fn listen(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (Rc<RefCell<Vec<String>>>, gpui_kit::Subscription) {
    let asked = Rc::new(RefCell::new(Vec::<String>::new()));
    let heard = asked.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::OpenMachine(name) = event {
                heard.borrow_mut().push(name.clone());
            }
        })
    });
    (asked, listening)
}

#[test]
fn the_section_names_the_computers_of_the_file_that_are_on_the_list_in_the_order_the_person_keeps_and_none_that_the_window_holds() {
    let config = Config { machines: ["studio", "vault", "attic"].map(entry).to_vec(), computers_disconnected: vec![" Attic".into(), "studio".into(), "nobody".into()], ..Config::default() };
    let none_held: Vec<String> = Vec::new();
    assert_eq!(Disconnected::of(&config, &none_held, false).names, ["studio", "attic"], "in the order of the file; a name that no computer has is no line");
    let ordered = Config { machine_order: vec!["attic".into(), "studio".into()], ..config.clone() };
    assert_eq!(Disconnected::of(&ordered, &none_held, false).names, ["attic", "studio"], "in the order that Settings, Computers keeps");
    assert_eq!(Disconnected::of(&config, &["studio".to_string()], false).names, ["attic"], "a computer that is held is the list's own, with its heading, whatever the file says for a moment");
    assert!(Disconnected::of(&Config::default(), &none_held, true).names.is_empty(), "nothing named, nothing said");
}

#[test]
fn a_computer_that_the_window_holds_under_other_blanks_or_capitals_is_still_the_windows_own_and_no_line_of_the_section() {
    // The order and the presence of the file's names are found by the blanks round a name and its capitals (`machine_order::place`); what the window holds is found the same way.
    let config = Config { machines: ["studio", "vault", "attic"].map(entry).to_vec(), computers_disconnected: vec!["studio".into(), "attic".into()], ..Config::default() };
    for held in [" studio", "Studio", "STUDIO  ", "\tstudio"] {
        assert_eq!(Disconnected::of(&config, &[held.to_string()], false).names, ["attic"], "{held:?} is the computer studio: the window holds it, and the section does not name it");
    }
    assert_eq!(Disconnected::of(&config, &["studio2".to_string()], false).names, ["studio", "attic"], "a computer that is only called nearly the same is another one");
}

#[test]
fn the_section_adds_nothing_when_empty_its_heading_when_shut_and_a_row_for_each_computer_when_open() {
    let section = |names: &[&str], open| Disconnected { names: names.iter().map(|name| name.to_string()).collect(), open };
    assert_eq!(section(&[], false).height(), 0.0);
    assert_eq!(section(&[], true).height(), 0.0, "an open section with nothing in it is not drawn");
    assert_eq!(section(&["a", "b"], false).height(), DISCONNECTED_GAP + DISCONNECTED_HEAD);
    assert_eq!(section(&["a", "b"], true).height(), DISCONNECTED_GAP + DISCONNECTED_HEAD + 2.0 * DISCONNECTED_ROW);
}

#[gpui_kit::test]
fn the_section_is_shut_with_its_heading_alone_until_it_is_pressed_and_then_has_a_row_and_a_connect_for_each_computer(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    // This Mac alone is open, and nothing is disconnected: nothing of the section is there.
    assert!(spots(cx, handle, "side-disconnected").is_empty());
    file(cx, &view, &["vault", "attic"]);
    let seen = spots(cx, handle, "side-disconnected");
    assert!(seen.contains_key("side-disconnected"), "{:?}", seen.keys());
    assert!(seen.keys().all(|name| name == "side-disconnected"), "shut: the heading and no row: {:?}", seen.keys());

    click(cx, handle, "side-disconnected", "side-disconnected");
    let seen = spots(cx, handle, "side-disconnected");
    for name in ["side-disconnected-0", "side-disconnected-1", "side-disconnected-connect-0", "side-disconnected-connect-1"] {
        assert!(seen.contains_key(name), "{name} is drawn once the section is open: {:?}", seen.keys());
    }
    let (heading, first, second) = (seen["side-disconnected"], seen["side-disconnected-0"], seen["side-disconnected-1"]);
    assert!(first[1] >= heading[1] + heading[3] && second[1] >= first[1] + first[3], "the rows are under the heading, in the order of the file: {seen:?}");

    // The same press shuts it again.
    click(cx, handle, "side-disconnected", "side-disconnected");
    assert!(spots(cx, handle, "side-disconnected").keys().all(|name| name == "side-disconnected"));
}

#[gpui_kit::test]
fn a_connect_asks_the_shell_for_its_own_computer_and_the_section_goes_with_the_last_one(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    file(cx, &view, &["vault", "attic"]);
    click(cx, handle, "side-disconnected", "side-disconnected");
    let (asked, _listening) = listen(cx, &view);
    click(cx, handle, "side-disconnected", "side-disconnected-connect-1");
    assert_eq!(*asked.borrow(), ["attic"], "the second row is the second computer: the shell takes its name off the list and connects it");
    // The file was saved without it: one row is left, and without the last the heading goes too.
    file(cx, &view, &["vault"]);
    assert!(spots(cx, handle, "side-disconnected-connect-").keys().eq(["side-disconnected-connect-0"]), "one row is left");
    file(cx, &view, &[]);
    assert!(spots(cx, handle, "side-disconnected").is_empty(), "nothing is disconnected, so nothing is said");
}

#[gpui_kit::test]
fn the_section_stands_under_the_rows_of_the_computers_that_are_held_and_the_length_of_the_list_counts_it(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    let resize = |cx: &mut TestAppContext, height: f32| {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(height)));
            window.bounds_changed(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    };
    // A short window and nine rows of a computer that is held make the list scroll, so that its length follows what it holds (as in `sidebar_computers_tests`).
    resize(cx, 300.0);
    let rows = (0..9).map(|tab| told("studio", tab, &format!("tab {tab}"), Look::Working, None)).collect::<Vec<_>>();
    add(cx, &view, "studio", Status::Ready, rows);
    let before = length(cx, handle, &view);
    assert!(before > 0.0, "the window is short enough for the list to scroll: {before}");
    file(cx, &view, &["vault", "attic"]);
    let shut = length(cx, handle, &view);
    assert!((shut - before - (DISCONNECTED_GAP + DISCONNECTED_HEAD)).abs() < 0.5, "the list was {before} long and is {shut} with the heading of the section");
    view.update(cx, |ws, cx| {
        ws.sidebar.disconnected_open = true;
        cx.notify();
    });
    let open_now = length(cx, handle, &view);
    assert!((open_now - shut - 2.0 * DISCONNECTED_ROW).abs() < 0.5, "an open section has a row for each computer: {shut} and {open_now}");
    // It stands under the rows of the computer that is held, at the foot: the window is tall again, so that all of the list is in sight.
    resize(cx, 1400.0);
    let seen = spots(cx, handle, "side-");
    let (row, heading) = (seen["side-far-tab-1-8"], seen["side-disconnected"]);
    assert!(heading[1] >= row[1] + row[3], "the section is after the last row: {heading:?} under {row:?}");
}

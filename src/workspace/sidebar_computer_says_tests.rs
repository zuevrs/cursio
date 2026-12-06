//! What the heading of a computer says of how it stands, and what a press on its sign or its words opens, in a window of GPUI's test platform (`b5232`), and the `New tab` that the quiet line of an
//! empty computer that is reached ends with (`b5213`), or the `Try again` that it ends with where the computer is down. Which words each state has, with no window, is the tests of
//! `sidebar_computer_says.rs`; the rows of the menu are `computer_menu_window_tests.rs`.
//! The computers are what the shared `Machines` is told, by hand, as `sidebar_computers_tests.rs` tells them.

use super::computers_tests::{add, told};
use super::says::Ink;
use super::*;
use crate::machines::{MachinesEvent, Status};
use crate::rail::Look;
use crate::workspace::popover_kit::{click, spots};
use crate::workspace::sidebar_hide_tests::settle;
use crate::workspace::tab_list_rows_tests::open;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

// A number that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const FRONT: PaneId = 9993;

fn dump(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| view.read(cx).describe_sidebar(cx))
}

fn say(cx: &mut TestAppContext, view: &Entity<Workspace>, name: &str, status: Status) {
    cx.update(|cx| {
        let machines = view.read(cx).machines.clone();
        machines.update(cx, |machines, cx| machines.set_status(name, status, cx));
    });
}

fn menu_layer(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<&'static str> {
    cx.update(|cx| view.read(cx).sidebar.menu.as_ref().map(|menu| menu.layer))
}

fn close_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.close_tab_menu(window, cx))).expect("the window is open");
    settle(cx);
}

/// Beside This Mac (0), in the order they were opened: `ready` (1) answers and has a tab, `wait` (2) is being reached, `gone` (3) could not be reached, `kept` (4) dropped and is picked up again and
/// `sign` (5) waits for a login.
fn five_computers(cx: &mut TestAppContext, view: &Entity<Workspace>) {
    add(cx, view, "ready", Status::Ready, vec![told("ready", 0, "api", Look::Working, None)]);
    add(cx, view, "wait", Status::Connecting, vec![]);
    add(cx, view, "gone", Status::Failed, vec![]);
    add(cx, view, "kept", Status::Reconnecting(2), vec![told("kept", 0, "web", Look::Waiting, None)]);
    add(cx, view, "sign", Status::Stuck("needs a login"), vec![]);
}

#[gpui_kit::test]
fn the_heading_of_a_computer_says_how_it_stands_in_words_on_its_own_line_and_one_that_is_well_says_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    five_computers(cx, &view);
    let seen = spots(cx, handle, "side-machine-");
    for ix in [0, 1] {
        assert!(!seen.contains_key(&format!("side-machine-words-{ix}")), "row {ix} is well (this Mac has no link to lose): no words: {:?}", seen.keys().collect::<Vec<_>>());
    }
    for ix in 2..=5 {
        let key = format!("side-machine-words-{ix}");
        let words = *seen.get(&key).unwrap_or_else(|| panic!("row {ix} says how it stands: {:?}", seen.keys().collect::<Vec<_>>()));
        let row = seen[&format!("side-machine-{ix}")];
        // On the line where the eye already is: inside the heading's own row, after its name.
        assert!(words[0] >= row[0] && words[0] + words[2] <= row[0] + row[2] + 0.5, "the words of row {ix} stand inside its row: {words:?} in {row:?}");
        assert!(words[1] >= row[1] - 0.5 && words[1] + words[3] <= row[1] + row[3] + 0.5, "the words of row {ix} stand on its height: {words:?} in {row:?}");
    }
    let text = dump(cx, &view);
    for line in ["    says Connecting [Dim]\n", "    says Offline [Danger, shows why]\n", "    says Reconnecting [Warn, shows why]\n", "    says Needs a login [Danger, shows why]\n"] {
        assert!(text.contains(line), "the dump says {line:?}:\n{text}");
    }
    assert_eq!(text.matches("    says ").count(), 4, "a computer that is well says nothing:\n{text}");
}

#[gpui_kit::test]
fn the_words_come_and_go_with_how_the_computer_stands(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    five_computers(cx, &view);
    let has_words = |cx: &mut TestAppContext, ix: usize| spots(cx, handle, "side-machine-").contains_key(&format!("side-machine-words-{ix}"));
    // It is reached: nothing to say. It drops, is picked up again, and no waiting mends it: words through all of it. It is back: nothing again.
    assert!(!has_words(cx, 1));
    say(cx, &view, "ready", Status::Reconnecting(1));
    assert!(has_words(cx, 1), "it dropped");
    assert!(dump(cx, &view).contains("    says Reconnecting [Warn, shows why]\n"));
    say(cx, &view, "ready", Status::Stuck("host key changed"));
    assert!(dump(cx, &view).contains("    says Host key changed [Danger, shows why]\n"), "{}", dump(cx, &view));
    say(cx, &view, "ready", Status::Ready);
    assert!(!has_words(cx, 1), "back: nothing to say");
    // The one being reached says so, and that is all it says until it is reached or fails.
    say(cx, &view, "wait", Status::Ready);
    assert!(!has_words(cx, 2));
}

#[gpui_kit::test]
fn a_press_on_the_sign_or_the_words_of_a_computer_in_trouble_opens_its_menu_and_is_no_press_on_the_heading(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    five_computers(cx, &view);
    let active = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).machines.read(cx).active);
    assert_eq!(active(cx), 0, "this Mac is in front");
    for name in ["side-machine-sign-3", "side-machine-words-3", "side-machine-words-4", "side-machine-words-5"] {
        click(cx, handle, "side-machine-", name);
        settle(cx);
        assert_eq!(menu_layer(cx, &view), Some("computer-menu"), "{name} opens the menu of its computer");
        close_menu(cx, handle, &view);
        assert_eq!(active(cx), 0, "{name} is no press on the heading, which would go to its computer");
    }
}

#[gpui_kit::test]
fn the_menu_of_a_computer_in_trouble_says_why_on_top_of_its_rows_and_one_that_is_well_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    five_computers(cx, &view);
    let machines = cx.update(|cx| view.read(cx).machines.clone());
    let heard = "connect to host gone port 22: Connection refused\n\nIs Remote Login switched on there?";
    cx.update(|cx| machines.update(cx, |machines, cx| machines.set_told("gone", Some(heard.to_string()), cx)));
    let why = |cx: &mut TestAppContext, ix: usize| cx.update(|cx| view.read(cx).computer_why(ix, cx));

    let gone = why(cx, 3).expect("a computer that could not be reached says why");
    assert_eq!((gone.title.as_str(), gone.ink), ("Refused", Ink::Danger));
    assert_eq!(gone.body, "Is Remote Login switched on there?", "the title says Refused, so the advice is the reason and ssh's own line is not said over again");
    let kept = why(cx, 4).expect("a link that is picked up again says so");
    assert_eq!((kept.title.as_str(), kept.ink), ("Reconnecting (try 2)", Ink::Warn));
    assert_eq!(why(cx, 1), None, "a computer that answers has nothing to explain");
    assert_eq!(why(cx, 2), None, "one that is only being reached has nothing to explain yet");
    assert_eq!(why(cx, 0), None, "this Mac has no link to lose");

    // The reason is drawn at the top of the menu, over its first row, and the words of the heading are what opens it.
    click(cx, handle, "side-machine-", "side-machine-words-3");
    settle(cx);
    let seen = spots(cx, handle, "computer-menu-");
    for name in ["computer-menu-why", "computer-menu-why-title", "computer-menu-why-body", "computer-menu-again"] {
        assert!(seen.contains_key(name), "{name} is drawn: {:?}", seen.keys().collect::<Vec<_>>());
    }
    let (block, first_row) = (seen["computer-menu-why"], seen["computer-menu-again"]);
    assert!(block[1] + block[3] <= first_row[1] + 0.5, "the reason stands above the rows: {block:?} over {first_row:?}");
    close_menu(cx, handle, &view);

    // A computer that is well has its rows and no reason.
    click(cx, handle, "side-machine-", "side-machine-sign-4");
    settle(cx);
    assert!(spots(cx, handle, "computer-menu-").contains_key("computer-menu-why"), "a link that dropped has one too");
    close_menu(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_computer_menu(1, gpui_kit::point(gpui_kit::px(40.0), gpui_kit::px(300.0)), window, cx))).expect("the window is open");
    settle(cx);
    assert!(!spots(cx, handle, "computer-menu-").contains_key("computer-menu-why"), "a computer that is well has no reason on its menu");
    close_menu(cx, handle, &view);
}

/// What the list asks of the shell for a start (`WorkspaceEvent::StartOnComputer`), as `computer | id | folder | words`.
fn listen_for_starts(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (Rc<RefCell<Vec<String>>>, gpui_kit::Subscription) {
    let asked: Rc<RefCell<Vec<String>>> = Rc::default();
    let seen = asked.clone();
    let sub = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::StartOnComputer { computer, id, folder, words } = event {
                seen.borrow_mut().push(format!("{computer} | {id} | {folder:?} | {words:?}"));
            }
        })
    });
    (asked, sub)
}

#[gpui_kit::test]
fn the_quiet_line_of_an_empty_computer_that_is_reached_ends_with_a_new_tab_that_asks_for_one_there_and_a_computer_that_is_down_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    add(cx, &view, "studio", Status::Ready, Vec::new());
    add(cx, &view, "lab", Status::Connecting, Vec::new());
    add(cx, &view, "attic", Status::Failed, Vec::new());
    let seen = spots(cx, handle, "side-machine-");
    assert!(seen.contains_key("side-machine-empty-new-1"), "the computer that is reached has the link: {:?}", seen.keys().collect::<Vec<_>>());
    assert!(!seen.contains_key("side-machine-empty-new-2") && !seen.contains_key("side-machine-empty-new-3"), "one that is not reached has none: {:?}", seen.keys().collect::<Vec<_>>());
    // The link stands on the quiet line, at its end, and the line is the height it was.
    let (line, link) = (seen["side-machine-empty-1"], seen["side-machine-empty-new-1"]);
    assert!(link[0] > line[0] && link[0] + link[2] <= line[0] + line[2] + 0.5 && link[1] >= line[1] - 0.5 && link[1] + link[3] <= line[1] + line[3] + 0.5, "{link:?} in {line:?}");

    let (starts, _heard) = listen_for_starts(cx, &view);
    click(cx, handle, "side-machine-", "side-machine-empty-new-1");
    assert_eq!(*starts.borrow(), [r#"studio | new-tab | None | """#], "a tab is asked of that computer, with no agent, no folder and no words (what its plus asks)");

    // It dropped: its link goes with the connection.
    say(cx, &view, "studio", Status::Reconnecting(1));
    assert!(!spots(cx, handle, "side-machine-").contains_key("side-machine-empty-new-1"));
}

/// What the list asks of the shared `Machines` for a new try of a link, as the number of the computer.
fn listen_for_retries(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (Rc<RefCell<Vec<usize>>>, gpui_kit::Subscription) {
    let asked: Rc<RefCell<Vec<usize>>> = Rc::default();
    let seen = asked.clone();
    let machines = cx.update(|cx| view.read(cx).machines.clone());
    let sub = cx.update(|cx| {
        cx.subscribe(&machines, move |_, event: &MachinesEvent, _| {
            if let MachinesEvent::Reconnect(ix) = event {
                seen.borrow_mut().push(*ix);
            }
        })
    });
    (asked, sub)
}

#[gpui_kit::test]
fn the_quiet_line_of_an_empty_computer_that_is_down_ends_with_the_try_again_of_its_menu_and_one_that_is_well_or_being_reached_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    add(cx, &view, "studio", Status::Ready, Vec::new());
    add(cx, &view, "lab", Status::Connecting, Vec::new());
    add(cx, &view, "attic", Status::Failed, Vec::new());
    add(cx, &view, "porch", Status::Stuck("needs a login"), Vec::new());
    add(cx, &view, "shed", Status::Reconnecting(2), Vec::new());
    let seen = spots(cx, handle, "side-machine-");
    let names: Vec<&String> = seen.keys().collect();
    for ix in [3, 4, 5] {
        assert!(seen.contains_key(&format!("side-machine-empty-again-{ix}")), "computer {ix} is down or waits for a person: its quiet line has the new try: {names:?}");
        assert!(!seen.contains_key(&format!("side-machine-empty-new-{ix}")), "and not a new tab, which a computer that is down cannot take: {names:?}");
    }
    for ix in [1, 2] {
        assert!(!seen.contains_key(&format!("side-machine-empty-again-{ix}")), "computer {ix} is well or is being reached (the try is on): no new try: {names:?}");
    }
    // The link stands on the quiet line, at its end, as the `New tab` does.
    let (line, link) = (seen["side-machine-empty-3"], seen["side-machine-empty-again-3"]);
    assert!(link[0] > line[0] && link[0] + link[2] <= line[0] + line[2] + 0.5 && link[1] >= line[1] - 0.5 && link[1] + link[3] <= line[1] + line[3] + 0.5, "{link:?} in {line:?}");

    // A press asks for the new try that the first row of the menu asks for, of that computer and no other, and opens no menu and goes to no computer.
    let (retries, _heard) = listen_for_retries(cx, &view);
    for ix in [3, 4, 5] {
        click(cx, handle, "side-machine-", &format!("side-machine-empty-again-{ix}"));
    }
    assert_eq!(*retries.borrow(), [3, 4, 5]);
    assert_eq!(menu_layer(cx, &view), None, "a press on the line is no press on a menu");
    assert_eq!(cx.update(|cx| view.read(cx).machines.read(cx).active), 0, "and none on a heading, which would go to that computer");
}

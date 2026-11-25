//! The fold of a Computer's heading in the list of tabs is kept for the next run, as the folds of the Sessions groups are (b4162; Rex Beta keeps the fold of a host): written with the rest of the
//! layout by the one writer of the layout file, by the name of the computer; read back by the window of this Mac that opens next, which folds the heading again; and a computer that is not there any
//! more leaves no row. Window tests of GPUI's test platform: the computers are opened by hand beside this Mac as `sidebar_computers_tests.rs` does it, a press on a heading goes through the real
//! input path, and the next run is a second window that restores the layout as the file has it (the text of it, which is all the file is).

use super::list_sort_tests::saved_tab;
use super::popover_kit::{click, window};
use super::sidebar::computers_tests::{add, told};
use super::tab_list_rows_tests::open;
use super::*;
use crate::machines::{Known, Machines, Status};
use crate::rail::Look;
use gpui_kit::TestAppContext;
use serde_json::{Value, json};

// A number that no other test gives a pane: what the window knows of a pane is kept for each number for the whole run.
const PANE: PaneId = 9926;

fn machines_of(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Entity<Machines> {
    cx.update(|cx| view.read(cx).machines.clone())
}

/// What the layout would say of the heading folds if it were written now: the key as the writer has it, null where it says nothing.
fn written(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Value {
    let layout = cx.update(|cx| serde_json::to_value(view.read(cx).state(cx)).expect("a layout is JSON"));
    layout.get("computers_folded").cloned().unwrap_or_default()
}

/// The layout of a file that names `folded`, as the next run reads it: a new server, and one tab to come back to.
fn kept(folded: &[&str]) -> State {
    let mut layout = serde_json::to_value(State { server_id: 999_999, active: 0, tabs: vec![saved_tab(1)], ..State::default() }).expect("a layout is JSON");
    layout["computers_folded"] = json!(folded);
    serde_json::from_value(layout).expect("the layout reads")
}

/// The window of the next run: this Mac's, restored from `state`, with `config` naming the computers `known` and none of them open yet, as the shell has it while its window restores.
fn next_run(cx: &mut TestAppContext, state: State, known: &[&str]) -> (crate::probe::WindowGuard, Entity<Workspace>) {
    let known: Vec<Known> = known.iter().map(|name| Known { name: name.to_string().into(), host: format!("{name}.example.org").into() }).collect();
    let (guard, _handle, view) = window(cx, move |window, cx| {
        let mut ws = super::door_tests::quiet_workspace(window, cx);
        ws.machines.update(cx, |machines, cx| machines.set_known(known, cx));
        ws.found.clear();
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        ws
    });
    (guard, view)
}

#[gpui_kit::test]
fn a_heading_that_was_folded_is_written_with_the_layout_and_folded_again_by_the_window_of_the_next_run(cx: &mut TestAppContext) {
    let (guard, handle, view, clock) = open(cx, &[(PANE, "mine")], false);
    add(cx, &view, "studio", Status::Ready, vec![told("studio", 0, "api", Look::Idle, None), told("studio", 1, "web", Look::Idle, None)]);
    assert_eq!(written(cx, &view), Value::Null, "nothing is folded, so the layout says nothing: a file of before reads the same");
    view.update(cx, |ws, _| ws.persist = true);
    // A press on the heading of the computer in front folds it (`here` is what the test's Machines call this Mac).
    click(cx, handle, "side-machine-", "side-machine-0");
    assert!(machines_of(cx, &view).read_with(cx, |machines, _| machines.is_folded("here")), "the press folded the heading");
    assert_eq!(written(cx, &view), json!(["here"]), "the layout names the computer whose heading is folded, by its name");
    assert!(view.read_with(cx, |ws, _| ws.save_task.is_some()), "and the press asks for the layout to be written, whichever window was in front when it came");
    // News that is no fold asks for nothing: the status of a computer comes and goes all day.
    view.update(cx, |ws, _| ws.save_task = None);
    machines_of(cx, &view).update(cx, |machines, cx| machines.set_status("studio", Status::Failed, cx));
    assert!(view.read_with(cx, |ws, _| ws.save_task.is_none()), "a status that changed writes no layout");
    let layout = cx.update(|cx| serde_json::to_string(&view.read(cx).state(cx))).expect("a layout is JSON");
    view.update(cx, |ws, _| {
        ws.save_task = None;
        ws.persist = false;
    });
    drop((guard, clock));

    // The next run reads the file's text, and the heading is folded before a computer is opened.
    let state: State = serde_json::from_str(&layout).expect("the layout reads");
    let (_guard, again) = next_run(cx, State { server_id: 999_999, active: 0, tabs: vec![saved_tab(1)], ..state }, &["studio"]);
    assert!(machines_of(cx, &again).read_with(cx, |machines, _| machines.is_folded("here")), "the heading that was folded is folded again");
    assert!(machines_of(cx, &again).read_with(cx, |machines, _| !machines.is_folded("studio")), "and no other");
}

#[gpui_kit::test]
fn a_computer_that_is_gone_leaves_no_row_in_what_is_read_and_none_in_what_is_written(cx: &mut TestAppContext) {
    // The file names three computers; the config names two of them (and one more that was never folded): `gone` was taken out of it.
    let (_guard, view) = next_run(cx, kept(&["studio", "gone", "devbox"]), &["studio", "devbox", "attic"]);
    let machines = machines_of(cx, &view);
    assert!(machines.read_with(cx, |machines, _| machines.is_folded("studio") && machines.is_folded("devbox")), "the headings of the computers that the config names are folded again, though none is open yet");
    assert!(machines.read_with(cx, |machines, _| !machines.is_folded("attic")), "a computer that was not folded is not");
    assert!(machines.read_with(cx, |machines, _| !machines.is_folded("gone")), "a name that no computer has any more is let go");
    assert_eq!(written(cx, &view), json!(["studio", "devbox"]), "so the next write has no row for it, and the others are in the order they were folded");
    // The computers are opened a moment later, as the shell does it; one that is closed takes its fold with it.
    add(cx, &view, "studio", Status::Ready, Vec::new());
    add(cx, &view, "devbox", Status::Ready, Vec::new());
    assert_eq!(written(cx, &view), json!(["studio", "devbox"]), "a computer coming up changes nothing in the folds");
    machines.update(cx, |machines, cx| machines.remove(2, cx));
    assert_eq!(written(cx, &view), json!(["studio"]), "a computer that was closed leaves no row");
}

#[gpui_kit::test]
fn a_heading_that_is_opened_again_is_named_by_no_row_and_the_press_asks_for_the_layout_to_be_written(cx: &mut TestAppContext) {
    // The pane has a number of its own, as what the window knows of a pane is kept for the whole run.
    let (_guard, handle, view, _clock) = open(cx, &[(PANE + 1, "mine")], false);
    add(cx, &view, "studio", Status::Ready, vec![told("studio", 0, "api", Look::Idle, None)]);
    view.update(cx, |ws, _| ws.persist = true);
    click(cx, handle, "side-machine-", "side-machine-0");
    assert_eq!(written(cx, &view), json!(["here"]), "a heading that is folded is named");
    view.update(cx, |ws, _| ws.save_task = None);
    // The press that opens it again is as much news for the layout as the press that folded it: the file that named the computer must not be the one that the next run folds it by.
    click(cx, handle, "side-machine-", "side-machine-0");
    assert!(machines_of(cx, &view).read_with(cx, |machines, _| !machines.is_folded("here")), "the second press opened the heading");
    assert_eq!(written(cx, &view), Value::Null, "an open heading is named by no row, and the layout says nothing of folds");
    assert!(view.read_with(cx, |ws, _| ws.save_task.is_some()), "and the press asks for the layout to be written");
    view.update(cx, |ws, _| {
        ws.save_task = None;
        ws.persist = false;
    });
}

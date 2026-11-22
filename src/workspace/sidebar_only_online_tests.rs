//! The switch `Only online` of the Computers page (`computers_only_online`, his A1046c) in the list of the tabs: ON, a computer that is not connected has no heading and no rows, except the computer in front and a
//! computer whose window has rows in this one, and one quiet line after the last computer says how many were left out; OFF, which is what a file that says nothing gives, the list is what it was. A window of
//! GPUI's test platform with stand-in panes for this Mac's own tabs; the other computers are what the shared `Machines` is told, by hand, as `sidebar_computers_tests.rs` tells them. The words of the quiet line are
//! pinned by the unit test of `left_out_words`, because the dump of the list has no line for them.

use super::*;
use crate::config::Config;
use crate::config_edit::Pick;
use crate::machines::Status;
use crate::palette::{Choice, Command};
use crate::rail::Look;
use crate::workspace::popover_kit::spots;
use crate::workspace::sidebar::computers_tests::{add, told};
use crate::workspace::sidebar_hide_tests::{listen, run, settle};
use crate::workspace::tab_list_rows_tests::open;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;

// A number that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const FRONT: PaneId = 9990;

/// Beside This Mac: `studio` is connected and has a tab, `lab` is still being reached, `gone` could not be reached, and `kept` dropped but its window still tells a tab. In the order they were opened
/// they are the computers 1 to 4 of the list.
fn four_computers(cx: &mut TestAppContext, view: &Entity<Workspace>) {
    add(cx, view, "studio", Status::Ready, vec![told("studio", 0, "api", Look::Working, None)]);
    add(cx, view, "lab", Status::Connecting, vec![]);
    add(cx, view, "gone", Status::Failed, vec![]);
    add(cx, view, "kept", Status::Reconnecting(2), vec![told("kept", 0, "web", Look::Waiting, None)]);
}

/// The switch is told as `apply_config` is when the shell has saved the pick.
fn switch(cx: &mut TestAppContext, view: &Entity<Workspace>, on: bool) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let config = Config { computers_only_online: on, ..ws.config.clone() };
            ws.apply_config(&config, cx);
        })
    });
    settle(cx);
}

fn say(cx: &mut TestAppContext, view: &Entity<Workspace>, name: &str, status: Status) {
    cx.update(|cx| {
        let machines = view.read(cx).machines.clone();
        machines.update(cx, |machines, cx| machines.set_status(name, status, cx));
    });
}

/// Whether anything of the computer at `ix` is drawn: its heading, its sign, its dot or its quiet line (every one of them ends in the number).
fn drawn(seen: &BTreeMap<String, [f32; 4]>, ix: usize) -> bool {
    seen.keys().any(|name| name.starts_with("side-machine-") && name.ends_with(&format!("-{ix}")))
}

fn dump(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| view.read(cx).describe_sidebar(cx))
}

/// How long the list is as the last frame left it: the second number of the line `list: scrolled X of Y` of the dump.
fn length(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> f32 {
    spots(cx, handle, "side-");
    let text = dump(cx, view);
    let line = text.lines().find(|line| line.trim_start().starts_with("list: scrolled")).expect("the list says how far it is scrolled");
    line.rsplit(" of ").next().and_then(|number| number.trim().parse().ok()).expect("a number of points")
}

#[test]
fn a_computer_is_left_out_only_while_the_switch_is_on_and_it_is_not_connected_nor_in_front_and_has_no_rows() {
    let states = [Status::Ready, Status::Connecting, Status::Failed, Status::Reconnecting(1), Status::Stuck("host key changed")];
    for status in states {
        for (in_front, has_rows) in [(false, false), (true, false), (false, true), (true, true)] {
            assert!(!is_left_out(false, status, in_front, has_rows), "{status:?}: with the switch off nothing is left out");
            let expected = !matches!(status, Status::Ready) && !in_front && !has_rows;
            assert_eq!(is_left_out(true, status, in_front, has_rows), expected, "{status:?}, in front {in_front}, with rows {has_rows}");
        }
    }
}

#[test]
fn the_quiet_line_says_how_many_were_left_out_and_names_none() {
    assert_eq!(left_out_words(1), "1 computer hidden");
    assert_eq!(left_out_words(2), "2 computers hidden");
    assert_eq!(left_out_words(11), "11 computers hidden");
}

#[gpui_kit::test]
fn with_the_switch_off_every_computer_is_listed_and_with_it_on_the_ones_not_connected_and_with_no_tab_are_not(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    four_computers(cx, &view);
    // Off, which is what a file that says nothing gives: every computer has its heading, the two with nothing to list say so, and no line says that any is left out.
    let seen = spots(cx, handle, "side-");
    for ix in 0..5 {
        assert!(drawn(&seen, ix), "computer {ix} is listed while the switch is off: {:?}", seen.keys());
    }
    assert!(seen.contains_key("side-machine-empty-2") && seen.contains_key("side-machine-empty-3"), "the two with nothing to list say so: {:?}", seen.keys());
    assert!(!seen.contains_key("side-computers-hidden"), "nothing is left out, so nothing says so");
    assert!(!dump(cx, &view).contains("left out"), "{}", dump(cx, &view));

    // On: This Mac, the connected one and the one that dropped but keeps its tab stay; the one being reached and the one that could not be reached are not drawn at all.
    switch(cx, &view, true);
    let seen = spots(cx, handle, "side-");
    for ix in [0, 1, 4] {
        assert!(drawn(&seen, ix), "computer {ix} stays: {:?}", seen.keys());
    }
    for ix in [2, 3] {
        assert!(!drawn(&seen, ix), "computer {ix} is left out, with its quiet line: {:?}", seen.keys());
    }
    assert!(seen.contains_key("side-far-tab-1-0") && seen.contains_key("side-far-tab-4-0"), "the rows of the two that stay are where they were: {:?}", seen.keys());
    let text = dump(cx, &view);
    assert!(text.contains("  machine lab\n    left out\n") && text.contains("  machine gone\n    left out\n"), "the dump says of the two that are left out that they are:\n{text}");
    assert_eq!(text.matches("    left out\n").count(), 2, "and of no other:\n{text}");
    assert!(text.contains("  machine kept [veiled]\n"), "a computer that dropped keeps its rows, veiled:\n{text}");

    // The one quiet line stands under the last of the computers, in the list, as high as the other quiet lines.
    let (note, last) = (seen["side-computers-hidden"], seen["side-far-tab-4-0"]);
    assert_eq!(note[3], QUIET, "{note:?}");
    assert!(note[1] >= last[1] + last[3], "it stands under the rows of the last computer: {note:?} under {last:?}");

    // Off again: the list is what it was.
    switch(cx, &view, false);
    let seen = spots(cx, handle, "side-");
    for ix in 0..5 {
        assert!(drawn(&seen, ix), "computer {ix} is back: {:?}", seen.keys());
    }
    assert!(!seen.contains_key("side-computers-hidden"), "the line is gone with the switch");
}

#[gpui_kit::test]
fn a_computer_that_comes_up_is_listed_at_once_and_the_line_is_gone_with_the_last_one_that_was_left_out(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    four_computers(cx, &view);
    switch(cx, &view, true);
    assert!(!drawn(&spots(cx, handle, "side-"), 2));
    say(cx, &view, "lab", Status::Ready);
    let seen = spots(cx, handle, "side-");
    assert!(drawn(&seen, 2), "lab is connected now: {:?}", seen.keys());
    assert!(!drawn(&seen, 3) && seen.contains_key("side-computers-hidden"), "gone is still left out, and the line still says so: {:?}", seen.keys());
    say(cx, &view, "gone", Status::Ready);
    let seen = spots(cx, handle, "side-");
    assert!(drawn(&seen, 3), "{:?}", seen.keys());
    assert!(!seen.contains_key("side-computers-hidden"), "no computer is left out, so the line is not drawn: {:?}", seen.keys());
    // And the other way: a computer that drops with no tab of its window listed is left out from then on.
    say(cx, &view, "studio", Status::Failed);
    cx.update(|cx| {
        let machines = view.read(cx).machines.clone();
        machines.update(cx, |machines, cx| machines.set_tabs("studio", Vec::new(), cx));
    });
    let seen = spots(cx, handle, "side-");
    assert!(!drawn(&seen, 1) && seen.contains_key("side-computers-hidden"), "studio dropped and has no tab left: {:?}", seen.keys());
}

#[gpui_kit::test]
fn the_computer_in_front_stays_listed_whatever_its_link_says(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    four_computers(cx, &view);
    cx.update(|cx| {
        let machines = view.read(cx).machines.clone();
        machines.update(cx, |machines, cx| machines.set_active(2, cx));
    });
    switch(cx, &view, true);
    let seen = spots(cx, handle, "side-");
    assert!(drawn(&seen, 2), "lab is still being reached, and it is the computer in front: {:?}", seen.keys());
    assert!(!drawn(&seen, 3), "gone is not in front and is left out: {:?}", seen.keys());
    assert!(seen.contains_key("side-computers-hidden"), "{:?}", seen.keys());
    assert!(dump(cx, &view).contains("  machine lab (front)\n"), "{}", dump(cx, &view));
}

#[gpui_kit::test]
fn the_length_of_the_list_counts_what_is_left_out_and_the_line_that_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    // Mended to the NEW fact: the length is what the list can scroll by, and in the 700 points that `open` gives a window the whole list fits, so it can scroll by only the room under it (`LIST_END`) whatever it holds
    // and the two lengths were both 20. A short window makes the list scroll, as in `sidebar_computers_tests`, and then the length follows what the list holds.
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(300.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    four_computers(cx, &view);
    let before = length(cx, handle, &view);
    switch(cx, &view, true);
    let after = length(cx, handle, &view);
    // Each of the two that are left out loses its heading (a computer after the first has 14 points more over it) and its quiet line; the list gains the one line that says how many.
    let expected = QUIET - 2.0 * (MACHINE + 14.0 + QUIET);
    assert!((after - before - expected).abs() < 0.5, "the list was {before} long and is {after}; it should change by {expected}");
    switch(cx, &view, false);
    assert!((length(cx, handle, &view) - before).abs() < 0.5, "switched off, the list is as long as it was");
}

#[gpui_kit::test]
fn with_this_mac_alone_the_switch_changes_nothing_and_no_line_is_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    switch(cx, &view, true);
    let seen = spots(cx, handle, "side-");
    assert!(seen.keys().all(|name| !name.starts_with("side-machine-") && name != "side-computers-hidden"), "one computer has no heading and nothing is left out: {:?}", seen.keys());
}

#[gpui_kit::test]
fn the_palette_command_flips_the_switch_and_says_the_state_it_goes_to(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    let picks = listen(cx, &view);
    let title = |cx: &mut TestAppContext| {
        cx.update(|cx| view.read(cx).palette_entries(cx).into_iter().find(|entry| entry.choice == Choice::Command(Command::ToggleOnlyOnline)).map(|entry| entry.title))
    };
    assert_eq!(title(cx).as_deref(), Some("Show only online computers"), "the command is in the palette while the switch is off, with the words of what a press does");
    run(cx, handle, &view, Command::ToggleOnlyOnline);
    assert_eq!(*picks.borrow(), [Pick::ComputersOnlyOnline(true)], "a press asks the shell to save the switch on, as the switch of Settings does");
    switch(cx, &view, true);
    assert_eq!(title(cx).as_deref(), Some("Show every computer"), "the title says the other state while the switch is on");
    run(cx, handle, &view, Command::ToggleOnlyOnline);
    assert_eq!(*picks.borrow(), [Pick::ComputersOnlyOnline(true), Pick::ComputersOnlyOnline(false)]);
}

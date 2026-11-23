//! The picture at the heading of a computer in the list of the tabs (his A1065, b3510) and the computers that the person chose to leave out of it (`computers_hidden`, b3512). A window of GPUI's test platform with stand-in panes for
//! this Mac's own tabs; the other computers are what the shared `Machines` is told, by hand, as `sidebar_computers_tests.rs` tells them. The drawing of the heading and the line that the dump says about it take the picture from
//! the same place (`heading_picture`), so what the dump says is what is drawn.

use super::*;
use crate::config::Config;
use crate::machines::Status;
use crate::rail::Look;
use crate::workspace::popover_kit::spots;
use crate::workspace::sidebar::computers_tests::{add, told};
use crate::workspace::sidebar_hide_tests::settle;
use crate::workspace::tab_list_rows_tests::open;
use std::collections::BTreeMap;
use gpui_kit::TestAppContext;

// A number that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const FRONT: PaneId = 9992;

/// The window is told what the file says now, as `apply_config` is when the shell has saved a pick.
fn apply(cx: &mut TestAppContext, view: &Entity<Workspace>, change: impl FnOnce(&mut Config)) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let mut config = ws.config.clone();
            change(&mut config);
            ws.apply_config(&config, cx);
        })
    });
    settle(cx);
}

fn dump(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| view.read(cx).describe_sidebar(cx))
}

#[gpui_kit::test]
fn a_computer_that_was_given_a_picture_has_it_at_its_heading_and_one_that_was_given_none_has_what_it_had(cx: &mut TestAppContext) {
    let (_guard, _handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    add(cx, &view, "studio", Status::Ready, vec![told("studio", 0, "api", Look::Working, None)]);
    add(cx, &view, "lab", Status::Ready, vec![told("lab", 0, "web", Look::Waiting, None)]);
    assert!(!dump(cx, &view).contains("    picture "), "no computer was given one, and the dump says nothing of it");

    apply(cx, &view, |config| config.computer_icons = vec!["studio=bot".to_string()]);
    let text = dump(cx, &view);
    assert!(text.contains(&format!("  machine studio\n    picture {}\n", crate::assets::BOT)), "{text}");
    assert_eq!(text.matches("    picture ").count(), 1, "and no other computer has one: {text}");

    apply(cx, &view, |config| config.computer_icons = vec!["studio=zap".to_string(), "lab=laptop".to_string()]);
    let text = dump(cx, &view);
    assert!(text.contains(&format!("  machine studio\n    picture {}\n", crate::assets::ZAP)), "the picture follows the file: {text}");
    assert!(text.contains(&format!("  machine lab\n    picture {}\n", crate::assets::LAPTOP)), "{text}");

    apply(cx, &view, |config| config.computer_icons.clear());
    assert!(!dump(cx, &view).contains("    picture "), "with the list empty every computer has what it had");
}

#[gpui_kit::test]
fn the_picture_of_a_heading_is_the_one_chosen_else_the_server_for_a_computer_over_ssh_and_the_laptop_for_this_mac(cx: &mut TestAppContext) {
    let (_guard, _handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    let picture = |cx: &mut TestAppContext, name: &str, remote: bool| cx.update(|cx| view.read(cx).heading_picture(name, remote));
    assert_eq!((picture(cx, "studio", true), picture(cx, "This Mac", false)), (crate::assets::SERVER, crate::assets::LAPTOP));
    apply(cx, &view, |config| config.computer_icons = vec!["studio=globe".to_string(), "This Mac=bot".to_string()]);
    assert_eq!(picture(cx, "studio", true), crate::assets::GLOBE);
    assert_eq!(picture(cx, "lab", true), crate::assets::SERVER, "a computer that the list does not name has the server");
    assert_eq!(picture(cx, "This Mac", false), crate::assets::LAPTOP, "this Mac is not one of the computers that a person gives a picture, whatever the list says");
}

/// Whether anything of the computer at `ix` is drawn: its heading, its sign, its dot or its quiet line (every one of them ends in the number).
fn drawn(seen: &BTreeMap<String, [f32; 4]>, ix: usize) -> bool {
    seen.keys().any(|name| name.starts_with("side-machine-") && name.ends_with(&format!("-{ix}")))
}

#[test]
fn a_computer_the_person_chose_to_hide_is_left_out_unless_it_is_in_front_or_has_rows() {
    for (in_front, has_rows) in [(false, false), (true, false), (false, true), (true, true)] {
        assert!(!is_chosen_out(false, in_front, has_rows), "a computer that was not chosen is never left out by the choice");
        assert_eq!(is_chosen_out(true, in_front, has_rows), !in_front && !has_rows, "in front {in_front}, with rows {has_rows}");
    }
}

#[gpui_kit::test]
fn a_computer_that_was_hidden_has_no_heading_and_the_quiet_line_counts_it_while_one_with_a_tab_stays(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    add(cx, &view, "studio", Status::Ready, vec![told("studio", 0, "api", Look::Working, None)]);
    add(cx, &view, "lab", Status::Ready, vec![]);
    add(cx, &view, "kept", Status::Ready, vec![told("kept", 0, "web", Look::Waiting, None)]);
    let seen = spots(cx, handle, "side-");
    for ix in 0..4 {
        assert!(drawn(&seen, ix), "computer {ix} is listed while none is hidden: {:?}", seen.keys());
    }
    assert!(!seen.contains_key("side-computers-hidden"), "nothing is left out, so nothing says so");

    // `lab` has nothing to list and `kept` has a tab: the choice leaves out the first and not the second.
    apply(cx, &view, |config| config.computers_hidden = vec!["lab".to_string(), "kept".to_string()]);
    let seen = spots(cx, handle, "side-");
    for ix in [0, 1, 3] {
        assert!(drawn(&seen, ix), "computer {ix} stays: {:?}", seen.keys());
    }
    assert!(!drawn(&seen, 2), "the computer that was hidden and has nothing open is not drawn at all: {:?}", seen.keys());
    assert!(seen.contains_key("side-computers-hidden"), "one quiet line says that one was left out: {:?}", seen.keys());
    let text = dump(cx, &view);
    assert!(text.contains("  machine lab\n    left out\n"), "the dump says that it is left out:\n{text}");
    assert_eq!(text.matches("    left out\n").count(), 1, "and of no other:\n{text}");

    apply(cx, &view, |config| config.computers_hidden.clear());
    let seen = spots(cx, handle, "side-");
    for ix in 0..4 {
        assert!(drawn(&seen, ix), "computer {ix} is listed again: {:?}", seen.keys());
    }
    assert!(!seen.contains_key("side-computers-hidden"), "and nothing says that one is left out");
}

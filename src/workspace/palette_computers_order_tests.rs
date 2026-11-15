//! The computers in the palette stand in the order that Settings, Computers keeps (`machine_order`), the ones that are open and the ones that are not in
//! one list, and this Mac, when it is not the one in front, before them. The window is GPUI's test platform; the pane is a stand-in.
use super::door_tests::quiet_workspace;
use super::popover_kit::window;
use super::*;
use crate::machines::{Chip, Known, Status};
use crate::palette::Choice;
use gpui_kit::TestAppContext;

/// The names of the computers that the palette offers, in the order it offers them.
fn offered(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<String> {
    cx.update(|cx| workspace.read(cx).palette_entries(cx))
        .into_iter()
        .filter_map(|entry| if let Choice::Machine(name) = entry.choice { Some(name) } else { None })
        .collect()
}

/// What a window is given: the person's own order, which may name none, and the chip that is in front. The config knows three computers in the order of
/// the file, `alpha`, `beta` and `gamma`, and `gamma` is open (the chip after this Mac's).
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

#[gpui_kit::test]
fn the_palette_lists_the_computers_as_it_always_did_when_no_order_is_left(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, given(&[], 0));
    // The one that is open comes first, then the ones that are not.
    assert_eq!(offered(cx, &workspace), ["gamma", "alpha", "beta"]);
}

#[gpui_kit::test]
fn the_palette_lists_the_computers_in_the_order_the_person_left_the_open_one_among_the_others(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, given(&["beta", "gamma", "alpha"], 0));
    assert_eq!(offered(cx, &workspace), ["beta", "gamma", "alpha"]);
}

#[gpui_kit::test]
fn a_computer_that_the_order_does_not_name_stands_after_the_ones_it_names_in_the_order_it_had(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, given(&["alpha"], 0));
    assert_eq!(offered(cx, &workspace), ["alpha", "gamma", "beta"]);
}

#[gpui_kit::test]
fn this_mac_stays_before_the_computers_when_another_one_is_in_front(cx: &mut TestAppContext) {
    // `gamma` is in front, so it is not offered, and this Mac (the first chip) is: before the others, whatever order the person left.
    let (_guard, _handle, workspace) = window(cx, given(&["beta", "alpha"], 1));
    let names = offered(cx, &workspace);
    assert_eq!(names.len(), 3, "{names:?}");
    assert!(!["alpha", "beta", "gamma"].contains(&names[0].as_str()), "this Mac is first: {names:?}");
    assert_eq!(names[1..], ["beta", "alpha"]);
}

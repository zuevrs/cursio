//! What the list of tabs calls this Mac (`this_mac_name`, `build132_rex_small_parity` t2, b649): the heading of this Mac over its tabs, when there is a
//! computer beside it, is what the person named it, and `This Mac` while they did not; the computers that were added keep their names; and with ONE
//! computer there is no heading, named or not. A window of GPUI's test platform holds a stand-in computer (a chip with a host and no ssh behind it).

use super::*;
use crate::machines::{Chip, Status};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{spots, window};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with the tabs down the side and this Mac named `named` ("" for not named); with `computers` the computers beside it, each a stand-in.
fn open(cx: &mut TestAppContext, named: &str, computers: &[&str]) -> Opened {
    let named = named.to_string();
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = crate::config::TabsLayout::Vertical;
        ws.config.this_mac_name = named.clone();
        tab_of(&mut ws, &[1], "shell", window, cx);
        ws.active = 0;
        ws
    });
    cx.update(|cx| {
        let machines = workspace.read(cx).machines.clone();
        machines.update(cx, |machines, cx| {
            for name in computers {
                machines.push(Chip { name: name.to_string().into(), host: Some(format!("{name}.example.org").into()), status: Status::Ready, attention: 0 }, cx);
            }
        });
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1320.0), gpui_kit::px(836.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .unwrap();
    (guard, handle, workspace)
}

/// The lines `machine NAME` of what the list says of itself, in the order of the rows.
fn machines(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<String> {
    let told = cx.update(|cx| workspace.read(cx).describe_sidebar(cx));
    told.lines().filter_map(|line| line.trim().strip_prefix("machine ")).map(str::to_string).collect()
}

#[gpui_kit::test]
fn this_mac_is_called_this_mac_until_it_is_named(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = open(cx, "", &["devbox"]);
    assert_eq!(machines(cx, &workspace), ["This Mac (front)", "devbox"]);
}

#[gpui_kit::test]
fn the_heading_of_this_mac_is_its_name_and_the_computer_beside_it_keeps_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, "  Studio  ", &["devbox"]);
    assert_eq!(machines(cx, &workspace), ["Studio (front)", "devbox"], "the name is trimmed, and only this Mac's heading is changed");
    let seen = spots(cx, handle, "side-machine-");
    assert!(seen.contains_key("side-machine-0") && seen.contains_key("side-machine-1"), "both headings are drawn: {:?}", seen.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_blank_name_or_one_of_line_breaks_is_this_mac(cx: &mut TestAppContext) {
    for named in ["   ", "\n\n", ""] {
        let (_guard, _handle, workspace) = open(cx, named, &["devbox"]);
        assert_eq!(machines(cx, &workspace)[0], "This Mac (front)", "{named:?}");
    }
}

#[gpui_kit::test]
fn a_long_name_is_cut_by_whole_clusters_in_the_heading(cx: &mut TestAppContext) {
    let name = format!("{}{}", "m".repeat(crate::sidebar::THIS_MAC_NAME_MOST), "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}");
    let (_guard, _handle, workspace) = open(cx, &name, &["devbox"]);
    assert_eq!(machines(cx, &workspace)[0], format!("{} (front)", "m".repeat(crate::sidebar::THIS_MAC_NAME_MOST)));
}

#[gpui_kit::test]
fn with_one_computer_there_is_no_heading_named_or_not(cx: &mut TestAppContext) {
    for named in ["", "Studio"] {
        let (_guard, handle, _workspace) = open(cx, named, &[]);
        let seen = spots(cx, handle, "side-machine-");
        assert!(seen.is_empty(), "{named:?}: one computer has no heading, as it never had: {:?}", seen.keys().collect::<Vec<_>>());
    }
}

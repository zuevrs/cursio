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

/// b963: the name that the settings give this Mac reaches a Thread that is already open (`apply_config` tells each one, b902), and not only the Threads that are made
/// after it: the place that the room row of an empty Thread names (`chat-new-where`) wears it, and goes back to `This Mac` when the name is taken away.
#[gpui_kit::test]
fn a_thread_that_is_open_says_this_mac_in_the_name_the_settings_give_it_when_they_change(cx: &mut TestAppContext) {
    const THREAD: PaneId = 61;
    const ROOT: &str = "/tmp/this-mac-thread-tests";
    let claude = crate::sessions::Product::Claude.name().to_string();
    let stand_in = format!("\"$CURSIO_BIN\" acp --name \"{claude}\" -- /bin/sh");
    let (_guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: claude.clone(), command: stand_in.clone() });
        tab_of(&mut ws, &[THREAD], "thread", window, cx);
        ws.active = 0;
        ws.panes[&THREAD].terminal.update(cx, |terminal, cx| {
            terminal.started_as(&stand_in);
            terminal.cwd = Some(std::path::PathBuf::from(ROOT));
            let told = [
                crate::chat::Event::Reset,
                crate::chat::Event::Hello { who: claude.clone(), cwd: ROOT.into(), ready: true, session: Some("this-mac-thread".into()) },
            ];
            terminal.hears(&told, cx);
        });
        ws
    });
    let draw = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            // The window is narrow, as it was when the row over the field of an empty Thread, which names the place in words, stood in a pane under 420 points only; since build305 the chain of
            // the foot line stands at every width and says the name given to This Mac in its tip, and the place is read from there (and from the row, where the row still stands).
            window.resize(gpui_kit::size(gpui_kit::px(400.0), gpui_kit::px(836.0)));
            window.bounds_changed(cx);
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
        let time = std::time::Duration::from_millis(600);
        cx.executor().advance_clock(time);
        crate::widgets::advance_clock(time);
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    };
    // Mended with build305 (the owner's A910, way C: the chain of the foot line stands at every width, so the row over the field of an empty Thread is gone wherever the window says where the
    // Thread works): the place is said in the TIP of the chain then (`On Studio upstairs in the corner`), and by the chip of the row (`chat-new-where`, in words) only where the row still stands.
    let place_of = |cx: &mut TestAppContext, named: &str| -> (Option<f32>, Option<String>) {
        cx.update(|cx| {
            workspace.update(cx, |ws, cx| {
                let mut config = ws.config.clone();
                config.this_mac_name = named.to_string();
                ws.apply_config(&config, cx);
            })
        });
        draw(cx);
        let row = spots(cx, handle, "chat-new-where").get("chat-new-where").map(|spot| spot[2]);
        let tip = cx.update(|cx| {
            let chat = workspace.read(cx).panes[&THREAD].chat.clone().expect("a Thread has its view");
            chat.read(cx).where_tip(cx)
        });
        assert!(row.is_some() || tip.is_some(), "the open Thread names its place, in the row over the field or in the tip of the chain");
        (row, tip)
    };
    let (plain, named, back) = (place_of(cx, ""), place_of(cx, "Studio upstairs in the corner"), place_of(cx, ""));
    if let (Some(plain), Some(named), Some(back)) = (&plain.1, &named.1, &back.1) {
        assert!(plain.to_lowercase().contains("on this mac"), "the tip says This Mac while it has no name: {plain:?}");
        assert!(named.contains("On Studio upstairs in the corner"), "the open Thread says the name that was given: {named:?}");
        assert_eq!(back, plain, "the open Thread says This Mac again when the name is taken away");
    } else {
        let (plain, named, back) = (plain.0.expect("the row"), named.0.expect("the row"), back.0.expect("the row"));
        assert!(named > plain + 40.0, "the open Thread says the name that was given: {named} wide, against {plain} for This Mac");
        assert!((back - plain).abs() <= 0.5, "the open Thread says This Mac again when the name is taken away: {back} wide, against {plain}");
    }
}

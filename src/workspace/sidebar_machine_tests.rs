//! The row of a computer in the vertical list (`side_machine`): a computer that cannot be reached has the alert sign where its icon stands
//! and no dot at the end of its row, and one that is being reached or is ready keeps its icon and the dot it had. A window of GPUI's test
//! platform holds a workspace with the tabs down the side and a computer in each state beside this Mac; a row says what it draws by the
//! names that the scripts know it by: `side-machine-N` for the row, `side-machine-sign-N` and `side-machine-dot-N` for what is on it.

use super::*;
use crate::machines::{Chip, Status};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{spots, window};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A computer over ssh as the list has it: its name, how it stands, and how many panes rang there while nobody was looking.
fn remote(name: &str, status: Status, attention: usize) -> Chip {
    Chip { name: name.to_string().into(), host: Some(format!("{name}.example.org").into()), status, attention }
}

/// The computers that come after this Mac, in the order of their rows (this Mac is row 0, the first of these is row 1).
const NAMES: [&str; 7] = ["ready", "rang", "connecting", "failed", "reconnecting", "stuck", "failed-and-rang"];

fn computers() -> Vec<Chip> {
    vec![
        remote(NAMES[0], Status::Ready, 0),
        remote(NAMES[1], Status::Ready, 2),
        remote(NAMES[2], Status::Connecting, 0),
        remote(NAMES[3], Status::Failed, 0),
        remote(NAMES[4], Status::Reconnecting(2), 0),
        remote(NAMES[5], Status::Stuck("needs a login"), 0),
        remote(NAMES[6], Status::Failed, 3),
    ]
}

/// A window with the tabs down the side and the computers of `computers` in the list, this Mac in front. It has one tab, because a window
/// with none draws the empty window (`empty_window.rs`: the last tab closed leaves it open) and not the list.
fn open(cx: &mut TestAppContext) -> Opened {
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = crate::config::TabsLayout::Vertical;
        tab_of(&mut ws, &[1], "shell", window, cx);
        ws.active = 0;
        ws
    });
    cx.update(|cx| {
        let machines = workspace.read(cx).machines.clone();
        machines.update(cx, |machines, cx| {
            for chip in computers() {
                machines.push(chip, cx);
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

/// What the computer called `name` is told, as the shell tells it when the connection is made, fails or drops.
fn say(cx: &mut TestAppContext, workspace: &Entity<Workspace>, name: &str, status: Status) {
    cx.update(|cx| {
        let machines = workspace.read(cx).machines.clone();
        machines.update(cx, |machines, cx| machines.set_status(name, status, cx));
    });
}

/// Which rows draw a sign, and which a dot, as the frame that was just drawn has it.
fn marks(cx: &mut TestAppContext, handle: AnyWindowHandle) -> (Vec<usize>, Vec<usize>) {
    let seen = spots(cx, handle, "side-machine-");
    let rows_with = |kind: &str| (0..=NAMES.len()).filter(|ix| seen.contains_key(&format!("side-machine-{kind}-{ix}"))).collect::<Vec<_>>();
    (rows_with("sign"), rows_with("dot"))
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 0.5
}

#[gpui_kit::test]
fn a_computer_that_cannot_be_reached_has_the_alert_sign_in_place_of_its_icon_and_no_dot_and_the_others_are_as_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx);
    let seen = spots(cx, handle, "side-machine-");
    for ix in 0..=NAMES.len() {
        assert!(seen.contains_key(&format!("side-machine-{ix}")), "row {ix} is drawn: {:?}", seen.keys().collect::<Vec<_>>());
    }
    // A computer that failed, one that is being picked up again and one that only a person can mend have the sign (rows 4, 5, 6), and so does
    // the one that failed while a pane there rang: it says it is down, and not that it called. Nothing else has one. The dot stays for
    // the computer that is being reached (3) and the one that rang while it was ready (2), and no other row has a dot.
    assert_eq!(marks(cx, handle), (vec![4, 5, 6, 7], vec![2, 3]), "rows with the sign, rows with the dot");

    // Every row is the one size it was, whatever it leads with.
    let first = seen["side-machine-0"];
    for ix in 0..=NAMES.len() {
        let [x, y, w, h] = seen[&format!("side-machine-{ix}")];
        assert!(near(x, first[0]) && near(w, first[2]) && near(h, MACHINE), "row {ix} is a row high and as wide as the first: {:?}", seen[&format!("side-machine-{ix}")]);
        assert!(ix == 0 || y > seen[&format!("side-machine-{}", ix - 1)][1], "row {ix} is under the one before it");
        // The sign stands where the icon did: at the row's padding, one icon big, in the middle of the row's height.
        if let Some([sx, sy, sw, sh]) = seen.get(&format!("side-machine-sign-{ix}")).copied() {
            assert!(near(sw, controls::ICON) && near(sh, controls::ICON), "the sign of row {ix} is an icon big: {sw} x {sh}");
            // Mended to the new fact: a computer's row stands on the inset of the list's one row (`calm::ROW_INSET`, 10), as the rows of tabs and sessions do, where it was the 12 of `controls::MD`.
            assert!(near(sx, x + crate::workspace::card::calm::ROW_INSET), "the sign of row {ix} is at the row's padding: {sx} for a row at {x}");
            assert!(near(sy, y + (MACHINE - controls::ICON) / 2.0), "the sign of row {ix} is in the middle of its height: {sy} for a row at {y}");
        }
        // The dot is where it was: seven points, at the far end of the row, in the middle of its height.
        if let Some([dx, dy, dw, dh]) = seen.get(&format!("side-machine-dot-{ix}")).copied() {
            assert!(near(dw, 7.0) && near(dh, 7.0), "the dot of row {ix} is seven points: {dw} x {dh}");
            assert!(near(dx + dw, x + w - crate::workspace::card::calm::ROW_INSET), "the dot of row {ix} is at the far end: {dx} + {dw} for a row ending at {}", x + w);
            assert!(near(dy, y + (MACHINE - 7.0) / 2.0), "the dot of row {ix} is in the middle of its height: {dy} for a row at {y}");
        }
    }
}

#[gpui_kit::test]
fn the_sign_comes_and_goes_with_how_the_computer_stands_and_the_one_in_front_has_it_too(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx);
    assert_eq!(marks(cx, handle), (vec![4, 5, 6, 7], vec![2, 3]));

    // It could not be reached; it is tried again, and the dot of a computer that is being reached stands where the sign stood; then it is there.
    say(cx, &workspace, "failed", Status::Connecting);
    assert_eq!(marks(cx, handle), (vec![5, 6, 7], vec![2, 3, 4]), "tried again: the sign gives way to the dot of a computer that is being reached");
    say(cx, &workspace, "failed", Status::Ready);
    assert_eq!(marks(cx, handle), (vec![5, 6, 7], vec![2, 3]), "ready: neither");

    // One that was ready drops, is picked up again by itself, and then no waiting mends it: the sign through all of it, and no dot.
    say(cx, &workspace, "ready", Status::Reconnecting(1));
    assert_eq!(marks(cx, handle), (vec![1, 5, 6, 7], vec![2, 3]));
    say(cx, &workspace, "ready", Status::Stuck("host key changed"));
    assert_eq!(marks(cx, handle), (vec![1, 5, 6, 7], vec![2, 3]));
    say(cx, &workspace, "ready", Status::Ready);
    assert_eq!(marks(cx, handle), (vec![5, 6, 7], vec![2, 3]), "back: its icon again");

    // The computer in front is a heading, and carries the sign as the others do. A computer that rang has its dot only while another is in
    // front; the one that is being reached has its dot in front or not.
    for (front, signs, dots) in [(5, vec![5, 6, 7], vec![2, 3]), (2, vec![5, 6, 7], vec![3]), (7, vec![5, 6, 7], vec![2, 3])] {
        cx.update(|cx| {
            let machines = workspace.read(cx).machines.clone();
            machines.update(cx, |machines, cx| machines.set_active(front, cx));
        });
        assert_eq!(marks(cx, handle), (signs, dots), "with row {front} in front");
    }
}

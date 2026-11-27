//! Where the strip of the windows that are put away stands (`put_away_at`, b4149, `float/put_away.rs`): at the corner that the setting names and, at a corner at the top, under the heads of the panes so that it
//! covers none of them; one corner for the strip of every tab; a chip that is carried and let go over another quarter of the panes asks for that corner, and one let go in the quarter that the strip stands in
//! asks for nothing. GPUI's test window: how the carrying feels is for a hand on the real one.

use super::float_minimize_tests::sized;
use super::float_window_tests::{Scene, open, run, settle};
use super::popover_kit::spots;
use super::*;
use crate::config::PutAwayAt;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;
use std::cell::RefCell;
use std::rc::Rc;

/// Five panes in one tab, three of them floats that are all put away: the chips of the panes 2, 3 and 4, in that order.
fn three_put_away(cx: &mut TestAppContext) -> Scene {
    let scene = open(cx, &[&[1, 2, 3, 4, 5]]);
    run(cx, scene.1, &scene.2, |ws, window, cx| {
        for pane in [2, 3, 4] {
            assert!(ws.pop_out(pane, window, cx));
        }
        assert_eq!(ws.minimize_all_floats(window, cx), 3);
    });
    scene
}

/// Whether two boxes (x, y, width, height) have a point in common.
fn crosses(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

fn here(x: f32, y: f32) -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y))
}

/// The middle of a box (x, y, width, height).
fn centre(rect: [f32; 4]) -> (f32, f32) {
    (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0)
}

/// The setting as the file says it: the window is told as a change of the file tells it, and drawn again.
fn put_at(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, view: &Entity<Workspace>, at: PutAwayAt) {
    run(cx, handle, view, |ws, _, cx| {
        ws.config.put_away_at = at;
        cx.notify();
    });
}

/// What the window asks the settings to write.
fn listen(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Rc<RefCell<Vec<Pick>>> {
    let picks: Rc<RefCell<Vec<Pick>>> = Rc::default();
    let log = picks.clone();
    cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) = event {
                log.borrow_mut().push(pick.clone());
            }
        })
        .detach();
    });
    picks
}

/// The area that the panes stand in, as the last frame laid it.
fn panes_area(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Rect {
    cx.update(|cx| view.read(cx).surface.get().panes)
}

#[gpui_kit::test]
fn the_strip_is_drawn_at_the_corner_that_the_setting_names_and_covers_no_head_of_a_pane(cx: &mut TestAppContext) {
    let (_guard, handle, view) = three_put_away(cx);
    sized(cx, handle, 1000.0);
    let panes = panes_area(cx, &view);
    for at in [PutAwayAt::BottomLeft, PutAwayAt::TopLeft, PutAwayAt::TopRight, PutAwayAt::BottomRight] {
        put_at(cx, handle, &view, at);
        let seen = spots(cx, handle, "float-");
        let strip = seen.get("float-strip").copied().unwrap_or_else(|| panic!("{at:?}: the strip is drawn; what is: {:?}", seen.keys().collect::<Vec<_>>()));
        for pane in [2, 3, 4] {
            assert!(seen.contains_key(&format!("float-chip-{pane}")), "{at:?}: the window that is put away as pane {pane} has its chip; what is: {:?}", seen.keys().collect::<Vec<_>>());
        }
        let (x, y) = centre(strip);
        let (at_left, at_top) = (matches!(at, PutAwayAt::BottomLeft | PutAwayAt::TopLeft), matches!(at, PutAwayAt::TopLeft | PutAwayAt::TopRight));
        assert_eq!(x < panes.x + panes.w / 2.0, at_left, "{at:?}: the strip is on the side of the panes that the setting names: {strip:?} in {panes:?}");
        assert_eq!(y < panes.y + panes.h / 2.0, at_top, "{at:?}: and at the end of the panes that it names: {strip:?} in {panes:?}");
        let heads = spots(cx, handle, "pane-head-");
        for pane in [1, 5] {
            let head = heads.get(&format!("pane-head-{pane}")).copied().unwrap_or_else(|| panic!("{at:?}: the head of pane {pane} is drawn; what is: {:?}", heads.keys().collect::<Vec<_>>()));
            assert!(!crosses(strip, head), "{at:?}: the strip {strip:?} covers the head of pane {pane}, {head:?}");
        }
    }
}

#[gpui_kit::test]
fn the_corner_is_one_for_the_strip_of_every_tab(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4, 5, 6]]);
    run(cx, handle, &view, |ws, window, cx| {
        for (tab, pane) in [(0, 2), (1, 5)] {
            ws.select_tab_at(tab, window, cx);
            assert!(ws.pop_out(pane, window, cx));
            assert!(ws.minimize_float(pane, window, cx));
        }
    });
    sized(cx, handle, 1000.0);
    put_at(cx, handle, &view, PutAwayAt::TopRight);
    let panes = panes_area(cx, &view);
    for tab in [1, 0] {
        run(cx, handle, &view, |ws, window, cx| ws.select_tab_at(tab, window, cx));
        let seen = spots(cx, handle, "float-");
        let strip = seen.get("float-strip").copied().unwrap_or_else(|| panic!("tab {tab}: the strip is drawn; what is: {:?}", seen.keys().collect::<Vec<_>>()));
        let (x, y) = centre(strip);
        assert!(x > panes.x + panes.w / 2.0 && y < panes.y + panes.h / 2.0, "tab {tab}: the strip of every tab is at the corner that the setting names: {strip:?} in {panes:?}");
    }
}

#[gpui_kit::test]
fn a_chip_carried_over_another_quarter_of_the_panes_asks_for_that_corner_and_one_let_go_in_its_own_asks_for_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = three_put_away(cx);
    sized(cx, handle, 1000.0);
    let picks = listen(cx, &view);
    let panes = panes_area(cx, &view);
    let carry = |cx: &mut TestAppContext, to: (f32, f32)| {
        let chip = spots(cx, handle, "float-").get("float-chip-2").copied().expect("the chip of pane 2 is drawn");
        let from = centre(chip);
        cx.update_window(handle, |_, window, cx| window.drag(here(from.0, from.1), here(to.0, to.1), cx)).expect("the window is open");
        settle(cx, handle);
    };
    let in_quarter = |across: f32, down: f32| (panes.x + panes.w * across, panes.y + panes.h * down);
    // From the foot at the left to the top right.
    carry(cx, in_quarter(0.75, 0.25));
    assert_eq!(*picks.borrow(), [Pick::PutAwayAt(PutAwayAt::TopRight)], "a chip let go over the top right quarter asks for that corner, and for nothing else");
    // The strip is at the top right once the file says so; a chip let go in the quarter that it stands in asks for nothing more.
    put_at(cx, handle, &view, PutAwayAt::TopRight);
    carry(cx, in_quarter(0.55, 0.2));
    assert_eq!(picks.borrow().len(), 1, "the strip is in that quarter already: {:?}", picks.borrow());
    // Over another quarter it asks again: the bottom left quarter is the foot at the left.
    carry(cx, in_quarter(0.25, 0.75));
    assert_eq!(*picks.borrow(), [Pick::PutAwayAt(PutAwayAt::TopRight), Pick::PutAwayAt(PutAwayAt::BottomLeft)]);
    // Carrying a chip is no press on it: no window came back.
    cx.update(|cx| {
        let ws = view.read(cx);
        let tab = ws.tabs[0].id;
        assert_eq!(ws.float.minimized(tab).count(), 3, "the three windows are still put away");
    });
}

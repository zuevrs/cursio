//! One key draws the head of every pane whole for a few seconds (`glance.rs`), in a window of GPUI's test platform: a head is drawn whole while a menu of its pane hangs from it, and the key holds
//! every head so for the span, and lets go of them when it is over. The heads stay where they were. The time is the test's (`sidebar_hide_tests::pass`), never the wall's, and the key is the
//! table's (`keymap/table.rs`) through the window's real input path. The other key, the top bar's, is read in `glance_tests.rs`.

use super::chrome_window_tests::scene;
use super::sidebar_hide_tests::{draw, open_with, pass, read, type_key, up};
use super::*;
use crate::config::{TabsHide, TabsLayout};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, ElementId, InputEvent as _, TestAppContext};
use std::sync::Arc;

/// The key of the glance at the heads, and the key of the glance at the top bar (for the one test that reads that they are two).
const HEADS_KEY: &str = "alt-cmd-shift-t";
const BAR_KEY: &str = "alt-cmd-b";

/// The keys the window has, as the app binds them.
fn keys(cx: &mut TestAppContext) {
    cx.update(crate::app::bind_keys);
}

/// The tile and the name of a head, whether GPUI draws them: not clear, not hidden, and with a box.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, id: (&'static str, PaneId)) -> bool {
    cx.update_window(handle, |_, window, _| window.try_find(id).map(|part| part.visible()))
        .expect("the window is open")
        .unwrap_or_else(|| panic!("{id:?} is not in the window"))
}

/// What GPUI says of the picture of a button of a head: `Some(drawn)`, or none where the button waits for no pointer because its head is held open.
fn picture(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &'static str, pane: PaneId) -> Option<bool> {
    let id = ElementId::NamedChild(Arc::new(ElementId::from((name, pane))), "picture".into());
    cx.update_window(handle, |_, window, _| window.try_find(id).map(|part| part.visible())).expect("the window is open")
}

/// Whether the head of `pane` is held whole: its tile and its name are drawn, and its buttons wait for no pointer.
fn whole(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) -> bool {
    let buttons = ["pane-move", "pane-close", "pane-split-right"].map(|name| picture(cx, handle, name, pane));
    drawn(cx, handle, ("pane-head-tile", pane)) && drawn(cx, handle, ("pane-drag", pane)) && buttons.iter().all(Option::is_none)
}

/// Whether the head of `pane` is clear at rest: nothing of it is drawn.
fn clear(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) -> bool {
    let buttons = ["pane-move", "pane-close", "pane-split-right"].map(|name| picture(cx, handle, name, pane));
    !drawn(cx, handle, ("pane-head-tile", pane)) && !drawn(cx, handle, ("pane-drag", pane)) && buttons.iter().all(|picture| *picture == Some(false))
}

/// The pointer is at a point of the body of the first pane, away from every head, and the frames after it are drawn.
fn rest_in_the_body(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    let rect = read(cx, workspace, |ws| ws.layout.rect_of(91)).expect("the pane is drawn");
    let (x, y) = (rect.x + rect.w / 2.0, rect.y + rect.h - 60.0);
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        let _ = window.dispatch_event(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: Default::default() }.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    draw(cx, handle);
    draw(cx, handle);
}

#[gpui_kit::test]
fn the_key_draws_every_head_for_three_seconds_and_they_are_clear_again_after(cx: &mut TestAppContext) {
    // The clock is the test's and only the test's: `widgets::now()` also runs with the wall, and the check at 2.8 s leaves 200 ms of the span, which a busy machine takes (this test ran 5 s of wall
    // at a load of 40 and the heads were let go before the check).
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92, 93], None, None);
    rest_in_the_body(cx, handle, &workspace);
    for pane in [91, 92, 93] {
        assert!(clear(cx, handle, pane), "the head of {pane} draws nothing at rest while the pointer is in a body");
    }

    type_key(cx, handle, HEADS_KEY);
    for pane in [91, 92, 93] {
        assert!(whole(cx, handle, pane), "the key draws the head of {pane} whole, as a head is that a menu holds open");
    }
    pass(cx, handle, 2800);
    assert!(whole(cx, handle, 92), "the heads stay for the three seconds");
    pass(cx, handle, 400);
    for pane in [91, 92, 93] {
        assert!(clear(cx, handle, pane), "the span is over and the head of {pane} is clear again");
    }
}

#[gpui_kit::test]
fn the_two_glances_are_two_keys_and_each_brings_its_own_thing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_with(cx, 1500.0, 2, |config| {
        config.tabs = TabsLayout::Vertical;
        config.tabs_hide = TabsHide::Auto;
    });
    keys(cx);
    draw(cx, handle);

    type_key(cx, handle, HEADS_KEY);
    assert!(!up(cx, &workspace), "the glance at the heads does not bring the list");
    pass(cx, handle, 3500);
    type_key(cx, handle, BAR_KEY);
    assert!(up(cx, &workspace), "the glance at the bar does");
    let pane = read(cx, &workspace, |ws| *ws.panes.keys().min().expect("a pane"));
    assert!(clear(cx, handle, pane), "and does not draw the heads, which were over with their own span");
}

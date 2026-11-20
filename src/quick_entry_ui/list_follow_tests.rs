//! The list under the card of the quick-entry bar is a box that is no taller than `quick_entry::LIST_MOST` and scrolls, and the arrow keys move the row that is lit in it:
//! a row that is lit stands in the sight of the box wherever it is in the list, the one that the list opens on and every one that a key moves to. With more agents than the box has
//! room for, a lit row below its edge is a choice that nobody can see: Return picks it all the same.

use super::*;
use crate::quick_entry::Kind;
use crate::theme::Appearance;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The height of a row of the list, in points (`list_view`).
const ROW: f32 = 36.0;

/// `count` agents that work, with nobody asking: the list opens on the new Thread under all of them.
fn working(count: usize) -> Vec<Agent> {
    (0..count)
        .map(|n| Agent { pane: (None, n as u32 + 1), name: format!("agent {n}"), place: None, kind: Kind::Terminal, look: Look::Working, secs: 0, ask: None })
        .collect()
}

/// A frame or three, as many as the box needs to take a scroll that was asked for.
fn draw(window: &mut Window, cx: &mut App) {
    for _ in 0..3 {
        window.render_frame(cx);
    }
}

/// A bar with `count` agents to go to and its list opened with Tab, in a window as big as the panel the shell makes for it, and the window.
fn opened(count: usize, cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<QuickEntryView>) {
    let theme = Theme::new(Appearance::Dark);
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, move |window, cx| cx.new(|cx| QuickEntryView::new(theme, true, window, cx))).expect("a window")
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px((quick_entry::WIDTH + 2.0 * quick_entry::MARGIN) as f32), gpui_kit::px(quick_entry::window_height() as f32)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| view.set_agents(working(count), Vec::new(), Vec::new(), None, window, cx));
        view.update(cx, |view, cx| view.press("tab", Mods::default(), window, cx));
        draw(window, cx);
    })
    .expect("the window is open");
    (handle, view)
}

/// Which row is lit, and how much of it, in points, is in the sight of the list.
fn in_sight(view: &Entity<QuickEntryView>, cx: &mut TestAppContext) -> (usize, f32) {
    let lit = cx.read(|cx| view.read(cx).list).expect("the list is open");
    let seen = crate::probe::visible_part(&format!("quick-entry-target-{lit}")).unwrap_or([0.0; 4]);
    (lit, seen[3])
}

#[gpui_kit::test]
fn the_list_opens_with_the_row_of_the_target_in_sight(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (_, view) = opened(30, cx);
    let (lit, seen) = in_sight(&view, cx);
    assert_eq!(lit, 30, "the new Thread is the target that nobody picked, and the row after the thirty agents");
    assert!(seen >= ROW - 1.0, "row {lit} is lit and {seen} of its {ROW} points are in sight");
}

#[gpui_kit::test]
fn the_row_that_a_key_moves_to_is_in_sight(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (handle, view) = opened(30, cx);
    for (key, times) in [("up", 25), ("down", 3), ("up", 8), ("down", 30)] {
        for _ in 0..times {
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| view.press(key, Mods::default(), window, cx));
                draw(window, cx);
            })
            .expect("the window is open");
            let (lit, seen) = in_sight(&view, cx);
            assert!(seen >= ROW - 1.0, "after `{key}`, row {lit} is lit and {seen} of its {ROW} points are in sight");
        }
    }
}

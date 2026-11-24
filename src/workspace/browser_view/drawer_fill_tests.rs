//! The fill of the drawer of the list that hides, in a window that has the person's native pages (his A1085g, 2026-11-24, A1037c reopened: «цвет сайдбара фона разный когда его руками
//! раскрываешь по кнопке и когда при наведении»; in his pictures the list that the pointer brought read a flat 40 of 255 beside a Thread where the list that a hand opened read 33 to 35).
//! The cause: the drawer keeps its flat fill when a system view could lie under it, and it asked whether the window HAS native pages, which is true for the rest of the window's life after one
//! Browser tab was opened, whichever tab is in front. A system view is over the window only while a page is DRAWN (`Workspace::native_page_drawn`), and only then does the cut of a layer fail
//! to reach what lies under the strip. The window is GPUI's test platform with a stand-in for the system's pages.

use super::head_like_thread_tests::{frames, native_browser};
use super::*;
use crate::glass_style::{Platform, Strength};
use crate::theme::{Appearance, Theme};
use gpui_kit::TestAppContext;

/// His window's look: the dark look on the glass of macOS 26, which the system tints itself.
fn glass_of_his_window() -> Theme {
    Theme::from_scheme(crate::theme::schemes::default_for(Appearance::Dark)).glassy_on(Platform::MacTinted, Strength::Calm)
}

/// What the drawer would be filled with in this frame, and whether the window has native pages and draws one.
fn state(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> (bool, bool, Option<gpui_kit::Hsla>) {
    cx.update(|cx| {
        let ws = ws.read(cx);
        (ws.native_active(), ws.native_page_drawn(), ws.drawer_fill())
    })
}

#[gpui_kit::test]
fn the_drawer_keeps_its_flat_fill_only_while_a_page_of_the_browser_is_drawn_over_the_window(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), _pane) = native_browser(cx);
    let glass = glass_of_his_window();
    cx.update(|cx| ws.update(cx, |ws, _| ws.theme = glass));
    frames(cx, handle);
    // The Browser is in front and its page is the system's: the cut of a layer does not reach a system view, so the drawer is covered with a flat fill, solid.
    let (active, drawn, fill) = state(cx, &ws);
    assert!(active && drawn, "the window has native pages and one is drawn: {active} {drawn}");
    let fill = fill.expect("a page that is drawn keeps the flat fill under the drawer");
    assert!((fill.a - 1.0).abs() < f32::EPSILON, "and it is solid: {fill:?}");
    assert_eq!(fill, crate::workspace::sidebar_hide::drawer_ground(&glass), "it is the flat ground of the glass, as it was");

    // A tab of the shell comes in front: the pages are still made (the window keeps them), but no system view is over the window, so the drawer lays nothing and shows the real glass, as the
    // list that a hand opens does. This is his window with a Thread in front: it read the flat fill here.
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.select_tab_at(0, window, cx))).expect("the window is open");
    frames(cx, handle);
    let (active, drawn, fill) = state(cx, &ws);
    assert!(active, "the window still has its native pages: opening a Browser tab once made them for good");
    assert!(!drawn, "but none is drawn while a Thread or a shell is in front");
    assert_eq!(fill, None, "so the drawer lays no fill on the glass and reads what the list reads, over any desktop");

    // The Browser comes back in front: the flat fill with it.
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.select_tab_at(1, window, cx))).expect("the window is open");
    frames(cx, handle);
    let (_, drawn, fill) = state(cx, &ws);
    assert!(drawn && fill.is_some(), "a page that is drawn again has the flat fill again");
}

/// The solid ground of Classic is the list's own colour, laid as it is, whatever is in front: the fix changes nothing there.
#[gpui_kit::test]
fn a_solid_ground_keeps_its_fill_whether_a_page_is_drawn_or_not(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), _pane) = native_browser(cx);
    let classic = Theme::from_scheme(crate::theme::schemes::default_for(Appearance::Dark));
    cx.update(|cx| ws.update(cx, |ws, _| ws.theme = classic));
    frames(cx, handle);
    assert_eq!(state(cx, &ws).2, Some(classic.window_ground()), "a page is drawn: the list's own colour");
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.select_tab_at(0, window, cx))).expect("the window is open");
    frames(cx, handle);
    assert_eq!(state(cx, &ws).2, Some(classic.window_ground()), "none is drawn: the same");
}

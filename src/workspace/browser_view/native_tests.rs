//! The person's own pages in the Browser (`native_pane.rs`), in windows that cannot draw them: the test platform has no layers to put a system view in, and a window of the default
//! build has none either, so a file that asks for `native` gets the pictures, a file that says nothing (the native page is its default) gets them too, and the keys that the native page would
//! take are the window's. The page itself is looked at in a real window (`Host` is the one place that cannot be run here).
use super::*;
use crate::config::BrowserView;
use crate::palette::Command;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit as kit;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

const SHELL: PaneId = 7800;

/// A window of one tab with a shell in it and a Browser tab in front, a frame drawn: the file says `said` of `browser_view`.
fn with_a_browser(cx: &mut TestAppContext, said: Option<BrowserView>) -> Scene {
    let (guard, handle, ws) = kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.browser_view = said;
        tab_of(&mut ws, &[SHELL], "shell", window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1200.0), gpui_kit::px(700.0)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    // The browser is being reached, as in the first moments of a window that wants it: nothing looks for the person's browser or starts one.
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser_being_reached()));
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.run_command(Command::NewBrowserTab, window, cx))).expect("the window is open");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    (guard, handle, ws)
}

#[gpui_kit::test]
fn a_file_that_asks_for_native_pages_gets_the_pictures_where_the_window_cannot_layer(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = with_a_browser(cx, Some(BrowserView::Native));
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert!(!ws.native_active(), "no system view was made: the window has no layers to put one in");
        assert!(!ws.native_person(), "and the pane is not the person's native pages");
        assert!(ws.browser_wanted(), "the pictures are wanted exactly as before, because a pane of the Browser is in front");
        let mut said = String::new();
        ws.browser_describe(&mut said);
        assert!(!said.contains("native:"), "the window says nothing of native pages: {said}");
    });
}

#[gpui_kit::test]
fn a_file_that_says_nothing_wants_the_native_page_and_a_build_with_no_layers_gets_the_pictures(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = with_a_browser(cx, None);
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!(ws.browser.native_seen, Some((None, false)), "the file's word and what it came to were looked at once: the native page is the default, this build cannot show it, and it came to the pictures");
        assert!(!ws.browser.native_failed, "nothing was tried, because the system said it cannot, so nothing failed");
        assert!(ws.browser.native.is_none());
    });
}

#[gpui_kit::test]
fn a_file_that_says_mirror_is_the_pictures(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = with_a_browser(cx, Some(BrowserView::Mirror));
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!(ws.browser.native_seen, Some((Some(BrowserView::Mirror), false)));
        assert!(!ws.native_active() && ws.browser_wanted());
    });
}

#[gpui_kit::test]
fn the_pictures_of_the_agents_page_are_where_the_window_reads_the_page(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = with_a_browser(cx, None);
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            ws.browser_agent_at(At { tab: 0, url: "https://example.com/".into(), title: "Example".into(), loading: false }, cx);
        });
        let ws = ws.read(cx);
        assert_eq!(ws.browser.at.url, "https://example.com/", "with no native page the picture's page is the page");
        assert_eq!(ws.browser.at.title, "Example");
    });
}

#[gpui_kit::test]
fn the_keys_of_the_native_page_are_the_windows_where_there_is_none(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_a_browser(cx, Some(BrowserView::Native));
    for command in [Command::Find, Command::FindNext, Command::FindPrevious, Command::Bigger, Command::Smaller, Command::ActualSize] {
        let taken = handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_command(&command, window, cx))).expect("the window is open");
        assert!(!taken, "{command:?} is left to the window while no native page has the keyboard");
    }
}

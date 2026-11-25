//! A sheet of the shell stands over the whole window also in a window that has the person's own pages (his A1101, 2026-11-25 19:15, from a picture of the settings: the head of the list of
//! tabs and the tab that was in front were drawn across the settings card, over its search field and the line `General`). Once the pages exist the window's own layer (the list of tabs,
//! the drawer, the palette, the menus) is drawn deferred, after the whole tree, and a sheet that is only the last child of the shell was under it, so the list also took the clicks that
//! were meant for the sheet. The window is the shell of GPUI's test platform over a closed session with two stand-in tabs; the pages are a stand-in host that does nothing (`Quiet`);
//! what is read is what a click of the real input path does to the list.

use super::head_like_thread_tests::Quiet;
use super::*;
use crate::config::{Config, TabsLayout};
use crate::workspace::door_tests::tab_of;
use crate::workspace::popover_kit as kit;
use crate::workspace::settings_toggle_tests::{opened_with, settings_open, settle};
use gpui_kit::TestAppContext;

const ONE: PaneId = 7870;
const TWO: PaneId = 7871;

/// The place of the tab in front.
fn front(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> usize {
    workspace.read_with(cx, |ws, _| ws.active)
}

#[gpui_kit::test]
fn a_click_on_the_list_behind_the_settings_is_the_settings_where_the_window_has_the_persons_pages(cx: &mut TestAppContext) {
    let o = opened_with(cx, Config { tabs: TabsLayout::Vertical, ..Config::default() });
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    o.handle
        .update(cx, |_, window, cx| {
            window.resize(gpui_kit::size(gpui_kit::px(1400.0), gpui_kit::px(800.0)));
            window.bounds_changed(cx);
            local.update(cx, |ws, cx| {
                tab_of(ws, &[ONE], "one", window, cx);
                tab_of(ws, &[TWO], "two", window, cx);
                ws.active = 0;
                // The person's own pages are made, as they are for the rest of the life of a window in which a Browser tab was opened.
                ws.native_stand_in(Rc::new(Quiet), window, cx);
            })
        })
        .expect("the window is open");
    settle(cx, &o);
    assert!(local.read_with(cx, |ws, _| ws.native_active()), "the window has the person's pages, so it draws its own layer after the tree");
    // The control: with nothing over the list, a click on a row of it brings that tab to the front.
    kit::click(cx, o.handle, "side-tab-", "side-tab-1");
    settle(cx, &o);
    assert_eq!(front(cx, &local), 1, "a click on the second row of the list brings its tab to the front");
    kit::click(cx, o.handle, "side-tab-", "side-tab-0");
    settle(cx, &o);
    assert_eq!(front(cx, &local), 0, "and a click on the first row brings the first tab back");
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.open_settings(window, cx))).expect("the window is open");
    settle(cx, &o);
    assert!(settings_open(cx, &o), "the settings are open over the window");
    // The settings are over the list: a click on the second row is the settings', and the tab in front stays where it was.
    kit::click(cx, o.handle, "side-tab-", "side-tab-1");
    settle(cx, &o);
    assert_eq!(front(cx, &local), 0, "a click on the list behind the settings does not bring that tab to the front");
}

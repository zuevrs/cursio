//! The window's side of `display_p3` (b3498): a window is in the screen's own gamut unless the file says off, one that is made with the setting off keeps it, a window takes the
//! setting when it moves (`set_display_p3`, which tells the layer of the window on a Mac) and asking for the same twice is asking once. What the window shows is the same numbers
//! either way, matched another way by the Mac, so no colour of the theme moves: the look's own flag is what changes, and the theme beside it is what it was.

use super::look::Look;
use super::*;
use crate::theme::schemes;
use gpui_kit::{AppContext as _, TestAppContext, WindowOptions};

/// A window of the test platform whose workspace has no tab and no server, made with this config.
fn open(cx: &mut TestAppContext, config: Config) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Workspace>) {
    let guard = crate::probe::lock_window();
    let scheme = schemes::find("nord").expect("the list has Nord");
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::theme::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| {
                let session = Session::connect(false).expect("test session");
                session.close();
                let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
                let mut ws = Workspace::new(scheme, config, session, crate::config::State::default(), None, machines, window, cx);
                ws._scan = None;
                ws._quiet = None;
                ws._news = None;
                ws.files.watch = None;
                ws.projects.watch = None;
                ws.browser = super::browser_view::Browser::new(cx);
                ws.runs = super::schedules::Runs::default();
                let ids: Vec<PaneId> = ws.panes.keys().copied().collect();
                for id in ids {
                    ws.session.unregister(id);
                }
                ws.tabs.clear();
                ws.panes.clear();
                ws
            })
        })
        .expect("a window")
    });
    (guard, handle, view)
}

fn told(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    cx.update(|cx| workspace.read(cx).look.display_p3)
}

fn ask(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>, on: bool) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.set_display_p3(on, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_window_is_in_the_screens_own_gamut_until_it_is_told_otherwise_and_takes_the_setting_when_it_moves(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, Config::default());
    assert!(told(cx, &workspace), "a window has always been drawn in the screen's own gamut: the setting is on until the file says otherwise");
    let before = cx.update(|cx| workspace.read(cx).theme);
    ask(cx, handle, &workspace, false);
    assert!(!told(cx, &workspace), "the setting moved: the window is matched as sRGB");
    assert_eq!(cx.update(|cx| workspace.read(cx).theme), before, "no colour of the theme moved: the same numbers are matched another way");
    ask(cx, handle, &workspace, false);
    assert!(!told(cx, &workspace), "a second Off is not a step further");
    ask(cx, handle, &workspace, true);
    assert!(told(cx, &workspace), "and it comes back");
    assert_eq!(cx.update(|cx| workspace.read(cx).theme), before, "with the theme as it was");
}

#[gpui_kit::test]
fn a_window_that_is_made_with_the_setting_off_keeps_it_from_its_first_frame(cx: &mut TestAppContext) {
    let off = Config::parse("[terminal]\ndisplay_p3 = false\n").expect("a file with the key off");
    let (_guard, handle, workspace) = open(cx, off);
    assert!(!told(cx, &workspace), "a window of a file that says off is matched as sRGB from the start");
    ask(cx, handle, &workspace, true);
    assert!(told(cx, &workspace));
}

#[gpui_kit::test]
fn the_look_of_a_window_is_in_the_setting_as_it_is_made_and_a_theme_is_not_where_it_is_kept(cx: &mut TestAppContext) {
    let _ = cx;
    let scheme = schemes::find("nord").expect("the list has Nord");
    assert!(Look::new(scheme, false).display_p3, "a look is made in the screen's own gamut");
    let off = Look::new(scheme, false).with_display_p3(false);
    assert!(!off.display_p3);
    assert_eq!(off.dress(scheme), Look::new(scheme, false).dress(scheme), "the setting is no colour: the theme made of either look is the same");
}

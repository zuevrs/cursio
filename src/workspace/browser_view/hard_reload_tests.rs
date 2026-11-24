//! A hard reload: Shift with the reload key asks the server for the page again, with nothing of it taken from the cache, as every browser's does. The decisions are data (`page_key`, which the
//! keys of a Mac and of a PC share); the keys are pressed through the app's own key map in a window with a pane of the Browser (as `keys_tests` does), where Shift-Command-R was the key of
//! `Rename Tab` and the page was never asked (it is the row `hard-reload` in the key context `Browser` since b3811, and the tab is renamed by the key everywhere else); and for the person's own pages the system's web view is asked the one thing, `Go::HardReload`, where a page that did not load has its address asked for
//! again (there is nothing in the cache to leave out of a page that never came).
use super::keys_tests::{open_page, settle};
use super::unreachable_tests::Noting;
use super::head_like_thread_tests::{frames, native_browser_with};
use super::*;
use crate::browser::native::model::Change;
use crate::browser::native::Go;
use gpui_kit::{AnyWindowHandle, Modifiers, TestAppContext};
use std::cell::RefCell;

fn held(control: bool, shift: bool, platform: bool) -> Modifiers {
    Modifiers { control, alt: false, shift, platform, function: false }
}

/// What came out of the receiver of the commands since it was last looked at, of the two that are about reloading.
fn reloads(rx: &mpsc::Receiver<Cmd>) -> Vec<Cmd> {
    rx.try_iter().filter(|cmd| matches!(cmd, Cmd::Reload | Cmd::HardReload)).collect()
}

#[test]
fn shift_with_the_reload_key_is_a_hard_reload_on_a_mac_and_on_a_pc_and_the_plain_key_is_the_reload_it_was() {
    assert_eq!(page_key(false, None, "r", &held(false, true, true)), Some(PageKey::HardReload), "a Mac: Shift-Command-R");
    assert_eq!(page_key(true, None, "r", &held(true, true, false)), Some(PageKey::HardReload), "a PC: Ctrl+Shift+R");
    assert_eq!(page_key(false, None, "r", &held(false, false, true)), Some(PageKey::Reload), "a Mac: Command-R");
    assert_eq!(page_key(true, None, "r", &held(true, false, false)), Some(PageKey::Reload), "a PC: Ctrl+R");
    assert_eq!(page_key(false, None, "r", &held(false, true, false)), None, "Shift alone is the page's");
}

fn keyboard_in_the_page(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |ws, cx| {
                let focus = ws.browser.focus.clone();
                window.focus(&focus, cx);
            })
        })
        .expect("the window is open");
    settle(cx, handle);
    assert!(handle.update(cx, |_, window, cx| view.read(cx).browser_has_keyboard(window)).expect("the window is open"), "the page has the keyboard");
}

#[gpui_kit::test]
fn with_the_keyboard_in_the_page_shift_command_r_asks_for_the_page_from_the_server_and_command_r_does_not(cx: &mut TestAppContext) {
    let (_guard, handle, view, rx, _peer) = open_page(cx);
    settle(cx, handle);
    keyboard_in_the_page(cx, handle, &view);
    reloads(&rx);
    cx.simulate_keystrokes(handle, "cmd-r");
    assert_eq!(reloads(&rx), [Cmd::Reload], "Command-R is the reload it was");
    cx.simulate_keystrokes(handle, "cmd-shift-r");
    assert_eq!(reloads(&rx), [Cmd::HardReload], "Shift-Command-R is the page again from the server, and the tab is not renamed");
}

#[gpui_kit::test]
fn with_the_keyboard_in_the_address_bar_it_is_a_hard_reload_too(cx: &mut TestAppContext) {
    let (_guard, handle, view, rx, _peer) = open_page(cx);
    settle(cx, handle);
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.browser_edit_address(window, cx))).expect("the window is open");
    settle(cx, handle);
    assert!(handle.update(cx, |_, window, cx| view.read(cx).browser_address_has_keyboard(window, cx)).expect("the window is open"), "the address bar has the keyboard");
    reloads(&rx);
    cx.simulate_keystrokes(handle, "cmd-shift-r");
    assert_eq!(reloads(&rx), [Cmd::HardReload]);
}

#[gpui_kit::test]
fn with_the_keyboard_in_a_pane_that_is_not_the_page_the_key_is_still_the_tabs_rename_and_the_page_hears_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view, rx, _peer) = open_page(cx);
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    settle(cx, handle);
    assert!(!handle.update(cx, |_, window, cx| view.read(cx).browser_has_keyboard(window)).expect("the window is open"), "the keyboard is in the shell");
    reloads(&rx);
    cx.simulate_keystrokes(handle, "cmd-shift-r");
    settle(cx, handle);
    assert_eq!(reloads(&rx), Vec::<Cmd>::new(), "the page was not asked: the key is the window's there");
}

#[gpui_kit::test]
fn a_hard_reload_of_the_persons_page_asks_the_web_view_and_one_that_did_not_load_asks_for_its_address(cx: &mut TestAppContext) {
    let sent = Rc::new(RefCell::new(Vec::new()));
    let ((_guard, handle, ws), _pane) = native_browser_with(cx, Rc::new(Noting(sent.clone())));
    cx.update(|cx| ws.update(cx, |ws, _| assert!(ws.native_send(&Cmd::HardReload), "the person's pages take it")));
    assert_eq!(sent.borrow().last(), Some(&Go::HardReload), "the page is asked of the server again");
    cx.update(|cx| ws.update(cx, |ws, _| ws.native_send(&Cmd::Reload)));
    assert_eq!(sent.borrow().last(), Some(&Go::Reload), "a plain reload is still the plain one");

    let address = "http://127.0.0.1:8939/";
    let tab = cx.update(|cx| ws.read(cx).native_tab().expect("a tab").id);
    for change in [Change::Loading(true), Change::Url(address.to_string()), Change::Failed("the connection was refused".to_string()), Change::Url(String::new()), Change::Loading(false)] {
        cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, change, cx)));
    }
    frames(cx, handle);
    cx.update(|cx| ws.update(cx, |ws, _| ws.native_send(&Cmd::HardReload)));
    assert_eq!(sent.borrow().last(), Some(&Go::Url(address.to_string())), "a page that did not load is asked for by its address: a reload of the error would show the error");
}

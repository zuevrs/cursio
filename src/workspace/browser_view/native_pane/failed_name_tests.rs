//! What a page that did not load is called: the card in its place says `Can't reach` and the address, so the tab of the window, the chip of the Browser's own tab and the foot say the
//! address too, and not the title of the page that was there before it. A window of the test platform with a stand-in for the system's web view.
use super::scene_tests::with_pages_seen;
use super::*;
use crate::browser::native::model::Change;
use crate::workspace::float_window_tests::settle;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// What the front tab's page says, in the order the system says it: it is at the address, loads, has its title, and stops loading.
fn loaded(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, url: &str, title: &str) {
    let tab = cx.update(|cx| ws.read(cx).native_tab().expect("a tab in front").id);
    for change in [Change::Url(url.to_string()), Change::Loading(true), Change::Title(title.to_string()), Change::Loading(false)] {
        cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, change, cx)));
        settle(cx, handle);
    }
}

/// The address that did not open: it is asked for, the page loads, and the system says why it could not.
fn refused(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, url: &str) {
    let tab = cx.update(|cx| ws.read(cx).native_tab().expect("a tab in front").id);
    for change in [Change::Url(url.to_string()), Change::Loading(true), Change::Failed("the connection was refused".to_string())] {
        cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, change, cx)));
        settle(cx, handle);
    }
}

/// What the window's tab is called, and what the chip of the Browser's own tab is called.
fn names(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> (String, String) {
    cx.update(|cx| {
        let ws = ws.read(cx);
        (ws.browser_name(), tab_label(&ws.native_tab().expect("a tab in front").page))
    })
}

#[gpui_kit::test]
fn a_page_that_did_not_load_is_named_by_the_address_that_was_asked_for_and_not_by_the_page_before_it(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _went) = with_pages_seen(cx, &[]);
    loaded(cx, handle, &ws, "https://good.example/", "Good page");
    assert_eq!(names(cx, &ws), ("Good page".to_string(), "Good page".to_string()), "a page that loaded is called what it says");

    refused(cx, handle, &ws, "https://bad.example/");
    let address = shown_address("https://bad.example/");
    assert_eq!(names(cx, &ws), (address.clone(), address), "the card says it could not reach the address, and the tab and the chip say the same");

    loaded(cx, handle, &ws, "https://good.example/", "Good page");
    assert_eq!(names(cx, &ws).0, "Good page", "and the page that loads is called what it says again, though the system says nothing new of a title that did not change");
}

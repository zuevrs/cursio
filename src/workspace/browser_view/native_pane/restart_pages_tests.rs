//! A restart keeps the person's open pages: the Browser says which they are for the layout (`browser_pages_saved`), and a window that comes up with them opens them again in their order with the
//! one that was in front in front (`browser_pages_restored`). A page that did not load is kept as its address and comes back as that page.
use super::scene_tests::{with_pages_restored, with_pages_seen};
use super::*;
use crate::browser::native::model::Change;
use crate::config::BrowserPages;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::float_window_tests::settle;
use crate::workspace::popover_kit as kit;
use gpui_kit::TestAppContext;

fn pages(urls: &[&str], front: usize) -> BrowserPages {
    BrowserPages::kept(urls.iter().map(|url| url.to_string()).collect(), front).expect("pages")
}

fn urls_of(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> (Vec<String>, usize) {
    cx.update(|cx| {
        let ws = ws.read(cx);
        let native = ws.browser.native.as_ref().expect("the pages are made");
        (native.tabs.iter().map(|tab| tab.page.url.clone()).collect(), native.tabs.iter().position(|tab| tab.id == native.current).expect("a tab is in front"))
    })
}

fn open(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, ws: &Entity<Workspace>, url: &str) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_open_tab(Some(url.to_string()), window, cx))).expect("the window is open");
    settle(cx, handle);
}

#[gpui_kit::test]
fn the_pages_that_are_open_are_what_the_layout_keeps_in_their_order_with_the_one_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _) = with_pages_seen(cx, &[]);
    let saved = |cx: &mut TestAppContext| cx.update(|cx| ws.read(cx).browser_pages_saved());
    assert_eq!(saved(cx), Some(pages(&["https://example.com/"], 0)), "the page of the first tab");
    open(cx, handle, &ws, "https://a.example/");
    open(cx, handle, &ws, "https://b.example/");
    assert_eq!(saved(cx), Some(pages(&["https://example.com/", "https://a.example/", "https://b.example/"], 2)), "the tab that was opened last is in front");
    let second = cx.update(|cx| ws.read(cx).browser.native.as_ref().unwrap().tabs[1].id);
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_select_tab(second, window, cx))).expect("the window is open");
    assert_eq!(saved(cx), Some(pages(&["https://example.com/", "https://a.example/", "https://b.example/"], 1)), "and the one the person went back to is");
    let layout = cx.update(|cx| ws.read(cx).state(cx));
    assert_eq!(layout.browser_pages, saved(cx), "it is the layout's key");
}

#[gpui_kit::test]
fn a_page_that_did_not_load_is_kept_as_its_address_and_a_closed_page_is_not_kept(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _) = with_pages_seen(cx, &[]);
    open(cx, handle, &ws, "http://127.0.0.1:8939/");
    let tab = cx.update(|cx| ws.read(cx).native_tab().expect("a tab is in front").id);
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, Change::Failed("the connection was refused".to_string()), cx)));
    settle(cx, handle);
    let saved = cx.update(|cx| ws.read(cx).browser_pages_saved()).expect("pages are kept");
    assert_eq!(saved.urls, ["https://example.com/", "http://127.0.0.1:8939/"], "the page that failed is one of them, by the address that did not open");
    assert_eq!(saved.front, 1);
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_close_tab(tab, window, cx))).expect("the window is open");
    let saved = cx.update(|cx| ws.read(cx).browser_pages_saved()).expect("pages are kept");
    assert_eq!(saved.urls, ["https://example.com/"], "a page that was closed is not asked back");
}

#[gpui_kit::test]
fn a_blank_tab_is_no_page_and_a_window_with_only_one_keeps_none(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _) = with_pages_seen(cx, &[]);
    let tab = cx.update(|cx| ws.read(cx).native_tab().expect("a tab is in front").id);
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_close_tab(tab, window, cx))).expect("the window is open");
    settle(cx, handle);
    assert_eq!(cx.update(|cx| ws.read(cx).browser_pages_saved()), None, "the last page was closed and a blank tab stands: a restart opens no page");
}

#[gpui_kit::test]
fn a_window_that_comes_up_with_kept_pages_opens_them_in_their_order_and_the_one_in_front_is_in_front(cx: &mut TestAppContext) {
    let kept = pages(&["https://a.example/", "http://127.0.0.1:8939/", "https://c.example/"], 1);
    let (_guard, _handle, ws, _) = with_pages_restored(cx, &kept);
    let (urls, front) = urls_of(cx, &ws);
    assert_eq!(urls, kept.urls, "the pages are back, and the blank tab that a new web view starts with is gone");
    assert_eq!(front, 1, "the page that was in front is in front");
    assert!(cx.update(|cx| ws.read(cx).giving.pages_asleep.is_none()), "nothing waits any more");
    assert_eq!(cx.update(|cx| ws.read(cx).browser_pages_saved()), Some(kept), "and a window that is closed now keeps the same pages");
}

#[gpui_kit::test]
fn a_page_that_did_not_load_comes_back_as_that_page_and_not_as_nothing(cx: &mut TestAppContext) {
    let kept = pages(&["https://a.example/", "http://127.0.0.1:8939/"], 1);
    let (_guard, handle, ws, _) = with_pages_restored(cx, &kept);
    let tab = cx.update(|cx| ws.read(cx).native_tab().expect("a tab is in front").id);
    assert_eq!(cx.update(|cx| ws.read(cx).native_tab().map(|tab| tab.page.url.clone())), Some("http://127.0.0.1:8939/".to_string()), "the tab is opened at the address that did not open");
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, Change::Failed("the connection was refused".to_string()), cx)));
    settle(cx, handle);
    let failed = cx.update(|cx| ws.read(cx).native_tab().map(|tab| (tab.page.url.clone(), tab.page.failed.is_some())));
    assert_eq!(failed, Some(("http://127.0.0.1:8939/".to_string(), true)), "the host says it did not load: the page is the failed page, with its address");
}

#[gpui_kit::test]
fn addresses_that_are_no_pages_of_the_web_are_not_opened(cx: &mut TestAppContext) {
    let odd = BrowserPages { urls: vec!["file:///etc/hosts".to_string(), "https://ok.example/".to_string(), "javascript:alert(1)".to_string()], front: 2, ..Default::default() };
    let (_guard, _handle, ws, _) = with_pages_restored(cx, &odd);
    let (urls, front) = urls_of(cx, &ws);
    assert_eq!((urls, front), (vec!["https://ok.example/".to_string()], 0), "only the page of the web is opened, and it is in front");
}

#[gpui_kit::test]
fn a_window_that_has_no_pane_of_the_browser_waits_for_no_pages(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[7801], "shell", window, cx);
        ws
    });
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser_pages_restored(Some(&pages(&["https://a.example/"], 0)))));
    assert!(cx.update(|cx| ws.read(cx).giving.pages_asleep.is_none()), "no pane is the Browser, so no web view will be made to open them");
}

//! A link from outside the bar (a Thread, a localhost pill, a port chip, a menu) never replaces the page that the person has in front: it goes to the tab that already shows the address, else to a
//! blank tab, else to a new one. An address that is typed in the bar replaces the page in front, as it always did.
use super::scene_tests::with_pages_seen;
use super::*;
use crate::workspace::float_window_tests::settle;
use gpui_kit::{AnyWindowHandle, TestAppContext};

fn tab(id: TabId, url: &str, loading: bool) -> NativeTab {
    NativeTab { id, page: PageState { url: url.to_string(), loading, ..PageState::default() }, own_blank: url.is_empty(), scope: None, width: Default::default() }
}

#[test]
fn the_same_address_is_found_whatever_the_case_of_its_host_a_default_port_or_a_bare_slash() {
    assert!(same_address("https://example.com", "https://example.com/"));
    assert!(same_address("HTTPS://Example.COM/a", "https://example.com/a"));
    assert!(same_address("http://localhost:80/x", "http://localhost/x"));
    assert!(same_address("https://example.com:443", "https://example.com/"));
    assert!(same_address("  https://example.com/a?b=1#c  ", "https://example.com/a?b=1#c"));
    assert!(!same_address("http://example.com/", "https://example.com/"), "a page on http is not the page on https");
    assert!(!same_address("https://example.com/a", "https://example.com/b"));
    assert!(!same_address("https://example.com/a", "https://example.com/a#top"), "an address with another anchor is another place on the page");
    assert!(!same_address("http://localhost:3000/", "http://localhost:3001/"));
    assert!(!same_address("", ""), "nothing is not an address that a tab shows");
}

#[test]
fn a_link_goes_to_the_tab_that_shows_it_else_to_a_blank_tab_else_to_a_new_one() {
    let tabs = vec![tab(1, "https://a.example/", false), tab(2, "https://b.example/x", false), tab(3, "", false)];
    assert_eq!(tab_for_link(&tabs, 1, "https://b.example/x"), LinkTab::Show(2), "the tab that shows the address comes to the front");
    assert_eq!(tab_for_link(&tabs, 2, "https://a.example"), LinkTab::Show(1));
    assert_eq!(tab_for_link(&tabs, 1, "https://c.example/"), LinkTab::Load(3), "no tab has it, and a blank one takes it");
    let full = vec![tab(1, "https://a.example/", false), tab(2, "https://b.example/x", true)];
    assert_eq!(tab_for_link(&full, 1, "https://c.example/"), LinkTab::New, "the pages that are open are kept, and the link is a tab of its own");
    assert_eq!(tab_for_link(&full, 2, "https://c.example/"), LinkTab::New, "a page that is still loading is a page");
    assert_eq!(tab_for_link(&[], 1, "https://c.example/"), LinkTab::New);
}

#[test]
fn the_tab_in_front_is_looked_at_first_and_a_page_that_did_not_load_is_loaded_again() {
    let twice = vec![tab(1, "https://a.example/", false), tab(2, "https://a.example/", false)];
    assert_eq!(tab_for_link(&twice, 2, "https://a.example/"), LinkTab::Show(2), "the one in front, where two show the address");
    assert_eq!(tab_for_link(&twice, 1, "https://a.example/"), LinkTab::Show(1));
    let mut broken = vec![tab(1, "https://a.example/", false), tab(2, "http://localhost:3000/", false)];
    broken[1].page.failed = Some("The connection was refused".to_string());
    assert_eq!(tab_for_link(&broken, 1, "http://localhost:3000"), LinkTab::Load(2), "the dev server may be up now: the tab that said it was not is asked again");
}

fn pages(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> (Vec<String>, String) {
    cx.update(|cx| {
        let ws = ws.read(cx);
        let native = ws.browser.native.as_ref().expect("the pages are there");
        (native.tabs.iter().map(|tab| tab.page.url.clone()).collect(), ws.native_tab().map(|tab| tab.page.url.clone()).unwrap_or_default())
    })
}

fn link(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, url: &str) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_open_link(url.to_string(), window, cx))).expect("the window is open");
    settle(cx, handle);
}

#[gpui_kit::test]
fn a_link_leaves_the_page_in_front_and_a_typed_address_replaces_it(cx: &mut TestAppContext) {
    let (_guard, handle, ws, went) = with_pages_seen(cx, &[]);
    let first = "https://example.com/";
    assert_eq!(pages(cx, &ws), (vec![first.to_string()], first.to_string()), "the window starts on one page");

    link(cx, handle, &ws, "https://docs.example.org/guide");
    let (urls, front) = pages(cx, &ws);
    assert_eq!(urls.len(), 2, "the page the person was on is still a tab: {urls:?}");
    assert_eq!(urls[0], first);
    assert_eq!(front, "https://docs.example.org/guide", "and the link is the tab in front");

    link(cx, handle, &ws, "https://example.com");
    let (urls, front) = pages(cx, &ws);
    assert_eq!((urls.len(), front.as_str()), (2, first), "an address that a tab shows brings that tab to the front and makes no other");

    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_open_tab(None, window, cx))).expect("the window is open");
    settle(cx, handle);
    link(cx, handle, &ws, "https://news.example/today");
    let (urls, front) = pages(cx, &ws);
    assert_eq!(urls.len(), 3, "the blank tab took the link, and no fourth tab was made: {urls:?}");
    assert_eq!(front, "https://news.example/today");
    assert_eq!(went.to.borrow().last().map(String::as_str), Some("https://news.example/today"), "the web view was told to go to it in that tab");

    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_navigate("https://typed.example/".to_string(), window, cx))).expect("the window is open");
    settle(cx, handle);
    let (urls, front) = pages(cx, &ws);
    assert_eq!(urls.len(), 3, "a typed address makes no tab: {urls:?}");
    assert_eq!(front, "https://typed.example/", "it replaces the page in front");
}

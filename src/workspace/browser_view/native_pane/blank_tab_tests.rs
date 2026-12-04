//! A new blank tab and the web view: the blank page that the host loads into it for itself is no page on its way, so the view is not put in front of the window's empty page while it loads
//! (the white block that a new tab showed for a moment), and the tab is a page's again when an address is typed or a page says it is at one. A window of the test platform with a stand-in for
//! the system's web view that keeps where the page's container was put.
use super::scene_tests::with_pages_seen;
use super::*;
use crate::browser::native::model::Change;
use crate::workspace::float_window_tests::settle;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// A new tab with nothing in it, in front: what the button for a new tab opens (the scene's own first tab is at an address).
fn open_blank(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_open_tab(None, window, cx))).expect("the window is open");
    settle(cx, handle);
}

/// The front tab's id and whether the pane takes its page for blank (nothing to draw), as the card reads it.
fn front(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> (TabId, bool, bool) {
    cx.update(|cx| {
        let tab = ws.read(cx).native_tab().expect("the pane has a tab in front");
        (tab.id, is_blank(&tab.page), tab.page.loading)
    })
}

#[gpui_kit::test]
fn the_blank_page_that_a_new_tab_loads_for_itself_does_not_bring_the_web_view_in_front_of_the_empty_page(cx: &mut TestAppContext) {
    let (_guard, handle, ws, went) = with_pages_seen(cx, &[]);
    open_blank(cx, handle, &ws);
    let (tab, blank, _) = front(cx, &ws);
    assert!(blank, "a new tab is blank");
    // What a web view says as it loads the blank page that it was given: it loads, it is at no address, it stops.
    for change in [Change::Url("about:blank".to_string()), Change::Loading(true)] {
        cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, change, cx)));
        settle(cx, handle);
        let (_, blank, loading) = front(cx, &ws);
        assert!(blank && !loading, "its own blank page loading is no page on its way: blank {blank}, loading {loading}");
        assert!(went.placed.borrow().last().cloned().flatten().is_none(), "and the web view is not put in the window over the empty page: {:?}", went.placed.borrow().last());
    }
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, Change::Loading(false), cx)));
    settle(cx, handle);
    assert!(front(cx, &ws).1, "the page that is loaded is blank still");
}

#[gpui_kit::test]
fn an_address_typed_in_a_blank_tab_brings_the_web_view_and_what_it_says_of_loading_is_taken_from_then_on(cx: &mut TestAppContext) {
    let (_guard, handle, ws, went) = with_pages_seen(cx, &[]);
    open_blank(cx, handle, &ws);
    let (tab, blank, _) = front(cx, &ws);
    assert!(blank, "a new tab is blank");
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_navigate("https://example.com/".to_string(), window, cx))).expect("the window is open");
    settle(cx, handle);
    let (_, blank, loading) = front(cx, &ws);
    assert!(!blank && loading, "an address typed is a page on its way at once: blank {blank}, loading {loading}");
    assert!(went.placed.borrow().last().cloned().flatten().is_some(), "and the web view is put in the window for it");
    // The tab's own blank page is let go of: the words of the web view are taken as they come, the end of a load as well as its start.
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, Change::Loading(false), cx)));
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, Change::Loading(true), cx)));
    assert_eq!(front(cx, &ws), (tab, false, true), "a load that starts after the address is typed is a load");
}

#[gpui_kit::test]
fn a_tab_that_is_opened_at_an_address_takes_every_word_of_its_page_and_a_blank_tab_goes_on_when_a_page_says_where_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _) = with_pages_seen(cx, &[]);
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_open_tab(Some("https://example.com/".to_string()), window, cx))).expect("the window is open");
    let (tab, blank, loading) = front(cx, &ws);
    assert!(!blank && loading, "a tab opened at an address is a page on its way");
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, Change::Loading(false), cx)));
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, Change::Loading(true), cx)));
    assert!(front(cx, &ws).2, "a tab that never was blank takes the start of a load");

    // A blank tab whose web view says that it is at an address (a page that the tab was taken to by something that is not the address field) is a page's from then on.
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_open_tab(None, window, cx))).expect("the window is open");
    let (second, blank, _) = front(cx, &ws);
    assert!(blank, "the new tab is blank");
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(second, Change::Loading(true), cx)));
    assert!(!front(cx, &ws).2, "its own page's load is not taken");
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(second, Change::Url("https://example.org/".to_string()), cx)));
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(second, Change::Loading(true), cx)));
    assert_eq!(front(cx, &ws), (second, false, true), "a tab that is at an address takes the load that follows");
}

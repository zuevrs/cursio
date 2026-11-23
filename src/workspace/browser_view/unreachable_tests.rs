//! An address that cannot be reached says so (his A1039d, 2026-11-21: typing `127.0.0.1:8939` with nothing listening emptied the field and left `Open a page` in the page's place). The
//! web view says its page is blank after a first load that failed, so the Mac's delegate tells the address that failed and why (`Change::Url`, `Change::Failed`, in the words of
//! `io_words`), and the window keeps that address in the field and says `Can't reach 127.0.0.1:8939` with the reason in the page's place, and `Try again`, which asks for the same
//! address. These tests say to the window what the delegate says, in the order it says it, in a window with a stand-in for the system's web view that notes where it is sent; the delegate's
//! own words are pinned in `src/browser/native/macos.rs`, and what a real web view does after a refused connection is looked at in a real window, which the kit cannot show.
use super::head_like_thread_tests::{frames, native_browser_with};
use super::native_pane::{capital, host_of, unreachable_title};
use super::*;
use crate::browser::native::model::{Change, TabId};
use crate::browser::native::{Go, Host};
use crate::workspace::popover_kit as kit;
use gpui_kit::{Bounds, Pixels, TestAppContext};
use std::cell::RefCell;

/// A host that does nothing and notes where the window sends a page.
pub(super) struct Noting(pub(super) Rc<RefCell<Vec<Go>>>);

impl Host for Noting {
    fn place(&self, _window: &mut Window, _bounds: Option<Bounds<Pixels>>) {}
    fn open(&self, _tab: TabId, _url: &str) -> Result<(), String> {
        Ok(())
    }
    fn select(&self, _tab: TabId) {}
    fn close(&self, _tab: TabId) {}
    fn go(&self, _tab: TabId, to: Go) {
        self.0.borrow_mut().push(to);
    }
    fn zoom(&self, _tab: TabId, _zoom: f64) {}
    fn find(&self, _tab: TabId, _text: &str, _backwards: bool) {}
    fn script(&self, _tab: TabId, _source: &str) {}
    fn inspect(&self, _tab: TabId) -> bool {
        false
    }
    fn focus(&self, _on: bool) {}
    fn has_focus(&self) -> bool {
        false
    }
    fn clear_data(&self) {}
}

const ADDRESS: &str = "http://127.0.0.1:8939/";
const REFUSED: &str = "the connection was refused";

/// What the delegate of the Mac's web view tells after a load of `ADDRESS` that nothing answers, in its order: the load begins, the address that failed and why, and then the web view's own
/// say of its page, which is blank because it never had one.
fn the_page_refuses(cx: &mut TestAppContext, ws: &Entity<Workspace>, tab: TabId) {
    for change in [Change::Loading(true), Change::Url(ADDRESS.to_string()), Change::Failed(REFUSED.to_string()), Change::Url(String::new()), Change::Loading(false)] {
        cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, change, cx)));
    }
}

fn the_tab(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> TabId {
    cx.update(|cx| ws.read(cx).native_tab().expect("a tab").id)
}

#[test]
fn the_host_that_could_not_be_reached_is_named_with_its_port_and_the_reason_starts_with_a_capital() {
    assert_eq!(host_of("http://127.0.0.1:8939/"), "127.0.0.1:8939");
    assert_eq!(host_of("https://example.com/a/b?c=d#e"), "example.com");
    assert_eq!(host_of("http://user:pw@host.test:81/x"), "host.test:81", "what stands before an @ is nobody's business here");
    assert_eq!(host_of("about:blank"), "");
    assert_eq!(host_of(""), "");
    assert_eq!(unreachable_title("http://127.0.0.1:8939/"), "Can't reach 127.0.0.1:8939");
    assert_eq!(unreachable_title("about:blank"), "This page could not be opened", "an address with no host is said plainly");
    assert_eq!(capital("the connection was refused"), "The connection was refused");
    assert_eq!(capital("it took too long"), "It took too long");
    assert_eq!(capital(""), "");
}

#[gpui_kit::test]
fn an_address_that_cannot_be_reached_stays_in_the_field_and_the_page_says_why(cx: &mut TestAppContext) {
    let sent = Rc::new(RefCell::new(Vec::new()));
    let ((_guard, handle, ws), _pane) = native_browser_with(cx, Rc::new(Noting(sent)));
    let tab = the_tab(cx, &ws);
    the_page_refuses(cx, &ws, tab);
    frames(cx, handle);
    cx.update(|cx| {
        let ws = ws.read(cx);
        let page = &ws.native_tab().expect("a tab").page;
        assert_eq!(page.url, ADDRESS, "the address that failed is the page's, not the blank page that the web view says it has");
        assert_eq!(page.failed.as_deref(), Some(REFUSED), "and the reason is kept");
        assert!(!page.loading);
        assert_eq!(shown_address(&ws.browser.at.url), "127.0.0.1:8939", "the field says what was typed");
        assert!(!ws.browser_page_ready(), "a page that is not there is not one to pick from");
    });
    let said = kit::spots(cx, handle, "state-native-failed");
    assert!(said.contains_key("state-native-failed"), "the page's place says what happened: {:?}", said.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_blank_address_that_comes_after_the_failure_does_not_take_the_address_or_the_failure_away(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), _pane) = native_browser_with(cx, Rc::new(Noting(Rc::default())));
    let tab = the_tab(cx, &ws);
    the_page_refuses(cx, &ws, tab);
    for blank in ["", "about:blank"] {
        cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, Change::Url(blank.to_string()), cx)));
    }
    frames(cx, handle);
    cx.update(|cx| {
        let page = &ws.read(cx).native_tab().expect("a tab").page;
        assert_eq!((page.url.as_str(), page.failed.as_deref()), (ADDRESS, Some(REFUSED)));
    });
    assert!(kit::spots(cx, handle, "state-native-failed").contains_key("state-native-failed"));
}

#[gpui_kit::test]
fn try_again_asks_for_the_same_address_and_a_load_that_begins_takes_the_failure_away(cx: &mut TestAppContext) {
    let sent = Rc::new(RefCell::new(Vec::new()));
    let ((_guard, handle, ws), _pane) = native_browser_with(cx, Rc::new(Noting(sent.clone())));
    let tab = the_tab(cx, &ws);
    the_page_refuses(cx, &ws, tab);
    frames(cx, handle);
    kit::click(cx, handle, "native-", "native-try-again");
    assert_eq!(sent.borrow().last(), Some(&Go::Url(ADDRESS.to_string())), "a reload of a page that never was would do nothing: the address is asked for again");
    // The load begins: the failure of the one before is over, and the page's place is the page's again.
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, Change::Loading(true), cx)));
    frames(cx, handle);
    cx.update(|cx| assert_eq!(ws.read(cx).native_tab().expect("a tab").page.failed, None));
    assert!(kit::spots(cx, handle, "state-native-failed").is_empty(), "the page's place says nothing of a failure that is over");
}

#[gpui_kit::test]
fn a_failure_with_no_address_of_its_own_says_it_plainly_over_the_page_that_stood(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), _pane) = native_browser_with(cx, Rc::new(Noting(Rc::default())));
    let tab = the_tab(cx, &ws);
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, Change::Failed("it took too long".to_string()), cx)));
    frames(cx, handle);
    cx.update(|cx| {
        let page = &ws.read(cx).native_tab().expect("a tab").page;
        assert_eq!(page.url, "https://example.com/", "no address came with the failure: the page's own stays");
        assert_eq!(page.failed.as_deref(), Some("it took too long"));
    });
    assert!(kit::spots(cx, handle, "state-native-failed").contains_key("state-native-failed"));
}

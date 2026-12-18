//! The system's web view let go of for want of memory, and its pages opened again when the Browser is shown (`sleep.rs`). The window is GPUI's test platform, the web view is a stand-in that
//! writes down what it was told, and the time and the system's word are the test's own: nothing waits and nothing asks the machine how short of memory it is.

use super::scene_tests::with_pages_seen;
use super::*;
use crate::workspace::memory_notice::SleepingPages;
use gpui_kit::{AnyWindowHandle, Bounds, Pixels, TestAppContext};
use std::cell::RefCell;

/// What a web view was told, in the order it was told.
#[derive(Default)]
pub(super) struct Told {
    opened: RefCell<Vec<(TabId, String)>>,
    selected: RefCell<Vec<TabId>>,
    closed: RefCell<Vec<TabId>>,
    /// An address that this web view will not open.
    refuses: RefCell<Option<String>>,
}

struct Pages(Rc<Told>);

impl Host for Pages {
    fn place(&self, _window: &mut Window, _bounds: Option<Bounds<Pixels>>) {}
    fn open(&self, tab: TabId, url: &str) -> Result<(), String> {
        if self.0.refuses.borrow().as_deref() == Some(url) {
            return Err("this web view does not open it".to_string());
        }
        self.0.opened.borrow_mut().push((tab, url.to_string()));
        Ok(())
    }
    fn select(&self, tab: TabId) {
        self.0.selected.borrow_mut().push(tab);
    }
    fn close(&self, tab: TabId) {
        self.0.closed.borrow_mut().push(tab);
    }
    fn go(&self, _tab: TabId, _to: Go) {}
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

pub(super) const FIRST: &str = "https://example.com/";
pub(super) const SECOND: &str = "https://a.example/";
pub(super) const THIRD: &str = "https://b.example/";

pub(super) fn secs(count: u64) -> Duration {
    Duration::from_secs(count)
}

/// A window whose Browser has three pages open, the second in front, with the Browser's tab in front of the window.
pub(super) fn with_three_pages(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, ws, _told) = with_pages_seen(cx, &[]);
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                ws.native_open_tab(Some(SECOND.to_string()), window, cx);
                ws.native_open_tab(Some(THIRD.to_string()), window, cx);
                ws.native_select_tab(2, window, cx);
            })
        })
        .expect("the window is open");
    (guard, handle, ws)
}

/// The Browser's tab is in front of the window (`true`), or the first tab, which is a shell's, is.
pub(super) fn browser_in_front(cx: &mut TestAppContext, ws: &Entity<Workspace>, front: bool) {
    cx.update(|cx| ws.update(cx, |ws, _| ws.active = usize::from(front)));
}

/// The window's look at its panes, at `now`: it times how long the Browser has been out of view.
fn look(cx: &mut TestAppContext, ws: &Entity<Workspace>, now: Instant) {
    cx.update(|cx| ws.update(cx, |ws, _| ws.memory_tick(now)));
}

/// The system is short of memory: whether the web view was let go of, if the Browser has been out of view for `hidden_for` as of `now`.
fn sleeps(cx: &mut TestAppContext, ws: &Entity<Workspace>, hidden_for: Duration, now: Instant) -> bool {
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_sleep_for_memory(hidden_for, now, cx)))
}

pub(super) fn held(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    cx.update(|cx| ws.read(cx).native_active())
}

/// The pages that were kept when the web view was let go of.
pub(super) fn asleep(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<SleepingPages> {
    cx.update(|cx| ws.read(cx).giving.pages_asleep.clone())
}

/// The addresses of the tabs of the web view, and the address of the one in front.
pub(super) fn tabs(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> (Vec<String>, Option<String>) {
    cx.update(|cx| {
        let ws = ws.read(cx);
        let native = ws.browser.native.as_ref().expect("the web view is made");
        (native.tabs.iter().map(|tab| tab.page.url.clone()).collect(), ws.native_tab().map(|tab| tab.page.url.clone()))
    })
}

/// A web view is made again, as the first frame that draws the Browser makes it (`native_follow_pages`), but with a stand-in that writes down what it is told.
pub(super) fn made_again(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, told: &Rc<Told>) {
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                let (wake, woken) = futures::channel::mpsc::unbounded::<()>();
                ws.native_begin(Rc::new(Pages(told.clone())), Events::new(wake), woken, Visited::default(), window, cx);
            })
        })
        .expect("the window is open");
}

#[gpui_kit::test]
fn a_web_view_that_is_in_front_is_never_let_go_of_whatever_the_system_says(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = with_three_pages(cx);
    let now = Instant::now();
    look(cx, &ws, now);
    assert!(!sleeps(cx, &ws, Duration::ZERO, now + secs(600)), "a Browser in front is being looked at");
    assert!(held(cx, &ws), "its web view is still there");
    assert_eq!(asleep(cx, &ws), None, "and nothing was kept");
}

#[gpui_kit::test]
fn a_web_view_out_of_view_is_let_go_of_at_once_where_no_wait_is_asked_and_its_pages_are_kept_in_order(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = with_three_pages(cx);
    browser_in_front(cx, &ws, false);
    let now = Instant::now();
    assert!(sleeps(cx, &ws, Duration::ZERO, now), "the system is about to end programs: no wait for a web view that nobody sees");
    assert!(!held(cx, &ws), "the web view is gone");
    assert_eq!(
        asleep(cx, &ws),
        Some(SleepingPages { urls: vec![FIRST.to_string(), SECOND.to_string(), THIRD.to_string()], front: 1, ..Default::default() }),
        "the pages are kept as addresses, in the order of the tabs, and the place of the one that was in front"
    );
    assert!(!sleeps(cx, &ws, Duration::ZERO, now), "there is no web view to let go of the second time");
}

#[gpui_kit::test]
fn the_first_word_of_trouble_waits_until_the_browser_has_been_out_of_view_for_two_minutes(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = with_three_pages(cx);
    let start = Instant::now();
    look(cx, &ws, start);
    browser_in_front(cx, &ws, false);
    look(cx, &ws, start + secs(1));
    assert!(!sleeps(cx, &ws, secs(120), start + secs(100)), "the Browser went out of view a minute and a half ago");
    assert!(held(cx, &ws));
    assert!(sleeps(cx, &ws, secs(120), start + secs(125)), "two minutes after the look that saw it go");
    assert!(!held(cx, &ws));
}

#[gpui_kit::test]
fn a_look_at_the_browser_begins_the_count_of_its_time_out_of_view_again(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = with_three_pages(cx);
    let start = Instant::now();
    browser_in_front(cx, &ws, false);
    look(cx, &ws, start);
    // The person is back at the Browser for a moment, and leaves it again.
    browser_in_front(cx, &ws, true);
    look(cx, &ws, start + secs(100));
    browser_in_front(cx, &ws, false);
    look(cx, &ws, start + secs(110));
    assert!(!sleeps(cx, &ws, secs(120), start + secs(200)), "it has been out of view for ninety seconds, not for the three minutes since the first time");
    assert!(sleeps(cx, &ws, secs(120), start + secs(231)), "two minutes after the second time it went");
}

#[gpui_kit::test]
fn the_pages_open_again_in_their_order_with_the_one_that_was_in_front_in_front_when_the_web_view_is_made_again(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_three_pages(cx);
    browser_in_front(cx, &ws, false);
    assert!(sleeps(cx, &ws, Duration::ZERO, Instant::now()));

    // The person goes back to the Browser: the first frame that draws it makes a web view again.
    browser_in_front(cx, &ws, true);
    let told = Rc::new(Told::default());
    made_again(cx, handle, &ws, &told);
    assert_eq!(
        tabs(cx, &ws),
        (vec![FIRST.to_string(), SECOND.to_string(), THIRD.to_string()], Some(SECOND.to_string())),
        "the three pages are tabs again, in their order, and the second is in front: no blank tab is left over"
    );
    let opened: Vec<String> = told.opened.borrow().iter().map(|(_, url)| url.clone()).collect();
    assert_eq!(opened, ["", FIRST, SECOND, THIRD], "a new web view starts with a blank tab, and the pages are opened after it");
    assert_eq!(told.closed.borrow().len(), 1, "the blank tab is closed");
    assert_eq!(asleep(cx, &ws), None, "the pages are opened once");
}

#[gpui_kit::test]
fn a_browser_that_held_only_blank_tabs_comes_back_with_one_blank_tab(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _told) = with_pages_seen(cx, &[]);
    // The one tab goes blank: a person who opened a tab and typed nothing.
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(1, model::Change::Url(String::new()), cx)));
    browser_in_front(cx, &ws, false);
    assert!(sleeps(cx, &ws, Duration::ZERO, Instant::now()), "the web view goes all the same");
    assert_eq!(asleep(cx, &ws), Some(SleepingPages::default()), "a blank tab has no page to open again, but the web view was let go of");

    browser_in_front(cx, &ws, true);
    let told = Rc::new(Told::default());
    made_again(cx, handle, &ws, &told);
    assert_eq!(tabs(cx, &ws).0, [""], "one blank tab, as a new Browser has");
    assert!(told.closed.borrow().is_empty(), "and none is closed");
}

#[gpui_kit::test]
fn a_page_that_the_new_web_view_will_not_open_is_left_out_and_the_rest_come_back(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_three_pages(cx);
    browser_in_front(cx, &ws, false);
    assert!(sleeps(cx, &ws, Duration::ZERO, Instant::now()));
    browser_in_front(cx, &ws, true);
    let told = Rc::new(Told::default());
    *told.refuses.borrow_mut() = Some(SECOND.to_string());
    made_again(cx, handle, &ws, &told);
    assert_eq!(tabs(cx, &ws).0, [FIRST, THIRD], "the page that was refused is not a tab");
    assert!(tabs(cx, &ws).1.is_some(), "and one of the pages that were opened is in front");
}

const OPENED: &str = "https://c.example/";

#[gpui_kit::test]
fn a_browser_that_was_showing_the_agents_browser_keeps_its_web_view(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = with_three_pages(cx);
    // An agent opened a page while the person was elsewhere: the pane shows the agent's browser, with the person's pages kept behind it.
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_agent_opened(cx)));
    browser_in_front(cx, &ws, false);
    assert!(!sleeps(cx, &ws, Duration::ZERO, Instant::now()), "what would come back is the person's pages, and the pane was on the agent's");
    assert!(held(cx, &ws), "the web view is still there");
    assert_eq!(asleep(cx, &ws), None, "and nothing was kept");
}

#[gpui_kit::test]
fn the_tab_of_the_browser_keeps_the_name_of_its_page_while_the_pages_are_away(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = with_three_pages(cx);
    let name = |cx: &mut TestAppContext| cx.update(|cx| (ws.read(cx).browser_name(), ws.read(cx).browser_page_url().to_string()));
    let before = name(cx);
    assert_eq!(before.1, SECOND, "the page in front is where the window reads the address of the Browser");
    browser_in_front(cx, &ws, false);
    assert!(sleeps(cx, &ws, Duration::ZERO, Instant::now()));
    assert_eq!(name(cx), before, "the tab is called what it was called");
}

#[gpui_kit::test]
fn an_address_typed_while_the_web_view_is_let_go_of_takes_the_place_of_the_page_in_front_and_is_not_sent_to_the_pictures(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_three_pages(cx);
    browser_in_front(cx, &ws, false);
    assert!(sleeps(cx, &ws, Duration::ZERO, Instant::now()));
    // The bar brings the Browser to the front and opens its address before any frame has drawn the pane.
    browser_in_front(cx, &ws, true);
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.browser_navigate_url(OPENED.to_string(), By::Typing, window, cx))).expect("the window is open");
    assert!(cx.update(|cx| ws.read(cx).browser.pending.is_none()), "nothing was kept for the browser of the pictures to open");
    assert!(!held(cx, &ws), "the web view is made by the frame that draws the Browser, and not by an address");
    assert_eq!(
        asleep(cx, &ws),
        Some(SleepingPages { urls: vec![FIRST.to_string(), OPENED.to_string(), THIRD.to_string()], front: 1, ..Default::default() }),
        "the address took the place of the page that was in front"
    );

    let told = Rc::new(Told::default());
    made_again(cx, handle, &ws, &told);
    assert_eq!(
        tabs(cx, &ws),
        (vec![FIRST.to_string(), OPENED.to_string(), THIRD.to_string()], Some(OPENED.to_string())),
        "and it is the page in front when the pages are back"
    );
}

// MENDED to the new fact: a link of a Thread used to take the place of the page in front, as a typed address does (the test above); it is a page of its own now, after the others, and the page that
// was in front is kept.
#[gpui_kit::test]
fn a_link_opened_while_the_web_view_is_let_go_of_is_a_page_after_the_others_and_the_page_in_front_is_kept(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_three_pages(cx);
    browser_in_front(cx, &ws, false);
    assert!(sleeps(cx, &ws, Duration::ZERO, Instant::now()));
    // A link of a Thread brings the Browser to the front and opens its address before any frame has drawn the pane.
    browser_in_front(cx, &ws, true);
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.browser_navigate_url(OPENED.to_string(), By::Link, window, cx))).expect("the window is open");
    assert!(cx.update(|cx| ws.read(cx).browser.pending.is_none()), "nothing was kept for the browser of the pictures to open");
    assert!(!held(cx, &ws), "the web view is made by the frame that draws the Browser, and not by an address");
    assert_eq!(
        asleep(cx, &ws),
        Some(SleepingPages { urls: vec![FIRST.to_string(), SECOND.to_string(), THIRD.to_string(), OPENED.to_string()], front: 3, ..Default::default() }),
        "the link is a page of its own, and the one in front is kept"
    );

    let told = Rc::new(Told::default());
    made_again(cx, handle, &ws, &told);
    assert_eq!(
        tabs(cx, &ws),
        (vec![FIRST.to_string(), SECOND.to_string(), THIRD.to_string(), OPENED.to_string()], Some(OPENED.to_string())),
        "and it is the page in front when the pages are back"
    );
}

#[gpui_kit::test]
fn a_link_to_a_page_that_was_open_when_the_web_view_was_let_go_of_brings_that_page_to_the_front(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_three_pages(cx);
    browser_in_front(cx, &ws, false);
    assert!(sleeps(cx, &ws, Duration::ZERO, Instant::now()));
    browser_in_front(cx, &ws, true);
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.browser_navigate_url(THIRD.to_string(), By::Link, window, cx))).expect("the window is open");
    assert_eq!(
        asleep(cx, &ws),
        Some(SleepingPages { urls: vec![FIRST.to_string(), SECOND.to_string(), THIRD.to_string()], front: 2, ..Default::default() }),
        "no page is added: the one that shows the address is the one in front"
    );
}

#[gpui_kit::test]
fn the_first_address_of_a_window_that_never_drew_the_browser_is_the_first_page_of_its_new_web_view_and_is_not_sent_to_the_pictures(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _told) = with_pages_seen(cx, &[]);
    // A window whose Browser was never drawn: the file wants the person's pages (the window knew it from its first frame) and no web view has been made yet. The test window has a stand-in view
    // to let go of, so it goes in the same turn as the address, before any frame has drawn the pane (a frame here would try to make a real view, which a test window cannot).
    // The `Open` chip of a Thread's local server makes the pane and opens its address in one turn of the window too.
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                ws.native_stop(cx);
                assert!(ws.browser.native.is_none() && ws.giving.pages_asleep.is_none(), "no web view, and nothing kept: the case is the very first one");
                ws.browser_navigate_url(OPENED.to_string(), By::Link, window, cx);
            })
        })
        .expect("the window is open");
    assert!(cx.update(|cx| ws.read(cx).browser.pending.is_none()), "nothing was kept for the browser of the pictures to open: it was, and the pane stood on a blank page");
    assert_eq!(asleep(cx, &ws), Some(SleepingPages { urls: vec![OPENED.to_string()], front: 0, ..Default::default() }), "the address waits for the web view as the one page of it");

    let told = Rc::new(Told::default());
    made_again(cx, handle, &ws, &told);
    assert_eq!(tabs(cx, &ws), (vec![OPENED.to_string()], Some(OPENED.to_string())), "the first frame that draws the Browser makes the view and the page is the one in front, with no blank tab beside it");
    // The view starts with a blank tab of its own, which it opens first and the page then replaces.
    assert_eq!(told.opened.borrow().iter().map(|(_, url)| url.as_str()).filter(|url| !url.is_empty()).collect::<Vec<_>>(), [OPENED], "and the view was told to open it");
    assert_eq!(asleep(cx, &ws), None, "nothing is left waiting");
}

#[gpui_kit::test]
fn an_address_opened_where_nothing_was_let_go_of_is_left_to_the_pages_that_are_there(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = with_three_pages(cx);
    assert!(!cx.update(|cx| ws.update(cx, |ws, _| ws.native_asleep_takes(OPENED, By::Link))), "the web view is there: the address is for it");
    assert_eq!(asleep(cx, &ws), None);
}

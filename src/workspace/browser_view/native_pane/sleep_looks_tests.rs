//! How a tab was looked at, its zoom and its width, comes back with its page: when the system's web view is let go of for want of memory and made again, and when the window starts again with the pages that
//! its layout kept (`sleep.rs`). A look is the tab's own, so each tab gets back the one it had and none gets another's. The window is GPUI's test platform and the web view is a stand-in that writes down
//! the zooms it was told; nothing waits and nothing asks the machine how short of memory it is.

use super::scene_tests::{with_pages_restored, with_pages_seen};
use super::sleep_tests::{FIRST, SECOND, THIRD, asleep, browser_in_front};
use super::*;
use crate::browser::native::width::PageWidth;
use crate::config::{BrowserPages, PageLook};
use gpui_kit::{AnyWindowHandle, Bounds, Pixels, TestAppContext};
use std::cell::RefCell;

const LINKED: &str = "https://d.example/";

/// What a web view that was made again was told: the zoom of each tab, in the order they were told.
#[derive(Default)]
struct Wake {
    zoomed: RefCell<Vec<(TabId, f64)>>,
}

struct Again(Rc<Wake>);

impl Host for Again {
    fn place(&self, _window: &mut Window, _bounds: Option<Bounds<Pixels>>) {}
    fn open(&self, _tab: TabId, _url: &str) -> Result<(), String> {
        Ok(())
    }
    fn select(&self, _tab: TabId) {}
    fn close(&self, _tab: TabId) {}
    fn go(&self, _tab: TabId, _to: Go) {}
    fn zoom(&self, tab: TabId, zoom: f64) {
        self.0.zoomed.borrow_mut().push((tab, zoom));
    }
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

/// The look of a page that was zoomed to `zoom` per cent and narrowed to `width` CSS pixels.
fn look(zoom: u32, width: u32) -> PageLook {
    PageLook { zoom: Some(zoom), width: Some(width) }
}

/// What each tab of the web view has of its look, in the order of the tabs: its address, its zoom in per cent and its width in CSS pixels (none for the panel's own).
fn looks(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<(String, u32, Option<u32>)> {
    cx.update(|cx| {
        let native = ws.read(cx).browser.native.as_ref().expect("the web view is made");
        native.tabs.iter().map(|tab| (tab.page.url.clone(), model::percent(tab.page.zoom), tab.width.css())).collect()
    })
}

fn tab_ids_now(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<TabId> {
    cx.update(|cx| ws.read(cx).browser.native.as_ref().map(|native| native.tabs.iter().map(|tab| tab.id).collect()).unwrap_or_default())
}

/// What the three pages that the scene is given have when each has been looked at in its own way: the first zoomed in one step and narrowed to a phone's width, the second left as it opened,
/// the third zoomed out two steps and narrowed to a width that was typed. The second is in front, and the Browser's tab is in front of the window.
fn looked_at(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, ws, _went) = with_pages_seen(cx, &[]);
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                let first = ws.browser.native.as_ref().expect("the web view is made").current;
                ws.native_open_tab(Some(SECOND.to_string()), window, cx);
                let second = ws.browser.native.as_ref().expect("the web view is made").current;
                ws.native_open_tab(Some(THIRD.to_string()), window, cx);
                let third = ws.browser.native.as_ref().expect("the web view is made").current;
                ws.native_select_tab(first, window, cx);
                ws.native_zoom(1, cx);
                assert!(ws.native_set_width(PageWidth::Phone));
                ws.native_select_tab(third, window, cx);
                ws.native_zoom(-1, cx);
                ws.native_zoom(-1, cx);
                assert!(ws.native_set_width(PageWidth::chosen(500)));
                ws.native_select_tab(second, window, cx);
            })
        })
        .expect("the window is open");
    (guard, handle, ws)
}

/// The three looks that `looked_at` gives, as `looks` reads them.
fn three_looks() -> Vec<(String, u32, Option<u32>)> {
    vec![(FIRST.to_string(), 110, Some(390)), (SECOND.to_string(), 100, None), (THIRD.to_string(), 80, Some(500))]
}

fn sleep(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_sleep_for_memory(Duration::ZERO, Instant::now(), cx)))
}

/// A web view is made again, as the first frame that draws the Browser makes it (`native_follow_pages`), with a stand-in that writes down the zooms it is told.
fn again(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) -> Rc<Wake> {
    let told = Rc::new(Wake::default());
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                let (wake, woken) = futures::channel::mpsc::unbounded::<()>();
                ws.native_begin(Rc::new(Again(told.clone())), Events::new(wake), woken, Visited::default(), window, cx);
            })
        })
        .expect("the window is open");
    told
}

#[gpui_kit::test]
fn each_tab_made_again_after_its_web_view_was_let_go_of_has_the_zoom_and_the_width_it_had_and_no_other_tab_has_them(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = looked_at(cx);
    assert_eq!(looks(cx, &ws), three_looks(), "the scene has three tabs, each looked at in its own way");
    // Two rounds: what a tab made again has is kept again when the web view is let go of the second time.
    for round in 1..=2 {
        browser_in_front(cx, &ws, false);
        assert!(sleep(cx, &ws), "round {round}: the web view of a Browser that nobody sees is let go of");
        let kept = asleep(cx, &ws).expect("the pages are kept");
        assert_eq!(kept.looks, vec![look(110, 390), PageLook::default(), look(80, 500)], "round {round}: the looks are kept page by page, with the address of each");
        browser_in_front(cx, &ws, true);
        let told = again(cx, handle, &ws);
        assert_eq!(looks(cx, &ws), three_looks(), "round {round}: each page is open again with its own zoom and its own width");
        let ids = tab_ids_now(cx, &ws);
        assert_eq!(*told.zoomed.borrow(), vec![(ids[0], 1.1), (ids[2], 0.8)], "round {round}: the web view was told the zoom of the two tabs that were zoomed, and nothing for the one that was not");
        assert_eq!(cx.update(|cx| ws.read(cx).native_zoom_head()), "Zoom 100%", "round {round}: the page in front is the one that was in front, and it is as it was");
    }
}

#[gpui_kit::test]
fn a_tab_made_again_goes_on_from_its_own_zoom_and_a_change_of_one_tab_leaves_the_others_as_they_are(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = looked_at(cx);
    browser_in_front(cx, &ws, false);
    assert!(sleep(cx, &ws));
    browser_in_front(cx, &ws, true);
    let _told = again(cx, handle, &ws);
    let ids = tab_ids_now(cx, &ws);
    // A step goes on from the zoom the first tab got back (110 to 125), and the width is the tab's, so a width chosen on the third does not reach the others.
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                ws.native_select_tab(ids[0], window, cx);
                ws.native_zoom(1, cx);
                ws.native_select_tab(ids[2], window, cx);
                assert!(ws.native_set_width(PageWidth::Tablet));
            })
        })
        .expect("the window is open");
    assert_eq!(
        looks(cx, &ws),
        vec![(FIRST.to_string(), 125, Some(390)), (SECOND.to_string(), 100, None), (THIRD.to_string(), 80, Some(768))],
        "only the tabs that were changed have changed, each in what was changed"
    );
}

#[gpui_kit::test]
fn a_link_that_waits_for_the_web_view_is_a_plain_page_and_the_pages_that_were_there_keep_their_looks(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = looked_at(cx);
    browser_in_front(cx, &ws, false);
    assert!(sleep(cx, &ws));
    browser_in_front(cx, &ws, true);
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.browser_navigate_url(LINKED.to_string(), By::Link, window, cx))).expect("the window is open");
    let kept = asleep(cx, &ws).expect("the pages are kept");
    assert_eq!(kept.urls.len(), 4, "the link is a page of its own");
    assert_eq!(kept.looks, vec![look(110, 390), PageLook::default(), look(80, 500), PageLook::default()], "with the look of a new page, and the others keep theirs");
    let told = again(cx, handle, &ws);
    let mut want = three_looks();
    want.push((LINKED.to_string(), 100, None));
    assert_eq!(looks(cx, &ws), want);
    assert_eq!(told.zoomed.borrow().len(), 2, "the page of the link was told no zoom");
}

#[gpui_kit::test]
fn the_layout_keeps_the_look_of_each_tab_with_its_address(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = looked_at(cx);
    let saved = cx.update(|cx| ws.read(cx).browser_pages_saved()).expect("the pages are in the layout");
    assert_eq!(saved.urls, vec![FIRST.to_string(), SECOND.to_string(), THIRD.to_string()]);
    assert_eq!(saved.looks, vec![look(110, 390), PageLook::default(), look(80, 500)], "the layout says how each tab was looked at");
    assert_eq!(saved.front, 1);
    let state = cx.update(|cx| ws.read(cx).state(cx));
    assert_eq!(state.browser_pages, Some(saved), "and it is the layout's key");
}

#[gpui_kit::test]
fn a_window_that_starts_again_opens_each_page_with_the_zoom_and_the_width_it_had_and_keeps_them_for_the_next_start(cx: &mut TestAppContext) {
    let kept = BrowserPages::kept_with(vec![FIRST.to_string(), SECOND.to_string(), THIRD.to_string()], vec![look(110, 390), PageLook::default(), look(80, 500)], 1).expect("pages");
    // The pages open in the web view that the first draw makes, as a web view that was let go of opens them.
    let (_guard, _handle, ws, went) = with_pages_restored(cx, &kept);
    assert_eq!(looks(cx, &ws), three_looks(), "each page is open with its own zoom and width after a restart");
    assert_eq!(*went.zoomed.borrow(), vec![1.1, 0.8], "the web view was told the zoom of the tabs that had one");
    assert_eq!(cx.update(|cx| ws.read(cx).browser_pages_saved()), Some(kept), "and a window that is closed now keeps the same looks, so that a second restart gives them back");
}

#[gpui_kit::test]
fn a_layout_from_before_the_looks_opens_its_pages_as_pages_are_opened(cx: &mut TestAppContext) {
    let older = BrowserPages::kept(vec![FIRST.to_string(), SECOND.to_string()], 0).expect("pages");
    assert!(older.looks.is_empty());
    let (_guard, _handle, ws, went) = with_pages_restored(cx, &older);
    assert_eq!(looks(cx, &ws), vec![(FIRST.to_string(), 100, None), (SECOND.to_string(), 100, None)], "pages as they open");
    assert!(went.zoomed.borrow().is_empty(), "the web view was told no zoom");
}

#[gpui_kit::test]
fn the_look_of_an_address_that_is_no_page_of_the_web_is_left_out_with_it_and_does_not_go_to_the_next_page(cx: &mut TestAppContext) {
    // A layout written by hand: the first address is no page of the web, and the look that follows it is the look of the page that follows.
    let by_hand = BrowserPages { urls: vec!["file:///etc/hosts".to_string(), SECOND.to_string()], front: 1, looks: vec![look(150, 700), look(90, 450)] };
    let (_guard, _handle, ws, _went) = with_pages_restored(cx, &by_hand);
    assert_eq!(looks(cx, &ws), vec![(SECOND.to_string(), 90, Some(450))]);
}

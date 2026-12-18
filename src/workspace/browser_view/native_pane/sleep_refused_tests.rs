//! The pages that a web view held, opened again by a host that will not open one of them (`sleep.rs`): after the web view was let go of for want of memory, and after a restart that read them from the
//! layout. The page that was in front is the page in front, and where that page is the one that was refused the next page that opened is, or the last. Each page that opened has its own address, zoom and
//! width and none has another's, also where several tabs are at the same address. A page that was refused is told of once and is not asked for again. The window is GPUI's test platform and the web view
//! is a stand-in that refuses the asks it is told to; nothing waits and nothing asks the machine how short of memory it is.

use super::scene_tests::with_pages_seen;
use super::sleep_tests::{asleep, browser_in_front};
use super::*;
use crate::browser::native::width::PageWidth;
use gpui_kit::{AnyWindowHandle, Bounds, Pixels, TestAppContext};
use std::cell::RefCell;

const A: &str = "https://a.example/";
const B: &str = "https://b.example/";
const C: &str = "https://c.example/";
const D: &str = "https://d.example/";
const E: &str = "https://e.example/";

/// A page as a test makes it: its address, how many steps its zoom is moved from what pages open at (below 0 is smaller), and the width it is laid out at (none for the panel's own). The pages of a
/// test are all looked at in different ways, so a look that went to another page shows.
type Page = (&'static str, i32, Option<u32>);

const FIVE: [Page; 5] = [(A, 1, Some(390)), (B, -2, Some(500)), (C, 0, Some(768)), (D, 2, None), (E, -1, Some(1024))];

/// The same address in four tabs, each looked at in its own way.
const SAME: [Page; 4] = [(A, 1, Some(390)), (A, -2, Some(500)), (A, 0, Some(768)), (A, 2, None)];

/// A tab as the window has it: its address, its zoom in per cent and its width in CSS pixels (none for the panel's own).
type Looked = (String, u32, Option<u32>);

type Came = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, Rc<Book>);

/// What a web view that was made again was asked, and which of the asks it refuses.
#[derive(Default)]
struct Book {
    /// The address of each ask, in order, refused or not: the first is the blank tab that a new web view starts with.
    asked: RefCell<Vec<String>>,
    /// The asks, counted from the first, that this web view refuses.
    refuses: RefCell<Vec<usize>>,
}

struct Picky(Rc<Book>);

impl Host for Picky {
    fn place(&self, _window: &mut Window, _bounds: Option<Bounds<Pixels>>) {}
    fn open(&self, _tab: TabId, url: &str) -> Result<(), String> {
        let number = self.0.asked.borrow().len();
        self.0.asked.borrow_mut().push(url.to_string());
        if self.0.refuses.borrow().contains(&number) {
            return Err("this web view does not open it".to_string());
        }
        Ok(())
    }
    fn select(&self, _tab: TabId) {}
    fn close(&self, _tab: TabId) {}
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

/// A window whose web view holds these pages, the page `front` in front, each zoomed and laid out as it is given: the Browser's tab is in front of the window.
fn window_with(cx: &mut TestAppContext, pages: &[Page], front: usize) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, ws, _went) = with_pages_seen(cx, &[]);
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                // The scene's own page goes once the pages of the test are open.
                let scene_page = ws.browser.native.as_ref().expect("the web view is made").current;
                for (url, steps, width) in pages {
                    ws.native_open_tab(Some((*url).to_string()), window, cx);
                    for _ in 0..steps.abs() {
                        ws.native_zoom(steps.signum(), cx);
                    }
                    if let Some(css) = width {
                        assert!(ws.native_set_width(PageWidth::chosen(*css)));
                    }
                }
                ws.native_close_tab(scene_page, window, cx);
                let ids: Vec<TabId> = ws.browser.native.as_ref().expect("the web view is made").tabs.iter().map(|tab| tab.id).collect();
                ws.native_select_tab(ids[front], window, cx);
            })
        })
        .expect("the window is open");
    (guard, handle, ws)
}

/// What each tab of the web view has, in the order of the tabs, and the place of the tab in front.
fn looks(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> (Vec<Looked>, Option<usize>) {
    cx.update(|cx| {
        let native = ws.read(cx).browser.native.as_ref().expect("the web view is made");
        let tabs: Vec<Looked> = native.tabs.iter().map(|tab| (tab.page.url.clone(), model::percent(tab.page.zoom), tab.width.css())).collect();
        (tabs, native.tabs.iter().position(|tab| tab.id == native.current))
    })
}

/// The system is short of memory and nobody sees the Browser: its web view is let go of.
fn sleep(cx: &mut TestAppContext, ws: &Entity<Workspace>) {
    browser_in_front(cx, ws, false);
    assert!(cx.update(|cx| ws.update(cx, |ws, cx| ws.native_sleep_for_memory(Duration::ZERO, Instant::now(), cx))), "the web view of a Browser that nobody sees is let go of");
}

/// A web view is made again, as the first frame that draws the Browser makes it (`native_follow_pages`), by a host that refuses these asks (the first is the blank tab that a new web view starts with).
fn again(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, refuses: &[usize]) -> Rc<Book> {
    browser_in_front(cx, ws, true);
    let book = Rc::new(Book::default());
    *book.refuses.borrow_mut() = refuses.to_vec();
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                let (wake, woken) = futures::channel::mpsc::unbounded::<()>();
                ws.native_begin(Rc::new(Picky(book.clone())), Events::new(wake), woken, Visited::default(), window, cx);
            })
        })
        .expect("the window is open");
    book
}

/// A window whose web view holds `pages`, the page `front` in front, is let go of and made again by a host that refuses these places among the pages (the first page is place 0). The tabs that come back are the
/// pages that opened, in their order, each with the address, zoom and width that it had, and the page at place `owed` is in front. Each page was asked for once.
fn comes_back(cx: &mut TestAppContext, pages: &[Page], front: usize, refused: &[usize], owed: usize) -> Came {
    assert!(!refused.contains(&owed), "the page that is owed the front is one that opens");
    let (guard, handle, ws) = window_with(cx, pages, front);
    let before = looks(cx, &ws);
    assert_eq!((before.0.len(), before.1), (pages.len(), Some(front)), "the window holds the pages, with the one asked for in front");
    sleep(cx, &ws);
    let asks: Vec<usize> = refused.iter().map(|place| place + 1).collect();
    let book = again(cx, handle, &ws, &asks);
    let opened: Vec<usize> = (0..pages.len()).filter(|place| !refused.contains(place)).collect();
    let (tabs, in_front) = looks(cx, &ws);
    assert_eq!(tabs, opened.iter().map(|place| before.0[*place].clone()).collect::<Vec<_>>(), "the pages that opened, in their order, each with the look that it had");
    assert_eq!(in_front, opened.iter().position(|place| *place == owed), "the page that was in front is in front, and where it was refused the page that is owed it");
    assert_eq!(book.asked.borrow().len(), 1 + pages.len(), "the blank tab and each page were asked for once");
    (guard, handle, ws, book)
}

#[gpui_kit::test]
fn the_page_in_front_stays_in_front_when_the_first_of_four_pages_is_refused(cx: &mut TestAppContext) {
    let _done = comes_back(cx, &FIVE[..4], 2, &[0], 2);
}

#[gpui_kit::test]
fn the_page_in_front_stays_in_front_when_the_first_of_three_pages_is_refused_and_the_middle_one_was_in_front(cx: &mut TestAppContext) {
    let _done = comes_back(cx, &FIVE[..3], 1, &[0], 1);
}

#[gpui_kit::test]
fn the_page_in_front_stays_in_front_when_two_pages_before_it_are_refused(cx: &mut TestAppContext) {
    let _done = comes_back(cx, &FIVE, 3, &[0, 1], 3);
}

#[gpui_kit::test]
fn a_refused_page_that_was_in_front_gives_the_front_to_the_next_page_that_opened(cx: &mut TestAppContext) {
    // The third of five was in front and is refused, as the first is: the fourth is in front, and not the last.
    let _done = comes_back(cx, &FIVE, 2, &[0, 2], 3);
}

#[gpui_kit::test]
fn a_refused_first_page_that_was_in_front_gives_the_front_to_the_next_page(cx: &mut TestAppContext) {
    let _done = comes_back(cx, &FIVE[..3], 0, &[0], 1);
}

#[gpui_kit::test]
fn a_refused_last_page_that_was_in_front_gives_the_front_to_the_last_page_that_opened(cx: &mut TestAppContext) {
    let _done = comes_back(cx, &FIVE[..3], 2, &[2], 1);
}

#[gpui_kit::test]
fn a_refused_page_that_was_in_front_with_every_page_after_it_refused_too_gives_the_front_to_the_last_page_that_opened(cx: &mut TestAppContext) {
    let _done = comes_back(cx, &FIVE[..4], 1, &[1, 2, 3], 0);
}

#[gpui_kit::test]
fn the_same_address_in_several_tabs_keeps_each_tabs_own_look_when_the_first_two_are_refused(cx: &mut TestAppContext) {
    // The second tab was in front and is refused, as the first is: the third is in front, with the look that the third had (and not the second's, nor the fourth's).
    let _done = comes_back(cx, &SAME, 1, &[0, 1], 2);
}

#[gpui_kit::test]
fn the_same_address_in_several_tabs_keeps_each_tabs_own_look_when_two_pages_in_a_row_are_refused(cx: &mut TestAppContext) {
    let _done = comes_back(cx, &SAME, 2, &[1, 2], 3);
}

#[gpui_kit::test]
fn a_page_that_was_refused_is_told_of_once_and_is_not_asked_for_again(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _book) = comes_back(cx, &FIVE[..3], 1, &[1], 2);
    let after = looks(cx, &ws);
    for round in 1..=2 {
        sleep(cx, &ws);
        let book = again(cx, handle, &ws, &[]);
        assert_eq!(looks(cx, &ws), after, "round {round}: the pages that opened come back as they were, and the page that was refused does not");
        assert_eq!(book.asked.borrow().len(), 3, "round {round}: the blank tab and the two pages that are left are asked for, and nothing else");
        assert_eq!(asleep(cx, &ws), None, "round {round}: nothing waits to be asked for again");
    }
}

#[gpui_kit::test]
fn when_every_page_is_refused_one_blank_tab_is_left_and_nothing_is_asked_for_again(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = window_with(cx, &FIVE[..3], 1);
    sleep(cx, &ws);
    let book = again(cx, handle, &ws, &[1, 2, 3]);
    assert_eq!(looks(cx, &ws), (vec![(String::new(), 100, None)], Some(0)), "the blank tab that a new web view starts with stays, in front");
    assert_eq!(book.asked.borrow().len(), 4, "the blank tab and each page were asked for once");
    assert_eq!(asleep(cx, &ws), None, "nothing waits");
    for round in 1..=2 {
        sleep(cx, &ws);
        let book = again(cx, handle, &ws, &[]);
        assert_eq!(book.asked.borrow().len(), 1, "round {round}: the web view that comes back is asked for the blank tab only, and the pages that were refused are not asked for again");
        assert_eq!(looks(cx, &ws), (vec![(String::new(), 100, None)], Some(0)), "round {round}");
    }
}

#[gpui_kit::test]
fn a_restart_whose_web_view_will_not_open_the_first_page_still_puts_the_page_that_was_in_front_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = window_with(cx, &FIVE[..3], 1);
    let before = looks(cx, &ws);
    // The program is started again with the layout that it wrote: there is no web view, and the pages wait where a layout puts them (`browser_pages_restored`).
    let saved = cx.update(|cx| ws.read(cx).browser_pages_saved()).expect("the open pages are in the layout");
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_stop(cx)));
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser_pages_restored(Some(&saved))));
    assert!(asleep(cx, &ws).is_some(), "the pages wait for the first draw that makes a web view");
    let book = again(cx, handle, &ws, &[1]);
    let (tabs, in_front) = looks(cx, &ws);
    assert_eq!(tabs, vec![before.0[1].clone(), before.0[2].clone()], "the page that was refused is not a tab, and the others are as they were");
    assert_eq!(in_front, Some(0), "the page that was in front is in front");
    assert_eq!(book.asked.borrow().len(), 4, "the blank tab and each page were asked for once");
}

//! The address that a person is typing in the bar of the Browser while a page does not load, another page comes to the front, words come late and the web view is let go of and made again: what is typed
//! is the person's, in the bar, and no page's. No failure, no switch of pages, no word of a page and no new web view asks any page for it (it is gone to by Enter in the bar and by nothing else, in the page
//! that is in front, once), and the bar that is opened over another page offers that page's own address. A page that did not load is asked for again by the address that it did not load, once for each press of
//! `Try again`, whatever is typed in the bar. A window of the test platform whose pages are a host that keeps what it was asked (`life_kit_tests.rs`): nothing starts a web view, and every word that a page says is
//! said by the test, as the system says it.
use super::super::head_like_thread_tests::frames;
use super::life_kit_tests::*;
use super::scene_tests::{press, the_field_has_the_keyboard, type_in_the_field};
use super::sleep_tests::{asleep, browser_in_front, tabs};
use super::*;
use crate::browser::native::model::{Change, TabId};
use crate::browser::native::Go;
use crate::browser::Cmd;
use crate::workspace::float_window_tests::settle;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const ONE: &str = "https://one.test/";
const TWO: &str = "https://two.test/";
/// An address that was asked for and did not load.
const AWAY: &str = "https://away.test/report";
/// What the person types in the bar: no page's address until Enter is pressed.
const DRAFT: &str = "https://draft.test/page";
const REFUSED: &str = "the connection was refused";

/// A page of the web in the tab, as the system tells of one that loaded.
fn loads(cx: &mut TestAppContext, ws: &Entity<Workspace>, tab: TabId, url: &str, title: &str) {
    for change in [Change::Loading(true), Change::Url(url.to_string()), Change::Title(title.to_string()), Change::Loading(false)] {
        say(cx, ws, tab, change);
    }
}

/// A page that was asked for at `url` and did not load, as the system tells of it: the address that was asked for stays the page's, and the system calls its page blank.
fn does_not_load(cx: &mut TestAppContext, ws: &Entity<Workspace>, tab: TabId, url: &str) {
    for change in [Change::Loading(true), Change::Url(url.to_string()), Change::Failed(REFUSED.to_string()), Change::Url(String::new()), Change::Loading(false)] {
        say(cx, ws, tab, change);
    }
}

/// An address is asked for in the page in front, as a link of a Thread or a line that was typed and sent asks for it.
fn goes_to(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, url: &str) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_navigate(url.to_string(), window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The person chooses the bar, as a click on it or its key does, and types `text` over what it held.
fn types(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, text: &str) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.browser_edit_address(window, cx))).expect("the window is open");
    type_in_the_field(cx, handle, ws, text);
}

/// The person gives up what is typed: Escape puts the rows under the bar away where there are some, and the next Escape gives the keyboard back to the page.
fn gives_up(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) {
    for _ in 0..2 {
        if !the_field_has_the_keyboard(cx, handle, ws) {
            break;
        }
        press(cx, handle, "escape");
    }
}

/// What the bar holds.
fn bar(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> String {
    cx.update(|cx| ws.read(cx).browser.field.as_ref().map(|field| field.read(cx).text().to_string()).unwrap_or_default())
}

/// Whether anything that the host was asked had what was typed in it.
fn was_asked_for_the_draft(host: &Record) -> bool {
    host.calls.borrow().iter().any(|call| format!("{call:?}").contains("draft.test"))
}

#[gpui_kit::test]
fn an_address_that_is_typed_is_asked_of_no_page_by_a_failure_a_switch_of_pages_or_a_late_word_and_a_try_again_asks_for_the_failed_address_once(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    let first = front(cx, &ws);
    loads(cx, &ws, first, ONE, "One");
    let second = open_tab(cx, handle, &ws, Some(TWO));
    loads(cx, &ws, second, TWO, "Two");
    select_tab(cx, handle, &ws, first);

    // An address is asked for in the first page, and while it is on its way the person types another in the bar. The first does not load.
    goes_to(cx, handle, &ws, AWAY);
    let mark = host.mark();
    types(cx, handle, &ws, DRAFT);
    assert!(the_field_has_the_keyboard(cx, handle, &ws), "the person is typing");
    does_not_load(cx, &ws, first, AWAY);
    settle(cx, handle);
    assert_eq!(bar(cx, &ws), DRAFT, "what is typed is not lost when the page fails");
    assert!(the_field_has_the_keyboard(cx, handle, &ws), "and the keyboard is still in the bar");
    let failed = page_of(cx, &ws, first);
    assert_eq!((failed.url.as_str(), failed.failed.as_deref()), (AWAY, Some(REFUSED)), "the page failed at the address that it was asked for, and not at what is typed");
    assert!(host.since(mark).is_empty(), "no page was asked for anything");

    // The person goes to the second page with the words still in the bar: the keyboard is the page's, so Enter would reach no address, and the pane says the second page.
    select_tab(cx, handle, &ws, second);
    settle(cx, handle);
    assert_eq!(host.since(mark), vec![Call::Select(second)], "the system is told which page to show, and no page is asked for anything");
    assert!(!the_field_has_the_keyboard(cx, handle, &ws), "what is typed is not where the keyboard is");
    assert_eq!(at(cx, &ws).0, TWO, "the pane says the page in front");

    // The first page says more, late: its load ends well after all (the system's page of an error tries again by itself).
    loads(cx, &ws, first, AWAY, "Away");
    settle(cx, handle);
    assert_eq!(host.since(mark), vec![Call::Select(second)], "what a page says is no request of any page");
    assert_eq!(at(cx, &ws).0, TWO, "and the pane still says the page in front");
    let other = page_of(cx, &ws, second);
    assert_eq!((other.url.as_str(), other.title.as_str(), other.failed.as_deref(), other.loading), (TWO, "Two", None, false), "the page in front is as it was");

    // The bar that is opened over the second page holds that page's address, and nothing of what was typed for the first.
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.browser_edit_address(window, cx))).expect("the window is open");
    settle(cx, handle);
    assert_eq!(bar(cx, &ws), TWO, "the bar offers the address of the page that it is opened over");

    // Back in the first page, which fails again, the person types again and presses `Try again`: the address that did not load is asked for, once, of its own page, and what is typed is not what is asked for.
    select_tab(cx, handle, &ws, first);
    settle(cx, handle);
    does_not_load(cx, &ws, first, AWAY);
    types(cx, handle, &ws, DRAFT);
    let mark = host.mark();
    assert!(cx.update(|cx| ws.read(cx).native_send(&Cmd::Reload)), "the person's pages take the press");
    assert_eq!(host.since(mark), vec![Call::Go(first, Go::Url(AWAY.to_string()))], "one request, of the page that failed, for the address that it did not load");
    assert_eq!(bar(cx, &ws), DRAFT, "and what is typed is still in the bar");

    // The person gives up what was typed: the keyboard goes back to the page. Nothing that follows (the page's words, a switch of pages and back) asks for it.
    gives_up(cx, handle, &ws);
    assert!(!the_field_has_the_keyboard(cx, handle, &ws), "Escape gives the keyboard back to the page");
    loads(cx, &ws, first, AWAY, "Away");
    select_tab(cx, handle, &ws, second);
    select_tab(cx, handle, &ws, first);
    settle(cx, handle);
    assert!(!was_asked_for_the_draft(&host), "no page was asked for what was typed and given up: {:?}", host.calls.borrow());
    assert_eq!(host.since(mark), vec![Call::Go(first, Go::Url(AWAY.to_string())), Call::Select(second), Call::Select(first)], "only the one request and the two switches");

    // Enter in the bar is the way that what is typed goes anywhere: the page in front is asked for it, once.
    types(cx, handle, &ws, DRAFT);
    let mark = host.mark();
    press(cx, handle, "enter");
    assert!(matches!(host.since(mark).as_slice(), [Call::Go(tab, Go::Url(url))] if *tab == first && url.starts_with("https://draft.test/")), "one request, of the page in front: {:?}", host.since(mark));
    agree(cx, &ws, &host, "after the address was gone to");
}

/// The system is short of memory and the Browser is out of view: whether the web view was let go of. Frames are drawn after it, so that what the last ones held of the web view is let go of too.
fn sleeps(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) -> bool {
    browser_in_front(cx, ws, false);
    let gone = cx.update(|cx| ws.update(cx, |ws, cx| ws.native_sleep_for_memory(Duration::ZERO, Instant::now(), cx)));
    frames(cx, handle);
    gone
}

/// The person is back at the Browser and the first frame that draws it makes a web view again, over a host of the test's own: that host.
fn wakes(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) -> Rc<Record> {
    browser_in_front(cx, ws, true);
    let host = Rc::new(Record::default());
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                let (wake, woken) = futures::channel::mpsc::unbounded::<()>();
                ws.native_begin(Rc::new(Lifeline(host.clone())), Events::new(wake), woken, Visited::default(), window, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
    host
}

#[gpui_kit::test]
fn an_address_that_is_typed_is_opened_by_no_web_view_that_is_made_again_and_the_page_that_did_not_load_is_asked_for_once_by_its_own_address(cx: &mut TestAppContext) {
    let (_guard, handle, ws, old) = open(cx);
    let first = front(cx, &ws);
    loads(cx, &ws, first, ONE, "One");
    let second = open_tab(cx, handle, &ws, Some(TWO));
    loads(cx, &ws, second, TWO, "Two");
    select_tab(cx, handle, &ws, first);
    goes_to(cx, handle, &ws, AWAY);
    does_not_load(cx, &ws, first, AWAY);
    types(cx, handle, &ws, DRAFT);

    // The web view is let go of with its pages. They wait as the addresses that they were asked for, the first at the one that did not load, and what is typed is the address of none of them.
    assert!(sleeps(cx, handle, &ws), "the web view of a Browser that nobody sees is let go of");
    assert!(old.ended(), "the host is gone");
    let mark = old.mark();
    let waiting = asleep(cx, &ws).expect("the pages wait");
    assert_eq!((waiting.urls.clone(), waiting.front), (vec![AWAY.to_string(), TWO.to_string()], 0), "each page waits at its own address, and the page in front is the first");

    // The web view that is made again opens the same pages, each at its own address, and asks for nothing that was typed.
    let new = wakes(cx, handle, &ws);
    let ids = tab_ids(cx, &ws);
    assert_eq!(tabs(cx, &ws), (vec![AWAY.to_string(), TWO.to_string()], Some(AWAY.to_string())), "the pages are open again in their order, the first in front");
    assert!(old.since(mark).is_empty(), "nothing was asked of the web view that was let go of");
    assert!(!was_asked_for_the_draft(&new), "nothing that was typed is opened: {:?}", new.calls.borrow());

    // The first page does not load in the new web view either: the person tries again, and the address that did not load is asked for, once, of that page.
    does_not_load(cx, &ws, ids[0], AWAY);
    loads(cx, &ws, ids[1], TWO, "Two");
    settle(cx, handle);
    let mark = new.mark();
    assert!(cx.update(|cx| ws.read(cx).native_send(&Cmd::Reload)), "the person's pages take the press");
    assert_eq!(new.since(mark), vec![Call::Go(ids[0], Go::Url(AWAY.to_string()))], "one request, of the page that failed, for the address that it did not load");
    assert!(!was_asked_for_the_draft(&new), "and still nothing that was typed: {:?}", new.calls.borrow());
    agree(cx, &ws, &new, "after the web view was made again");
}

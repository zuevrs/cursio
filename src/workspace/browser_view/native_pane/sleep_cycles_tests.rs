//! The system's web view let go of and made again, over and over (`sleep.rs`), and the Browser's pane closed and opened again, against a host that holds a view for each tab that is open and says
//! when it ends (`life_kit_tests.rs`): a web view that was let go of is gone with every page it held, the one that is made after it holds the pages that were kept and none of the old ones,
//! the setting that goes back to the pictures lets go of it too, and a pane that is closed leaves the web view and its pages where they were. Nothing starts a web view and nothing waits.
use super::life_kit_tests::*;
use super::sleep_tests::{FIRST, SECOND, THIRD, asleep, browser_in_front, held, tabs};
use super::*;
use crate::palette::Command;
use crate::workspace::float_window_tests::settle;
use crate::workspace::memory_notice::SleepingPages;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The addresses of the three pages, in the order of the tabs.
fn pages() -> Vec<String> {
    vec![FIRST.to_string(), SECOND.to_string(), THIRD.to_string()]
}

/// A window whose Browser has three pages open, the second in front, with the Browser's tab in front of the window.
fn three_pages(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, ws, host) = open(cx);
    let second = open_tab(cx, handle, &ws, Some(SECOND));
    open_tab(cx, handle, &ws, Some(THIRD));
    select_tab(cx, handle, &ws, second);
    (guard, handle, ws, host)
}

/// The system is short of memory and asks for no wait: whether the web view was let go of.
fn short_of_memory(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_sleep_for_memory(Duration::ZERO, Instant::now(), cx)))
}

/// Frames are drawn, so that what the last ones held of the web view is let go of too.
fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        for _ in 0..3 {
            window.render_frame(cx);
        }
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// A web view is made again, as the first frame that draws the Browser makes it (`native_follow_pages`), over a host of the test's own: that host.
fn made_again(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) -> Rc<Record> {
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
fn a_web_view_let_go_of_and_made_again_over_and_over_leaves_one_host_and_a_view_for_each_page(cx: &mut TestAppContext) {
    let (_guard, handle, ws, mut host) = three_pages(cx);
    agree(cx, &ws, &host, "before the first sleep");
    let mut gone: Vec<Rc<Record>> = Vec::new();
    for round in 1..=6 {
        browser_in_front(cx, &ws, false);
        assert!(short_of_memory(cx, &ws), "round {round}: the web view of a Browser that nobody sees is let go of");
        assert_eq!(asleep(cx, &ws), Some(SleepingPages { urls: pages(), front: 1, ..Default::default() }), "round {round}: the pages are kept as addresses, with the place of the one in front");
        assert_eq!(at(cx, &ws).0, SECOND, "round {round}: the Browser keeps the address of its page while the pages are away");
        frames(cx, handle);
        assert!(host.ended(), "round {round}: nothing of the window holds the host that was let go of");
        assert!(host.alive().is_empty(), "round {round}: and no view of it is alive");
        gone.push(host);
        browser_in_front(cx, &ws, true);
        host = made_again(cx, handle, &ws);
        assert_eq!(tabs(cx, &ws), (pages(), Some(SECOND.to_string())), "round {round}: the pages are open again in their order, the one that was in front is in front");
        assert_eq!(asleep(cx, &ws), None, "round {round}: and nothing is kept for another wake");
        assert_eq!(host.alive().len(), 3, "round {round}: the new host holds a view for each page, and none for the blank tab that it began with");
        agree(cx, &ws, &host, &format!("round {round}, made"));
        settle(cx, handle);
        agree(cx, &ws, &host, &format!("round {round}, drawn"));
        for old in &gone {
            assert!(old.ended() && old.alive().is_empty(), "round {round}: a host that was let go of stays gone");
        }
    }
}

#[gpui_kit::test]
fn a_web_view_that_is_let_go_of_takes_the_card_of_the_find_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _old) = three_pages(cx);
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_open_find(window, cx))).expect("the window is open");
    let card = |cx: &mut TestAppContext| cx.update(|cx| ws.read(cx).browser.native.as_ref().map(|native| (native.finding.open, native.finding.field.is_some())));
    assert_eq!(card(cx), Some((true, true)), "the card is open");
    browser_in_front(cx, &ws, false);
    assert!(short_of_memory(cx, &ws));
    assert_eq!(card(cx), None, "there is no web view and so no card");
    browser_in_front(cx, &ws, true);
    let host = made_again(cx, handle, &ws);
    assert_eq!(card(cx), Some((false, false)), "the web view that is made after it has no card open: a search is of the page that was searched");
    assert!(host.calls.borrow().iter().all(|call| !matches!(call, Call::Find(..))), "and no page was asked to look for anything");
}

#[gpui_kit::test]
fn a_setting_that_goes_back_to_the_pictures_lets_go_of_the_web_view_and_its_pages(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = three_pages(cx);
    assert!(held(cx, &ws));
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.browser_view = Some(BrowserView::Mirror)));
    frames(cx, handle);
    assert!(!held(cx, &ws), "the pages are the pictures' now");
    assert!(host.ended(), "the host is let go of");
    assert!(host.alive().is_empty(), "and no view of it is alive");
    assert_eq!(asleep(cx, &ws), None, "nothing is kept for a web view that is not wanted");
}

#[gpui_kit::test]
fn a_setting_that_goes_back_to_the_pictures_forgets_the_pages_that_were_kept_for_a_web_view(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = three_pages(cx);
    browser_in_front(cx, &ws, false);
    assert!(short_of_memory(cx, &ws));
    assert!(asleep(cx, &ws).is_some(), "the pages wait for a web view");
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.browser_view = Some(BrowserView::Mirror)));
    frames(cx, handle);
    assert_eq!(asleep(cx, &ws), None, "a window that wants no web view does not keep pages for one");
    assert!(host.ended() && host.alive().is_empty());
}

#[gpui_kit::test]
fn a_pane_of_the_browser_closed_and_opened_over_and_over_shows_the_same_web_view_and_its_pages(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = three_pages(cx);
    let made = host.opened();
    let before = tab_ids(cx, &ws);
    let in_front = front(cx, &ws);
    for round in 1..=4 {
        handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.run_command(Command::ClosePane, window, cx))).expect("the window is open");
        settle(cx, handle);
        assert!(cx.update(|cx| ws.read(cx).browser_pane().is_none()), "round {round}: no pane of the Browser is left");
        assert!(held(cx, &ws), "round {round}: the web view stays with the window, and its pages with it");
        handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.run_command(Command::NewBrowserTab, window, cx))).expect("the window is open");
        settle(cx, handle);
        assert!(cx.update(|cx| ws.read(cx).browser_pane().is_some()), "round {round}: a pane of the Browser is there again");
        assert_eq!(host.opened(), made, "round {round}: no page was made again");
        assert_eq!(tab_ids(cx, &ws), before, "round {round}: the tabs are the ones that were open");
        assert_eq!(front(cx, &ws), in_front, "round {round}: and the same one is in front");
        agree(cx, &ws, &host, &format!("round {round}"));
    }
    assert!(!host.ended(), "the host is the one that was there");
}

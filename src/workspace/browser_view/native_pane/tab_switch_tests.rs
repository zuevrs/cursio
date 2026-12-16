//! What changes when another page of the person's pages comes to the front, in a window of the test platform whose pages are a host that keeps what it was asked (`life_kit_tests.rs`): what the pane
//! says of the page in front and what each chip says of its own page, a load that one page has and another has not, the search and the pick that the window put into the page that was left (taken
//! off it, in that page, and nothing asked of the page that comes), and a navigation that was stopped (the page and its history stay as they were). Nothing starts a web view.
use super::life_kit_tests::*;
use super::*;
use crate::browser::native::model::{Change, TabId};
use crate::browser::native::Go;
use crate::browser::Cmd;
use crate::workspace::float_window_tests::settle;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The card of the find opens and words are typed in it, as a person does: what the card held is chosen, and the new words take its place.
fn look_for(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, text: &str) {
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                ws.native_open_find(window, cx);
                let field = ws.browser.native.as_ref().and_then(|native| native.finding.field.clone()).expect("the card has its field");
                field.update(cx, |field, cx| {
                    field.select_all(window, cx);
                    field.type_text(text, window, cx);
                });
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
}

/// What the card of the find says: whether it is open, and what the last search found.
fn card(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> (bool, Option<bool>) {
    cx.update(|cx| {
        let finding = &ws.read(cx).browser.native.as_ref().expect("the person's pages are made").finding;
        (finding.open, finding.found)
    })
}

/// What the window believes that it put into the page in front: the numbers of the outlines, and whether the pick is on.
fn put_into_the_page(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> (Vec<u32>, bool) {
    cx.update(|cx| {
        let native = ws.read(cx).browser.native.as_ref().expect("the person's pages are made");
        (native.marked.clone(), native.picking)
    })
}

#[gpui_kit::test]
fn the_pane_says_the_page_in_front_and_each_chip_says_its_own_page(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    let first = front(cx, &ws);
    say(cx, &ws, first, Change::Title("Alpha".to_string()));
    let second = open_tab(cx, handle, &ws, Some("https://two.test/"));
    say(cx, &ws, second, Change::Title("Beta".to_string()));
    let named = |cx: &mut TestAppContext| cx.update(|cx| ws.read(cx).browser_name());
    let said = |cx: &mut TestAppContext| {
        let now = at(cx, &ws);
        (now.0, now.1)
    };
    let chips = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let native = ws.read(cx).browser.native.as_ref().expect("the person's pages are made");
            native.tabs.iter().map(|tab| (tab.id, tab_label(&tab.page))).collect::<Vec<_>>()
        })
    };
    assert_eq!(said(cx), ("https://two.test/".to_string(), "Beta".to_string()), "the pane says the page in front");
    assert_eq!(named(cx), "Beta", "and so does the tab of the window");
    // The page behind says more of itself: its chip changes, and the pane, which says the page in front, does not.
    say(cx, &ws, first, Change::Title("Alpha again".to_string()));
    say(cx, &ws, first, Change::Url("https://example.com/next".to_string()));
    assert_eq!(said(cx), ("https://two.test/".to_string(), "Beta".to_string()), "a page behind is not what the pane says");
    assert_eq!(named(cx), "Beta");
    assert_eq!(chips(cx), vec![(first, "Alpha again".to_string()), (second, "Beta".to_string())], "each chip says its own page");
    select_tab(cx, handle, &ws, first);
    assert_eq!(said(cx), ("https://example.com/next".to_string(), "Alpha again".to_string()), "what the page behind said is what the pane says when it comes to the front");
    assert_eq!(named(cx), "Alpha again");
    assert_eq!(chips(cx), vec![(first, "Alpha again".to_string()), (second, "Beta".to_string())], "and the chips are as they were");
    agree(cx, &ws, &host, "after both pages said their words");
}

#[gpui_kit::test]
fn a_load_is_a_tabs_own_and_the_pane_says_whether_the_page_in_front_loads(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    let first = front(cx, &ws);
    say(cx, &ws, first, Change::Loading(true));
    assert!(at(cx, &ws).2, "the page in front loads");
    let second = open_tab(cx, handle, &ws, Some("https://two.test/"));
    assert!(at(cx, &ws).2, "a page that was opened at an address is on its way");
    say(cx, &ws, second, Change::Loading(false));
    assert!(!at(cx, &ws).2, "the page in front has ended, whatever the page behind does");
    assert!(page_of(cx, &ws, first).loading, "and the page behind goes on loading, as it did");
    say(cx, &ws, first, Change::Loading(false));
    say(cx, &ws, first, Change::Loading(true));
    assert!(!at(cx, &ws).2, "a page behind that begins to load again does not make the pane load");
    select_tab(cx, handle, &ws, first);
    assert!(at(cx, &ws).2, "the pane says it when that page comes to the front");
    select_tab(cx, handle, &ws, second);
    assert!(!at(cx, &ws).2, "and does not say it when the page that is done comes back");
    agree(cx, &ws, &host, "after the loads");
}

#[gpui_kit::test]
fn a_search_is_taken_off_the_page_that_was_searched_and_none_is_asked_of_the_page_that_comes(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    let first = front(cx, &ws);
    look_for(cx, handle, &ws, "needle");
    assert_eq!(host.finds_of(first).last().map(String::as_str), Some("needle"), "the words are looked for in the page in front");
    found(cx, &ws, first, true);
    assert_eq!(card(cx, &ws), (true, Some(true)));
    let mark = host.mark();
    let second = open_tab(cx, handle, &ws, Some("https://two.test/"));
    assert_eq!(
        host.since(mark),
        vec![Call::Open(second, "https://two.test/".to_string()), Call::Select(second), Call::Find(first, String::new())],
        "the marks are taken off the page that was searched, in that page, and the page that comes is asked nothing"
    );
    assert_eq!(card(cx, &ws), (true, None), "the card keeps its words and says nothing of a page that was not searched");
    // What the first page answers to the empty search is no answer of the card, which is the second page's.
    found(cx, &ws, first, false);
    assert_eq!(card(cx, &ws), (true, None));
    // The words typed again are looked for in the page in front, and its answer is the card's.
    look_for(cx, handle, &ws, "other");
    assert_eq!(host.finds_of(second).last().map(String::as_str), Some("other"));
    found(cx, &ws, second, false);
    assert_eq!(card(cx, &ws), (true, Some(false)));
    let mark = host.mark();
    select_tab(cx, handle, &ws, first);
    assert_eq!(host.since(mark), vec![Call::Select(first), Call::Find(second, String::new())], "going back takes the marks off the page that has them");
    assert_eq!(card(cx, &ws), (true, None));
    // With the card closed nothing of a search stands in any page: a switch asks none of them to let go of one.
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_close_find(window, cx))).expect("the window is open");
    assert_eq!(host.of(first).last(), Some(&Call::Find(first, String::new())), "closing the card ends the search in the page in front");
    let mark = host.mark();
    select_tab(cx, handle, &ws, second);
    assert_eq!(host.since(mark), vec![Call::Select(second)]);
    agree(cx, &ws, &host, "after the searches");
}

#[gpui_kit::test]
fn the_outlines_and_the_pick_that_the_window_put_into_a_page_come_off_it_when_another_page_is_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    let first = front(cx, &ws);
    // What a frame leaves after a pick that was turned on and two elements that were chosen, and the new tab in the same update, so that no frame comes between.
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                let native = ws.browser.native.as_mut().expect("the person's pages are made");
                native.marked = vec![1, 2];
                native.picking = true;
                ws.native_open_tab(Some("https://two.test/".to_string()), window, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
    let second = front(cx, &ws);
    assert_eq!(
        host.scripts_of(first),
        vec![picker::keep_script(&[]), picker::STOP.to_string()],
        "the outlines come off the page that had them, and the end of the pick is the page's last word"
    );
    assert!(host.scripts_of(second).is_empty(), "the page that comes to the front has none of it and is told nothing");
    assert_eq!(put_into_the_page(cx, &ws), (Vec::new(), false), "the window lets go of all of it");
    settle(cx, handle);
    assert!(host.scripts_of(second).is_empty(), "and the frames that follow tell the page nothing either");
    assert_eq!(host.scripts_of(first).len(), 2, "nor is the page that was left told again");
    agree(cx, &ws, &host, "after the pick was let go of");
}

#[gpui_kit::test]
fn a_page_that_is_closed_with_outlines_in_it_is_told_nothing_and_the_window_lets_go_of_them(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    let first = front(cx, &ws);
    let second = open_tab(cx, handle, &ws, Some("https://two.test/"));
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                let native = ws.browser.native.as_mut().expect("the person's pages are made");
                native.marked = vec![3];
                native.picking = true;
                ws.native_close_tab(second, window, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
    assert_eq!(front(cx, &ws), first, "the page before it is in front");
    assert!(host.scripts_of(second).is_empty(), "a page that is gone is told nothing");
    assert!(host.scripts_of(first).is_empty(), "and the page that comes back has none of it");
    assert_eq!(put_into_the_page(cx, &ws), (Vec::new(), false));
    agree(cx, &ws, &host, "after the close");
}

#[gpui_kit::test]
fn a_switch_that_leaves_nothing_of_the_window_in_a_page_asks_the_page_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    let first = front(cx, &ws);
    let second = open_tab(cx, handle, &ws, Some("https://two.test/"));
    let mark = host.mark();
    select_tab(cx, handle, &ws, first);
    select_tab(cx, handle, &ws, second);
    assert_eq!(host.since(mark), vec![Call::Select(first), Call::Select(second)], "the system is told which page to show and nothing else of the pages");
    let third = open_tab(cx, handle, &ws, Some("https://three.test/"));
    let mark = host.mark();
    close_tab(cx, handle, &ws, second);
    assert_eq!(host.since(mark), vec![Call::Close(second)], "a page behind that is closed is let go of and nothing is said to the others");
    assert_eq!(front(cx, &ws), third);
    agree(cx, &ws, &host, "after the switches");
}

/// A first page that is loaded (with nothing behind it or ahead of it) and has the address that the stand-in gives it: its title is `Alpha`.
fn loaded_first_page(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> TabId {
    let tab = front(cx, ws);
    for change in [Change::Title("Alpha".to_string()), Change::History { back: false, forward: false }, Change::Loading(false)] {
        say(cx, ws, tab, change);
    }
    tab
}

/// An address is typed in the bar of the pane.
fn type_the_address(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, url: &str) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_navigate(url.to_string(), window, cx))).expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_navigation_that_is_stopped_leaves_the_page_and_its_history_as_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    let tab = loaded_first_page(cx, &ws);
    let seen = visits(cx, &ws);
    assert_eq!(seen, vec!["https://example.com/".to_string()], "the page that is loaded is in the history");
    type_the_address(cx, handle, &ws, "https://b.test/");
    assert_eq!(host.of(tab).last(), Some(&Call::Go(tab, Go::Url("https://b.test/".to_string()))), "the tab is asked to go there");
    say(cx, &ws, tab, Change::Url("https://b.test/".to_string()));
    say(cx, &ws, tab, Change::Loading(true));
    let now = at(cx, &ws);
    assert_eq!((now.0.as_str(), now.2), ("https://b.test/", true), "the pane says the page that is on its way");
    // Stop is pressed. A web view says the page that it still shows, and that the load is over.
    assert!(cx.update(|cx| ws.read(cx).native_send(&Cmd::InputStop)), "the person's pages take the press");
    assert_eq!(host.of(tab).last(), Some(&Call::Go(tab, Go::Stop)));
    say(cx, &ws, tab, Change::Url("https://example.com/".to_string()));
    say(cx, &ws, tab, Change::Loading(false));
    let page = page_of(cx, &ws, tab);
    assert_eq!((page.url.as_str(), page.title.as_str(), page.loading, page.failed.as_deref()), ("https://example.com/", "Alpha", false, None), "the page is the one that was there");
    assert_eq!((page.can_back, page.can_forward), (false, false), "and its history is as it was");
    assert_eq!(visits(cx, &ws), seen, "a page that was never loaded is no visit");
    let now = at(cx, &ws);
    assert_eq!((now.0.as_str(), now.1.as_str(), now.2), ("https://example.com/", "Alpha", false), "the pane says it");
    let arrows = cx.update(|cx| ws.read(cx).arrows_can());
    assert_eq!(arrows, Arrows { back: false, forward: false, reload: true }, "the arrows are what they were");
    agree(cx, &ws, &host, "after the stop");
}

#[gpui_kit::test]
fn a_navigation_that_ends_puts_its_page_in_the_history_once_and_lights_back(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    let tab = loaded_first_page(cx, &ws);
    type_the_address(cx, handle, &ws, "https://b.test/");
    for change in [
        Change::Url("https://b.test/".to_string()),
        Change::Loading(true),
        Change::Title("Beta".to_string()),
        Change::History { back: true, forward: false },
        Change::Loading(false),
    ] {
        say(cx, &ws, tab, change);
    }
    let page = page_of(cx, &ws, tab);
    assert_eq!((page.url.as_str(), page.title.as_str(), page.loading), ("https://b.test/", "Beta", false));
    assert_eq!(visits(cx, &ws), vec!["https://b.test/".to_string(), "https://example.com/".to_string()], "the new page is on top of the history, once");
    let arrows = cx.update(|cx| ws.read(cx).arrows_can());
    assert_eq!(arrows, Arrows { back: true, forward: false, reload: true }, "Back is lit: there is a page behind");
    agree(cx, &ws, &host, "after the navigation");
}

#[gpui_kit::test]
fn back_and_forward_are_asked_of_the_page_in_front_and_each_page_has_its_own_history(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    let first = loaded_first_page(cx, &ws);
    say(cx, &ws, first, Change::History { back: true, forward: false });
    let second = open_tab(cx, handle, &ws, Some("https://two.test/"));
    for change in [Change::Loading(false), Change::History { back: false, forward: false }] {
        say(cx, &ws, second, change);
    }
    let can = |cx: &mut TestAppContext| cx.update(|cx| ws.read(cx).arrows_can());
    let ask = |cx: &mut TestAppContext, cmd: Cmd| assert!(cx.update(|cx| ws.read(cx).native_send(&cmd)), "the person's pages take it");
    assert_eq!(can(cx), Arrows { back: false, forward: false, reload: true }, "the page in front has nothing behind it");
    select_tab(cx, handle, &ws, first);
    assert_eq!(can(cx), Arrows { back: true, forward: false, reload: true }, "the page that has one behind it lights Back when it is in front");
    let mark = host.mark();
    ask(cx, Cmd::Back);
    assert_eq!(host.since(mark), vec![Call::Go(first, Go::Back)], "Back is asked of the page in front and of no other");
    // The page went back: it says the address it is at now and that a page is ahead of it.
    say(cx, &ws, first, Change::Url("https://example.com/older".to_string()));
    say(cx, &ws, first, Change::History { back: false, forward: true });
    assert_eq!(can(cx), Arrows { back: false, forward: true, reload: true });
    select_tab(cx, handle, &ws, second);
    assert_eq!(can(cx), Arrows { back: false, forward: false, reload: true }, "the other page has the history it had");
    select_tab(cx, handle, &ws, first);
    let mark = host.mark();
    ask(cx, Cmd::Forward);
    assert_eq!(host.since(mark), vec![Call::Go(first, Go::Forward)], "and Forward too");
    agree(cx, &ws, &host, "after the history was walked");
}

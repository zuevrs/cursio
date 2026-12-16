//! The life of a tab of the person's pages, in a window of the test platform whose pages are a host that keeps what it was asked and holds a view for each open tab (`life_kit_tests.rs`): a second
//! tab beside the first and what the pane is (one pane, however many tabs), a tab closed while its page loads (what the system has still to say of it comes to a tab that is gone), a tab closed
//! behind the page in front, the tab that comes to the front, tabs opened and closed over and over, the last tab closed, and a page that the system cannot make. Nothing starts a web view.
use super::life_kit_tests::*;
use crate::browser::native::model::Change;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_second_tab_is_a_tab_of_the_one_pane_and_comes_to_the_front(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    let first = front(cx, &ws);
    let shape = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let ws = ws.read(cx);
            (ws.tabs.len(), ws.panes.len(), ws.browser_holder())
        })
    };
    let before = shape(cx);
    assert!(before.2.is_some(), "the window draws the page in a pane of the Browser");
    assert_eq!(host.alive(), vec![first], "one page, one view");
    let mark = host.mark();
    let second = open_tab(cx, handle, &ws, Some("https://two.test/"));
    assert_ne!(second, first, "a tab has a number of its own");
    assert_eq!(shape(cx), before, "a tab of the person's pages is no tab and no pane of the window: the one pane of the Browser holds both of them");
    assert_eq!(tab_ids(cx, &ws), vec![first, second], "the new tab stands after the one that was in front");
    assert_eq!(front(cx, &ws), second, "and is in front");
    assert_eq!(host.since(mark), vec![Call::Open(second, "https://two.test/".to_string()), Call::Select(second)], "the system was asked for one page, and to show it");
    assert_eq!(at(cx, &ws).0, "https://two.test/", "the pane says the page in front");
    assert_eq!(page_of(cx, &ws, first).url, "https://example.com/", "and the first page is what it was");
    agree(cx, &ws, &host, "after the second tab");
}

#[gpui_kit::test]
fn a_tab_that_is_closed_while_it_loads_takes_what_its_page_says_after_it_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    let first = front(cx, &ws);
    let slow = open_tab(cx, handle, &ws, Some("https://slow.test/"));
    say(cx, &ws, slow, Change::Url("https://slow.test/".to_string()));
    say(cx, &ws, slow, Change::Loading(true));
    assert!(page_of(cx, &ws, slow).loading, "the page is on its way");
    close_tab(cx, handle, &ws, slow);
    assert_eq!(tab_ids(cx, &ws), vec![first], "the tab is gone");
    assert_eq!(front(cx, &ws), first, "and the page that was before it is in front again");
    assert_eq!(host.alive(), vec![first], "with its view");
    let (kept, visited) = (at(cx, &ws), visits(cx, &ws));
    // What the system had still to say of the page that is gone: its title, a redirect, a step in its history, that it stopped, that it failed, and the answer of a search in it.
    for change in [
        Change::Title("Slow".to_string()),
        Change::Url("https://slow.test/next".to_string()),
        Change::History { back: true, forward: false },
        Change::Loading(false),
        Change::Failed("The connection was lost".to_string()),
    ] {
        say(cx, &ws, slow, change);
    }
    found(cx, &ws, slow, true);
    assert_eq!(tab_ids(cx, &ws), vec![first], "no word of a page that is gone makes a tab again");
    assert_eq!(at(cx, &ws), kept, "and none of them is what the pane says of the page in front");
    assert_eq!(visits(cx, &ws), visited, "a page that was closed before it finished is no visit");
    assert_eq!(page_of(cx, &ws, first).url, "https://example.com/");
    agree(cx, &ws, &host, "after the late words");
}

#[gpui_kit::test]
fn a_tab_that_is_closed_behind_the_one_in_front_leaves_that_page_and_the_host_as_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    let first = front(cx, &ws);
    let loading = open_tab(cx, handle, &ws, Some("https://loading.test/"));
    let third = open_tab(cx, handle, &ws, Some("https://three.test/"));
    say(cx, &ws, third, Change::Url("https://three.test/".to_string()));
    say(cx, &ws, third, Change::Title("Three".to_string()));
    say(cx, &ws, third, Change::Loading(false));
    let (kept, page) = (at(cx, &ws), page_of(cx, &ws, third));
    let mark = host.mark();
    close_tab(cx, handle, &ws, loading);
    assert_eq!(tab_ids(cx, &ws), vec![first, third]);
    assert_eq!(front(cx, &ws), third, "the page in front is the one that was");
    assert_eq!(host.since(mark), vec![Call::Close(loading)], "the system was asked to let one page go, and nothing of the page that it shows");
    assert_eq!(at(cx, &ws), kept, "the pane says what it said");
    assert_eq!(page_of(cx, &ws, third), page, "and the page in front is the page that it was");
    say(cx, &ws, loading, Change::Title("Late".to_string()));
    assert_eq!(at(cx, &ws), kept, "a word of the page that was closed is not heard");
    say(cx, &ws, third, Change::Title("Three again".to_string()));
    assert_eq!(at(cx, &ws).1, "Three again", "and the page in front goes on being heard");
    agree(cx, &ws, &host, "after the close behind");
}

#[gpui_kit::test]
fn the_tab_after_the_one_closed_comes_to_the_front_and_the_one_before_where_none_is_after(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    let one = front(cx, &ws);
    let two = open_tab(cx, handle, &ws, Some("https://two.test/"));
    let three = open_tab(cx, handle, &ws, Some("https://three.test/"));
    select_tab(cx, handle, &ws, two);
    close_tab(cx, handle, &ws, two);
    assert_eq!(front(cx, &ws), three, "the tab that stood after the one that was closed comes to the front");
    assert_eq!(host.shown.get(), Some(three), "and the system shows it");
    close_tab(cx, handle, &ws, three);
    assert_eq!(front(cx, &ws), one, "none stands after the last, so the one before it does");
    agree(cx, &ws, &host, "after both closes");
}

#[gpui_kit::test]
fn tabs_opened_and_closed_over_and_over_leave_no_view_and_no_number_used_twice(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    let first = front(cx, &ws);
    for round in 0..12 {
        let url = format!("https://round{round}.test/");
        let tab = open_tab(cx, handle, &ws, Some(&url));
        say(cx, &ws, tab, Change::Url(url.clone()));
        say(cx, &ws, tab, Change::Loading(true));
        // One round in two, the page that is closed is not the one in front.
        if round % 2 == 1 {
            select_tab(cx, handle, &ws, first);
        }
        close_tab(cx, handle, &ws, tab);
        say(cx, &ws, tab, Change::Loading(false));
        assert_eq!(tab_ids(cx, &ws), vec![first], "round {round}: only the first tab is left");
        assert_eq!(host.alive(), vec![first], "round {round}: a page that was closed is let go of");
        assert_eq!(front(cx, &ws), first, "round {round}: the first page is in front");
    }
    let opened = host.opened();
    assert_eq!(opened.len(), 13, "one view for the first tab and one for each round");
    assert!(opened.windows(2).all(|pair| pair[0] < pair[1]), "a tab's number is never given again: {opened:?}");
    agree(cx, &ws, &host, "after the rounds");
}

#[gpui_kit::test]
fn the_last_tab_closed_over_and_over_is_a_blank_tab_each_time_and_its_page_is_let_go_of(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    for round in 0..6 {
        let tab = front(cx, &ws);
        assert_eq!(tab_ids(cx, &ws), vec![tab], "round {round}: one tab");
        close_tab(cx, handle, &ws, tab);
        let now = front(cx, &ws);
        assert!(now > tab, "round {round}: the tab that takes its place has a number of its own ({now} after {tab})");
        assert_eq!(tab_ids(cx, &ws), vec![now], "round {round}: the pane always has a page to type an address in");
        let page = page_of(cx, &ws, now);
        assert!(page.url.is_empty() && !page.loading, "round {round}: the tab that takes its place is blank: {page:?}");
        assert_eq!(host.alive(), vec![now], "round {round}: the page that was closed is let go of");
        agree(cx, &ws, &host, &format!("round {round}"));
        // What the system says after of the page that was closed does not come to the blank tab.
        say(cx, &ws, tab, Change::Url("https://late.test/".to_string()));
        say(cx, &ws, tab, Change::Title("Late".to_string()));
        assert_eq!(page_of(cx, &ws, now), page, "round {round}: the blank tab is as it was");
    }
}

#[gpui_kit::test]
fn a_page_that_the_system_cannot_make_is_no_tab(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    let first = front(cx, &ws);
    host.refuse.set(true);
    let in_front = open_tab(cx, handle, &ws, Some("https://two.test/"));
    assert_eq!(in_front, first, "the tab in front is the one that was");
    assert_eq!(tab_ids(cx, &ws), vec![first], "no tab was made for a page that the system could not make");
    assert_eq!(host.alive(), vec![first]);
    assert_eq!(host.shown.get(), Some(first), "and the page that is shown was not changed");
    let next = open_tab(cx, handle, &ws, Some("https://three.test/"));
    assert_eq!(tab_ids(cx, &ws), vec![first, next], "the window goes on: the next tab opens");
    agree(cx, &ws, &host, "after the page that was refused");
}

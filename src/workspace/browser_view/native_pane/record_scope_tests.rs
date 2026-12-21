//! One attempt of the record of failed requests, as the window keeps it beside a Thread, through what happens to a page while a person reproduces a problem: another tab's page says things, the page
//! is loaded again and laid out wider part way through, a redirect answers a request, the network fails and the page does not load and is tried again, the person leaves the tab and comes back, or
//! stops the record with a request still in flight, and then chooses one row of what it found. What these tests hold to: the words of another tab's page, and of another record, are never this
//! record's; what a page says after the record ended is nothing; a request that was redirected is one row that says where it ended; what goes to the prompt is the row that was chosen, after what the
//! person wrote and once, and nothing that a request carried that only the person holds; and the width is the tab's own, so no attempt, reload, try again or other tab takes it. The window is GPUI's
//! test platform, the pages are a host that writes down what it was asked (`life_kit_tests.rs`), and every word that a page says is said by the test as the page's script says it: nothing here starts
//! a web view, a program or a connection.
use super::life_kit_tests::*;
use super::sleep_tests::browser_in_front;
use super::*;
use crate::browser::native::capture::{Outcome, Row, Sees, State, Stop};
use crate::browser::native::model::Change;
use crate::browser::native::width::PageWidth;
use crate::chat::Event as Told;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::float_window_tests::settle;
use crate::workspace::popover_kit as kit;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const BASE: PaneId = 7970;
/// The Thread of an agent, and beside it the Browser, in one tab.
const THREAD: PaneId = BASE;
const BROWSER: PaneId = BASE + 1;
const SHELL: PaneId = BASE + 2;

/// The page that the person works on: the address carries what only the person holds.
const PAGE: &str = "https://app.test/projects/launch?token=s3cr3tvalue1234567890abcdef&email=bob%40example.com#frag-s3cr3tvalue1234567890abcdef";
const OTHER: &str = "https://docs.test/guide";
const SECRET: &str = "s3cr3tvalue1234567890abcdef";

/// What the window holds of the record, as a test reads it.
#[derive(Debug, PartialEq)]
struct Held {
    tab: TabId,
    state: State,
    seen: u32,
    rows: Vec<Row>,
    chosen: Vec<bool>,
}

/// A window of two tabs: a shell, and a tab of the Thread of an agent and the Browser, whose pages are a host that can see the requests of a page. The Browser's tab is in front.
fn scene(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, ws) = kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.browser_view = Some(BrowserView::Native);
        ws.browser_being_reached();
        tab_of(&mut ws, &[SHELL], "shell", window, cx);
        tab_of(&mut ws, &[THREAD, BROWSER], "page", window, cx);
        ws.make_browser(BROWSER, window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1200.0), gpui_kit::px(700.0)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&THREAD].terminal.clone();
        let told = [
            Told::Reset,
            Told::Hello { who: "Claude".into(), cwd: "/w/scope".into(), ready: true, session: Some("scope".into()) },
            Told::Takes { image: true },
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
    });
    cx.run_until_parked();
    let host = Rc::new(Record::default());
    host.sees.set(Sees::Scripts);
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_stand_in(Rc::new(Lifeline(host.clone())), window, cx))).expect("the window is open");
    cx.run_until_parked();
    // The Browser's tab comes to the front once its web view is there: a frame that drew a Browser with none would make one.
    browser_in_front(cx, &ws, true);
    settle(cx, handle);
    (guard, handle, ws, host)
}

/// What the Thread beside the Browser has written in its prompt.
fn draft(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> String {
    cx.update(|cx| {
        let chat = ws.read(cx).panes[&THREAD].chat.clone().expect("the pane is a Thread");
        chat.read(cx).draft(cx)
    })
}

/// A page of the web in the tab, as the system tells of one that loaded (and of one that is loaded again).
fn loaded(cx: &mut TestAppContext, ws: &Entity<Workspace>, tab: TabId, url: &str, title: &str) {
    for change in [Change::Loading(true), Change::Url(url.to_string()), Change::Title(title.to_string()), Change::Loading(false)] {
        say(cx, ws, tab, change);
    }
}

/// A line of the `...` menu is pressed.
fn do_page(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, what: PageDo) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.page_menu_do(what, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// How a tab is looked at: its zoom in per cent and its width in CSS pixels (none for the panel's own).
fn look_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, tab: TabId) -> (u32, Option<u32>) {
    cx.update(|cx| {
        let native = ws.read(cx).browser.native.as_ref().expect("the web view is made");
        let entry = native.tabs.iter().find(|entry| entry.id == tab).unwrap_or_else(|| panic!("tab {tab} is not open"));
        (model::percent(entry.page.zoom), entry.width.css())
    })
}

/// The word that the record held now carries, if one is held.
fn nonce_of(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| ws.read(cx).browser.native.as_ref().and_then(|native| native.recording.as_ref()).map(|recording| recording.capture.nonce().to_string()))
}

/// The record held now, if one is held.
fn held(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<Held> {
    cx.update(|cx| {
        let recording = ws.read(cx).browser.native.as_ref()?.recording.as_ref()?;
        Some(Held { tab: recording.tab, state: recording.capture.state(), seen: recording.capture.seen(), rows: recording.capture.rows().to_vec(), chosen: recording.chosen.clone() })
    })
}

fn sheet_is_open(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    cx.update(|cx| ws.read(cx).browser.native.as_ref().is_some_and(|native| native.sheet.is_some()))
}

/// The page's script says something, as the system's web view hands it over: true when the window took it for the record's.
fn hear(cx: &mut TestAppContext, ws: &Entity<Workspace>, tab: TabId, json: &str) -> bool {
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_record_hears(tab, json, cx)))
}

fn word(nonce: &str, rest: &str) -> String {
    format!(r#"{{"n":"{nonce}",{rest}}}"#)
}

fn hello(nonce: &str) -> String {
    word(nonce, r#""k":"h""#)
}

fn begins(nonce: &str, id: u32, method: &str, address: &str) -> String {
    word(nonce, &format!(r#""k":"s","i":{id},"m":"{method}","u":"{address}""#))
}

fn ends(nonce: &str, id: u32, status: u16, took: u32) -> String {
    word(nonce, &format!(r#""k":"e","i":{id},"s":{status},"d":{took}"#))
}

fn ends_after_redirect(nonce: &str, id: u32, status: u16, to: &str) -> String {
    word(nonce, &format!(r#""k":"e","i":{id},"s":{status},"f":"{to}","d":40"#))
}

fn gives_up(nonce: &str, id: u32, why: &str, took: u32) -> String {
    word(nonce, &format!(r#""k":"x","i":{id},"w":"{why}","d":{took}"#))
}

fn tick_rows(cx: &mut TestAppContext, ws: &Entity<Workspace>, rows: &[usize]) {
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            for row in rows {
                ws.native_record_toggle(*row, cx);
            }
        })
    });
}

/// The button that adds the rows that were ticked to the prompt is pressed.
fn add(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_record_add(window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// Nothing that only the person holds is in `text`, which is what `place` has.
fn nothing_private(text: &str, place: &str) {
    for private in [SECRET, "bob", "0123456789", "frag-", "hunter2"] {
        assert!(!text.contains(private), "{private:?} is in {place}: {text}");
    }
}

/// The words of failed requests that go to a prompt have no query in them, and no name of a key that a query held.
fn no_query(text: &str) {
    for query in ["?", "api_key", "sig=", "token=", "code="] {
        assert!(!text.contains(query), "{query:?} is in the rows that went to the prompt: {text}");
    }
}

#[gpui_kit::test]
fn the_row_that_was_chosen_goes_to_the_prompt_alone_through_a_chatty_tab_a_reload_a_wider_page_a_redirect_and_a_stop_with_a_request_in_flight(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = scene(cx);
    let first = front(cx, &ws);
    loaded(cx, &ws, first, PAGE, "Launch");
    let other = open_tab(cx, handle, &ws, Some(OTHER));
    loaded(cx, &ws, other, OTHER, "Guide");
    select_tab(cx, handle, &ws, first);
    do_page(cx, handle, &ws, PageDo::Width(PageWidth::Phone));
    assert_eq!((look_of(cx, &ws, first), look_of(cx, &ws, other)), ((100, PageWidth::Phone.css()), (100, None)), "the page in front is laid out for a phone, the other is as pages open");

    do_page(cx, handle, &ws, PageDo::Record);
    let attempt = nonce_of(cx, &ws).expect("a record was made");
    assert_eq!(host.records_of(first).iter().filter(|call| call.is_some()).count(), 1, "the script went into the page in front");
    assert!(host.records_of(other).is_empty(), "and into no other page");
    assert!(hear(cx, &ws, first, &hello(&attempt)), "the page's greeting is the record's");

    // Another tab's page makes requests, in the record's own words and in words of its own: neither is the record's, however often it is said, and a stranger's word from this tab's page is not either.
    for id in 1..=3 {
        assert!(!hear(cx, &ws, other, &begins(&attempt, id, "GET", "https://docs.test/chatter")), "the record's word from another tab's page is not heard");
        assert!(!hear(cx, &ws, other, &begins("cp-another-tab", id, "GET", "https://docs.test/chatter")));
        assert!(!hear(cx, &ws, first, &begins("cp-another-tab", id, "GET", "https://docs.test/chatter")));
    }
    assert_eq!(held(cx, &ws).map(|held| (held.state, held.seen, held.rows.len())), Some((State::Armed, 0, 0)), "none of it was counted");

    let orders = format!("https://bob:hunter2@api.test/v1/orders?api_key={SECRET}");
    let download = format!("https://cdn.test/download/0123456789/file.bin?sig={SECRET}");
    assert!(hear(cx, &ws, first, &begins(&attempt, 1, "POST", &orders)));
    assert!(hear(cx, &ws, first, &begins(&attempt, 2, "GET", "https://api.test/v1/items")));
    assert!(hear(cx, &ws, first, &begins(&attempt, 3, "GET", &download)));
    assert!(hear(cx, &ws, first, &begins(&attempt, 4, "GET", "https://api.test/v1/export")));

    // The person makes the page wider and the page is loaded again while the requests are in flight: the record is the page's, so it goes on, and the page's script says again that it is in place.
    do_page(cx, handle, &ws, PageDo::Width(PageWidth::Tablet));
    loaded(cx, &ws, first, PAGE, "Launch");
    settle(cx, handle);
    assert!(hear(cx, &ws, first, &hello(&attempt)));
    assert_eq!(held(cx, &ws).map(|held| (held.tab, held.state, held.seen)), Some((first, State::Armed, 4)), "the same record goes on, and the requests are still counted");
    assert_eq!(host.records_of(first).iter().filter(|call| call.is_some()).count(), 1, "the page was given the script once, and a width or a reload asked it nothing more");
    assert_eq!(look_of(cx, &ws, first), (100, PageWidth::Tablet.css()), "the width that was chosen last is the tab's after the reload");

    let login = format!("https://login.test/callback?code={SECRET}&state=a#x");
    assert!(hear(cx, &ws, first, &ends_after_redirect(&attempt, 1, 401, &login)));
    assert!(hear(cx, &ws, first, &ends(&attempt, 2, 200, 12)));
    assert!(hear(cx, &ws, first, &gives_up(&attempt, 3, "network", 30)));
    let going = held(cx, &ws).expect("the record is held");
    assert_eq!((going.state, going.seen, going.rows.len()), (State::Armed, 4, 2), "two of the four failed, and the fourth is still in flight");
    assert_eq!((going.rows[0].address.as_str(), going.rows[0].to.as_deref()), ("https://api.test/v1/orders", Some("https://login.test/callback")), "a redirect is one row, and says where it ended, made as small as every address");

    // The person stops it with the fourth request still in flight: what it found is shown, and nothing is ticked.
    do_page(cx, handle, &ws, PageDo::RecordStop);
    let stopped = held(cx, &ws).expect("the record is held");
    assert_eq!((stopped.tab, stopped.state, stopped.seen, stopped.rows.len(), stopped.chosen.clone()), (first, State::Ended(Stop::Stopped), 4, 2, vec![false, false]));
    assert!(sheet_is_open(cx, &ws), "what it found is shown where the person is looking");

    // What the page says after the record ended is nothing: the request in flight fails, a new one begins and ends, and an old one ends again with another answer. The word is still the record's,
    // so the pick never takes it for its own.
    assert!(hear(cx, &ws, first, &gives_up(&attempt, 4, "network", 90)));
    assert!(hear(cx, &ws, first, &begins(&attempt, 9, "GET", "https://api.test/late")));
    assert!(hear(cx, &ws, first, &ends(&attempt, 9, 500, 3)));
    assert!(hear(cx, &ws, first, &ends(&attempt, 1, 500, 3)));
    assert_eq!(held(cx, &ws), Some(stopped), "the record is what it was when it ended");

    // The person chooses the row that was redirected, and only that one goes to the prompt.
    tick_rows(cx, &ws, &[0]);
    add(cx, handle, &ws);
    let said = draft(cx, &ws);
    assert!(said.contains("app.test/projects/launch"), "the page is named: {said}");
    assert!(said.contains("POST https://api.test/v1/orders: status 401") && said.contains("after a redirect to https://login.test/callback"), "the row that was chosen is there, and where its redirect ended: {said}");
    assert!(!said.contains("cdn.test") && !said.contains("api.test/v1/items") && !said.contains("api.test/v1/export") && !said.contains("api.test/late"), "no row that was not chosen, and nothing said after the end, is there: {said}");
    nothing_private(&said, "the prompt");
    no_query(&said);
    assert_eq!((look_of(cx, &ws, first), look_of(cx, &ws, other)), ((100, PageWidth::Tablet.css()), (100, None)), "the width is the tab's own: the attempt, the reload and the other tab's page took none");

    // Asking again starts from nothing and leaves the prompt as it was: the old word is nobody's, and the page is as wide as it was.
    do_page(cx, handle, &ws, PageDo::Record);
    let again = nonce_of(cx, &ws).expect("a record was made");
    assert_ne!(again, attempt);
    assert_eq!(held(cx, &ws).map(|held| (held.state, held.seen, held.rows.len())), Some((State::Armed, 0, 0)), "a new attempt starts from nothing");
    assert!(!hear(cx, &ws, first, &begins(&attempt, 10, "GET", "https://api.test/late")), "and what the old record was told is nobody's now");
    assert_eq!(draft(cx, &ws), said, "the prompt has what it had, once");
    assert_eq!(look_of(cx, &ws, first), (100, PageWidth::Tablet.css()));
}

#[gpui_kit::test]
fn a_record_that_moved_to_another_tab_takes_neither_the_words_nor_the_rows_of_the_one_before_and_the_prompt_has_only_the_attempt_that_was_chosen_from(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = scene(cx);
    let first = front(cx, &ws);
    loaded(cx, &ws, first, PAGE, "Launch");
    let other = open_tab(cx, handle, &ws, Some(OTHER));
    loaded(cx, &ws, other, OTHER, "Guide");
    select_tab(cx, handle, &ws, first);
    do_page(cx, handle, &ws, PageDo::Record);
    let one = nonce_of(cx, &ws).expect("a record was made");
    assert!(hear(cx, &ws, first, &hello(&one)));
    assert!(hear(cx, &ws, first, &begins(&one, 1, "GET", "https://api.test/first")));
    assert!(hear(cx, &ws, first, &ends(&one, 1, 500, 9)));

    // The person goes to the other tab: the first record ends where it stood, and keeps what it found for the menu.
    select_tab(cx, handle, &ws, other);
    settle(cx, handle);
    assert_eq!(held(cx, &ws).map(|held| (held.tab, held.state, held.seen, held.rows.len())), Some((first, State::Ended(Stop::Left), 1, 1)));
    assert_eq!(host.records_of(first).last(), Some(&None), "the page that was left is told to let go");

    // A record of the other tab replaces it, from nothing, with a word of its own, and both pages count their requests from 1.
    do_page(cx, handle, &ws, PageDo::Record);
    let two = nonce_of(cx, &ws).expect("a record was made");
    assert_ne!(two, one);
    assert!(hear(cx, &ws, other, &hello(&two)));
    assert!(!hear(cx, &ws, first, &begins(&two, 1, "GET", "https://api.test/crossed")), "this record's word from the page that was left is not heard");
    assert!(!hear(cx, &ws, other, &begins(&one, 2, "GET", "https://api.test/crossed")), "the word of the record that is gone is not heard from this tab's page");
    assert!(!hear(cx, &ws, first, &begins(&one, 3, "GET", "https://api.test/crossed")), "nor from its own");
    assert!(hear(cx, &ws, other, &begins(&two, 1, "GET", "https://docs.test/api/list")));
    assert!(hear(cx, &ws, other, &ends(&two, 1, 503, 8)));
    let second = held(cx, &ws).expect("the record is held");
    assert_eq!((second.tab, second.state, second.seen), (other, State::Armed, 1));
    assert_eq!(second.rows.iter().map(|row| row.address.as_str()).collect::<Vec<_>>(), ["https://docs.test/api/list"], "its one row is its own page's, and none of the first page's");

    do_page(cx, handle, &ws, PageDo::RecordStop);
    tick_rows(cx, &ws, &[0]);
    add(cx, handle, &ws);
    let said = draft(cx, &ws);
    assert!(said.contains("docs.test/guide") && said.contains("GET https://docs.test/api/list: status 503"), "the attempt that was chosen from is what the prompt has: {said}");
    assert!(!said.contains("api.test/first") && !said.contains("app.test"), "and nothing of the other tab's attempt, or of its page: {said}");
    nothing_private(&said, "the prompt");
    no_query(&said);
}

/// The person writes in the prompt of the Thread beside the Browser, as the words of a page are put there: after what is written.
fn writes(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, words: &str) {
    handle
        .update(cx, |_, window, cx| {
            let chat = ws.read(cx).panes[&THREAD].chat.clone().expect("the pane is a Thread");
            chat.update(cx, |chat, cx| chat.add_text(words, window, cx));
        })
        .expect("the window is open");
    cx.run_until_parked();
}

/// A page that is loaded again and does not load, as the system tells of it: the address that was asked for stays the page's, and the system calls its page blank.
fn does_not_load(cx: &mut TestAppContext, ws: &Entity<Workspace>, tab: TabId, url: &str) {
    for change in [Change::Loading(true), Change::Url(url.to_string()), Change::Failed("the connection was refused".to_string()), Change::Url(String::new()), Change::Loading(false)] {
        say(cx, ws, tab, change);
    }
}

#[gpui_kit::test]
fn a_network_that_fails_in_one_attempt_after_a_narrow_page_and_a_try_again_and_a_return_to_the_tab_leave_its_rows_its_width_and_the_prompt_as_they_were_and_take_nothing_of_another_tab(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = scene(cx);
    let first = front(cx, &ws);
    loaded(cx, &ws, first, PAGE, "Launch");
    let other = open_tab(cx, handle, &ws, Some(OTHER));
    loaded(cx, &ws, other, OTHER, "Guide");
    select_tab(cx, handle, &ws, first);

    // The person has written a line of their own in the prompt, lays the page out for a phone and asks for a record.
    writes(cx, handle, &ws, "Look at why the launch fails");
    let written = draft(cx, &ws);
    assert!(written.starts_with("Look at why the launch fails"), "what the person wrote is in the prompt: {written}");
    do_page(cx, handle, &ws, PageDo::Width(PageWidth::Phone));
    let phone = ((100, PageWidth::Phone.css()), (100, None));
    assert_eq!((look_of(cx, &ws, first), look_of(cx, &ws, other)), phone, "the page in front is laid out for a phone, the other is as pages open");
    do_page(cx, handle, &ws, PageDo::Record);
    let attempt = nonce_of(cx, &ws).expect("a record was made");
    assert!(hear(cx, &ws, first, &hello(&attempt)), "the page's greeting is the record's");

    // The network fails in the middle of the attempt: a request of the page gets no answer, and the page, loaded again, does not load either. A page that did not load is not a page that was left. A long
    // request of the page stays open, as a poll does, so that the record is not over by itself in the time that this test takes.
    let orders = format!("https://bob:hunter2@api.test/v1/orders?api_key={SECRET}");
    assert!(hear(cx, &ws, first, &begins(&attempt, 1, "POST", &orders)));
    assert!(hear(cx, &ws, first, &begins(&attempt, 2, "GET", "https://api.test/v1/events")));
    assert!(hear(cx, &ws, first, &gives_up(&attempt, 1, "network", 30)));
    does_not_load(cx, &ws, first, PAGE);
    settle(cx, handle);
    let broken = page_of(cx, &ws, first);
    assert_eq!((broken.url.as_str(), broken.failed.as_deref()), (PAGE, Some("the connection was refused")), "the page failed at the address that it was asked for");
    assert_eq!(held(cx, &ws).map(|held| (held.tab, held.state, held.seen, held.rows.len())), Some((first, State::Armed, 2, 1)), "the record goes on with the row that it has");
    assert_eq!(look_of(cx, &ws, first), phone.0, "and the page is as wide as it was");

    // The person presses `Try again`: the address that did not load is asked for, once, of its own page, and the page loads. Its script says that it is in place in the new document and the request that
    // failed is made again, and fails again: the same record goes on, with a row for each, and the page was given the script once.
    let mark = host.mark();
    kit::click(cx, handle, "native-", "native-try-again");
    let asked: Vec<Call> = host.since(mark).into_iter().filter(|call| matches!(call, Call::Go(..))).collect();
    assert_eq!(asked, vec![Call::Go(first, Go::Url(PAGE.to_string()))], "one request, of the page that failed, for the address that it did not load");
    loaded(cx, &ws, first, PAGE, "Launch");
    settle(cx, handle);
    assert!(page_of(cx, &ws, first).failed.is_none(), "the page loads");
    assert!(hear(cx, &ws, first, &hello(&attempt)));
    assert!(hear(cx, &ws, first, &begins(&attempt, 1, "POST", &orders)));
    assert!(hear(cx, &ws, first, &gives_up(&attempt, 1, "network", 40)));
    assert_eq!(held(cx, &ws).map(|held| (held.tab, held.state, held.seen, held.rows.len())), Some((first, State::Armed, 3, 2)), "three requests were made, two got no answer, and the long one is still open");
    assert_eq!(host.records_of(first).iter().filter(|call| call.is_some()).count(), 1, "the page was given the script once, and a try again asked it nothing more");
    assert_eq!(look_of(cx, &ws, first), phone.0, "the width that was chosen is the tab's after the try again");

    // The person goes to the other tab, whose page says things in the record's own word and in words of its own: the record ends where it stood and keeps both rows, and nothing of that page is counted.
    select_tab(cx, handle, &ws, other);
    settle(cx, handle);
    let left = held(cx, &ws).expect("the record is held");
    assert_eq!((left.tab, left.state, left.seen, left.rows.len()), (first, State::Ended(Stop::Left), 3, 2));
    assert_eq!(host.records_of(first).last(), Some(&None), "the page that was left is told to let go");
    assert!(host.records_of(other).is_empty(), "and no other page was given a script");
    for id in 1..=3 {
        assert!(!hear(cx, &ws, other, &begins(&attempt, id, "GET", "https://docs.test/chatter")), "the record's word from another tab's page is not heard");
        assert!(!hear(cx, &ws, other, &gives_up("cp-another-tab", id, "network", 5)));
    }
    // The page that was left says what it had in flight, late: it is nothing to a record that ended.
    assert!(hear(cx, &ws, first, &begins(&attempt, 7, "GET", "https://api.test/late")));
    assert!(hear(cx, &ws, first, &gives_up(&attempt, 7, "network", 90)));

    // The person comes back: the record is what it was when the page was left, no record starts by itself, and the page is as wide as it was.
    select_tab(cx, handle, &ws, first);
    settle(cx, handle);
    assert_eq!(held(cx, &ws), Some(left), "nothing that the pages said since is in the record");
    assert!(!sheet_is_open(cx, &ws), "and nothing is shown until the person asks");
    assert_eq!((look_of(cx, &ws, first), look_of(cx, &ws, other)), phone, "the width is the tab's own: the failure, the try again and the other tab took none");
    assert_eq!(draft(cx, &ws), written, "the prompt has what it had");

    // What it found is there to look at. The person ticks the row of the second try alone, and it goes to the prompt after what they wrote, once.
    do_page(cx, handle, &ws, PageDo::RecordShow);
    assert!(sheet_is_open(cx, &ws), "what it found is shown when the person asks for it");
    tick_rows(cx, &ws, &[1]);
    add(cx, handle, &ws);
    let said = draft(cx, &ws);
    assert!(said.starts_with(&written), "what the person wrote stays where it was: {said}");
    assert_eq!(said.matches("Failed requests recorded").count(), 1, "the rows are in the prompt once: {said}");
    assert!(said.contains("app.test/projects/launch") && said.contains("(1 of 3 requests seen)"), "the page is named, and how many of its requests the row is of: {said}");
    assert!(said.contains("POST https://api.test/v1/orders: no answer (network error or blocked), 40 ms"), "the row that was ticked is there: {said}");
    assert!(!said.contains("30 ms") && !said.contains("api.test/v1/events") && !said.contains("api.test/late") && !said.contains("docs.test"), "no row that was not ticked, no request that was open, and nothing of the other page or said late, is there: {said}");
    nothing_private(&said, "the prompt");
    no_query(&said);
    assert_eq!((look_of(cx, &ws, first), look_of(cx, &ws, other)), phone);

    // Asking again from this tab starts from nothing, with a word of its own: the old word and the other page's are nobody's, the other page never has a script, and the prompt is as it was.
    do_page(cx, handle, &ws, PageDo::Record);
    let again = nonce_of(cx, &ws).expect("a record was made");
    assert_ne!(again, attempt);
    assert_eq!(held(cx, &ws).map(|held| (held.tab, held.state, held.seen, held.rows.len())), Some((first, State::Armed, 0, 0)), "a new attempt starts from nothing");
    assert_eq!(host.records_of(first).iter().filter(|call| call.is_some()).count(), 2, "the page was given the script of the new record, once");
    assert!(host.records_of(other).is_empty());
    assert!(hear(cx, &ws, first, &hello(&again)));
    assert!(!hear(cx, &ws, other, &begins(&again, 1, "GET", "https://docs.test/chatter")), "the new word from the other tab's page is not heard either");
    assert!(!hear(cx, &ws, first, &begins(&attempt, 8, "GET", "https://api.test/late")), "and what the old record was told is nobody's now");
    assert_eq!(draft(cx, &ws), said, "the prompt has what it had, once");
    assert_eq!(look_of(cx, &ws, first), phone.0);
}

#[gpui_kit::test]
fn a_tab_that_moves_to_another_page_before_a_frame_has_seen_it_takes_nothing_that_page_does_into_the_attempt_and_a_retry_there_starts_from_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = scene(cx);
    let first = front(cx, &ws);
    loaded(cx, &ws, first, PAGE, "Launch");
    do_page(cx, handle, &ws, PageDo::Record);
    let attempt = nonce_of(cx, &ws).expect("a record was made");
    assert!(hear(cx, &ws, first, &hello(&attempt)));
    assert!(hear(cx, &ws, first, &begins(&attempt, 1, "GET", "https://api.test/v1/items")));
    assert!(hear(cx, &ws, first, &ends(&attempt, 1, 500, 9)));
    assert!(hear(cx, &ws, first, &begins(&attempt, 2, "GET", "https://api.test/v1/export")));

    // A link is followed in the tab. The system tells of the move, and then of the words of the page it moved to, which carry the record's own word (the script is put in every document of the
    // web view): all in one go, with no frame between that has asked where the page is.
    for change in [Change::Loading(true), Change::Url(OTHER.to_string())] {
        say(cx, &ws, first, change);
    }
    assert!(hear(cx, &ws, first, &hello(&attempt)), "the new page's greeting is the record's word, so the pick never takes it for its own");
    assert_eq!(held(cx, &ws).map(|held| held.state), Some(State::Ended(Stop::Left)), "the record ended with the first word of the page that the tab moved to");
    assert_eq!(host.records_of(first).last(), Some(&None), "and the page is told to let go");
    assert!(hear(cx, &ws, first, &begins(&attempt, 1, "GET", &format!("https://docs.test/search?q=hunter2&key={SECRET}"))));
    assert!(hear(cx, &ws, first, &ends(&attempt, 1, 404, 7)));
    assert!(hear(cx, &ws, first, &gives_up(&attempt, 2, "network", 8)));
    for change in [Change::Title("Guide".to_string()), Change::Loading(false)] {
        say(cx, &ws, first, change);
    }
    settle(cx, handle);
    let items = Row { method: "GET".to_string(), address: "https://api.test/v1/items".to_string(), to: None, outcome: Outcome::Status(500), took_ms: 9 };
    assert_eq!(
        held(cx, &ws),
        Some(Held { tab: first, state: State::Ended(Stop::Left), seen: 2, rows: vec![items], chosen: vec![false] }),
        "it has the two requests of the first page and the one that failed, and nothing that the next page did, before or after a frame"
    );

    // What it found is what the person can choose from: the first page's row goes to the prompt with the first page's name, and nothing of the page that came after.
    do_page(cx, handle, &ws, PageDo::RecordShow);
    tick_rows(cx, &ws, &[0]);
    add(cx, handle, &ws);
    let said = draft(cx, &ws);
    assert!(said.contains("app.test/projects/launch") && said.contains("1. GET https://api.test/v1/items: status 500, 9 ms") && said.contains("(1 of 2 requests seen)"), "{said}");
    assert!(!said.contains("docs.test") && !said.contains("404") && !said.contains("v1/export"), "nothing of the page that came after, and no request that did not fail, is in it: {said}");
    nothing_private(&said, "the prompt");
    no_query(&said);

    // The person asks again on the page that the tab is at now: from nothing, with a word of its own, so what the first record was told is nobody's, and what is added has this page's failure and
    // none of the first attempt.
    do_page(cx, handle, &ws, PageDo::Record);
    let again = nonce_of(cx, &ws).expect("a record was made");
    assert_ne!(again, attempt);
    assert_eq!(held(cx, &ws).map(|held| (held.tab, held.state, held.seen, held.rows.len())), Some((first, State::Armed, 0, 0)), "a new attempt starts from nothing");
    assert!(!hear(cx, &ws, first, &ends(&attempt, 2, 500, 3)), "the first record's word is nobody's now");
    assert!(hear(cx, &ws, first, &hello(&again)));
    assert!(hear(cx, &ws, first, &begins(&again, 1, "GET", "https://docs.test/api/search")));
    assert!(hear(cx, &ws, first, &ends(&again, 1, 404, 7)));
    do_page(cx, handle, &ws, PageDo::RecordStop);
    tick_rows(cx, &ws, &[0]);
    add(cx, handle, &ws);
    let both = draft(cx, &ws);
    assert!(both.starts_with(&said), "what was in the prompt stays: {both}");
    let more = &both[said.len()..];
    assert!(more.contains("docs.test/guide") && more.contains("1. GET https://docs.test/api/search: status 404, 7 ms"), "the retry's failure is added: {more}");
    assert!(!more.contains("app.test") && !more.contains("api.test") && !more.contains("500"), "and nothing of the first attempt: {more}");
    nothing_private(more, "what was added");
    no_query(more);
}

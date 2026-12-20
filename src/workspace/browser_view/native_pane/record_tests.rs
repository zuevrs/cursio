//! The record of failed requests, as the window holds it, against a host that keeps what it was asked and says what it can see (`life_kit_tests.rs`). What these tests hold to: the record is put into the
//! tab in front, after it was asked for, and into no other; it ends where the attempt does or where the person leaves the page; a tab that is closed takes it away; nothing private that a page's
//! requests carried is in a row or in a line that the window says; and a record that was in no position to know never says that nothing failed. The words that the page's script sends are
//! said here as the script says them. A real web view is not part of this: that the script runs in a page is for the minis (`native_record_real_tests`).
use super::life_kit_tests::*;
use super::*;
use crate::browser::native::capture::{Row, Sees, State, Stop, Summary};
use crate::browser::native::model::Change;
use crate::workspace::float_window_tests::settle;
use gpui_kit::{AnyWindowHandle, ClipboardItem, TestAppContext};

/// What the window holds of a record, as a test reads it.
#[derive(Debug, PartialEq)]
struct Held {
    tab: TabId,
    state: State,
    rows: usize,
    seen: u32,
    chosen: Vec<bool>,
}

fn held(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<Held> {
    cx.update(|cx| {
        let recording = ws.read(cx).browser.native.as_ref()?.recording.as_ref()?;
        Some(Held {
            tab: recording.tab,
            state: recording.capture.state(),
            rows: recording.capture.rows().len(),
            seen: recording.capture.seen(),
            chosen: recording.chosen.clone(),
        })
    })
}

fn rows_of(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<Row> {
    cx.update(|cx| ws.read(cx).browser.native.as_ref().and_then(|native| native.recording.as_ref()).map(|recording| recording.capture.rows().to_vec()).unwrap_or_default())
}

fn summary(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<Summary> {
    cx.update(|cx| ws.read(cx).browser.native.as_ref().and_then(|native| native.recording.as_ref()).and_then(|recording| recording.capture.summary()))
}

/// The word that this record's messages carry.
fn nonce(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> String {
    cx.update(|cx| {
        ws.read(cx).browser.native.as_ref().and_then(|native| native.recording.as_ref()).map(|recording| recording.capture.nonce().to_string()).expect("a record is held")
    })
}

fn sheet_is_requests(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    cx.update(|cx| ws.read(cx).browser.native.as_ref().is_some_and(|native| native.sheet == Some(Sheet::Requests)))
}

/// What the foot says, if it says anything.
fn said(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| ws.read(cx).browser.said.as_ref().map(|(said, _)| said.clone()))
}

/// The lines of the head's `...` that are for the record.
fn record_menu(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<MenuLine> {
    cx.update(|cx| ws.read(cx).page_menu_groups().into_iter().flatten().filter(|line| line.key.starts_with("page-record")).collect())
}

/// What a line of the page's group does.
fn page_do(line: &MenuLine) -> Option<PageDo> {
    if let LineDo::Page(what) = &line.what { Some(*what) } else { None }
}

/// A line of the menu is pressed, as the pane's menu does it.
fn ask(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, what: PageDo) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.page_menu_do(what, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The page's script says something, as the system's web view hands it over: true when the window took it for the record's.
fn hear(cx: &mut TestAppContext, ws: &Entity<Workspace>, tab: TabId, json: &str) -> bool {
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_record_hears(tab, json, cx)))
}

/// The record's clock goes on to `now` milliseconds from its start.
fn tick(cx: &mut TestAppContext, ws: &Entity<Workspace>, now: u64) {
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_record_tick_at(now, cx)));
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

/// A window with a host that can look at requests, the first tab's page at an address, and a record asked for on it that the page has said it is in.
fn recording(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, Rc<Record>, TabId, String) {
    let (guard, handle, ws, host) = open(cx);
    host.sees.set(Sees::Scripts);
    let tab = front(cx, &ws);
    ask(cx, handle, &ws, PageDo::Record);
    let word = nonce(cx, &ws);
    assert!(hear(cx, &ws, tab, &hello(&word)), "the page's greeting is the record's");
    (guard, handle, ws, host, tab, word)
}

#[gpui_kit::test]
fn a_page_view_that_cannot_see_requests_says_so_and_is_asked_for_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    let tab = front(cx, &ws);
    let lines = record_menu(cx, &ws);
    assert_eq!(lines.len(), 1, "the line is there, so that a person who looks for it is told why they cannot have it");
    assert!(!lines[0].enabled && lines[0].why_not.is_some(), "grey, with its reason: {:?}", lines[0].why_not);
    ask(cx, handle, &ws, PageDo::Record);
    assert!(host.records_of(tab).is_empty(), "nothing was asked of a host that cannot look");
    assert_eq!(held(cx, &ws), None, "and no record was made, so none can ever say that nothing failed");
    assert!(said(cx, &ws).is_some(), "the person is told that it cannot be done");
    host.sees.set(Sees::Scripts);
    let lines = record_menu(cx, &ws);
    assert!(lines[0].enabled && lines[0].why_not.is_none(), "where the host can look the line is ready");
}

#[gpui_kit::test]
fn a_record_is_put_into_the_tab_in_front_after_it_was_asked_for_and_taken_off_when_it_ends(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    host.sees.set(Sees::Scripts);
    let first = front(cx, &ws);
    let second = open_tab(cx, handle, &ws, Some("https://two.test/"));
    assert!(host.records_of(first).is_empty() && host.records_of(second).is_empty(), "nothing is put into any page before the person asked");
    ask(cx, handle, &ws, PageDo::Record);
    assert!(host.records_of(first).is_empty(), "the tab behind is not asked");
    let word = nonce(cx, &ws);
    let put = host.records_of(second);
    assert_eq!(put.len(), 1, "one script goes into the tab in front: {put:?}");
    assert!(put[0].as_deref().is_some_and(|script| script.contains(&word)), "and it carries the word that only this record knows");
    assert_eq!(held(cx, &ws).map(|held| (held.tab, held.state)), Some((second, State::Armed)));
    let menu = record_menu(cx, &ws);
    assert_eq!(menu.iter().map(page_do).collect::<Vec<_>>(), vec![Some(PageDo::RecordStop)], "while it goes on the menu offers to stop it");

    assert!(hear(cx, &ws, second, &hello(&word)));
    assert!(hear(cx, &ws, second, &begins(&word, 1, "GET", "https://api.two.test/items")));
    assert!(hear(cx, &ws, second, &begins(&word, 2, "POST", "https://api.two.test/save")));
    assert!(hear(cx, &ws, second, &ends(&word, 1, 200, 12)));
    assert!(hear(cx, &ws, second, &ends(&word, 2, 500, 80)));
    assert!(!sheet_is_requests(cx, &ws), "the sheet waits for the attempt to be over");
    tick(cx, &ws, 20_000);
    assert_eq!(held(cx, &ws).map(|held| held.state), Some(State::Ended(Stop::Done)));
    assert_eq!(rows_of(cx, &ws).len(), 1, "the request that went well is no row");
    assert_eq!(host.records_of(second), vec![put[0].clone(), None], "the page is told to stop reporting when the record ends");
    assert!(sheet_is_requests(cx, &ws), "what it found is shown where the person is looking");
    settle(cx, handle);
    assert!(sheet_is_requests(cx, &ws), "and the sheet draws");
    let mut described = String::new();
    cx.update(|cx| ws.read(cx).native_describe(&mut described));
    assert!(described.contains("requests") && described.contains("rows 1"), "a scripted run reads it: {described}");
    assert!(host.records_of(first).is_empty(), "the tab behind was never asked");
}

#[gpui_kit::test]
fn what_is_not_the_records_word_is_nothing_to_it(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    host.sees.set(Sees::Scripts);
    let tab = front(cx, &ws);
    let other = open_tab(cx, handle, &ws, Some("https://two.test/"));
    select_tab(cx, handle, &ws, tab);
    ask(cx, handle, &ws, PageDo::Record);
    let word = nonce(cx, &ws);
    assert!(!hear(cx, &ws, tab, &hello("cp-0000000000000000")), "a page that does not know the word cannot speak for the record");
    assert!(!hear(cx, &ws, other, &hello(&word)), "and the word of this record is not heard from another tab");
    assert!(!hear(cx, &ws, tab, "not a message"), "words that are no message are no record's");
    assert!(!hear(cx, &ws, tab, &word.repeat(2000)), "and neither is one that is longer than a message can be");
    assert!(!hear(cx, &ws, tab, &begins(&word, 1, "GET", "https://x.test/").replace("\"s\"", "\"zz\"")), "a kind that the record does not know is nothing");
    let picks = cx.update(|cx| ws.read(cx).browser.native.as_ref().map(|native| native.nonce.clone()).expect("the pages are made"));
    assert!(!hear(cx, &ws, tab, &hello(&picks)), "the pick's own word is the pick's, and goes on to it");
    assert_eq!(held(cx, &ws).map(|held| (held.seen, held.rows)), Some((0, 0)), "nothing was taken from any of them");
    assert!(hear(cx, &ws, tab, &hello(&word)));
}

#[gpui_kit::test]
fn a_record_that_was_never_greeted_says_it_could_not_begin_and_never_that_nothing_failed(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    host.sees.set(Sees::Scripts);
    let tab = front(cx, &ws);
    ask(cx, handle, &ws, PageDo::Record);
    let word = nonce(cx, &ws);
    // The page makes requests and the script is not heard: it is no greeting, so nothing is known.
    assert!(hear(cx, &ws, tab, &begins(&word, 1, "GET", "https://api.test/a")));
    tick(cx, &ws, 3_000);
    assert_eq!(held(cx, &ws).map(|held| held.state), Some(State::Ended(Stop::Unhooked)));
    assert_eq!(summary(cx, &ws), Some(Summary::CouldNotBegin));
    assert!(sheet_is_requests(cx, &ws), "it says so where the person is looking");
    assert_eq!(host.records_of(tab).last(), Some(&None), "and the page is told to let go");
}

#[gpui_kit::test]
fn a_record_that_saw_the_page_make_requests_and_none_fail_says_no_request_failed_with_the_count(cx: &mut TestAppContext) {
    let (_guard, _handle, ws, _host, tab, word) = recording(cx);
    assert!(hear(cx, &ws, tab, &begins(&word, 1, "GET", "https://api.test/a")));
    assert!(hear(cx, &ws, tab, &ends(&word, 1, 200, 5)));
    assert!(hear(cx, &ws, tab, &begins(&word, 2, "GET", "https://api.test/b")));
    assert!(hear(cx, &ws, tab, &ends(&word, 2, 304, 5)));
    tick(cx, &ws, 5_000);
    assert_eq!(summary(cx, &ws), Some(Summary::NoFailures { seen: 2 }));
}

#[gpui_kit::test]
fn a_record_whose_page_made_no_requests_says_so_and_ends_after_a_minute(cx: &mut TestAppContext) {
    let (_guard, _handle, ws, host, tab, _word) = recording(cx);
    tick(cx, &ws, 59_000);
    assert_eq!(held(cx, &ws).map(|held| held.state), Some(State::Armed), "it waits for the person to reproduce the problem");
    tick(cx, &ws, 60_000);
    assert_eq!(held(cx, &ws).map(|held| held.state), Some(State::Ended(Stop::Expired)));
    assert_eq!(summary(cx, &ws), Some(Summary::NothingSeen), "a page that made no request is not a page whose requests all went well");
    assert_eq!(host.records_of(tab).last(), Some(&None));
}

#[gpui_kit::test]
fn a_page_that_is_left_ends_the_record_and_a_reload_or_a_new_query_does_not(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host, tab, word) = recording(cx);
    assert!(hear(cx, &ws, tab, &begins(&word, 1, "GET", "https://api.test/a")));
    assert!(hear(cx, &ws, tab, &ends(&word, 1, 503, 9)));
    say(cx, &ws, tab, Change::Url("https://example.com/#top".to_string()));
    say(cx, &ws, tab, Change::Url("https://example.com/?page=2".to_string()));
    settle(cx, handle);
    assert_eq!(held(cx, &ws).map(|held| held.state), Some(State::Armed), "the same page again, with another query or a fragment, is the page the record was asked for");
    say(cx, &ws, tab, Change::Url("https://example.com/other".to_string()));
    settle(cx, handle);
    assert_eq!(held(cx, &ws).map(|held| (held.state, held.rows)), Some((State::Ended(Stop::Left), 1)), "another page ends it, and what it found stays");
    assert_eq!(host.records_of(tab).last(), Some(&None), "the page is told to let go");
    assert!(!sheet_is_requests(cx, &ws), "a page that was left is not covered by a sheet that nobody asked to see");
    assert!(said(cx, &ws).is_some(), "the foot says that it ended");
    // Late words of the old page are nothing.
    assert!(hear(cx, &ws, tab, &begins(&word, 9, "GET", "https://api.test/late")));
    assert_eq!(held(cx, &ws).map(|held| held.seen), Some(1));
}

#[gpui_kit::test]
fn a_record_that_went_with_its_page_ends_as_one_that_was_left_and_the_loss_of_no_record_or_of_another_tabs_is_nothing_to_it(cx: &mut TestAppContext) {
    let (_guard, _handle, ws, host, tab, word) = recording(cx);
    assert!(hear(cx, &ws, tab, &begins(&word, 1, "GET", "https://api.test/a")));
    assert!(hear(cx, &ws, tab, &ends(&word, 1, 503, 9)));
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_record_lost(tab.wrapping_add(1), cx)));
    assert_eq!(held(cx, &ws).map(|held| held.state), Some(State::Armed), "what the host says of the record of a tab that is not this record's is nothing to it");
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_record_lost(tab, cx)));
    assert_eq!(held(cx, &ws).map(|held| (held.tab, held.state, held.rows, held.seen)), Some((tab, State::Ended(Stop::Left), 1, 1)), "a record that went with its page ends as one that was left, and what it found stays");
    assert_eq!(host.records_of(tab).last(), Some(&None), "the page that is there is told to let go: it is the one that was made again, and has none to take out");
    assert_eq!(said(cx, &ws).as_deref(), Some(tr!("Stopped recording requests: the page was left")), "the foot says that it ended, and not that nothing failed");
    assert!(!sheet_is_requests(cx, &ws), "no sheet covers a page that nobody asked to look at again");
    assert_eq!(summary(cx, &ws), Some(Summary::Failed { failed: 1, seen: 1 }), "what was seen before the page went is what it says, and no more");
    // A record that has ended is not ended again, and what the old page says late is nothing.
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_record_lost(tab, cx)));
    assert!(hear(cx, &ws, tab, &begins(&word, 9, "GET", "https://api.test/late")));
    assert_eq!(held(cx, &ws).map(|held| (held.state, held.seen)), Some((State::Ended(Stop::Left), 1)));
    assert_eq!(host.records_of(tab).iter().filter(|call| call.is_none()).count(), 1, "the page was told to let go once");
}

#[gpui_kit::test]
fn another_tab_in_front_ends_the_record_and_a_new_one_is_for_that_tab_alone(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host, first, word) = recording(cx);
    assert!(hear(cx, &ws, first, &begins(&word, 1, "GET", "https://api.test/a")));
    assert!(hear(cx, &ws, first, &ends(&word, 1, 404, 9)));
    let second = open_tab(cx, handle, &ws, Some("https://two.test/"));
    settle(cx, handle);
    assert_eq!(held(cx, &ws).map(|held| (held.tab, held.state)), Some((first, State::Ended(Stop::Left))));
    assert_eq!(host.records_of(first).last(), Some(&None), "the tab that was left is told to let go");
    let menu = record_menu(cx, &ws);
    assert_eq!(menu.iter().map(page_do).collect::<Vec<_>>(), vec![Some(PageDo::Record)], "the tab in front has nothing of the other tab's record: it can only ask for its own");
    ask(cx, handle, &ws, PageDo::Record);
    assert_eq!(held(cx, &ws).map(|held| (held.tab, held.rows, held.state)), Some((second, 0, State::Armed)), "one record is held, and it is the new one's");
    assert_eq!(host.records_of(second).iter().filter(|call| call.is_some()).count(), 1);
    select_tab(cx, handle, &ws, first);
    settle(cx, handle);
    assert_eq!(held(cx, &ws).map(|held| (held.tab, held.state)), Some((second, State::Ended(Stop::Left))), "the first tab's rows were let go of when the second record was asked for");
    agree(cx, &ws, &host, "after the records");
}

#[gpui_kit::test]
fn a_tab_that_is_closed_takes_its_record_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    host.sees.set(Sees::Scripts);
    let _first = front(cx, &ws);
    let second = open_tab(cx, handle, &ws, Some("https://two.test/"));
    ask(cx, handle, &ws, PageDo::Record);
    assert!(held(cx, &ws).is_some());
    close_tab(cx, handle, &ws, second);
    settle(cx, handle);
    assert_eq!(held(cx, &ws), None, "nothing of the tab is kept");
    assert_eq!(host.records_of(second).iter().filter(|call| call.is_some()).count(), 1, "and the page that is gone was not asked anything after");
    let mut described = String::new();
    cx.update(|cx| ws.read(cx).native_describe(&mut described));
    assert!(!described.contains("native record"), "{described}");
}

#[gpui_kit::test]
fn the_person_stops_a_record_and_sees_what_it_found(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host, tab, word) = recording(cx);
    assert!(hear(cx, &ws, tab, &begins(&word, 1, "PUT", "https://api.test/a")));
    assert!(hear(cx, &ws, tab, &gives_up(&word, 1, "timeout", 30_000)));
    ask(cx, handle, &ws, PageDo::RecordStop);
    assert_eq!(held(cx, &ws).map(|held| (held.state, held.rows)), Some((State::Ended(Stop::Stopped), 1)));
    assert!(sheet_is_requests(cx, &ws));
    assert_eq!(host.records_of(tab).last(), Some(&None));
    let menu = record_menu(cx, &ws);
    assert_eq!(
        menu.iter().map(|line| (page_do(line), line.enabled)).collect::<Vec<_>>(),
        vec![(Some(PageDo::RecordShow), true), (Some(PageDo::Record), true)],
        "what it found can be looked at again, and a new one asked for"
    );
    // Asking again starts from nothing, with a word of its own.
    let before = word.clone();
    ask(cx, handle, &ws, PageDo::Record);
    assert_ne!(nonce(cx, &ws), before);
    assert_eq!(held(cx, &ws).map(|held| (held.rows, held.seen, held.state)), Some((0, 0, State::Armed)));
    assert!(!sheet_is_requests(cx, &ws), "the sheet of the earlier record is not this one's");
    assert!(!hear(cx, &ws, tab, &begins(&before, 2, "GET", "https://api.test/b")), "and the old word is no longer heard");
}

#[gpui_kit::test]
fn a_view_that_refuses_the_script_leaves_no_record(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    host.sees.set(Sees::Scripts);
    let tab = front(cx, &ws);
    host.refuse_record.set(true);
    ask(cx, handle, &ws, PageDo::Record);
    assert_eq!(host.records_of(tab).len(), 1, "it was asked once");
    assert_eq!(held(cx, &ws), None, "and refused: no record stands that could say nothing failed");
    assert!(!sheet_is_requests(cx, &ws));
    assert!(said(cx, &ws).is_some(), "the person is told");
    ask(cx, handle, &ws, PageDo::Record);
    assert!(held(cx, &ws).is_some(), "a second ask, that the view takes, makes one");
}

#[gpui_kit::test]
fn the_agents_browser_coming_to_the_front_ends_the_record_of_a_page(cx: &mut TestAppContext) {
    let (_guard, _handle, ws, host, tab, _word) = recording(cx);
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            ws.native_show(Source::Agent, cx);
            ws.native_record_follow(cx);
        })
    });
    assert_eq!(held(cx, &ws).map(|held| held.state), Some(State::Ended(Stop::Left)));
    assert_eq!(host.records_of(tab).last(), Some(&None));
}

#[gpui_kit::test]
fn nothing_private_that_the_requests_carried_is_in_a_row_in_the_log_or_in_what_goes_to_the_prompt(cx: &mut TestAppContext) {
    let (_guard, _handle, ws, _host, tab, word) = recording(cx);
    let secret = "s3cr3tvalue1234567890abcdef";
    let person = "bob@example.com";
    let sent = [
        format!("https://api.test/v1/users/{person}/reset/{secret}?token={secret}&email=bob%40example.com#frag-{secret}"),
        format!("https://bob:hunter2@api.test/v1/orders?api_key={secret}"),
        format!("https://api.test/v1/session;jsessionid={secret}/profile"),
        format!("https://cdn.test/download/0123456789/file.bin?sig={secret}"),
    ];
    for (n, address) in sent.iter().enumerate() {
        let id = n as u32 + 1;
        assert!(hear(cx, &ws, tab, &begins(&word, id, "POST", address)));
    }
    assert!(hear(cx, &ws, tab, &ends_after_redirect(&word, 1, 500, &format!("https://login.test/callback?code={secret}&state=a#x"))));
    assert!(hear(cx, &ws, tab, &ends(&word, 2, 403, 7)));
    assert!(hear(cx, &ws, tab, &gives_up(&word, 3, "network", 7)));
    assert!(hear(cx, &ws, tab, &ends(&word, 4, 404, 7)));
    tick(cx, &ws, 20_000);
    let rows = rows_of(cx, &ws);
    assert_eq!(rows.len(), 4, "every one of them failed and is a row");
    let kept = format!("{rows:?}");
    let report = {
        let refs: Vec<&Row> = rows.iter().collect();
        crate::browser::native::capture::report(&refs, &crate::browser::native::capture::minimize("https://example.com/?next=/account/9999999999"), 4)
    };
    let mut described = String::new();
    cx.update(|cx| ws.read(cx).native_describe(&mut described));
    #[cfg(target_os = "macos")]
    let logged = window_said().join("\n");
    #[cfg(not(target_os = "macos"))]
    let logged = String::new();
    let foot = said(cx, &ws).unwrap_or_default();
    for (place, text) in [("a row", &kept), ("the report for the prompt", &report), ("the scripted run's lines", &described), ("the window's log", &logged), ("the foot", &foot)] {
        for private in [secret, person, "bob", "hunter2", "frag-", "jsessionid", "0123456789", "9999999999", "state=a", "code="] {
            assert!(!text.contains(private), "{private:?} is in {place}: {text}");
        }
    }
    assert!(kept.contains("api.test") && kept.contains("login.test"), "the places that failed are still said: {kept}");
}

#[gpui_kit::test]
fn the_person_chooses_the_rows_and_none_is_chosen_for_them_and_with_no_thread_nothing_goes_anywhere(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _host, tab, word) = recording(cx);
    for (id, status) in [(1u32, 500u16), (2, 404)] {
        assert!(hear(cx, &ws, tab, &begins(&word, id, "GET", &format!("https://api.test/r{id}"))));
        assert!(hear(cx, &ws, tab, &ends(&word, id, status, 3)));
    }
    tick(cx, &ws, 20_000);
    assert_eq!(held(cx, &ws).map(|held| held.chosen), Some(vec![false, false]), "the record ticks nothing: that is for the person");
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_record_toggle(1, cx)));
    assert_eq!(held(cx, &ws).map(|held| held.chosen), Some(vec![false, true]));
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_record_choose_all(true, cx)));
    assert_eq!(held(cx, &ws).map(|held| held.chosen), Some(vec![true, true]));
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_record_choose_all(false, cx)));
    assert_eq!(held(cx, &ws).map(|held| held.chosen), Some(vec![false, false]));
    // A press on the end of the list of rows asks for a row that is not there: nothing.
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_record_toggle(9, cx)));
    assert_eq!(held(cx, &ws).map(|held| held.chosen), Some(vec![false, false]));
    // The window has a shell and no Thread: the rows that were chosen go nowhere, nothing is put on the clipboard, and nothing is lost.
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("what the person copied".to_string())));
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_record_toggle(0, cx)));
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_record_add(window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text())), Some("what the person copied".to_string()), "the clipboard is the person's");
    assert!(said(cx, &ws).is_some(), "the foot says there is no Thread to add them to");
    assert_eq!(held(cx, &ws).map(|held| held.chosen), Some(vec![true, false]), "and what was chosen stays chosen");
    // With nothing chosen there is nothing to add, and nothing is said.
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_record_choose_all(false, cx)));
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_record_add(window, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn a_discarded_record_is_gone_and_a_page_that_still_ran_it_is_told_to_stop(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host, tab, _word) = recording(cx);
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_record_discard(window, cx))).expect("the window is open");
    assert_eq!(held(cx, &ws), None);
    assert_eq!(host.records_of(tab).len(), 2, "put in, taken off: {:?}", host.records_of(tab));
    assert_eq!(host.records_of(tab).last(), Some(&None));
}

#[gpui_kit::test]
fn more_than_a_record_keeps_ends_it_and_says_how_much_was_left_out(cx: &mut TestAppContext) {
    let (_guard, _handle, ws, _host, tab, word) = recording(cx);
    let most = crate::browser::native::capture::MOST_ROWS as u32;
    for id in 1..=most + 1 {
        assert!(hear(cx, &ws, tab, &begins(&word, id, "GET", "https://api.test/a")));
        assert!(hear(cx, &ws, tab, &ends(&word, id, 500, 1)));
    }
    assert_eq!(held(cx, &ws).map(|held| (held.state, held.rows)), Some((State::Ended(Stop::Full), most as usize)));
    assert!(sheet_is_requests(cx, &ws));
    let left = cx.update(|cx| ws.read(cx).browser.native.as_ref().and_then(|native| native.recording.as_ref()).map(|recording| recording.capture.left_out()));
    assert_eq!(left, Some(1));
}

//! What a person's Browser keeps and what it lets go of when the system's web view is let go of and made again (`sleep.rs`), or ends, where the work stands beside a Thread: a tab laid out at a phone's
//! width and zoomed, the failed requests that a record of it found and the question about a page that did not load, both put on the prompt of the Thread as words with nothing private in them, and
//! what the new web view has of any of it. The window is GPUI's test platform, the pages are a host that writes down what it was asked (`life_kit_tests.rs`), and every word that a page says is said
//! by the test, as the system says it: nothing here starts a web view, a program or a connection.
use super::super::head_like_thread_tests::frames;
use super::life_kit_tests::*;
use super::sleep_tests::{asleep, browser_in_front, tabs};
use super::*;
use crate::browser::native::capture::Sees;
use crate::browser::native::model::Change;
use crate::browser::native::width::PageWidth;
use crate::chat::Event as Told;
use crate::config::PageLook;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::float_window_tests::settle;
use crate::workspace::popover_kit as kit;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const BASE: PaneId = 7960;
/// The Thread of an agent, and beside it the Browser, in one tab.
const THREAD: PaneId = BASE;
const BROWSER: PaneId = BASE + 1;
const SHELL: PaneId = BASE + 2;

/// The page that the person works on: the address carries what only the person holds.
const PAGE: &str = "https://app.test/projects/launch?token=s3cr3tvalue1234567890abcdef&email=bob%40example.com#frag-s3cr3tvalue1234567890abcdef";
const OTHER: &str = "https://docs.test/guide";
/// A page that did not load, with a token in its address.
const SHOP: &str = "https://shop.example/plans?token=abc123secret456&page=2";
const REFUSED: &str = "the connection was refused";
const SECRET: &str = "s3cr3tvalue1234567890abcdef";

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
            Told::Hello { who: "Claude".into(), cwd: "/w/restore".into(), ready: true, session: Some("restore".into()) },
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

/// What the foot says, if it says anything.
fn foot(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| ws.read(cx).browser.said.as_ref().map(|(said, _)| said.clone()))
}

/// A page of the web in the tab, as the system tells of one that loaded.
fn loaded(cx: &mut TestAppContext, ws: &Entity<Workspace>, tab: TabId, url: &str, title: &str) {
    for change in [Change::Loading(true), Change::Url(url.to_string()), Change::Title(title.to_string()), Change::Loading(false)] {
        say(cx, ws, tab, change);
    }
}

/// A page that did not load, as the system tells of it: the address that was asked for stays the page's and the system calls its page blank.
fn did_not_load(cx: &mut TestAppContext, ws: &Entity<Workspace>, tab: TabId, url: &str, why: &str) {
    for change in [Change::Loading(true), Change::Url(url.to_string()), Change::Failed(why.to_string()), Change::Url(String::new()), Change::Loading(false)] {
        say(cx, ws, tab, change);
    }
}

/// A line of the `...` menu is pressed.
fn do_page(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, what: PageDo) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.page_menu_do(what, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The page in front is laid out at a phone's width and zoomed one step, as the menu does it.
fn phone_and_zoomed(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) {
    do_page(cx, handle, ws, PageDo::Width(PageWidth::Phone));
    do_page(cx, handle, ws, PageDo::ZoomIn);
}

/// An address is opened as a link of a Thread opens it.
fn link(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, url: &str) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.browser_navigate_url(url.to_string(), By::Link, window, cx))).expect("the window is open");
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

/// The look of a page that was zoomed one step and laid out for a phone.
fn phone() -> (u32, Option<u32>) {
    (110, PageWidth::Phone.css())
}

/// The word that the record held now carries, if one is held.
fn nonce_of(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| ws.read(cx).browser.native.as_ref().and_then(|native| native.recording.as_ref()).map(|recording| recording.capture.nonce().to_string()))
}

/// The rows that are ticked in the record held now, if one is held.
fn chosen(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<Vec<bool>> {
    cx.update(|cx| ws.read(cx).browser.native.as_ref().and_then(|native| native.recording.as_ref()).map(|recording| recording.chosen.clone()))
}

fn sheet_is_open(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    cx.update(|cx| ws.read(cx).browser.native.as_ref().is_some_and(|native| native.sheet.is_some()))
}

/// What the head's `...` offers about the record, for the tab in front.
fn record_lines(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<PageDo> {
    cx.update(|cx| ws.read(cx).record_lines().into_iter().filter_map(|line| if let LineDo::Page(what) = line.what { Some(what) } else { None }).collect())
}

fn hear(cx: &mut TestAppContext, ws: &Entity<Workspace>, tab: TabId, json: &str) -> bool {
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_record_hears(tab, json, cx)))
}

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

fn gives_up(nonce: &str, id: u32, why: &str, took: u32) -> String {
    word(nonce, &format!(r#""k":"x","i":{id},"w":"{why}","d":{took}"#))
}

/// A record of the failed requests of the page in front: asked for and greeted by the page, which makes three requests, one of them that goes well, and goes quiet. What it found is two rows, the
/// order that failed with a status and then the download that got no answer, and its sheet stands over the page. The word that its messages carried is the answer.
fn recorded(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, tab: TabId) -> String {
    do_page(cx, handle, ws, PageDo::Record);
    let nonce = nonce_of(cx, ws).expect("a record was made");
    assert!(hear(cx, ws, tab, &hello(&nonce)), "the page's greeting is the record's");
    assert!(hear(cx, ws, tab, &begins(&nonce, 1, "POST", &format!("https://api.test/v1/orders?api_key={SECRET}"))));
    assert!(hear(cx, ws, tab, &begins(&nonce, 2, "GET", "https://api.test/v1/items")));
    assert!(hear(cx, ws, tab, &begins(&nonce, 3, "GET", &format!("https://cdn.test/download/0123456789/file.bin?sig={SECRET}"))));
    assert!(hear(cx, ws, tab, &ends(&nonce, 1, 500, 80)));
    assert!(hear(cx, ws, tab, &ends(&nonce, 2, 200, 12)));
    assert!(hear(cx, ws, tab, &gives_up(&nonce, 3, "network", 30)));
    tick(cx, ws, 20_000);
    assert_eq!(chosen(cx, ws), Some(vec![false, false]), "two requests failed, and the record ticks nothing");
    assert!(sheet_is_open(cx, ws), "what it found is shown where the person is looking");
    nonce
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
    for private in [SECRET, "bob", "0123456789", "frag-", "abc123secret456", "hunter2"] {
        assert!(!text.contains(private), "{private:?} is in {place}: {text}");
    }
}

/// The words of failed requests that go to a prompt have no query in them, and no name of a key that a query held.
fn no_query(text: &str) {
    for query in ["?", "api_key", "sig=", "token="] {
        assert!(!text.contains(query), "{query:?} is in the rows that went to the prompt: {text}");
    }
}

/// The system is short of memory and the Browser is out of view: whether its web view was let go of. A frame is drawn after it, so that what the last ones held of the web view is let go of too.
fn sleeps(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) -> bool {
    browser_in_front(cx, ws, false);
    let gone = cx.update(|cx| ws.update(cx, |ws, cx| ws.native_sleep_for_memory(Duration::ZERO, Instant::now(), cx)));
    frames(cx, handle);
    gone
}

/// The person is back at the Browser and the first frame that draws it makes a web view again, over a host that can see requests and is a new one.
fn wakes(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) -> Rc<Record> {
    browser_in_front(cx, ws, true);
    let host = Rc::new(Record::default());
    host.sees.set(Sees::Scripts);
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
fn a_phone_width_tab_that_added_its_failed_requests_to_the_prompt_comes_back_as_it_was_and_the_prompt_keeps_them_once(cx: &mut TestAppContext) {
    let (_guard, handle, ws, old) = scene(cx);
    let first = front(cx, &ws);
    loaded(cx, &ws, first, PAGE, "Launch");
    let other = open_tab(cx, handle, &ws, Some(OTHER));
    loaded(cx, &ws, other, OTHER, "Guide");
    select_tab(cx, handle, &ws, first);
    phone_and_zoomed(cx, handle, &ws);
    assert_eq!((look_of(cx, &ws, first), look_of(cx, &ws, other)), (phone(), (100, None)), "the page in front is laid out for a phone and zoomed, the other is as pages open");

    let old_word = recorded(cx, handle, &ws, first);
    tick_rows(cx, &ws, &[0, 1]);
    add(cx, handle, &ws);
    let kept = draft(cx, &ws);
    assert!(kept.contains("app.test/projects/launch") && kept.contains("api.test") && kept.contains("cdn.test"), "the page and the two places that failed are in the prompt: {kept}");
    nothing_private(&kept, "the prompt");
    no_query(&kept);

    // The system is short of memory and the Browser is out of view: the web view goes, with the record, and the prompt is the Thread's.
    assert!(sleeps(cx, handle, &ws), "the web view of a Browser that nobody sees is let go of");
    assert!(old.ended(), "the host is gone");
    assert_eq!(draft(cx, &ws), kept, "the prompt was not touched");
    let waiting = asleep(cx, &ws).expect("the pages wait");
    assert_eq!((waiting.urls.clone(), waiting.front), (vec![PAGE.to_string(), OTHER.to_string()], 0));
    assert_eq!(waiting.looks, vec![PageLook { zoom: Some(110), width: Some(390) }, PageLook::default()], "each page keeps how it was looked at");

    let new = wakes(cx, handle, &ws);
    let ids = tab_ids(cx, &ws);
    assert_eq!(tabs(cx, &ws), (vec![PAGE.to_string(), OTHER.to_string()], Some(PAGE.to_string())), "the pages are open in their order, and the one that was in front is in front");
    assert_eq!(front(cx, &ws), ids[0]);
    assert_eq!((look_of(cx, &ws, ids[0]), look_of(cx, &ws, ids[1])), (phone(), (100, None)), "the page in front is a phone's width and zoomed as it was, and the other took none of it");
    assert_eq!(draft(cx, &ws), kept, "the prompt has what it had, and once");
    assert_eq!(nonce_of(cx, &ws), None, "the new web view holds no record: what the old one found is not this page's");
    assert!(!sheet_is_open(cx, &ws), "and no sheet of it stands over the page");
    assert_eq!(record_lines(cx, &ws), vec![PageDo::Record], "the menu offers a record from nothing, and none of rows that are gone");
    assert!(!hear(cx, &ws, ids[0], &begins(&old_word, 9, "GET", "https://api.test/late")), "the word of the old record is nobody's");
    add(cx, handle, &ws);
    assert_eq!(draft(cx, &ws), kept, "a press on the button that adds rows has none to add");
    assert!(new.records_of(ids[0]).is_empty() && new.records_of(ids[1]).is_empty(), "no page of the new web view was given a script before the person asked");

    // A record that is asked for now is the restored tab's own, from nothing, and with a word of its own.
    do_page(cx, handle, &ws, PageDo::Record);
    let new_word = nonce_of(cx, &ws).expect("a record was made");
    assert_ne!(new_word, old_word);
    assert_eq!(chosen(cx, &ws), Some(Vec::new()), "nothing is ticked in it");
    let put = new.records_of(ids[0]);
    assert_eq!(put.len(), 1, "one script went into the tab in front: {put:?}");
    assert!(put[0].as_deref().is_some_and(|script| script.contains(&new_word) && !script.contains(&old_word)));
    assert!(!hear(cx, &ws, ids[0], &begins(&old_word, 10, "GET", "https://api.test/late")), "and the old word is still nobody's");
}

#[gpui_kit::test]
fn a_page_that_did_not_load_keeps_its_address_its_look_and_its_one_question_through_a_restart_of_the_web_view_and_is_asked_for_again_by_its_own_tab(cx: &mut TestAppContext) {
    let (_guard, handle, ws, old) = scene(cx);
    let first = front(cx, &ws);
    did_not_load(cx, &ws, first, SHOP, REFUSED);
    phone_and_zoomed(cx, handle, &ws);
    // A second page that was asked for at the same address and did not load either: it is in front and is laid out as pages open.
    let second = open_tab(cx, handle, &ws, Some(SHOP));
    did_not_load(cx, &ws, second, SHOP, REFUSED);
    assert_eq!((look_of(cx, &ws, first), look_of(cx, &ws, second)), (phone(), (100, None)));
    frames(cx, handle);
    let drawn = kit::spots(cx, handle, "native-");
    assert!(drawn.contains_key("native-try-again") && drawn.contains_key("native-ask-agent"), "the page has both ways out: {:?}", drawn.keys().collect::<Vec<_>>());

    kit::click(cx, handle, "native-", "native-ask-agent");
    let asked = draft(cx, &ws);
    assert!(asked.contains("shop.example/plans") && asked.contains(REFUSED), "the question names the page and why: {asked}");
    nothing_private(&asked, "the prompt");

    // The layout says the two pages, each how it was looked at, and says it the same after it is written and read.
    let state = cx.update(|cx| ws.read(cx).state(cx));
    let saved = state.browser_pages.clone().expect("the pages are in the layout");
    assert_eq!((saved.urls.clone(), saved.front), (vec![SHOP.to_string(), SHOP.to_string()], 1), "two pages at one address are two pages, and the second is in front");
    assert_eq!(saved.looks, vec![PageLook { zoom: Some(110), width: Some(390) }, PageLook::default()]);
    let read_back: crate::config::State = serde_json::from_str(&serde_json::to_string(&state).expect("the layout is written")).expect("the layout is read");
    assert_eq!(read_back.browser_pages, Some(saved), "the layout that was written is the layout that is read");

    assert!(sleeps(cx, handle, &ws));
    let mark = old.mark();
    let new = wakes(cx, handle, &ws);
    let ids = tab_ids(cx, &ws);
    assert_eq!(tabs(cx, &ws), (vec![SHOP.to_string(), SHOP.to_string()], Some(SHOP.to_string())));
    assert_eq!(front(cx, &ws), ids[1], "the second of the two is in front, as it was");
    assert_eq!((look_of(cx, &ws, ids[0]), look_of(cx, &ws, ids[1])), (phone(), (100, None)), "each of the two keeps its own look: they are told apart by their place and not by their address");
    for id in &ids {
        let page = page_of(cx, &ws, *id);
        assert!(page.failed.is_none() && page.loading && page.url == SHOP, "a page that is asked for again is on its way, at the address that was asked for: {page:?}");
    }
    assert_eq!(draft(cx, &ws), asked, "the prompt has the one question that it had");

    // The new web view cannot reach it either: the page in front says so and is asked for again, in its own tab, by the address it was asked for.
    did_not_load(cx, &ws, ids[1], SHOP, REFUSED);
    frames(cx, handle);
    kit::click(cx, handle, "native-", "native-try-again");
    assert_eq!(new.of(ids[1]).last(), Some(&Call::Go(ids[1], Go::Url(SHOP.to_string()))), "the tab in front is asked for the address again");
    assert!(new.of(ids[0]).iter().all(|call| !matches!(call, Call::Go(..))), "and the other page at that address is left alone");
    assert!(old.since(mark).is_empty(), "nothing was asked of the web view that was let go of");
    assert_eq!(draft(cx, &ws), asked, "asking again adds no second question");
}

#[gpui_kit::test]
fn a_web_view_let_go_of_between_the_choosing_of_rows_and_the_press_that_adds_them_adds_nothing_and_the_next_record_starts_with_none_chosen(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _old) = scene(cx);
    let tab = front(cx, &ws);
    loaded(cx, &ws, tab, PAGE, "Launch");
    recorded(cx, handle, &ws, tab);
    tick_rows(cx, &ws, &[1]);
    assert_eq!(chosen(cx, &ws), Some(vec![false, true]));
    let before = foot(cx, &ws);

    assert!(sleeps(cx, handle, &ws));
    add(cx, handle, &ws);
    assert_eq!(draft(cx, &ws), "", "the web view is gone with the rows: nothing is added");
    assert_eq!(foot(cx, &ws), before, "and nothing is said of an adding that did not happen");

    let _new = wakes(cx, handle, &ws);
    let tab = front(cx, &ws);
    assert_eq!(chosen(cx, &ws), None, "no row is chosen in a web view that holds no record");
    add(cx, handle, &ws);
    assert_eq!(draft(cx, &ws), "", "and the press has nothing to add after the page is back either");

    // The page makes the same requests again and a record of them starts from nothing: the row that was chosen before is not chosen now.
    recorded(cx, handle, &ws, tab);
    tick_rows(cx, &ws, &[0]);
    add(cx, handle, &ws);
    let added = draft(cx, &ws);
    assert!(added.contains("api.test") && !added.contains("cdn.test"), "only the row that was ticked in this record went: {added}");
    nothing_private(&added, "the prompt");
    no_query(&added);
}

#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn a_page_whose_process_ended_between_the_choosing_of_rows_and_the_press_that_adds_them_adds_those_rows_and_no_others(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = scene(cx);
    let tab = front(cx, &ws);
    loaded(cx, &ws, tab, PAGE, "Launch");
    phone_and_zoomed(cx, handle, &ws);
    let word_of_the_record = recorded(cx, handle, &ws, tab);
    tick_rows(cx, &ws, &[1]);
    let asked_of_the_page = host.records_of(tab);

    // The page's process ends and the system loads the page again by itself (`Event::Crashed`): the window's record is the window's, and the page is the same page.
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_hear(web::Event::Crashed { tab }, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(front(cx, &ws), tab, "the same tab is in front");
    assert_eq!(look_of(cx, &ws, tab), phone(), "and it is laid out as it was");
    assert_eq!(chosen(cx, &ws), Some(vec![false, true]), "the rows that were ticked are the rows that are ticked");
    assert_eq!(nonce_of(cx, &ws), Some(word_of_the_record), "the record is the one that was asked for");
    assert!(sheet_is_open(cx, &ws), "and what it found is still shown");
    assert_eq!(host.records_of(tab), asked_of_the_page, "and the page was asked nothing more about it");

    add(cx, handle, &ws);
    let added = draft(cx, &ws);
    assert!(added.contains("cdn.test") && !added.contains("api.test"), "the row that was ticked is added, and the other is not: {added}");
    nothing_private(&added, "the prompt");
    no_query(&added);
}

/// The person writes in the prompt of the Thread beside the Browser, as the words of a page are put there: after what is written.
fn typed(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, words: &str) {
    handle
        .update(cx, |_, window, cx| {
            let chat = ws.read(cx).panes[&THREAD].chat.clone().expect("the pane is a Thread");
            chat.update(cx, |chat, cx| chat.add_text(words, window, cx));
        })
        .expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_record_that_went_with_its_page_in_the_middle_of_an_attempt_keeps_what_it_found_for_the_press_that_adds_it_and_a_record_that_is_refused_and_asked_for_again_leaves_the_prompt_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = scene(cx);
    let tab = front(cx, &ws);
    loaded(cx, &ws, tab, PAGE, "Launch");
    typed(cx, handle, &ws, "My own words about this page.");
    let written = draft(cx, &ws);
    assert!(written.starts_with("My own words about this page."), "what the person wrote is in the prompt: {written}");
    do_page(cx, handle, &ws, PageDo::Record);
    let first = nonce_of(cx, &ws).expect("a record was made");
    assert!(hear(cx, &ws, tab, &hello(&first)), "the page's greeting is the record's");
    assert!(hear(cx, &ws, tab, &begins(&first, 1, "POST", &format!("https://api.test/v1/orders?api_key={SECRET}"))));
    assert!(hear(cx, &ws, tab, &begins(&first, 3, "GET", &format!("https://cdn.test/download/0123456789/file.bin?sig={SECRET}"))));
    assert!(hear(cx, &ws, tab, &ends(&first, 1, 500, 80)));
    assert!(hear(cx, &ws, tab, &gives_up(&first, 3, "network", 30)));

    // The browser process of the web view ends in the middle of the attempt and the page is made again with no record (`Event::RecordLost`): the record ends as it does for a page that was left, and what it found is
    // held for the menu to show and covers nothing by itself.
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_record_lost(tab, cx)));
    cx.run_until_parked();
    assert_eq!(chosen(cx, &ws), Some(vec![false, false]), "the two requests that failed are held, and none is ticked for the person");
    assert!(!sheet_is_open(cx, &ws), "a record that went with its page says so in the foot and puts no sheet over the page");
    assert_eq!(record_lines(cx, &ws), vec![PageDo::RecordShow, PageDo::Record], "what it found can be looked at, and a new record asked for");
    assert_eq!(draft(cx, &ws), written, "and nothing went to the prompt by itself");
    do_page(cx, handle, &ws, PageDo::RecordShow);
    assert!(sheet_is_open(cx, &ws));
    tick_rows(cx, &ws, &[1]);
    add(cx, handle, &ws);
    let added = draft(cx, &ws);
    assert!(added.starts_with(&written), "what was written stays where it was: {added}");
    assert!(added.contains("cdn.test") && !added.contains("api.test"), "the row that was ticked is added, and the other is not: {added}");
    nothing_private(&added, "the prompt");
    no_query(&added);

    // The person asks again and the page cannot take the script: no record is held, the prompt is as it was, and a record that is asked for once more is a record of its own.
    host.refuse_record.set(true);
    do_page(cx, handle, &ws, PageDo::Record);
    assert_eq!(nonce_of(cx, &ws), None, "a record that the page refused is no record");
    assert_eq!(draft(cx, &ws), added, "and the prompt is as it was");
    let before = host.records_of(tab).iter().filter(|script| script.is_some()).count();
    let second = recorded(cx, handle, &ws, tab);
    assert_ne!(second, first, "the record that is asked for again has a word of its own");
    assert_eq!(host.records_of(tab).iter().filter(|script| script.is_some()).count(), before + 1, "and the page was asked for it once");
    assert!(!hear(cx, &ws, tab, &begins(&first, 1, "GET", "https://late.test/x")), "the words that the page before says late are nobody's");
    tick_rows(cx, &ws, &[0]);
    add(cx, handle, &ws);
    let again = draft(cx, &ws);
    assert!(again.starts_with(&added), "what was in the prompt stays and the rows of this record are put after it: {again}");
    assert!(again.contains("api.test") && !again.contains("late.test"), "the row of this record is added, and no word of the one before: {again}");
    assert_eq!(again.matches("cdn.test").count(), added.matches("cdn.test").count(), "and the row that was added before is not added again: {again}");
    nothing_private(&again, "the prompt");
    no_query(&again);
}

#[gpui_kit::test]
fn a_loss_that_the_host_tells_of_between_the_choosing_of_rows_and_the_press_that_adds_them_leaves_the_record_the_rows_and_the_prompt_as_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = scene(cx);
    let tab = front(cx, &ws);
    loaded(cx, &ws, tab, PAGE, "Launch");
    phone_and_zoomed(cx, handle, &ws);
    typed(cx, handle, &ws, "My own words about this page.");
    let written = draft(cx, &ws);
    let word_of_the_record = recorded(cx, handle, &ws, tab);
    tick_rows(cx, &ws, &[1]);
    let asked_of_the_page = host.records_of(tab);

    // The browser process of the web view ends and the host says that a record went with the page (`Event::RecordLost`): this record ended before, the page had none to lose, and the loss is nothing to it.
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_record_lost(tab, cx)));
    cx.run_until_parked();
    assert_eq!(front(cx, &ws), tab, "the same tab is in front");
    assert_eq!(look_of(cx, &ws, tab), phone(), "and it is laid out as it was");
    assert_eq!(chosen(cx, &ws), Some(vec![false, true]), "the rows that were ticked are the rows that are ticked");
    assert_eq!(nonce_of(cx, &ws), Some(word_of_the_record), "the record is the one that was asked for");
    assert!(sheet_is_open(cx, &ws), "and what it found is still shown");
    assert_eq!(host.records_of(tab), asked_of_the_page, "and the page was asked nothing more about it");
    assert_eq!(draft(cx, &ws), written, "nothing went to the prompt by itself");

    add(cx, handle, &ws);
    let added = draft(cx, &ws);
    assert!(added.starts_with(&written), "what was written stays where it was: {added}");
    assert!(added.contains("cdn.test") && !added.contains("api.test"), "the row that was ticked is added, and the other is not: {added}");
    nothing_private(&added, "the prompt");
    no_query(&added);
}

#[gpui_kit::test]
fn switching_to_another_workspace_tab_ends_the_attempt_even_before_the_next_frame(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = scene(cx);
    let tab = front(cx, &ws);
    loaded(cx, &ws, tab, PAGE, "Launch");
    do_page(cx, handle, &ws, PageDo::Record);
    let nonce = nonce_of(cx, &ws).expect("a record was made");
    assert!(hear(cx, &ws, tab, &hello(&nonce)));
    assert!(hear(cx, &ws, tab, &begins(&nonce, 1, "GET", "https://api.test/one")));
    assert!(hear(cx, &ws, tab, &ends(&nonce, 1, 404, 18)));
    browser_in_front(cx, &ws, false);
    assert!(hear(cx, &ws, tab, &begins(&nonce, 2, "GET", "https://other.test/two")));
    assert_eq!(host.records_of(tab).last(), Some(&None));
    assert!(record_lines(cx, &ws).is_empty());
    browser_in_front(cx, &ws, true);
    assert_eq!(chosen(cx, &ws), Some(vec![false]));
    tick_rows(cx, &ws, &[0]);
    add(cx, handle, &ws);
    let added = draft(cx, &ws);
    assert!(added.contains("api.test") && !added.contains("other.test"), "{added}");
}

#[gpui_kit::test]
fn rows_that_are_added_while_another_tab_is_in_front_go_to_no_prompt_and_wait_for_the_press_that_comes_in_the_tab_of_the_browser(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _host) = scene(cx);
    let tab = front(cx, &ws);
    loaded(cx, &ws, tab, PAGE, "Launch");
    typed(cx, handle, &ws, "My own words about this page.");
    let written = draft(cx, &ws);
    recorded(cx, handle, &ws, tab);
    tick_rows(cx, &ws, &[1]);

    // The press comes while the first tab, a shell's, is in front: the Thread of the Browser's tab is not the one that the person is in, and the shell has none to give the rows to.
    browser_in_front(cx, &ws, false);
    let said_before = foot(cx, &ws);
    add(cx, handle, &ws);
    assert_eq!(draft(cx, &ws), written, "the Thread of the other tab was given nothing");
    assert_ne!(foot(cx, &ws), said_before, "and the foot says that there is no Thread to give them to");
    assert_eq!(chosen(cx, &ws), Some(vec![false, true]), "the rows that were ticked are still ticked");
    assert!(sheet_is_open(cx, &ws), "and what the record found is still there to be looked at");

    // The other tab might also have a Thread. It must not inherit the selection or receive a report meant for the Browser's own tab.
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&SHELL].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[
                Told::Reset,
                Told::Hello { who: "Claude".into(), cwd: "/w/other".into(), ready: true, session: Some("other".into()) },
                Told::Takes { image: true },
            ], cx)
        });
    });
    cx.run_until_parked();
    let other = cx.update(|cx| ws.read(cx).panes[&SHELL].chat.clone().expect("the other tab has its own Thread"));
    let original = cx.update(|cx| other.read(cx).draft(cx));
    let nonce = nonce_of(cx, &ws);
    do_page(cx, handle, &ws, PageDo::Record);
    assert_eq!(nonce_of(cx, &ws), nonce, "the other tab cannot start over on the same page");
    tick_rows(cx, &ws, &[0]);
    add(cx, handle, &ws);
    assert_eq!(cx.update(|cx| other.read(cx).draft(cx)), original);
    assert_eq!(chosen(cx, &ws), Some(vec![false, true]));
    assert_eq!(draft(cx, &ws), written);

    // Back in the Browser's tab the same press adds them, once.
    browser_in_front(cx, &ws, true);
    add(cx, handle, &ws);
    let added = draft(cx, &ws);
    assert!(added.starts_with(&written), "what was written stays where it was: {added}");
    assert!(added.contains("cdn.test") && !added.contains("api.test"), "the row that was ticked is added, and the other is not: {added}");
    nothing_private(&added, "the prompt");
    no_query(&added);
}

#[gpui_kit::test]
fn a_web_view_that_ends_between_the_choosing_of_rows_and_the_press_that_adds_them_leaves_the_prompt_and_the_layout_and_the_next_start_opens_the_same_pages(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _old) = scene(cx);
    let first = front(cx, &ws);
    loaded(cx, &ws, first, PAGE, "Launch");
    phone_and_zoomed(cx, handle, &ws);
    let second = open_tab(cx, handle, &ws, Some(OTHER));
    loaded(cx, &ws, second, OTHER, "Guide");
    select_tab(cx, handle, &ws, first);
    recorded(cx, handle, &ws, first);
    tick_rows(cx, &ws, &[0]);
    let layout = cx.update(|cx| ws.read(cx).browser_pages_saved()).expect("the pages are in the layout");
    assert_eq!(layout.looks, vec![PageLook { zoom: Some(110), width: Some(390) }, PageLook::default()]);
    let before = foot(cx, &ws);

    // The web view ends, as the arm that hears `Event::Down` has it: the pages are kept for the layout, the web view is let go of, and the window keeps its pictures.
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            ws.native_pages_went_down();
            ws.native_stop(cx);
            ws.browser.native_failed = true;
        })
    });
    add(cx, handle, &ws);
    assert_eq!(draft(cx, &ws), "", "nothing was added: the rows went with the web view");
    assert_eq!(foot(cx, &ws), before, "and nothing is said of an adding that did not happen");
    assert_eq!(cx.update(|cx| ws.read(cx).browser_pages_saved()), Some(layout.clone()), "the layout still has the pages, in their order, with the look of each");

    // The next start reads the layout that was written, and its first web view opens the same pages, the same one in front, each as it was looked at.
    let written = serde_json::to_string(&cx.update(|cx| ws.read(cx).state(cx))).expect("the layout is written");
    let read: crate::config::State = serde_json::from_str(&written).expect("the layout is read");
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.browser.native_failed = false;
            ws.giving.pages_down = None;
            ws.browser_pages_restored(read.browser_pages.as_ref());
        })
    });
    let new = wakes(cx, handle, &ws);
    let ids = tab_ids(cx, &ws);
    assert_eq!(tabs(cx, &ws), (vec![PAGE.to_string(), OTHER.to_string()], Some(PAGE.to_string())));
    assert_eq!((look_of(cx, &ws, ids[0]), look_of(cx, &ws, ids[1])), (phone(), (100, None)));
    assert_eq!(nonce_of(cx, &ws), None, "a record is not part of a layout");
    assert!(!sheet_is_open(cx, &ws));
    assert!(new.records_of(ids[0]).is_empty(), "and no page was given a script");
    assert_eq!(draft(cx, &ws), "");
}

#[gpui_kit::test]
fn a_link_to_an_address_that_two_pages_have_leaves_the_one_in_front_in_front_whether_the_web_view_is_there_or_let_go_of(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _old) = scene(cx);
    let first = front(cx, &ws);
    loaded(cx, &ws, first, PAGE, "Launch");
    phone_and_zoomed(cx, handle, &ws);
    let second = open_tab(cx, handle, &ws, Some(PAGE));
    loaded(cx, &ws, second, PAGE, "Launch");
    let third = open_tab(cx, handle, &ws, Some(OTHER));
    loaded(cx, &ws, third, OTHER, "Guide");
    select_tab(cx, handle, &ws, second);

    // Where the web view is there the page in front is looked at first: it has the address, and stays in front.
    link(cx, handle, &ws, PAGE);
    assert_eq!((tab_ids(cx, &ws).len(), front(cx, &ws)), (3, second), "the page in front has the address already");
    link(cx, handle, &ws, OTHER);
    assert_eq!(front(cx, &ws), third, "a link to an address that one page has brings that page to the front");
    select_tab(cx, handle, &ws, second);

    // Where it is let go of the same link leaves the same page in front, and it is that page that comes back in front, with its own look.
    assert!(sleeps(cx, handle, &ws));
    browser_in_front(cx, &ws, true);
    link(cx, handle, &ws, PAGE);
    let waiting = asleep(cx, &ws).expect("the pages wait");
    assert_eq!((waiting.urls.len(), waiting.front), (3, 1), "no page is added, and the second of the two is the one in front, as it was");
    assert!(cx.update(|cx| ws.read(cx).browser.pending.is_none()), "and nothing was kept for the browser of the pictures to open");
    let _new = wakes(cx, handle, &ws);
    let ids = tab_ids(cx, &ws);
    assert_eq!(front(cx, &ws), ids[1]);
    assert_eq!((look_of(cx, &ws, ids[0]), look_of(cx, &ws, ids[1]), look_of(cx, &ws, ids[2])), (phone(), (100, None), (100, None)));
}

#[gpui_kit::test]
fn closing_the_tab_whose_failed_requests_are_shown_leaves_the_tab_that_takes_its_place_with_its_own_page_and_none_of_them(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _host) = scene(cx);
    let first = front(cx, &ws);
    loaded(cx, &ws, first, OTHER, "Guide");
    let second = open_tab(cx, handle, &ws, Some(PAGE));
    loaded(cx, &ws, second, PAGE, "Launch");
    phone_and_zoomed(cx, handle, &ws);
    recorded(cx, handle, &ws, second);
    tick_rows(cx, &ws, &[0, 1]);

    close_tab(cx, handle, &ws, second);
    settle(cx, handle);
    assert_eq!(front(cx, &ws), first, "the page that is left takes its place");
    assert_eq!(look_of(cx, &ws, first), (100, None), "and has the look that it had, not the closed page's");
    assert_eq!(nonce_of(cx, &ws), None, "the record of the page that was closed is let go of");
    assert!(!sheet_is_open(cx, &ws), "and its sheet does not stand over the page that takes its place");
    assert!(!kit::spots(cx, handle, "native-sheet-").contains_key("native-sheet-close"), "no card is drawn over it");
    assert_eq!(record_lines(cx, &ws), vec![PageDo::Record], "the menu offers a record of this page, and none of rows that are gone");
    add(cx, handle, &ws);
    assert_eq!(draft(cx, &ws), "", "nothing of the closed page's rows goes to the prompt");
}

#[gpui_kit::test]
fn closing_a_tab_that_is_not_in_front_leaves_the_failed_requests_of_the_page_in_front_as_they_are(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _host) = scene(cx);
    let first = front(cx, &ws);
    loaded(cx, &ws, first, OTHER, "Guide");
    let second = open_tab(cx, handle, &ws, Some(PAGE));
    loaded(cx, &ws, second, PAGE, "Launch");
    phone_and_zoomed(cx, handle, &ws);
    let word_of_the_record = recorded(cx, handle, &ws, second);
    tick_rows(cx, &ws, &[0]);

    close_tab(cx, handle, &ws, first);
    settle(cx, handle);
    assert_eq!((tab_ids(cx, &ws), front(cx, &ws)), (vec![second], second), "the page that was in front is the one that is left");
    assert_eq!(look_of(cx, &ws, second), phone(), "and it is laid out as it was");
    assert_eq!(nonce_of(cx, &ws), Some(word_of_the_record), "its record is still its record");
    assert_eq!(chosen(cx, &ws), Some(vec![true, false]), "with the row that was ticked");
    assert!(sheet_is_open(cx, &ws), "and what it found is still shown where the person is looking");
    add(cx, handle, &ws);
    let added = draft(cx, &ws);
    assert!(added.contains("api.test") && !added.contains("cdn.test"), "the row that was ticked is added, and the other is not: {added}");
    nothing_private(&added, "the prompt");
    no_query(&added);
}

#[gpui_kit::test]
fn the_blank_tab_that_takes_the_place_of_the_last_page_that_is_closed_has_nothing_of_that_page(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _host) = scene(cx);
    let only = front(cx, &ws);
    loaded(cx, &ws, only, PAGE, "Launch");
    phone_and_zoomed(cx, handle, &ws);
    recorded(cx, handle, &ws, only);
    tick_rows(cx, &ws, &[0, 1]);

    close_tab(cx, handle, &ws, only);
    settle(cx, handle);
    let blank = front(cx, &ws);
    assert_ne!(blank, only);
    assert_eq!(tab_ids(cx, &ws), vec![blank], "the pane always has a tab");
    assert_eq!(page_of(cx, &ws, blank).url, "", "it is blank");
    assert_eq!(look_of(cx, &ws, blank), (100, None), "and is laid out as a new tab is, not as the page that was closed");
    assert_eq!(nonce_of(cx, &ws), None);
    assert!(!sheet_is_open(cx, &ws));
    add(cx, handle, &ws);
    assert_eq!(draft(cx, &ws), "");
}

#[gpui_kit::test]
fn the_rows_of_a_page_that_is_not_in_front_are_not_ticked_or_added_by_a_press_that_comes_while_another_page_is_in_front_and_are_added_once_back_at_their_page(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _host) = scene(cx);
    let first = front(cx, &ws);
    loaded(cx, &ws, first, PAGE, "Launch");
    typed(cx, handle, &ws, "My own words about this page.");
    let written = draft(cx, &ws);
    recorded(cx, handle, &ws, first);
    tick_rows(cx, &ws, &[0]);
    assert_eq!(chosen(cx, &ws), Some(vec![true, false]));

    // Another page of the Browser comes to the front. The record is the first page's, and a press that reaches the model now is not for it: it ticks nothing, ticks nothing more, and adds nothing to
    // the Thread that is beside the Browser.
    let second = open_tab(cx, handle, &ws, Some(OTHER));
    loaded(cx, &ws, second, OTHER, "Guide");
    tick_rows(cx, &ws, &[1]);
    assert_eq!(chosen(cx, &ws), Some(vec![true, false]), "a row of the first page's record was not ticked from the second page");
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_record_choose_all(true, cx)));
    assert_eq!(chosen(cx, &ws), Some(vec![true, false]), "and neither was every row");
    add(cx, handle, &ws);
    assert_eq!(draft(cx, &ws), written, "the first page's rows went to no prompt from the second page");

    // Back at the first page, the same press adds the row that was ticked there, once.
    select_tab(cx, handle, &ws, first);
    add(cx, handle, &ws);
    let added = draft(cx, &ws);
    assert!(added.starts_with(&written), "what was written stays where it was: {added}");
    assert!(added.contains("api.test") && !added.contains("cdn.test"), "the row that was ticked is added, and the other is not: {added}");
    assert_eq!(added.matches("api.test").count(), 1, "once: {added}");
    nothing_private(&added, "the prompt");
    no_query(&added);
}

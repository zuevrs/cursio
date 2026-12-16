//! The start page of an empty Browser (`start.rs`): what it lists and under which name, whose servers and pages they are, what a press and a key do, and that it is never drawn over a page that is
//! there, a page on its way, or a browser that did not start. The windows are GPUI's test platform with a stand-in for the system's web view that notes where it is sent: no server is looked for,
//! no tunnel is made, and the person's own browser is not started. Nothing here pins a look.
use super::head_like_thread_tests::{frames, idle_browser, native_browser_with, SHELL};
use super::start::{layout, typed_text, unalias, Key, Server};
use super::unreachable_tests::Noting;
use super::*;
use crate::browser::native::model::{Change, TabId};
use crate::browser::native::recents::Seen;
use crate::browser::native::Go;
use gpui_kit::{Keystroke, TestAppContext};
use std::cell::RefCell;

fn server(computer: Option<&str>, port: u16, mine: bool) -> Server {
    let place = computer.map_or("This Mac".to_string(), |name| format!("{name} \u{b7} SSH"));
    Server { computer: computer.map(str::to_string), place, port, mine, label: None, alias: None }
}

fn seen(url: &str, label: &str, host: &str) -> Seen {
    Seen { url: url.to_string(), label: label.to_string(), host: host.to_string() }
}

fn keys(layout: &super::start::Layout) -> Vec<Key> {
    layout.keys()
}

fn local(port: u16) -> Key {
    Key::Server { computer: None, port }
}

// ---- the lists, as plain facts ----------------------------------------------------------------------------------------

#[test]
fn a_project_s_own_servers_come_first_and_the_others_are_apart_under_their_own_caption() {
    let servers = [server(None, 5173, false), server(None, 3000, true), server(None, 8080, true)];
    let made = layout(Some("web"), &None, &servers, &[]);
    assert_eq!(made.parts.len(), 2);
    assert_eq!(made.parts[0].rows.iter().map(|row| row.key.clone()).collect::<Vec<_>>(), vec![local(3000), local(8080)], "the ports of the Project, in order");
    assert!(made.parts[0].caption.contains("web"), "the Project's servers say whose they are: {}", made.parts[0].caption);
    assert_eq!(made.parts[1].rows.iter().map(|row| row.key.clone()).collect::<Vec<_>>(), vec![local(5173)]);
    assert!(!made.parts[1].caption.contains("web"), "a server that no pane of the Project found is never called the Project's: {}", made.parts[1].caption);
}

#[test]
fn with_no_project_nothing_is_called_a_project_s_even_when_a_server_says_it_is() {
    let servers = [server(None, 5173, false), server(None, 3000, true)];
    let made = layout(None, &None, &servers, &[]);
    assert_eq!(made.parts.len(), 1, "one list: without a Project nothing can be said to belong to one");
    assert_eq!(keys(&made), vec![local(3000), local(5173)]);
}

#[test]
fn a_port_that_two_computers_have_is_two_rows_that_say_which_computer_each_is() {
    let servers = [server(Some("devbox"), 3000, true), server(None, 3000, true)];
    let made = layout(Some("web"), &None, &servers, &[]);
    let rows: Vec<_> = made.parts.iter().flat_map(|part| part.rows.iter()).collect();
    assert_eq!(rows.len(), 2);
    assert_ne!(rows[0].key, rows[1].key, "the rows are told apart by the Computer, not by the port alone");
    assert_ne!(rows[0].aside, rows[1].aside, "and each says its Computer");
    assert!(rows.iter().any(|row| row.aside.contains("devbox")));
    assert_eq!(rows[0].key, Key::Server { computer: None, port: 3000 }, "this Mac first");
}

#[test]
fn a_forward_with_another_port_here_says_both_ports_and_a_named_one_says_its_name() {
    let mut forwarded = server(Some("devbox"), 3000, true);
    forwarded.alias = Some(13000);
    forwarded.label = Some("api".to_string());
    let made = layout(Some("web"), &Some("devbox".to_string()), &[forwarded], &[]);
    let row = &made.parts[0].rows[0];
    assert!(row.tip.contains("13000") && row.tip.contains("3000"), "the line that a rest says: {}", row.tip);
    assert!(row.aside.contains("api"), "{}", row.aside);
    assert_eq!(row.title, "localhost:3000", "the title is the Computer's own port, which is what the Computer calls it");
}

#[test]
fn more_other_servers_than_fit_are_counted_and_the_pages_are_few() {
    let servers: Vec<Server> = (3000..3010).map(|port| server(None, port, false)).collect();
    let pages: Vec<Seen> = (0..9).map(|n| seen(&format!("https://docs.test/page{n}"), &format!("Page {n}"), "docs.test")).collect();
    let made = layout(Some("web"), &None, &servers, &pages);
    assert!(made.more > 0, "what does not fit is counted");
    let shown: usize = made.parts.iter().map(|part| part.rows.len()).sum();
    assert!(shown <= 4 + 4, "a short page: {shown} rows");
    assert_eq!(made.parts.last().expect("parts").rows[0].title, "Page 0", "newest first, as they were kept");
}

#[test]
fn a_page_that_is_the_root_of_a_listed_server_is_not_listed_twice() {
    let servers = [server(None, 3000, true)];
    let pages = [seen("http://localhost:3000/", "App", "localhost:3000"), seen("http://localhost:3000/docs", "Docs", "localhost:3000")];
    let made = layout(Some("web"), &None, &servers, &pages);
    let titles: Vec<&str> = made.parts.iter().flat_map(|part| part.rows.iter()).map(|row| row.title.as_str()).collect();
    assert_eq!(titles, vec!["localhost:3000", "Docs"], "the server's row opens the root; the page under it stays");
}

#[test]
fn nothing_to_offer_is_an_empty_page() {
    assert!(layout(Some("web"), &None, &[], &[]).is_empty());
    assert!(layout(None, &None, &[], &[]).keys().is_empty());
}

#[test]
fn each_row_is_a_child_of_the_page_after_the_room_above_and_the_captions() {
    let servers = [server(None, 3000, true), server(None, 5173, true), server(None, 8080, false)];
    let made = layout(Some("web"), &None, &servers, &[seen("https://docs.test/", "Docs", "docs.test")]);
    // The children: the room above (0), a caption (1), 3000 (2), 5173 (3), a caption (4), 8080 (5), a caption (6), the page (7).
    let children: Vec<_> = (0..5).map(|n| made.child_of(n)).collect();
    assert_eq!(children, vec![Some(2), Some(3), Some(5), Some(7), None], "{:?}", keys(&made));
    assert_eq!(layout(None, &None, &[], &[]).child_of(0), None);
}

#[test]
fn an_address_that_a_forward_made_is_kept_as_the_computer_says_it() {
    let aliases = [(13000, 3000), (14000, 4000)];
    assert_eq!(unalias("http://127.0.0.1:13000/app?x=1", &aliases).as_deref(), Some("http://localhost:3000/app?x=1"), "the query goes on to be refused where pages are kept");
    assert_eq!(unalias("http://localhost:14000/", &aliases).as_deref(), Some("http://localhost:4000/"));
    assert_eq!(unalias("http://127.0.0.1:9999/", &aliases), None, "a loopback port that no forward has is nobody's page to say");
    assert_eq!(unalias("https://127.0.0.1:13000/", &aliases), None, "the forward carries plain pages only");
    assert_eq!(unalias("https://docs.test/a", &aliases).as_deref(), Some("https://docs.test/a"), "a page of the web is as it is");
    assert_eq!(unalias("http://127.0.0.1/", &aliases), None, "a loopback address with no port is none of the forwards");
}

#[test]
fn a_letter_is_text_for_the_bar_and_a_chord_a_space_and_a_name_of_a_key_are_not() {
    let plain = |source: &'static str| Keystroke::parse(source).expect("a keystroke");
    assert_eq!(typed_text(&plain("a")).as_deref(), Some("a"));
    assert_eq!(typed_text(&plain("3")).as_deref(), Some("3"));
    assert_eq!(typed_text(&plain(":")).as_deref(), Some(":"));
    assert_eq!(typed_text(&plain("cmd-a")), None);
    assert_eq!(typed_text(&plain("ctrl-a")), None);
    assert_eq!(typed_text(&plain("space")), None, "space presses a row");
    assert_eq!(typed_text(&plain("enter")), None);
    assert_eq!(typed_text(&plain("down")), None);
    assert_eq!(typed_text(&plain("tab")), None);
    let shifted = Keystroke { key: "a".into(), key_char: Some("A".into()), modifiers: gpui_kit::Modifiers { shift: true, ..Default::default() } };
    assert_eq!(typed_text(&shifted).as_deref(), Some("A"));
    let bare_shift = Keystroke { key: "a".into(), key_char: None, modifiers: gpui_kit::Modifiers { shift: true, ..Default::default() } };
    assert_eq!(typed_text(&bare_shift), None, "a shifted key with no character says none");
}

// ---- in a window ---------------------------------------------------------------------------------------------------------

fn found(cx: &mut TestAppContext, ws: &Entity<Workspace>, ports: Vec<u16>) {
    cx.update(|cx| ws.update(cx, |ws, cx| ws.panes[&SHELL].terminal.update(cx, |terminal, _| terminal.ports = ports)));
}

fn shown(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<Key> {
    cx.update(|cx| ws.read(cx).browser.start.shown.borrow().clone())
}

fn the_tab(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> TabId {
    cx.update(|cx| ws.read(cx).native_tab().expect("a tab").id)
}

/// The first tab as a person finds it: nothing opened. (The window tests' stand-in for the person's pages hands over a tab that has an address, so that the pane draws it.)
fn blank(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, ws: &Entity<Workspace>) {
    let tab = the_tab(cx, ws);
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, Change::Url(String::new()), cx)));
    frames(cx, handle);
}

/// What the web view of the tab says as a page comes to `url` and ends loading.
fn the_page_comes(cx: &mut TestAppContext, ws: &Entity<Workspace>, tab: TabId, url: &str, title: &str) {
    for change in [Change::Loading(true), Change::Url(url.to_string()), Change::Title(title.to_string()), Change::Loading(false)] {
        cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, change, cx)));
    }
}

fn press(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, ws: &Entity<Workspace>, key: Key) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.browser_start_open(key, window, cx))).expect("the window is open");
    frames(cx, handle);
}

fn go(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, ws: &Entity<Workspace>, address: &str) {
    let address = address.to_string();
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.browser_go(&address, By::Typing, window, cx))).expect("the window is open");
    frames(cx, handle);
}

/// A key goes to the start page as the window hands it on: from a row or from the page.
fn key_down(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, ws: &Entity<Workspace>, source: &'static str) -> bool {
    let event = KeyDownEvent { keystroke: Keystroke::parse(source).expect("a keystroke"), is_held: false, prefer_character_input: false };
    let used = handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.browser_start_key(&event, window, cx))).expect("the window is open");
    frames(cx, handle);
    used
}

fn on_row(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, ws: &Entity<Workspace>) -> Option<usize> {
    let rows = shown(cx, ws);
    handle
        .update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.browser_start_on(&rows, window, cx)))
        .expect("the window is open")
}

#[gpui_kit::test]
fn the_servers_that_panes_found_are_the_rows_of_a_blank_page(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), _pane) = native_browser_with(cx, Rc::new(Noting(Rc::default())));
    blank(cx, handle, &ws);
    assert!(cx.update(|cx| ws.read(cx).browser_start_wanted()), "a blank tab of the person's pages is the start page's place");
    found(cx, &ws, vec![5173, 3000]);
    frames(cx, handle);
    assert_eq!(shown(cx, &ws), vec![local(3000), local(5173)]);
}

#[gpui_kit::test]
fn a_press_on_a_server_goes_the_way_that_typing_it_goes(cx: &mut TestAppContext) {
    let sent = Rc::new(RefCell::new(Vec::new()));
    let ((_guard, handle, ws), _pane) = native_browser_with(cx, Rc::new(Noting(sent.clone())));
    blank(cx, handle, &ws);
    found(cx, &ws, vec![3000]);
    frames(cx, handle);
    press(cx, handle, &ws, local(3000));
    let asked: Vec<String> = sent.borrow().iter().filter_map(|go| if let Go::Url(url) = go { Some(url.clone()) } else { None }).collect();
    assert_eq!(asked.len(), 1, "one address was sent: {asked:?}");
    assert!(asked[0].contains("localhost:3000"), "{asked:?}");
    assert!(!cx.update(|cx| ws.read(cx).browser_start_wanted()), "the page that is on its way is not covered by the start page");
    assert!(shown(cx, &ws).is_empty(), "and no row of it is left to press");
}

#[gpui_kit::test]
fn a_server_that_stopped_since_the_last_frame_is_not_opened_and_the_foot_says_so(cx: &mut TestAppContext) {
    let sent = Rc::new(RefCell::new(Vec::new()));
    let ((_guard, handle, ws), _pane) = native_browser_with(cx, Rc::new(Noting(sent.clone())));
    found(cx, &ws, vec![3000]);
    frames(cx, handle);
    // The pane stops hearing the port, and the press arrives before the next frame has drawn the list again.
    found(cx, &ws, vec![]);
    press(cx, handle, &ws, local(3000));
    assert!(sent.borrow().iter().all(|go| !matches!(go, Go::Url(_))), "nothing was opened: {:?}", sent.borrow().len());
    let said = cx.update(|cx| ws.read(cx).browser.said.clone());
    assert!(said.is_some_and(|(words, _)| words.contains("3000")), "the foot names the port that is gone");
    assert!(shown(cx, &ws).is_empty(), "the list was made again without it");
}

#[gpui_kit::test]
fn a_press_on_a_server_of_another_computer_than_this_window_s_opens_nothing(cx: &mut TestAppContext) {
    let sent = Rc::new(RefCell::new(Vec::new()));
    let ((_guard, handle, ws), _pane) = native_browser_with(cx, Rc::new(Noting(sent.clone())));
    found(cx, &ws, vec![3000]);
    frames(cx, handle);
    press(cx, handle, &ws, Key::Server { computer: Some("devbox".to_string()), port: 3000 });
    assert!(sent.borrow().iter().all(|go| !matches!(go, Go::Url(_))), "a row of the other Computer's 3000 is not this Mac's 3000");
}

#[gpui_kit::test]
fn a_page_that_the_person_opened_is_listed_for_the_next_blank_tab_and_one_with_a_token_is_not(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), _pane) = native_browser_with(cx, Rc::new(Noting(Rc::default())));
    let tab = the_tab(cx, &ws);
    go(cx, handle, &ws, "https://docs.test/guide");
    the_page_comes(cx, &ws, tab, "https://docs.test/guide", "The guide");
    go(cx, handle, &ws, "https://docs.test/callback?code=abc123");
    the_page_comes(cx, &ws, tab, "https://docs.test/callback?code=abc123", "Done");
    let scope = cx.update(|cx| ws.read(cx).browser_scope());
    let list = cx.update(|cx| ws.read(cx).browser.start.recents.list(&scope).to_vec());
    assert_eq!(list.len(), 1, "{list:?}");
    assert_eq!(list[0].url, "https://docs.test/guide");
    assert_eq!(list[0].label, "The guide");
}

#[gpui_kit::test]
fn a_page_that_the_person_did_not_open_here_is_not_kept(cx: &mut TestAppContext) {
    let ((_guard, _handle, ws), _pane) = native_browser_with(cx, Rc::new(Noting(Rc::default())));
    let tab = the_tab(cx, &ws);
    // The tab was given no address by an address action of this window: a page that came to it by itself is not a visit of anything.
    the_page_comes(cx, &ws, tab, "https://elsewhere.test/page", "Elsewhere");
    let scope = cx.update(|cx| ws.read(cx).browser_scope());
    assert!(cx.update(|cx| ws.read(cx).browser.start.recents.list(&scope).is_empty()));
}

#[gpui_kit::test]
fn a_project_has_its_own_recent_pages(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), _pane) = native_browser_with(cx, Rc::new(Noting(Rc::default())));
    let tab = the_tab(cx, &ws);
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser.start.fixture = Some(super::start::Fixture { project: Some(Some("one".to_string())), ..Default::default() })));
    go(cx, handle, &ws, "https://docs.test/one");
    the_page_comes(cx, &ws, tab, "https://docs.test/one", "One");
    let names = |cx: &mut TestAppContext| -> Vec<String> {
        cx.update(|cx| {
            let layout = ws.read(cx).browser_start_layout(cx);
            layout.parts.iter().flat_map(|part| part.rows.iter().map(|row| row.title.clone())).collect()
        })
    };
    assert_eq!(names(cx), vec!["One".to_string()]);
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser.start.fixture = Some(super::start::Fixture { project: Some(Some("two".to_string())), ..Default::default() })));
    assert!(names(cx).is_empty(), "the other Project sees none of it");
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser.start.fixture = Some(super::start::Fixture { project: Some(None), ..Default::default() })));
    assert!(names(cx).is_empty(), "nor does a tab that is in no Project");
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser.start.fixture = Some(super::start::Fixture { project: Some(Some("one".to_string())), ..Default::default() })));
    assert_eq!(names(cx), vec!["One".to_string()], "and the first has them back");
}

#[gpui_kit::test]
fn the_blank_page_is_not_the_start_page_while_a_load_is_on_its_way_or_a_card_is_over_it(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), _pane) = native_browser_with(cx, Rc::new(Noting(Rc::default())));
    blank(cx, handle, &ws);
    assert!(cx.update(|cx| ws.read(cx).browser_start_wanted()));
    go(cx, handle, &ws, "https://docs.test/slow");
    assert!(!cx.update(|cx| ws.read(cx).browser_start_wanted()), "a page on its way");
    let tab = the_tab(cx, &ws);
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, Change::Failed("it took too long".to_string()), cx)));
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, Change::Loading(false), cx)));
    assert!(!cx.update(|cx| ws.read(cx).browser_start_wanted()), "a page that did not load says why and is not empty");
}

#[gpui_kit::test]
fn the_streamed_page_is_empty_only_at_rest_or_blank(cx: &mut TestAppContext) {
    let ((_guard, _handle, ws), _pane) = idle_browser(cx);
    let wanted = |cx: &mut TestAppContext| cx.update(|cx| ws.read(cx).browser_start_wanted());
    assert!(wanted(cx), "the browser at rest");
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser.conn = Conn::Starting));
    assert!(!wanted(cx), "a browser that is being looked for is not at rest");
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser.conn = Conn::Failed("it did not open".to_string())));
    assert!(!wanted(cx), "a browser that failed says so");
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser.conn = Conn::Disconnected));
    assert!(!wanted(cx), "a browser that stopped says so");
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser.conn = Conn::NoBrowser(browser::Standing::NotFound)));
    assert!(!wanted(cx), "a computer that has no browser says so");
}

#[gpui_kit::test]
fn the_keys_walk_the_rows_and_a_letter_goes_to_the_bar(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), _pane) = native_browser_with(cx, Rc::new(Noting(Rc::default())));
    blank(cx, handle, &ws);
    found(cx, &ws, vec![3000, 5173, 8080]);
    frames(cx, handle);
    assert_eq!(on_row(cx, handle, &ws), None, "the keyboard is not on a row until it is sent there");
    assert!(key_down(cx, handle, &ws, "down"), "Down from the page goes to the first row");
    assert_eq!(on_row(cx, handle, &ws), Some(0));
    assert!(key_down(cx, handle, &ws, "down"));
    assert!(key_down(cx, handle, &ws, "down"));
    assert_eq!(on_row(cx, handle, &ws), Some(2));
    assert!(key_down(cx, handle, &ws, "down"), "and past the last it comes round, as every list does");
    assert_eq!(on_row(cx, handle, &ws), Some(0));
    assert!(key_down(cx, handle, &ws, "end"));
    assert_eq!(on_row(cx, handle, &ws), Some(2));
    assert!(key_down(cx, handle, &ws, "home"));
    assert_eq!(on_row(cx, handle, &ws), Some(0));
    assert!(key_down(cx, handle, &ws, "up"), "Up from the first row goes back to the bar");
    assert_eq!(on_row(cx, handle, &ws), None);
    assert!(cx.update_window(handle, |_, window, cx| ws.read(cx).browser_address_has_keyboard(window, cx)).expect("the window is open"));
    assert!(key_down(cx, handle, &ws, "down"));
    assert!(key_down(cx, handle, &ws, "q"), "a letter on a row begins an address");
    assert!(cx.update_window(handle, |_, window, cx| ws.read(cx).browser_address_has_keyboard(window, cx)).expect("the window is open"));
    let typed = cx.update(|cx| ws.read(cx).browser.field.as_ref().map(|field| field.read(cx).text().to_string()));
    assert_eq!(typed.as_deref(), Some("q"));
    assert!(!key_down(cx, handle, &ws, "cmd-q"), "a chord is the window's");
}

#[gpui_kit::test]
fn the_keyboard_goes_back_to_the_bar_when_the_row_that_had_it_goes(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), _pane) = native_browser_with(cx, Rc::new(Noting(Rc::default())));
    blank(cx, handle, &ws);
    found(cx, &ws, vec![3000, 5173]);
    frames(cx, handle);
    assert!(key_down(cx, handle, &ws, "down"));
    assert_eq!(on_row(cx, handle, &ws), Some(0));
    found(cx, &ws, vec![]);
    frames(cx, handle);
    assert!(shown(cx, &ws).is_empty());
    assert!(cx.update_window(handle, |_, window, cx| ws.read(cx).browser_address_has_keyboard(window, cx)).expect("the window is open"), "a handle with no element in the frame would leave every key of the window unheard");
}

#[gpui_kit::test]
fn the_lists_that_are_made_again_do_not_move_the_keyboard_off_its_row(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), _pane) = native_browser_with(cx, Rc::new(Noting(Rc::default())));
    blank(cx, handle, &ws);
    found(cx, &ws, vec![3000, 5173]);
    frames(cx, handle);
    assert!(key_down(cx, handle, &ws, "down"));
    assert!(key_down(cx, handle, &ws, "down"));
    assert_eq!(shown(cx, &ws)[on_row(cx, handle, &ws).expect("on a row")], local(5173));
    // Another port is found: the rows are in another order and the keyboard stays on the row it was on, by what the row is.
    found(cx, &ws, vec![3000, 4000, 5173]);
    frames(cx, handle);
    let at = on_row(cx, handle, &ws).expect("still on a row");
    assert_eq!(shown(cx, &ws)[at], local(5173));
}

#[gpui_kit::test]
fn clearing_the_pages_clears_the_list(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), _pane) = native_browser_with(cx, Rc::new(Noting(Rc::default())));
    let tab = the_tab(cx, &ws);
    go(cx, handle, &ws, "https://docs.test/guide");
    the_page_comes(cx, &ws, tab, "https://docs.test/guide", "The guide");
    let scope = cx.update(|cx| ws.read(cx).browser_scope());
    assert_eq!(cx.update(|cx| ws.read(cx).browser.start.recents.list(&scope).len()), 1);
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_clear_data(cx)));
    assert!(cx.update(|cx| ws.read(cx).browser.start.recents.list(&scope).is_empty()));
}

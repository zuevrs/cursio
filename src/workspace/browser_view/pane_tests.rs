//! The Browser as a kind of tab (`pane.rs`), in a window: the palette's line opens a tab whose pane is the Browser, called by its page and marked with the globe in the strip's
//! row, the Go-to list and the vertical list; the tile of the new tab's page makes a pane of it beside a Thread; the tab closes as any tab does and is not kept to be reopened
//! as a shell; the address in its head takes a URL; its head is drawn at rest where the head of a shell is not; a tab with two panes of it draws the page once; the layout
//! keeps which panes they are; what a pane of a tab may do and the page cannot (pop out, be parked) it does not; and who makes a tab or a pane of it: a page that a program opens (behind the tab in front, with a note), and a
//! link of a Thread (beside it where there is room). The windows are GPUI's test platform with stand-in panes (a
//! closed session, nothing is spawned), and the browser is a view that is being reached and never is: nothing here looks for the person's browser or starts one.
use super::*;
use crate::agent_sheet::test_home::TestHome;
use crate::palette::{Choice, Command};
use crate::workspace::agent_door_tests::{begins_a_thread, window_of};
use crate::workspace::agent_switch_tests::own_catalogue;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit as kit;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The pane of the first tab of `with_a_shell`.
const SHELL: PaneId = 7700;

/// The pane of the Thread that `beside_a_thread` has.
const BASE: PaneId = 7710;

/// A window of one tab with a shell in it, a frame drawn.
fn with_a_shell(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, ws) = kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[SHELL], "shell", window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1200.0), gpui_kit::px(700.0)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    (guard, handle, ws)
}

/// The browser is being reached, as it is in the first moments of a window that wants it: `browser_follow` leaves it alone, so nothing looks for the person's browser or starts
/// one while a test opens a tab of the Browser kind.
fn quiet(cx: &mut TestAppContext, ws: &Entity<Workspace>) {
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser_being_reached()));
}

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, command: Command) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.run_command(command, window, cx))).expect("the window is open");
    cx.run_until_parked();
    // The pane that a split makes arrives on the motion clock: it is let run out, so that what is drawn stands where the pane stands (and a press on it is on it).
    crate::workspace::float_window_tests::settle(cx, handle);
}

/// The pane that has the keyboard in the tab in front.
fn front(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| ws.read(cx).front_pane_for_test().expect("a pane in front"))
}

fn tabs(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> usize {
    cx.update(|cx| ws.read(cx).tabs.len())
}

fn is_browser(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update(|cx| ws.read(cx).is_browser_pane(pane))
}

/// What the three places that name a tab call the tab in `ix`: its label (the strip, the title of the window), its row of the Go-to list and its row of the vertical list.
fn called(cx: &mut TestAppContext, ws: &Entity<Workspace>, ix: usize) -> [String; 3] {
    cx.update(|cx| {
        let ws = ws.read(cx);
        let listed = ws.tab_entries(cx).into_iter().find(|entry| matches!(entry.choice, Choice::Tab(at) if at == ix)).expect("the tab is in the Go-to list");
        [ws.tab_label(ix, cx).0, listed.title, ws.sidebar_rows(cx)[ix].title.clone()]
    })
}

/// The browser says which page it shows, as its header does.
fn the_page_is(cx: &mut TestAppContext, ws: &Entity<Workspace>, title: &str, url: &str) {
    let (title, url) = (title.to_string(), url.to_string());
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            ws.browser.at.title = title;
            ws.browser.at.url = url;
            cx.notify();
        })
    });
}

/// Two frames are drawn, as the window draws them between a press and the next key.
fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// Whether GPUI draws a part of a head that has an id of its own: not clear, not hidden, and with a box (`pane_view::seen`).
fn drawn_part(cx: &mut TestAppContext, handle: AnyWindowHandle, id: (&'static str, PaneId)) -> bool {
    cx.update_window(handle, |_, window, _| window.try_find(id).map(|part| part.visible()))
        .expect("the window is open")
        .unwrap_or_else(|| panic!("{id:?} is not in the window"))
}

/// The pointer is at this point of the window, as a hand puts it, and the frames after it are drawn (what a head draws is decided by where the pointer is).
fn point_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let _ = window.dispatch_event(
            gpui_kit::MouseMoveEvent { position: gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y)), pressed_button: None, modifiers: Default::default() }.to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The pointer comes onto the head of `pane`, and the frames after it are drawn: back, forward and reload are in the head of the Browser only while it is there (his A1020).
fn on_the_head_of(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) {
    let head = kit::spots(cx, handle, "pane-head-")[&format!("pane-head-{pane}")];
    point_at(cx, handle, (head[0] + head[2] / 2.0, head[1] + head[3] / 2.0));
}

#[gpui_kit::test]
fn the_palette_line_opens_a_tab_whose_pane_is_the_browser_called_by_its_page_and_marked_with_the_globe(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_a_shell(cx);
    quiet(cx, &ws);
    run(cx, handle, &ws, Command::NewBrowserTab);
    assert_eq!(tabs(cx, &ws), 2, "a tab was opened for it");
    let pane = front(cx, &ws);
    assert!(pane != SHELL && is_browser(cx, &ws, pane), "the pane in front, in the tab that is in front, is the Browser");
    assert!(!is_browser(cx, &ws, SHELL), "and the shell of the first tab is none");
    assert_eq!(cx.update(|cx| ws.read(cx).active), 1, "the tab is in front");
    // Before a page has a title the tab is called Browser, in the strip, the Go-to list and the vertical list alike; nothing is a folder, or a shell's name.
    assert_eq!(called(cx, &ws, 1), ["Browser", "Browser", "Browser"]);
    // The page's title is the name, wherever the tab is named; a page that has none is called by where it is.
    the_page_is(cx, &ws, "Example Domain", "https://example.com/");
    assert_eq!(called(cx, &ws, 1), ["Example Domain", "Example Domain", "Example Domain"]);
    the_page_is(cx, &ws, "", "https://example.com/docs/");
    assert_eq!(called(cx, &ws, 1), ["example.com/docs", "example.com/docs", "example.com/docs"]);
    the_page_is(cx, &ws, "Example Domain", "https://example.com/");
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!(ws.head_name(pane, cx), "Example Domain", "the head of the pane says the same");
        // The mark of the strip's tab and of the row of the vertical list is the globe, on the grey of a shell, with no status, and the row of the Go-to list wears it too.
        assert_eq!(ws.sidebar_rows(cx)[1].face, widgets::Face::Glyph(assets::GLOBE), "the row of the vertical list wears the globe");
        let badge = ws.badges(&[pane], &[]).into_iter().next().expect("the pane has a mark");
        assert_eq!((badge.face, badge.said.as_str()), (widgets::Face::Glyph(assets::GLOBE), BROWSER_NAME));
        assert_eq!(badge.look, crate::rail::Look::Idle, "and it asks for no one: the address does");
        let listed = ws.tab_entries(cx).into_iter().find(|entry| matches!(entry.choice, Choice::Tab(at) if at == 1)).expect("the tab is in the Go-to list");
        assert_eq!(listed.logo, Some(assets::GLOBE), "the Go-to list wears the globe, as a folder wears its own");
        assert_eq!(listed.detail.as_deref(), Some("https://example.com/"), "and says the address where a shell says its folder");
        assert!(ws.tabs[1].name.is_none(), "no name was given to it, so the page is the name");
    });
    // The keyboard is in the page, as a Terminal's is in its screen, and the browser is the one that is looked for.
    assert!(cx.update_window(handle, |_, window, cx| ws.read(cx).browser_has_keyboard(window)).expect("the window is open"), "the page has the keyboard");
    assert!(cx.update(|cx| ws.read(cx).browser_shown()), "the browser is shown, in the pane");
    assert!(cx.update(|cx| ws.read(cx).browser_wanted()), "and it is wanted exactly because a pane of the Browser is in front");
}

#[gpui_kit::test]
fn a_name_that_a_person_gave_the_tab_is_what_it_says_and_the_page_is_what_the_pane_says(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_a_shell(cx);
    quiet(cx, &ws);
    run(cx, handle, &ws, Command::NewBrowserTab);
    the_page_is(cx, &ws, "Example Domain", "https://example.com/");
    cx.update(|cx| ws.update(cx, |ws, _| ws.tabs[1].name = Some("docs".to_string())));
    assert_eq!(called(cx, &ws, 1), ["docs", "docs", "docs"], "the name that was typed is the tab's");
    let pane = front(cx, &ws);
    assert_eq!(cx.update(|cx| ws.read(cx).head_name(pane, cx)), "Example Domain", "and the head of the pane is still the page's");
}

#[gpui_kit::test]
fn a_second_new_browser_tab_takes_the_person_to_the_pane_that_there_is_and_makes_none(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_a_shell(cx);
    quiet(cx, &ws);
    run(cx, handle, &ws, Command::NewBrowserTab);
    let browser = front(cx, &ws);
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.select_tab_at(0, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_ne!(front(cx, &ws), browser, "the first tab is in front");
    run(cx, handle, &ws, Command::NewBrowserTab);
    assert_eq!((tabs(cx, &ws), front(cx, &ws)), (2, browser), "the window has one browser: the line goes to its tab and makes no second one");
}

/// A window with one Thread of the agent `Alpha` that has said nothing (the tab that is open already), the catalogue of `own_catalogue`, and a new tab that is a Thread's page.
fn beside_a_thread(cx: &mut TestAppContext, home: &TestHome) -> Scene {
    let (guard, handle, ws) = window_of(cx, home, &[(BASE, "claude")], false);
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            own_catalogue(ws);
            ws.config.new_tab = Some(crate::config::NewTabOpens::Thread);
            ws.projects.agents = Default::default();
        })
    });
    begins_a_thread(&ws, BASE, "Alpha", home, cx);
    (guard, handle, ws)
}

/// What the page of the Thread in `pane` says of itself (`chips 3 hint | alpha lit ring | beta | browser | terminal`); none where the pane is no page.
fn page_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> Option<String> {
    cx.update(|cx| ws.read(cx).panes.get(&pane)?.chat.as_ref().and_then(|chat| chat.read(cx).page_describe(cx)))
}

#[gpui_kit::test]
fn the_browser_is_split_beside_a_thread_by_the_tile_of_the_page_that_a_split_makes(cx: &mut TestAppContext) {
    let home = TestHome::new("browser-beside");
    let (_guard, handle, ws) = beside_a_thread(cx, &home);
    // The tab has no name of its own (`window_of` gives it one), so that it is called by the pane that has the keyboard.
    cx.update(|cx| ws.update(cx, |ws, _| ws.tabs[0].name = None));
    let thread_called = called(cx, &ws, 0)[0].clone();
    // A split of a Thread is the new tab's page beside it, and the Browser is one of its tiles, before the Terminal's.
    run(cx, handle, &ws, Command::SplitRight);
    let page = front(cx, &ws);
    assert_ne!(page, BASE, "the new pane has the keyboard");
    let said = page_of(cx, &ws, page).expect("the new pane is the page");
    assert!(said.contains("| browser | terminal"), "the Browser is a tile, next to the Terminal's, after the agents: {said}");
    quiet(cx, &ws);
    kit::click(cx, handle, "chat-start-", "chat-start-tile-browser");
    cx.run_until_parked();
    let browser = front(cx, &ws);
    assert!(is_browser(cx, &ws, browser), "the pane that the tile was chosen in is the Browser");
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!(ws.tabs.len(), 1, "it is the same tab");
        assert_eq!(ws.tabs[0].root.leaves(), vec![BASE, browser], "the Thread, and the Browser beside it, where the page was");
        assert!(ws.panes[&BASE].chat.is_some() && !ws.panes[&BASE].page, "the Thread is the Thread that it was");
        assert!(!ws.panes.contains_key(&page) && !ws.panes[&browser].page, "the page is gone: the pane is the Browser's");
        assert_eq!(ws.browser_holder(), Some(browser), "the pane that has the keyboard draws the page");
        assert!(ws.panes[&browser].terminal.read(cx).chat().is_none(), "what stands under it is a plain shell, which nobody sees");
    });
    // Both heads are drawn, and the Browser's has the address in it, with the arrows and the reload of the page, which come in with the pointer on the head (his A1020).
    let heads = kit::drawn(cx, handle, "pane-head-");
    assert!(heads.contains(&format!("pane-head-{BASE}")) && heads.contains(&format!("pane-head-{browser}")), "{heads:?}");
    on_the_head_of(cx, handle, browser);
    let bar = kit::drawn(cx, handle, "browser-");
    for name in ["browser-back", "browser-forward", "browser-reload", "browser-url"] {
        assert!(bar.contains(&name.to_string()), "{name} is in the head: {bar:?}");
    }
    // The tab is named by the pane that has the keyboard, as any tab is: the Browser's page now, and what the Thread calls it once the Thread has the keyboard again.
    the_page_is(cx, &ws, "Example Domain", "https://example.com/");
    assert_eq!(called(cx, &ws, 0)[0], "Example Domain");
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.focus_pane(BASE, window, cx))).expect("the window is open");
    assert_eq!(called(cx, &ws, 0)[0], thread_called, "the Thread names the tab while the keyboard is in it");
    assert_ne!(thread_called, "Example Domain");
}

#[gpui_kit::test]
fn the_digit_of_the_browser_tile_makes_the_browser_of_the_page_of_a_new_tab(cx: &mut TestAppContext) {
    let home = TestHome::new("browser-digit");
    let (_guard, handle, ws) = beside_a_thread(cx, &home);
    run(cx, handle, &ws, Command::NewTab);
    let page = front(cx, &ws);
    assert!(page_of(cx, &ws, page).is_some_and(|said| said.contains("| beta | browser | terminal")), "the Browser is the third tile");
    frames(cx, handle);
    quiet(cx, &ws);
    // The Browser is the third tile, and a digit is the tile of that place on the page.
    cx.simulate_keystrokes(handle, "3");
    cx.run_until_parked();
    let made = front(cx, &ws);
    assert!(is_browser(cx, &ws, made), "the digit made the Browser of the page's pane");
    assert_eq!(called(cx, &ws, 1), ["Browser", "Browser", "Browser"], "and the tab is the Browser's, no longer `New tab`");
}

#[gpui_kit::test]
fn the_browser_tile_with_option_opens_a_tab_of_the_browser_and_leaves_the_page_as_it_is(cx: &mut TestAppContext) {
    let home = TestHome::new("browser-alt");
    let (_guard, handle, ws) = beside_a_thread(cx, &home);
    run(cx, handle, &ws, Command::NewTab);
    let page = front(cx, &ws);
    let before = tabs(cx, &ws);
    quiet(cx, &ws);
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.page_pick(page, "browser", true, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(tabs(cx, &ws), before + 1, "a tab was made for it");
    let made = front(cx, &ws);
    assert!(made != page && is_browser(cx, &ws, made), "and it is the Browser");
    assert!(cx.update(|cx| ws.read(cx).panes[&page].page), "the page stays where it was, still a page");
}

#[gpui_kit::test]
fn a_browser_tab_closes_as_any_tab_does_and_is_not_kept_to_be_opened_again_as_a_shell(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_a_shell(cx);
    quiet(cx, &ws);
    run(cx, handle, &ws, Command::NewBrowserTab);
    let browser = front(cx, &ws);
    let kept = cx.update(|cx| ws.read(cx).closed.len());
    // The close button of its head, as every pane's has: the pane is the tab, so the tab goes.
    kit::click(cx, handle, "pane-close-", &format!("pane-close-{browser}"));
    cx.run_until_parked();
    assert_eq!(tabs(cx, &ws), 1, "the tab went with its only pane");
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert!(!ws.panes.contains_key(&browser) && ws.browser_pane().is_none(), "no pane of the Browser is left");
        assert!(ws.browsers_saved().is_empty(), "and the layout keeps none");
        assert_eq!(ws.closed.len(), kept, "nothing is kept to be reopened: what it would bring back is a plain shell");
    });
    // The same by the command of the key: the palette's line makes a tab, Close pane ends it.
    quiet(cx, &ws);
    run(cx, handle, &ws, Command::NewBrowserTab);
    assert_eq!(tabs(cx, &ws), 2);
    run(cx, handle, &ws, Command::ClosePane);
    assert_eq!(tabs(cx, &ws), 1, "Close pane closes the Browser as it closes a shell");
    assert_eq!(cx.update(|cx| ws.read(cx).closed.len()), kept);
}

#[gpui_kit::test]
fn the_tabs_of_the_browser_that_are_opened_and_closed_one_after_the_other_leave_nothing_of_their_panes_alive(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_a_shell(cx);
    quiet(cx, &ws);
    // What each pane of the Browser is made of: its screen, and the terminal and the document of the shell that is under it (nobody's, and the pane's own). A weak handle
    // for each, asked once the window has settled: a handle that is still good is a cycle, or a map of the window that only grows (a closed tab that stays costs its screen).
    let mut alive: Vec<(String, Box<dyn Fn() -> bool>)> = Vec::new();
    for round in 0..6 {
        run(cx, handle, &ws, Command::NewBrowserTab);
        let browser = front(cx, &ws);
        assert!(is_browser(cx, &ws, browser), "round {round}: the new tab is the Browser");
        let first = alive.len();
        cx.update(|cx| {
            let ws = ws.read(cx);
            let pane = &ws.panes[&browser];
            let (view, terminal, tsp) = (pane.view.downgrade(), pane.terminal.downgrade(), pane.tsp.downgrade());
            alive.push((format!("screen of the Browser's pane {browser}"), Box::new(move || view.upgrade().is_some())));
            alive.push((format!("terminal under the Browser's pane {browser}"), Box::new(move || terminal.upgrade().is_some())));
            alive.push((format!("document under the Browser's pane {browser}"), Box::new(move || tsp.upgrade().is_some())));
        });
        frames(cx, handle);
        // While the tab stands each of its handles is good: what is asked at the end is a question that can be answered yes.
        assert!(alive[first..].iter().all(|(_, is_alive)| is_alive()), "round {round}: the handles of the pane that stands are good");
        run(cx, handle, &ws, Command::ClosePane);
        assert_eq!(tabs(cx, &ws), 1, "round {round}: the tab went with its only pane");
    }
    cx.run_until_parked();
    crate::widgets::advance_clock(std::time::Duration::from_millis(500));
    cx.run_until_parked();
    let still: Vec<&str> = alive.iter().filter(|(_, is_alive)| is_alive()).map(|(name, _)| name.as_str()).collect();
    assert!(still.is_empty(), "{} of {} entities of closed Browser tabs are still alive: {still:?}", still.len(), alive.len());
}

#[gpui_kit::test]
fn the_address_in_the_head_takes_a_url_and_asks_for_the_page_and_the_keyboard_goes_to_it(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_a_shell(cx);
    quiet(cx, &ws);
    run(cx, handle, &ws, Command::NewBrowserTab);
    // The address is in the head of the pane, with the buttons of the page, which come in with the pointer on the head (his A1020).
    let browser = front(cx, &ws);
    on_the_head_of(cx, handle, browser);
    let bar = kit::drawn(cx, handle, "browser-");
    for name in ["browser-back", "browser-forward", "browser-reload", "browser-url"] {
        assert!(bar.contains(&name.to_string()), "{name} is in the head: {bar:?}");
    }
    // A press on it puts the keyboard in the address; what is typed is the address; Return asks for the page.
    kit::click(cx, handle, "browser-", "browser-url");
    frames(cx, handle);
    assert!(cx.update_window(handle, |_, window, cx| ws.read(cx).browser_address_has_keyboard(window, cx)).expect("the window is open"), "the keyboard is in the address");
    cx.simulate_input(handle, "example.com");
    cx.simulate_keystrokes(handle, "enter");
    cx.run_until_parked();
    let url = resolve_browser_address(None, &[], "example.com").expect("a word that is a host is an address");
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!(ws.browser.at.url, url, "the address is the page that was typed");
        assert_eq!(ws.browser.pending.as_deref(), Some(url.as_str()), "and the page is asked for: the browser is still being reached, so it is kept for it");
        assert!(ws.browser.at.loading);
        assert_eq!(ws.browser.field.as_ref().map(|field| field.read(cx).text().to_string()), Some(url.clone()), "the field says what was resolved");
    });
    assert!(cx.update_window(handle, |_, window, cx| ws.read(cx).browser_has_keyboard(window)).expect("the window is open"), "the page that it opens has the keyboard");
    // What is not an address is said, in the foot of the page, and nothing is asked for.
    kit::click(cx, handle, "browser-", "browser-url");
    frames(cx, handle);
    cx.simulate_input(handle, "file:///notes.txt");
    cx.simulate_keystrokes(handle, "enter");
    cx.run_until_parked();
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!(ws.browser.at.url, url, "a page of the computer's own files is not opened");
        assert!(ws.browser.said.is_some(), "and the reason is said");
    });
}

#[gpui_kit::test]
fn the_head_of_a_browser_pane_is_drawn_at_rest_where_the_head_of_a_shell_is_not(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_a_shell(cx);
    quiet(cx, &ws);
    run(cx, handle, &ws, Command::NewBrowserTab);
    let browser = front(cx, &ws);
    run(cx, handle, &ws, Command::SplitRight);
    let shell = front(cx, &ws);
    assert!(shell != browser && !is_browser(cx, &ws, shell), "a shell stands beside the Browser");
    // The pointer is in the body of the shell, well under its head: no head is pointed at.
    let shell_head = kit::spots(cx, handle, "pane-head-")[&format!("pane-head-{shell}")];
    point_at(cx, handle, (shell_head[0] + shell_head[2] / 2.0, shell_head[1] + shell_head[3] + 150.0));
    assert!(!drawn_part(cx, handle, ("pane-head-tile", shell)) && !drawn_part(cx, handle, ("pane-drag", shell)), "the head of a shell waits for the pointer: this is what the Browser's does not do");
    // The tile and the address are the part of the Browser's head that is there at rest, because the address is what asks the person for something. Its tools and buttons wait for the pointer
    // as those of a Thread's head do (b2357, `head_like_thread_tests`): they were drawn at rest before.
    assert!(drawn_part(cx, handle, ("pane-drag", browser)), "the Browser's tile is drawn at rest, because the address beside it is what asks the person for something");
    let bar = kit::spots(cx, handle, "browser-");
    // NEW FACT (his A1020, the form's way B): at rest the head is the tile and the address and the three arrows are not in it at all; they come in with the pointer (`head_like_thread_tests`).
    assert!(bar.contains_key("browser-url"), "the address is in the head at rest: {:?}", bar.keys().collect::<Vec<_>>());
    for name in ["browser-back", "browser-forward", "browser-reload"] {
        assert!(!bar.contains_key(name), "{name} is not in the head at rest: {:?}", bar.keys().collect::<Vec<_>>());
    }
    let head = kit::spots(cx, handle, "pane-head-")[&format!("pane-head-{browser}")];
    let url = bar["browser-url"];
    assert!(url[0] >= head[0] && url[0] + url[2] <= head[0] + head[2] + 0.5 && url[1] >= head[1] - 0.5 && url[1] + url[3] <= head[1] + head[3] + 0.5, "the address is inside the head: {url:?} in {head:?}");
}

#[gpui_kit::test]
fn a_tab_with_two_panes_of_the_browser_draws_the_page_in_the_one_with_the_keyboard_and_says_where_it_is_in_the_other(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_a_shell(cx);
    quiet(cx, &ws);
    run(cx, handle, &ws, Command::NewBrowserTab);
    let first = front(cx, &ws);
    run(cx, handle, &ws, Command::SplitRight);
    let second = front(cx, &ws);
    // The shell beside the Browser is made the Browser too, as the tile of a page would: the window has one browser, and two places for it.
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.make_browser(second, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| ws.read(cx).browser_holder()), Some(second), "the pane that has the keyboard draws the page");
    assert_eq!(front(cx, &ws), second, "and it keeps the keyboard: the two panes have one seat, and the first is not taken for the one that holds it");
    // The words that say where the page is stand in the other pane, once, and only they: the pane that draws the page says nothing of the kind.
    let words_in = |cx: &mut TestAppContext, pane: PaneId| {
        let said = kit::spots(cx, handle, "state-browser-");
        assert!(said.contains_key("state-browser-elsewhere") && said.keys().all(|name| name.starts_with("state-browser-elsewhere")), "{:?}", said.keys().collect::<Vec<_>>());
        let (head, at) = (kit::spots(cx, handle, "pane-head-")[&format!("pane-head-{pane}")], said["state-browser-elsewhere"]);
        at[0] >= head[0] - 0.5 && at[0] + at[2] <= head[0] + head[2] + 0.5 && at[1] >= head[1]
    };
    assert!(words_in(cx, first), "the first pane says where the page is");
    // A press on it brings the page to it, and the other says so in its turn.
    kit::click(cx, handle, "state-browser-", "state-browser-elsewhere");
    assert_eq!(cx.update(|cx| ws.read(cx).browser_holder()), Some(first));
    assert_eq!(front(cx, &ws), first, "the keyboard went with it");
    assert!(words_in(cx, second), "and now the second pane says it");
    // One browser has one list of panes in the layout, each pane once.
    assert_eq!(cx.update(|cx| ws.read(cx).browsers_saved()), vec![first.min(second), first.max(second)]);
}

#[gpui_kit::test]
fn the_panes_that_are_the_browser_are_saved_by_their_numbers_and_are_the_browser_again_as_the_panes_they_come_back_as(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_a_shell(cx);
    assert!(cx.update(|cx| ws.read(cx).state(cx)).browsers.is_empty(), "no pane is the Browser, so the layout keeps no list");
    quiet(cx, &ws);
    run(cx, handle, &ws, Command::NewBrowserTab);
    let browser = front(cx, &ws);
    let mut saved = cx.update(|cx| ws.read(cx).state(cx));
    assert_eq!(saved.browsers, [browser], "the number of the pane is what the layout keeps");
    // A layout is read back on a new server: the panes are made again under other numbers, and the one that was the Browser is the Browser as the pane that it is now.
    saved.server_id = 999_999;
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                ws.tabs.clear();
                ws.panes.clear();
                ws.persist = true;
                ws.restore(&saved, window, cx);
                ws.save_task = None;
                ws.persist = false;
            })
        })
        .expect("the window is open");
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!(ws.tabs.len(), 2, "both tabs came back");
        let shell = ws.tabs[0].root.leaves()[0];
        let page = ws.tabs[1].root.leaves()[0];
        assert!(!ws.is_browser_pane(shell), "the shell is a shell");
        assert!(ws.is_browser_pane(page), "the pane of the second tab is the Browser again");
        assert_eq!(ws.browsers_saved(), [page], "and it is saved as the pane it is now");
        assert_eq!(ws.tab_label(1, cx).0, "Browser", "the tab is called as it was");
    });
    // A number that no pane has makes nothing the Browser, and a pane that the layout does not name is not one.
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                let panes: Vec<PaneId> = ws.panes.keys().copied().collect();
                for id in &panes {
                    ws.panes.get_mut(id).expect("a pane").browser = None;
                }
                let mapped: Vec<(u32, PaneId)> = panes.iter().enumerate().map(|(at, id)| (at as u32 + 1, *id)).collect();
                ws.browsers_restored(&mapped, &[99], window, cx);
                assert!(panes.iter().all(|id| !ws.is_browser_pane(*id)));
            })
        })
        .expect("the window is open");
}

#[gpui_kit::test]
fn a_pane_of_the_browser_does_not_pop_out_and_is_not_parked_and_says_why(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_a_shell(cx);
    quiet(cx, &ws);
    run(cx, handle, &ws, Command::NewBrowserTab);
    let browser = front(cx, &ws);
    run(cx, handle, &ws, Command::SplitRight);
    let shell = front(cx, &ws);
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!(ws.float_hand(browser).why_not(), Some("The Browser stays in its tab"), "a float is a card over the tiles, and goes away: the page is in the tiles");
        assert_eq!(ws.float_hand(shell).why_not(), None, "the shell beside it can pop out, as any pane of a tab can");
    });
    let parked = handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.park_pane(browser, window, cx))).expect("the window is open");
    assert!(!parked && is_browser(cx, &ws, browser), "the pile keeps cards of programs; the page is not one");
    assert!(cx.update(|cx| ws.read(cx).parked_panes.is_empty()));
}

#[gpui_kit::test]
fn the_menu_of_a_browser_pane_has_what_is_done_to_a_pane_and_nothing_of_a_screen(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_a_shell(cx);
    quiet(cx, &ws);
    run(cx, handle, &ws, Command::NewBrowserTab);
    let browser = front(cx, &ws);
    run(cx, handle, &ws, Command::SplitRight);
    cx.update(|cx| {
        let ws = ws.read(cx);
        let menu = ws.browser_menu_lines(browser, cx);
        let keys: Vec<&str> = menu.keys().into_iter().flatten().collect();
        for key in ["split-right", "split-down", "close"] {
            assert!(keys.contains(&key), "{key} is a line of the menu of a Browser pane: {keys:?}");
        }
        for key in ["find", "clear", "open-scrollback", "restart", "copy", "paste", "ask"] {
            assert!(!keys.contains(&key), "{key} is the screen's and the page has none: {keys:?}");
        }
        // Mended to the new fact (b1618): this pane has company in its tab, so `Close other panes` follows Close pane, as it does in every pane's menu.
        assert_eq!(keys.iter().rev().take(2).rev().copied().collect::<Vec<_>>(), ["close", "close-others"], "Close pane and Close other panes are the last lines, as in every pane's menu");
    });
    // The head opens it, as the head of every pane does, with the keyboard kept where it is.
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.open_head_menu(browser, gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0)), window, cx))).expect("the window is open");
    let lines = kit::drawn(cx, handle, "pane-menu-");
    assert!(lines.contains(&"pane-menu-split-right".to_string()) && lines.contains(&"pane-menu-close".to_string()), "{lines:?}");
    assert!(!lines.contains(&"pane-menu-find".to_string()), "{lines:?}");
}

// ---- who makes a Browser tab or pane: a page that a program opens (`browser_looked`), and a link of a Thread (`browser_open_from_chat`) ----------------------------------

/// The time that the browser's host says a page was last opened at: each is later than the one before it, which is how a look tells a page that is new.
fn opened_at(second: u64) -> Option<SystemTime> {
    Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000 + second))
}

/// The window looks, and sees that a program opened a page at `seen` (what `browser_look` does with the host's own answer).
fn look(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, seen: Option<SystemTime>) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.browser_looked(seen, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// What the note that says a program opened a tab is about: who opened the tabs (`None` is a program that is no pane of the window) and what the tabs were called.
fn the_note(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<(Option<String>, Vec<String>)> {
    cx.update(|cx| ws.read(cx).tab_pill.shown().map(|pill| (pill.who.clone(), pill.tabs.iter().map(|one| one.name.clone()).collect())))
}

/// The tab at `ix` is gone to, the browser being reached as it is in the first moments of a window that wants it, so that nothing looks for the person's browser.
fn go_to_quietly(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, ix: usize) {
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                ws.browser_being_reached();
                ws.select_tab_at(ix, window, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
}

fn wanted(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    cx.update(|cx| ws.read(cx).browser_wanted())
}

/// A link of the Thread in `from` is chosen (the preview of a local address): what the window does with the Thread's `OpenBrowser`.
fn link(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, from: PaneId, url: &str) {
    let url = url.to_string();
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.browser_open_from_chat(from, url, window, cx))).expect("the window is open");
    cx.run_until_parked();
    crate::workspace::float_window_tests::settle(cx, handle);
}

fn resize(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32, height: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    crate::workspace::float_window_tests::settle(cx, handle);
}

#[gpui_kit::test]
fn a_page_that_a_program_opens_makes_a_tab_of_the_browser_behind_the_one_in_front_and_tells_of_it(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_a_shell(cx);
    quiet(cx, &ws);
    assert_eq!(the_note(cx, &ws), None);
    look(cx, handle, &ws, opened_at(1));
    assert_eq!(tabs(cx, &ws), 2, "a tab was made for the page");
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!(ws.active, 0, "behind the one in front: the person is where they were");
        assert_eq!(ws.tabs[0].focused, SHELL, "and so is the keyboard");
        let made = ws.tabs[1].root.leaves();
        assert!(made.len() == 1 && ws.is_browser_pane(made[0]), "the tab is the Browser's: its one pane is the page");
        assert!(!ws.browser_wanted(), "the browser is looked for when the person goes to the tab and not before: nothing is spent on a page that nobody looks at");
    });
    assert_eq!(called(cx, &ws, 1), ["Browser", "Browser", "Browser"], "it is called as the tab of the Browser is");
    // The person is told, as of any tab that a program opened: by a program that is no pane of this window, and by the name of the tab.
    assert_eq!(the_note(cx, &ws), Some((None, vec!["Browser".to_string()])), "the note says that a program opened Browser");
    // The same time again is no new page, and a page that comes after it is shown by the tab there is: the window has one browser, and one tab for it.
    look(cx, handle, &ws, opened_at(1));
    look(cx, handle, &ws, opened_at(2));
    assert_eq!((tabs(cx, &ws), the_note(cx, &ws).map(|(_, names)| names.len())), (2, Some(1)), "no second tab, and no second line in the note");
    // Going to the tab, as the note's Go does, shows the page there, and the note is over.
    go_to_quietly(cx, handle, &ws, 1);
    frames(cx, handle);
    assert!(cx.update(|cx| ws.read(cx).browser_holder().is_some()), "the pane of the tab in front draws the page");
    assert_eq!(the_note(cx, &ws), None, "the person went to the tab: there is nothing left to tell");
}

#[gpui_kit::test]
fn a_page_that_a_program_opens_goes_to_the_tab_of_the_browser_that_there_is_and_that_tab_is_told_of(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_a_shell(cx);
    quiet(cx, &ws);
    run(cx, handle, &ws, Command::NewBrowserTab);
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.select_tab_at(0, window, cx))).expect("the window is open");
    assert_eq!(the_note(cx, &ws), None, "the person made the tab: nobody is told of it");
    look(cx, handle, &ws, opened_at(1));
    assert_eq!(tabs(cx, &ws), 2, "the tab that the window has for the browser is the tab for this page too");
    assert_eq!(the_note(cx, &ws), Some((None, vec!["Browser".to_string()])), "and it is the one that the note speaks of");
}

#[gpui_kit::test]
fn a_page_that_a_program_opens_while_the_browser_is_in_front_is_shown_there_and_is_told_of_to_nobody(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_a_shell(cx);
    quiet(cx, &ws);
    run(cx, handle, &ws, Command::NewBrowserTab);
    look(cx, handle, &ws, opened_at(1));
    assert_eq!(tabs(cx, &ws), 2, "the person is looking at the page already: no tab is made");
    assert_eq!(the_note(cx, &ws), None, "and nothing is told");
}

#[gpui_kit::test]
fn a_page_that_a_program_opens_makes_nothing_where_the_person_chose_that_nothing_opens_by_itself(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_a_shell(cx);
    quiet(cx, &ws);
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.browser_panel = BrowserPanel::Manual));
    look(cx, handle, &ws, opened_at(1));
    assert_eq!((tabs(cx, &ws), the_note(cx, &ws)), (1, None), "a tab of the Browser is the person's to make");
    // It was the setting that held the tab back: with it set to `auto` again the next page makes the tab.
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.browser_panel = BrowserPanel::Auto));
    look(cx, handle, &ws, opened_at(2));
    assert_eq!(tabs(cx, &ws), 2, "as it is made when the person has not chosen otherwise");
}

#[gpui_kit::test]
fn the_browser_is_wanted_exactly_while_a_pane_of_it_is_in_the_tab_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_a_shell(cx);
    assert!(!wanted(cx, &ws), "a window with shells only has no use for the browser");
    quiet(cx, &ws);
    run(cx, handle, &ws, Command::NewBrowserTab);
    assert!(wanted(cx, &ws), "the page is in front");
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.select_tab_at(0, window, cx))).expect("the window is open");
    assert!(!wanted(cx, &ws), "the shell is in front: the page is a tab behind");
    go_to_quietly(cx, handle, &ws, 1);
    assert!(wanted(cx, &ws), "and it is wanted again when the person is back at it");
    run(cx, handle, &ws, Command::ClosePane);
    assert_eq!((tabs(cx, &ws), wanted(cx, &ws)), (1, false), "with the tab gone nothing is left that wants it");
}

#[gpui_kit::test]
fn a_link_of_a_thread_opens_the_page_in_a_pane_beside_the_thread_when_the_pane_has_the_room(cx: &mut TestAppContext) {
    let home = TestHome::new("browser-link-beside");
    let (_guard, handle, ws) = beside_a_thread(cx, &home);
    resize(cx, handle, 1400.0, 800.0);
    quiet(cx, &ws);
    link(cx, handle, &ws, BASE, "http://localhost:3000/");
    let browser = front(cx, &ws);
    assert!(browser != BASE && is_browser(cx, &ws, browser), "the pane that has the keyboard is the Browser");
    let url = resolve_browser_address(None, &[], "http://localhost:3000/").expect("a local address is an address");
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!(ws.tabs.len(), 1, "it is the Thread's own tab");
        assert_eq!(ws.tabs[0].root.leaves(), vec![BASE, browser], "the Thread, and the page beside it, where it can be read with the link in view");
        assert!(ws.panes[&BASE].chat.is_some() && !ws.is_browser_pane(BASE), "the Thread is the Thread it was");
        assert_eq!(ws.browser_holder(), Some(browser));
        assert_eq!(ws.browser.pending.as_deref(), Some(url.as_str()), "the page is asked for: the browser is still being reached, so it is kept for it");
        assert_eq!(ws.browser.at.url, url);
    });
    assert!(cx.update_window(handle, |_, window, cx| ws.read(cx).browser_has_keyboard(window)).expect("the window is open"), "the page has the keyboard");
    // A second link is the same pane: the window has one browser, and it goes to the address that was chosen.
    link(cx, handle, &ws, BASE, "http://localhost:4000/");
    let other = resolve_browser_address(None, &[], "http://localhost:4000/").expect("a local address is an address");
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!((ws.tabs.len(), ws.tabs[0].root.leaves()), (1, vec![BASE, browser]), "no pane, and no tab, was made for it");
        assert_eq!(ws.browser.pending.as_deref(), Some(other.as_str()));
    });
}

#[gpui_kit::test]
fn a_link_of_a_thread_whose_pane_has_no_room_for_a_page_beside_it_opens_a_tab_of_the_browser(cx: &mut TestAppContext) {
    let home = TestHome::new("browser-link-narrow");
    let (_guard, handle, ws) = beside_a_thread(cx, &home);
    resize(cx, handle, 640.0, 700.0);
    quiet(cx, &ws);
    link(cx, handle, &ws, BASE, "http://localhost:3000/");
    let browser = front(cx, &ws);
    assert!(is_browser(cx, &ws, browser), "the pane that has the keyboard is the Browser");
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!(ws.tabs.len(), 2, "a Thread that cannot be halved is left whole: the page has a tab of its own");
        assert_eq!((ws.tabs[0].root.leaves(), ws.tabs[1].root.leaves()), (vec![BASE], vec![browser]));
        assert_eq!(ws.active, 1, "the person asked for the page, and is taken to it");
        assert!(ws.browser.pending.is_some(), "and it is asked for");
    });
    // A second link goes to that tab, and makes none.
    link(cx, handle, &ws, BASE, "http://localhost:4000/");
    assert_eq!(tabs(cx, &ws), 2, "the window has one browser, and one tab for it");
}

#[gpui_kit::test]
fn a_link_of_a_thread_that_is_behind_goes_to_the_page_that_the_window_has_and_makes_no_pane(cx: &mut TestAppContext) {
    let home = TestHome::new("browser-link-behind");
    let (_guard, handle, ws) = beside_a_thread(cx, &home);
    quiet(cx, &ws);
    run(cx, handle, &ws, Command::NewBrowserTab);
    let browser = front(cx, &ws);
    // The Thread's tab is behind the tab of the Browser, so there is no room to be taken beside the Thread: the page that the window has is the page of the link.
    link(cx, handle, &ws, BASE, "http://localhost:3000/");
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!(ws.tabs.len(), 2);
        assert_eq!(ws.panes.values().filter(|pane| pane.browser.is_some()).count(), 1, "one browser, one pane: none was made for the link");
        assert_eq!(ws.browser_holder(), Some(browser));
        assert!(ws.browser.pending.is_some(), "and the page of the link is asked for in it");
    });
}

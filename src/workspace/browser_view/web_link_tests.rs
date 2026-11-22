//! A web link that a ⌘-click opens in a pane, with the setting `Open web links in` at `Cursio` (`[terminal] web_links`): the pane's view tells the window
//! (`TerminalViewEvent::OpenWebLink`), and the window opens the page in a tab of the Browser kind (the one it has for it, when it has one), takes the person there and asks for
//! the address. A change of the setting reaches the panes that are open and the ones that are made after it. The windows are GPUI's test platform with stand-in panes (a closed
//! session, nothing is spawned), and the browser is a view that is being reached and never is: nothing here looks for the person's browser or starts one.
use super::*;
use crate::config::WebLinks;
use crate::view::TerminalViewEvent;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit as kit;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The pane of the only tab of `with_a_shell`.
const SHELL: PaneId = 7800;

/// A window of one tab with a shell in it, a frame drawn, and the browser being reached as it is in the first moments of a window that wants it.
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
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser_being_reached()));
    (guard, handle, ws)
}

/// The setting `web_links`, as the window is given it: the settings are applied, and every pane is told.
fn set(cx: &mut TestAppContext, ws: &Entity<Workspace>, setting: WebLinks) {
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            let mut config = ws.config.clone();
            config.terminal.web_links = setting;
            ws.apply_config(&config, cx);
        })
    });
}

/// What the view of `pane` does with a web link that is pressed in it.
fn the_view_has(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> WebLinks {
    cx.update(|cx| ws.read(cx).panes[&pane].view.read(cx).web_links)
}

/// The view of `pane` tells the window that a web link was pressed in it, as the view does when the setting says `Cursio`.
fn pressed(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, pane: PaneId, url: &str) {
    let view = cx.update(|cx| ws.read(cx).panes[&pane].view.clone());
    cx.update(|cx| view.update(cx, |_, cx| cx.emit(TerminalViewEvent::OpenWebLink(url.to_string()))));
    cx.run_until_parked();
    crate::workspace::float_window_tests::settle(cx, handle);
}

#[gpui_kit::test]
fn a_web_link_of_a_pane_opens_in_a_tab_of_the_browser_and_the_one_tab_is_used_again(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_a_shell(cx);
    assert_eq!(the_view_has(cx, &ws, SHELL), WebLinks::System, "a window that was not told otherwise leaves a web link to the system");
    set(cx, &ws, WebLinks::Cursio);
    assert_eq!(the_view_has(cx, &ws, SHELL), WebLinks::Cursio, "the setting reaches the pane that is open, with no restart");

    pressed(cx, handle, &ws, SHELL, "https://example.com/docs");
    let url = resolve_browser_address(None, &[], "https://example.com/docs").expect("a web address is an address");
    let browser = cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!(ws.tabs.len(), 2, "the page has a tab of its own: a shell is not split, what is typed in it is what the person is looking at");
        let leaves = ws.tabs[1].root.leaves();
        assert!(leaves.len() == 1 && ws.is_browser_pane(leaves[0]), "the new tab is the Browser's, with the page in it");
        assert_eq!(ws.tabs[0].root.leaves(), vec![SHELL], "the tab of the shell is as it was");
        assert_eq!(ws.active, 1, "the person asked for the page, and is taken to it");
        assert_eq!(ws.browser.pending.as_deref(), Some(url.as_str()), "the address is asked for: the browser is still being reached, so it is kept for it");
        leaves[0]
    });
    assert_eq!(the_view_has(cx, &ws, browser), WebLinks::Cursio, "a pane that is made after the setting has it too");

    // A second link goes to the tab there is, and makes none: the window has one browser, and one tab for it.
    // The browser is still being reached, as it was when the first link was pressed: a computer with no browser at all (the second Mac mini) has the looking over within the frames of the
    // first press, and then no address is kept for a browser that is not there (`Meets::Nothing`), which is another thing than what this test is about.
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser_being_reached()));
    pressed(cx, handle, &ws, SHELL, "https://example.com/other");
    let other = resolve_browser_address(None, &[], "https://example.com/other").expect("a web address is an address");
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!(ws.tabs.len(), 2, "no second tab for the second page");
        assert_eq!(ws.browser.pending.as_deref(), Some(other.as_str()), "the page is the one that was pressed last");
    });
}

#[gpui_kit::test]
fn the_setting_goes_back_to_the_system_in_the_panes_that_are_open(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = with_a_shell(cx);
    set(cx, &ws, WebLinks::Cursio);
    assert_eq!(the_view_has(cx, &ws, SHELL), WebLinks::Cursio);
    set(cx, &ws, WebLinks::System);
    assert_eq!(the_view_has(cx, &ws, SHELL), WebLinks::System, "a link goes to the system again, with no restart");
}

/// The pane `SHELL` hears of a Thread (the start line of an agent and what it says first), and the window makes the Thread's view for it, as it does in a session.
fn made_a_thread(cx: &mut TestAppContext, ws: &Entity<Workspace>) {
    use crate::chat::{Event, How};
    let claude = crate::vendors::VendorId::Claude.spec();
    let command = format!("\"$CURSIO_BIN\" acp --name \"{}\" -- {}", claude.display_name, claude.default_acp_command.unwrap_or(claude.tui_binary));
    let folder = crate::testkit::scratch::dir("web-link-thread").to_string_lossy().into_owned();
    let events = vec![
        Event::Reset,
        Event::Hello { who: claude.display_name.into(), cwd: folder, ready: true, session: Some("s1".into()) },
        Event::Forkable { can: true },
        Event::User { text: "where are the docs?".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "They are at https://example.com/docs.".into(), fresh: true },
        Event::Done { how: How::Fine, words: String::new(), secs: 1 },
    ];
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&SHELL].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.started_as(&command);
            terminal.hears(&events, cx);
        });
    });
    cx.run_until_parked();
}

/// What the Thread of `SHELL` has for the setting.
fn the_thread_has(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> WebLinks {
    cx.update(|cx| ws.read(cx).panes[&SHELL].chat.clone().expect("the pane shows a Thread").read(cx).web_links())
}

#[gpui_kit::test]
fn the_setting_reaches_the_thread_of_a_pane_that_is_open(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = with_a_shell(cx);
    made_a_thread(cx, &ws);
    assert_eq!(the_thread_has(cx, &ws), WebLinks::System, "a Thread that is made while the setting is at its default leaves a web link to the system");
    set(cx, &ws, WebLinks::Cursio);
    assert_eq!(the_thread_has(cx, &ws), WebLinks::Cursio, "the setting reaches the Thread that is open, with no restart");
    set(cx, &ws, WebLinks::System);
    assert_eq!(the_thread_has(cx, &ws), WebLinks::System, "and goes back to the system");
}

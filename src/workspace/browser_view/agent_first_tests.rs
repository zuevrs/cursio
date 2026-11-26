//! A page that an agent opened before the pane of the Browser was made is what the pane shows when it is first drawn: the person's own pages are made by that frame, and they begin on the
//! agent's browser, with the person's own blank tab behind it and the chip that goes back to it one press away; the note that tells of the tab that a program made lands there too. The
//! windows are GPUI's test platform, which draws a window once more when an update that changed it ends. Where the system makes the pages, the frame that draws the pane first makes them;
//! here the test makes them with a host that does nothing (`Quiet`) at that moment (`native_first_draw`), and the browser is a view that is being reached and never is: a frame that
//! draws the pane while the window holds no connection would look for the person's browser, so every step that brings a Browser pane in front says the browser is being reached first.
use super::head_like_thread_tests::{chips_of, frames, native_browser, with_a_shell, Peer, Quiet, Scene};
use super::native_pane::{agent_at_work, Source};
use super::*;
use crate::config::BrowserView;
use crate::palette::Command;
use crate::workspace::popover_kit as kit;
use gpui_kit::{AnyWindowHandle, TestAppContext};

fn opened_at(second: u64) -> Option<SystemTime> {
    Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000 + second))
}

/// A window of one shell whose system can make the person's own pages, as the window knows from its first frame, and in which the pane of the Browser has not made them yet. A frame
/// that draws the pane before the test's `first_draw` finds the attempt made (`native_failed`), so that none reaches the system.
fn before_the_pane_is_made(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, ws) = with_a_shell(cx);
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.config.browser_view = Some(BrowserView::Native);
            ws.browser.native_seen = Some((ws.config.browser_view, true));
            ws.browser.native_failed = true;
            ws.browser_being_reached();
        })
    });
    (guard, handle, ws)
}

/// A program opened a page at this second: the window looks and sees the stamp of it change (what `browser_look` does with the host's own answer).
fn an_agent_opens_a_page(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, second: u64) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.browser_looked(opened_at(second), window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The person goes to the tab at `ix`, as a click on it does. The frame that follows draws the pane, which makes no pages of the person's (`native_failed`): that is the test's `first_draw`.
fn goes_to_the_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, ix: usize) {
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

/// The frame that makes the pane's pages for the first time. The task that would look for the agent's browser, if the draw begins that, is dropped before it runs.
fn first_draw(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) {
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                ws.native_first_draw(Rc::new(Quiet), window, cx);
                ws.browser.starting = None;
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
}

fn on_the_agents_side(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    cx.update(|cx| ws.read(cx).browser.native.as_ref().is_some_and(|native| native.source == Source::Agent))
}

fn on_the_persons_side(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    cx.update(|cx| ws.read(cx).native_person())
}

fn starting(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    cx.update(|cx| matches!(ws.read(cx).browser.conn, Conn::Starting))
}

fn tabs(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> usize {
    cx.update(|cx| ws.read(cx).tabs.len())
}

/// The connection of a window that holds a view of the agent's browser, and the other end of its socket, which stays with the caller so that what the window sends has somewhere to go.
fn a_live_conn() -> (Conn, Peer) {
    let (out_stream, in_stream) = crate::os_socket::Stream::pair().expect("a socket pair");
    let _ = in_stream.set_nonblocking(true);
    let (tx, rx) = mpsc::channel();
    (Conn::Live(Live { link: Arc::new(Link::new(out_stream)), out: tx, queued: Arc::new(Mutex::new(VecDeque::new())), _reading: Task::ready(()) }), (rx, in_stream))
}

/// The browser live, as the window has it once the view of the agent's browser is open.
fn live(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Peer {
    let (conn, peer) = a_live_conn();
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            ws.browser.conn = conn;
            cx.notify();
        })
    });
    peer
}

#[gpui_kit::test]
fn a_page_that_an_agent_opened_before_the_pane_was_made_is_what_the_pane_shows_when_it_is_first_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = before_the_pane_is_made(cx);
    an_agent_opens_a_page(cx, handle, &ws, 1);
    assert_eq!(tabs(cx, &ws), 2, "a tab of the Browser was made behind the shell, and the person is where they were");
    assert!(cx.update(|cx| ws.read(cx).browser.native.is_none()), "no pane has made the person's pages yet: that is the case here");
    goes_to_the_tab(cx, handle, &ws, 1);
    first_draw(cx, handle, &ws);
    assert!(on_the_agents_side(cx, &ws), "the pane stands on the agent's browser: that is the page that was opened");
    assert!(starting(cx, &ws), "and the window is reaching it");
    // The view of the agent's browser opens: the chip that puts the person back on their own pages is the one drawn, and the one that goes to the agent's is not, as it stands there.
    let _peer = live(cx, &ws);
    frames(cx, handle);
    let bar = kit::spots(cx, handle, "native-source-");
    assert!(bar.contains_key("native-source-person"), "the person's own pages are one press away: {:?}", bar.keys().collect::<Vec<_>>());
    assert!(!bar.contains_key("native-source-agent"), "and the agent's browser is the one in front: {:?}", bar.keys().collect::<Vec<_>>());
    // One press, and their own pages are there, with the blank tab that the pane made when it began, and no other.
    kit::click(cx, handle, "native-source-", "native-source-person");
    assert!(on_the_persons_side(cx, &ws), "the person's own pages are in front");
    assert_eq!(cx.update(|cx| ws.read(cx).native_tab().map(|tab| tab.page.url.is_empty())), Some(true), "the tab in front is the blank tab");
    let strip = kit::spots(cx, handle, "native-tab-");
    assert_eq!(chips_of(&strip, "native-tab-").len(), 1, "and it is the one tab: {:?}", strip.keys().collect::<Vec<_>>());
    let chip = kit::spots(cx, handle, "native-source-");
    assert!(chip.contains_key("native-source-agent"), "the chip that goes to the agent's browser stands at the end of the strip again: {:?}", chip.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_pane_that_is_first_drawn_on_the_agents_browser_begins_the_connection_to_it_that_the_next_frame_would_undo(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = before_the_pane_is_made(cx);
    an_agent_opens_a_page(cx, handle, &ws, 1);
    goes_to_the_tab(cx, handle, &ws, 1);
    // The window found no browser of the agent's the last time it looked, and says so by standing at rest: a pane of the agent's browser over that connection is put back on the person's
    // own pages by the frame that draws it (`native_reconcile`), which is what the draw has to see to first.
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser.conn = Conn::Idle));
    first_draw(cx, handle, &ws);
    assert!(starting(cx, &ws), "the draw began the connection to the agent's browser");
    frames(cx, handle);
    assert!(on_the_agents_side(cx, &ws), "so the frames that follow leave the pane where the draw put it");
    assert!(starting(cx, &ws), "and nothing here reached anything");
}

#[gpui_kit::test]
fn a_pane_that_no_agent_opened_a_page_for_is_first_drawn_on_the_persons_own_pages(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = before_the_pane_is_made(cx);
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.run_command(Command::NewBrowserTab, window, cx))).expect("the window is open");
    cx.run_until_parked();
    first_draw(cx, handle, &ws);
    assert!(on_the_persons_side(cx, &ws), "nothing was opened by an agent: the pane begins as it always did");
}

#[gpui_kit::test]
fn the_choice_of_the_agents_browser_is_for_the_first_draw_only(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = before_the_pane_is_made(cx);
    an_agent_opens_a_page(cx, handle, &ws, 1);
    goes_to_the_tab(cx, handle, &ws, 1);
    first_draw(cx, handle, &ws);
    assert!(on_the_agents_side(cx, &ws));
    // The pages are let go of and made again (the file asked for the pictures and then for the pages): no page was opened since, so the pane begins on the person's own.
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser.native = None));
    first_draw(cx, handle, &ws);
    assert!(on_the_persons_side(cx, &ws), "the page was shown once, and that was its draw");
}

#[gpui_kit::test]
fn a_page_that_an_agent_opens_while_the_pane_is_there_brings_the_pane_to_the_agents_browser_and_keeps_no_choice_for_a_draw_that_will_not_come(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), _pane) = native_browser(cx);
    assert!(on_the_persons_side(cx, &ws), "the pane has the person's own pages");
    // The agent's browser is followed again once the pane is on it, so the window is reaching it, and no look for the person's browser is made.
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser_being_reached()));
    an_agent_opens_a_page(cx, handle, &ws, 1);
    assert!(on_the_agents_side(cx, &ws), "a page that an agent opens brings the pane to the agent's browser");
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser.native = None));
    first_draw(cx, handle, &ws);
    assert!(on_the_persons_side(cx, &ws), "the pane was there to be brought: nothing was kept for the pane that is made after it");
}

#[gpui_kit::test]
fn a_window_that_makes_no_pages_of_its_own_keeps_no_choice_for_a_draw_of_them(cx: &mut TestAppContext) {
    // The window's first frame found that its system shows the pictures (`native_seen`), so a page that an agent opens is shown by the pictures, which are the agent's browser as they are.
    let (_guard, handle, ws) = with_a_shell(cx);
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser_being_reached()));
    an_agent_opens_a_page(cx, handle, &ws, 1);
    frames(cx, handle);
    goes_to_the_tab(cx, handle, &ws, 1);
    // The file is changed to the person's own pages later, and the pane makes them: it begins on them, as no page was opened since.
    first_draw(cx, handle, &ws);
    assert!(on_the_persons_side(cx, &ws), "a page that was shown as a picture is not shown a second time as the first thing of the pages");
}

#[test]
fn the_chip_of_the_agents_browser_says_at_work_only_for_the_persons_pages_over_a_live_view_that_is_busy() {
    let (live, _peer) = a_live_conn();
    assert!(agent_at_work(Source::Person, &live, true), "the person's pages are in front, the view is live and a command of the agent is running");
    assert!(!agent_at_work(Source::Person, &live, false), "the view is live and says that nothing is running");
    assert!(!agent_at_work(Source::Agent, &live, true), "the agent's browser in front is its own pictures: they say it");
    for conn in [Conn::Off, Conn::Starting, Conn::Idle, Conn::Disconnected, Conn::Failed("it stopped".to_string())] {
        assert!(!agent_at_work(Source::Person, &conn, true), "with no live view nothing is known of the agent, whatever was heard last");
    }
}

#[gpui_kit::test]
fn the_chip_that_goes_to_the_agents_browser_has_a_dot_while_the_agent_is_at_work_in_it_and_has_none_when_it_is_not(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), _pane) = native_browser(cx);
    // The view stays while control of the agent's browser is the person's (`browser_wanted`), so what the agent says of itself is heard with the person's pages in front. The three are
    // set in one step: the draw that an update brings would let go of a view that is held for no reason.
    let (conn, _peer) = a_live_conn();
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            ws.browser.conn = conn;
            ws.browser.agent.taken_over = true;
            ws.browser.agent.busy = true;
            cx.notify();
        })
    });
    let chip = kit::spots(cx, handle, "native-source-");
    assert!(chip.contains_key("native-source-agent"), "the chip that goes to the agent's browser is drawn, with one tab: {:?}", chip.keys().collect::<Vec<_>>());
    assert!(chip.contains_key("native-source-agent-dot"), "and a dot says that the agent is at work in it: {:?}", chip.keys().collect::<Vec<_>>());
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            ws.browser.agent.busy = false;
            cx.notify();
        })
    });
    let chip = kit::spots(cx, handle, "native-source-");
    assert!(chip.contains_key("native-source-agent"), "the chip stays when the agent stops: {:?}", chip.keys().collect::<Vec<_>>());
    assert!(!chip.contains_key("native-source-agent-dot"), "and the dot goes: {:?}", chip.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_go_of_the_note_that_tells_of_the_tab_a_program_made_lands_on_the_agents_page_when_the_pane_is_first_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = before_the_pane_is_made(cx);
    an_agent_opens_a_page(cx, handle, &ws, 1);
    assert!(cx.update(|cx| ws.read(cx).tab_pill.shown().is_some()), "the person is told that a program made a tab");
    // A press on the Go, with the browser being reached when the pane comes in front (the frames that drew the note, with a shell in front, let go of the view).
    kit::spots(cx, handle, "tab-pill");
    let (x, y) = crate::probe::centre("tab-pill-go").expect("the Go of the note is drawn");
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser_being_reached()));
    kit::click_at(cx, handle, x, y);
    assert_eq!(cx.update(|cx| ws.read(cx).active), 1, "the Go went to the tab of the Browser");
    assert!(cx.update(|cx| ws.read(cx).tab_pill.shown().is_none()), "and the note is over");
    first_draw(cx, handle, &ws);
    assert!(on_the_agents_side(cx, &ws), "the page that the person was told of is what the pane shows");
}

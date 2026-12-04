//! Where the title that a Thread carried and the title that an agent keeps for its session meet (`fix179_switch_followups`, t2, b700). A Thread that goes on
//! with another agent has ONE title, the one it had (`Across`, `fix176` t1); an agent's own title for its session is written down under the agent and the
//! session and put back when that session is told again with none said (`thread_titles`, `fix175` t5). The new agent names its session after the pointer
//! alone (`Continue Claude Code handoff`), the window rightly does not take that for the Thread's title, but the second rule wrote it down all the same, and
//! a trip to the agent's screen and back, or a window that was opened again, put it back over the title the Thread carried.
//!
//! Nothing here starts an agent: the catalogue is the test's own, and the Thread is told what a session would tell it.

use super::across_window_tests::{after_a_turn, comes_up, go_on_with, hear, names_the_session, title_of};
use super::door_tests::{pane_info, quiet_workspace};
use super::limit_continue_window_tests::no_accounts;
use super::popover_kit::window;
use super::*;
use crate::chat::{Event, How};
use crate::wire::PaneInfo;
use gpui_kit::TestAppContext;

/// What a new agent names its session after the pointer to a brief, as the real Codex did.
const NAMED_AFTER_THE_POINTER: &str = "Continue Claude Code handoff";

#[gpui_kit::test]
fn the_name_that_the_new_agent_gave_its_session_is_not_put_back_over_the_title_the_thread_carried(cx: &mut TestAppContext) {
    let _titles = crate::testkit::thread_usage::use_test_dir("across-title-kept");
    let _store = no_accounts("across-title-kept");
    let scene = after_a_turn(cx, "across-title-kept", How::Fine, "Arithmetic");
    let codex = go_on_with(cx, &scene, "codex");
    comes_up(cx, &scene, codex, "Codex", "across-title-kept-codex");
    // Codex names the session after the pointer: it says so as an event of the conversation and as the title of its screen.
    hear(cx, &scene, codex, &[Event::Titled { title: Some(NAMED_AFTER_THE_POINTER.to_string()) }]);
    names_the_session(cx, &scene, codex, NAMED_AFTER_THE_POINTER);
    assert_eq!(title_of(cx, &scene, codex).as_deref(), Some("Arithmetic"), "the Thread keeps the title it had while the agent names the session");

    // The same session is told again from its beginning with no title said (a Thread that went to the agent's screen and came back, a window that was opened
    // again): the head says the title that was carried, and not the agent's name for the session.
    hear(cx, &scene, codex, &[Event::Reset]);
    comes_up(cx, &scene, codex, "Codex", "across-title-kept-codex");
    assert_eq!(title_of(cx, &scene, codex).as_deref(), Some("Arithmetic"), "the head says the carried title");
    let heading = cx.update(|cx| scene.ws.read(cx).panes[&codex].terminal.read(cx).heading());
    assert_eq!(heading, "Arithmetic", "and so does what the tab and the rail are called by");
    let told = cx.update(|cx| scene.ws.read(cx).panes[&codex].terminal.read(cx).chat().and_then(|log| log.title.clone()));
    assert_ne!(told.as_deref(), Some(NAMED_AFTER_THE_POINTER), "and the conversation was not given the pointer's name as its own");
}

#[gpui_kit::test]
fn a_thread_that_never_went_on_still_has_the_title_its_agent_gave_the_session_put_back(cx: &mut TestAppContext) {
    // The rule of `fix175` stands where nothing was carried: a Thread of one agent that the agent named, told again with no title, is called by that name.
    let _titles = crate::testkit::thread_usage::use_test_dir("across-title-free");
    let _store = no_accounts("across-title-free");
    let scene = after_a_turn(cx, "across-title-free", How::Fine, "Arithmetic");
    let pane = super::across_window_tests::PANE;
    hear(cx, &scene, pane, &[Event::Titled { title: Some("Sums and products".to_string()) }]);
    hear(cx, &scene, pane, &[Event::Reset]);
    comes_up(cx, &scene, pane, "Claude Code", "across-title-free-claude");
    let told = cx.update(|cx| scene.ws.read(cx).panes[&pane].terminal.read(cx).chat().and_then(|log| log.title.clone()));
    assert_eq!(told.as_deref(), Some("Sums and products"), "a title that an agent said for its session is put back where nothing was carried");
}

// A named Thread whose tab waits behind another (`fix256b`): Claude Code named a Thread `PONG reply test`, `+` opened another Thread of the same agent, and after a
// few seconds the first tab and its head said `Claude Code`. The window lets go of the history of a tab that waits (`tune_history`), and a title that was put back
// from the file is the pane's and not the emulator's, which says that it has none when its options change. The pane alone is in `terminal_title_tests`.

/// The pane of the first tab, and the pane of the Thread that `+` opens.
const WAITING: PaneId = 2561;
const FRONT: PaneId = 2562;

/// A tab of one stand-in pane that keeps as many lines of history as a pane of the window does: `pane_info` keeps 100, fewer than a pane that is let go of keeps,
/// so nothing that the other tests of the window make was ever let go of.
fn deep_tab(ws: &mut Workspace, id: PaneId, window: &mut Window, cx: &mut Context<Workspace>) {
    let info = PaneInfo { scrollback: 10_000, ..pane_info(id) };
    let attached = ws.attach_pane(&info, window, cx);
    ws.session.unregister(attached);
    super::panes::set_pane_procs_for_test(id, info.pid, Vec::new());
    let tab = ws.next_tab;
    ws.next_tab += 1;
    ws.tabs.push(Tab { id: tab, root: Node::Leaf(id), focused: id, name: None, kept_with: None, pinned: false, zoomed: None });
}

/// The session of Claude Code opens in the pane's Thread: the agent says who it is and which session, and says no title.
fn session_opens(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId, session: &str) {
    let events = [Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/tmp/project".into(), ready: true, session: Some(session.into()) }];
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
    });
}

/// What the tab at `ix` is called in the row, and what the head of its pane `pane` says.
fn says(cx: &mut TestAppContext, ws: &Entity<Workspace>, ix: usize, pane: PaneId) -> (String, String) {
    cx.update(|cx| {
        let ws = ws.read(cx);
        (ws.tab_label(ix, cx).0, ws.head_name(pane, cx))
    })
}

#[gpui_kit::test]
fn a_named_thread_keeps_its_name_on_its_tab_and_in_its_head_while_another_thread_of_the_agent_is_in_front(cx: &mut TestAppContext) {
    let _titles = crate::testkit::thread_usage::use_test_dir("across-title-waits");
    // The agent named the session and the window wrote that down: a Thread that went to the agent's screen and came back, or a window opened again.
    crate::thread_titles::remember("Claude Code", "waits-1", "PONG reply test");
    let (_guard, handle, ws) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.builtin_agents = Some(false);
        deep_tab(&mut ws, WAITING, window, cx);
        ws.active = 0;
        ws
    });
    session_opens(cx, &ws, WAITING, "waits-1");
    let named = ("PONG reply test".to_string(), "PONG reply test".to_string());
    assert_eq!(says(cx, &ws, 0, WAITING), named, "the Thread is called by the title that was kept");

    // `+` opens another Thread of the same agent in a tab of its own, which is in front; the first tab waits behind it until the window lets go of its history.
    cx.update_window(handle, |_, window, cx| {
        ws.update(cx, |ws, cx| {
            deep_tab(ws, FRONT, window, cx);
            ws.active = 1;
            ws.tune_history(cx);
        })
    })
    .expect("the window is open");
    session_opens(cx, &ws, FRONT, "waits-2");
    let agents = ("Claude Code".to_string(), "Claude Code".to_string());
    assert_eq!(says(cx, &ws, 1, FRONT), agents, "the new Thread has no title yet and is called by its agent");
    cx.update_window(handle, |_, _, cx| {
        ws.update(cx, |ws, cx| {
            ws.panes.get_mut(&WAITING).expect("the first pane").hidden_since = Instant::now().checked_sub(Duration::from_secs(60));
            ws.tune_history(cx);
            ws.panes[&WAITING].terminal.update(cx, |terminal, cx| {
                assert!(terminal.is_light(), "the history of the tab that waited is let go of");
                terminal.flush_incoming(cx);
            });
        })
    })
    .expect("the window is open");
    assert_eq!(says(cx, &ws, 0, WAITING), named, "the first tab and its head still say the title that the agent gave the Thread");
    assert_eq!(says(cx, &ws, 1, FRONT), agents, "and the new Thread is called by its agent");

    // The person comes back to the first tab: its history is taken back and its title is still the Thread's.
    cx.update_window(handle, |_, _, cx| {
        ws.update(cx, |ws, cx| {
            ws.active = 0;
            ws.tune_history(cx);
            ws.panes[&WAITING].terminal.update(cx, |terminal, cx| terminal.flush_incoming(cx));
        })
    })
    .expect("the window is open");
    assert_eq!(says(cx, &ws, 0, WAITING), named, "and when the person comes back to it");
}

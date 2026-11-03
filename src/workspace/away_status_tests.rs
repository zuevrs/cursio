//! A Thread whose agent ends its turn, asks, or fails while the window is away (minimized, or behind another program) is told to the system
//! and marked for a look the moment the server says how the agent is, with no frame drawn and not a tick of the clock gone (`fix150`, b464;
//! Tern 0.9.8 fixed an agent's notice that waited for its window). A window that is away is not drawn, so nothing that the tests do here draws
//! one: the workspace is opened and then only told what the server tells a window (`Terminal::apply_info` sets the word and says `Status`).
//! "Away" is `notify::pretend_active(Some(false))`, which is what `window_active` says for a window that is not the one in front.
//!
//! What a real macOS does with a covered window (App Nap slows its timers) is not in reach of a test. What is here is the other half: that
//! nothing between the word of the server and the note waits for a timer or a frame of this window. The one timer on the way is the 3 ms
//! with which a terminal folds a burst of news into one (`Terminal::build`, `pump`), and it comes before this point. The system is told by
//! the shell, whose half is in `shell/away_status_tests.rs`.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::chat::{AskKind, Detail, Event, How, Shape};
use crate::notify::Kind;
use crate::terminal::TerminalEvent;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

/// The tab in front, with a shell in it, and behind it the tab of the Thread.
pub(super) const FRONT: PaneId = 51;
pub(super) const THREAD: PaneId = 52;

pub(super) type Told = Rc<RefCell<Vec<(PaneId, Kind)>>>;

/// The window is said to be away (or in front) for as long as this lives.
pub(super) struct Standing;

impl Standing {
    fn away(away: bool) -> Standing {
        crate::notify::pretend_active(Some(!away));
        Standing
    }
}

impl Drop for Standing {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

/// A window of two tabs, the Thread's behind, and what its panes say to the system listened to.
pub(super) fn scene(cx: &mut TestAppContext, away: bool) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, Told, Standing) {
    let standing = Standing::away(away);
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[FRONT], "work", window, cx);
        tab_of(&mut ws, &[THREAD], "thread", window, cx);
        ws.active = 0;
        ws
    });
    let told: Told = Rc::default();
    let log = told.clone();
    cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Notify(note) = event {
                log.borrow_mut().push((note.pane, note.kind));
            }
        })
        .detach();
    });
    (guard, handle, workspace, told, standing)
}

/// What the program of the Thread tells when it is up and the person has said something.
pub(super) fn up() -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude Code".into(), cwd: "/w/away-status".into(), ready: true, session: Some("away-status-test".into()) },
        Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
    ]
}

/// The program of the Thread prints `events`, as `cursio acp` does into the pane. No frame is drawn.
pub(super) fn prints(cx: &mut TestAppContext, workspace: &Entity<Workspace>, events: Vec<Event>) {
    let terminal = cx.update(|cx| workspace.read(cx).panes[&THREAD].terminal.clone());
    terminal.update(cx, |terminal, cx| {
        terminal.hears(&events, cx);
        cx.notify();
    });
    cx.run_until_parked();
}

/// The server says how the agent of the Thread is, as it does when the agent's hook or its engine reports (`Incoming::Info`): the word is
/// set and the window is told. What is ready to run runs, and the clock does not move: whatever the window does for this, it does at once.
pub(super) fn says(cx: &mut TestAppContext, workspace: &Entity<Workspace>, state: AgentState, message: &str) {
    let terminal = cx.update(|cx| workspace.read(cx).panes[&THREAD].terminal.clone());
    terminal.update(cx, |terminal, cx| {
        let was = terminal.status.as_ref().map(|status| status.state);
        terminal.status = Some(PaneStatus {
            state,
            message: Some(message.to_string()),
            serial: 1,
            task: Some("run the tests".to_string()),
            activity: None,
            agent: Some("Claude Code".to_string()),
            subagents: Vec::new(),
            session: Some("away-status-test".to_string()),
            doing: None,
        });
        cx.emit(TerminalEvent::Status { was });
        cx.notify();
    });
    cx.run_until_parked();
}

/// A second goes by, and what was due runs: the tick of the window looks at its agents, and the executor's timers fire.
fn a_second_goes_by(cx: &mut TestAppContext) {
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
}

pub(super) fn marked(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    cx.update(|cx| workspace.read(cx).panes[&THREAD].attention)
}

#[gpui_kit::test]
fn a_turn_that_ends_in_a_window_that_is_away_is_told_to_the_system_at_once_and_marks_the_pane(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace, told, _away) = scene(cx, true);
    prints(cx, &workspace, up());
    says(cx, &workspace, AgentState::Working, "");
    assert!(told.borrow().is_empty(), "nothing is told while the agent works: {:?}", told.borrow());
    assert!(!marked(cx, &workspace));
    prints(cx, &workspace, vec![Event::Done { how: How::Fine, words: "done".into(), secs: 5 }]);
    says(cx, &workspace, AgentState::Done, "all the tests pass");
    assert_eq!(*told.borrow(), [(THREAD, Kind::Finished)], "the end of the turn reached the system with no timer run and no frame drawn");
    assert!(marked(cx, &workspace), "and the pane is marked for a look (the rail, the Dock and the tab say it)");
    a_second_goes_by(cx);
    assert_eq!(*told.borrow(), [(THREAD, Kind::Finished)], "the tick of the window does not say it again");
}

#[gpui_kit::test]
fn an_agent_that_asks_in_a_window_that_is_away_is_told_to_the_system_at_once_and_marks_the_pane(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace, told, _away) = scene(cx, true);
    prints(cx, &workspace, up());
    let ask = Event::Ask {
        id: 1,
        what: AskKind::Permission,
        title: "cargo".into(),
        details: vec![Detail::Output("$ cargo test".into())],
        offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
        shape: Shape::default(),
    };
    let began = Event::ToolBegan { id: "call-1".into(), title: "cargo".into(), kind: "execute".into(), parent: None, agent: None, args: None };
    prints(cx, &workspace, vec![began, ask]);
    says(cx, &workspace, AgentState::Waiting, "Permission: cargo test");
    assert_eq!(*told.borrow(), [(THREAD, Kind::Waiting)], "the ask reached the system with no timer run and no frame drawn");
    assert!(marked(cx, &workspace));
    a_second_goes_by(cx);
    assert_eq!(*told.borrow(), [(THREAD, Kind::Waiting)], "and the tick of the window does not say it again");
}

#[gpui_kit::test]
fn a_turn_that_fails_in_a_window_that_is_away_is_told_to_the_system_at_once(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace, told, _away) = scene(cx, true);
    prints(cx, &workspace, up());
    prints(cx, &workspace, vec![Event::Done { how: How::Failed, words: "it failed: out of money".into(), secs: 5 }]);
    says(cx, &workspace, AgentState::Error, "it failed: out of money");
    assert_eq!(*told.borrow(), [(THREAD, Kind::Failed)]);
    assert!(marked(cx, &workspace));
}

/// The other half of the same rule: a window in front says nothing to the system for a pane behind its front tab, and marks the pane.
#[gpui_kit::test]
fn the_same_turn_in_a_window_that_is_in_front_is_marked_and_not_told_to_the_system(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace, told, _away) = scene(cx, false);
    prints(cx, &workspace, up());
    says(cx, &workspace, AgentState::Working, "");
    prints(cx, &workspace, vec![Event::Done { how: How::Fine, words: "done".into(), secs: 5 }]);
    says(cx, &workspace, AgentState::Done, "all the tests pass");
    assert!(told.borrow().is_empty(), "{:?}", told.borrow());
    assert!(marked(cx, &workspace));
}

//! What a pane, a tab or a Thread leaves behind when it is closed: nothing. The entities that a pane is made of (its screen, its
//! terminal, its Thread, its document) are held by the window's pane and by what the pane subscribed to; when the pane is closed the
//! last strong handle of each goes, and a handle that is still good after the window has settled is a cycle or a map that only grows
//! (a closed tab that stays in memory costs its screen for as long as the window lives). A weak handle for each is kept, and asked.

use super::*;
use crate::config::{Config, State};
use crate::session::Session;
use crate::theme::Appearance;
use crate::workspace::popover_kit;
use gpui_kit::test::TestWindowExt as _;

fn pane_info(id: PaneId) -> PaneInfo {
    PaneInfo {
        id,
        pid: id + 100,
        cols: 80,
        rows: 24,
        scrollback: 100,
        process: "cursio".to_string(),
        cwd: Some("/tmp".to_string()),
        title: None,
        exited: None,
        status: None,
        name: None,
        ports: Vec::new(),
        parent: None,
        children: Vec::new(),
        manager: false,
        tab: None,
    }
}

/// A tab of one pane that the server of the test never heard of, with the words of a Thread when `thread` (idle: it closes on one press).
fn attach_tab(ws: &mut Workspace, id: PaneId, thread: bool, window: &mut Window, cx: &mut Context<Workspace>) {
    let attached = ws.attach_pane(&pane_info(id), window, cx);
    ws.session.unregister(attached);
    if thread {
        let terminal = ws.panes[&attached].terminal.clone();
        let events = [
            crate::chat::Event::Reset,
            crate::chat::Event::Hello { who: "Claude Code".into(), cwd: "/tmp".into(), ready: true, session: None },
            crate::chat::Event::User { text: "hello".into(), queued: false, files: Vec::new() },
            crate::chat::Event::Said { text: "Hello. This is an answer with `code` and a list:\n\n- one\n- two\n".into(), fresh: true },
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
    }
    let tab_id = ws.next_tab;
    ws.next_tab += 1;
    ws.tabs.push(Tab { id: tab_id, root: Node::Leaf(attached), focused: attached, name: None, kept_with: None, pinned: false, zoomed: None });
}

/// What of the panes that were closed is still alive: a question for each of their entities, by name.
type Alive = Vec<(String, Box<dyn Fn() -> bool>)>;

fn watch(ws: &Workspace, id: PaneId, into: &mut Alive) {
    let pane = &ws.panes[&id];
    let (view, terminal, tsp) = (pane.view.downgrade(), pane.terminal.downgrade(), pane.tsp.downgrade());
    into.push((format!("screen of pane {id}"), Box::new(move || view.upgrade().is_some())));
    into.push((format!("terminal of pane {id}"), Box::new(move || terminal.upgrade().is_some())));
    into.push((format!("document of pane {id}"), Box::new(move || tsp.upgrade().is_some())));
    if let Some(chat) = pane.chat.as_ref().map(|chat| chat.downgrade()) {
        into.push((format!("Thread of pane {id}"), Box::new(move || chat.upgrade().is_some())));
    }
}

/// The window the other tests of the tabs use: a workspace on a session that is closed at once, with no pane of its own.
fn a_workspace(cx: &mut gpui_kit::TestAppContext) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Workspace>) {
    popover_kit::window(cx, |window, cx| {
        let session = Session::connect(false).expect("test session");
        session.close();
        let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
        let scheme = crate::theme::schemes::default_for(Appearance::Dark);
        let mut ws = Workspace::new(scheme, Config::default(), session, State::default(), None, machines, window, cx);
        ws._scan = None;
        ws._quiet = None;
        ws._news = None;
        ws.files.watch = None;
        ws.projects.watch = None;
        let ids: Vec<PaneId> = ws.panes.keys().copied().collect();
        for id in ids {
            ws.session.unregister(id);
        }
        ws.tabs.clear();
        ws.panes.clear();
        ws
    })
}

/// Two frames of the window, as it is drawn while a pane is in front.
fn draw(cx: &mut gpui_kit::TestAppContext, handle: gpui_kit::AnyWindowHandle) {
    for _ in 0..2 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    }
}

/// What is still alive of what was watched, once the window has settled.
fn left(cx: &mut gpui_kit::TestAppContext, alive: &Alive) -> Vec<String> {
    cx.run_until_parked();
    crate::widgets::advance_clock(std::time::Duration::from_millis(500));
    cx.run_until_parked();
    alive.iter().filter(|(_, is_alive)| is_alive()).map(|(name, _)| name.clone()).collect()
}

#[gpui_kit::test]
fn the_panes_of_tabs_that_are_closed_one_after_the_other_are_let_go_of(cx: &mut gpui_kit::TestAppContext) {
    let (_guard, handle, workspace) = a_workspace(cx);
    // One tab stays, so that the window is never emptied.
    let _ = handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| attach_tab(ws, 1, false, window, cx)));
    let mut alive: Alive = Vec::new();
    for round in 0..12u32 {
        let (id, thread) = (10 + round, round % 2 == 1);
        let _ = handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| attach_tab(ws, id, thread, window, cx)));
        let _ = handle.update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                watch(ws, id, &mut alive);
                ws.select_tab_at(ws.tabs.len() - 1, window, cx);
            })
        });
        draw(cx, handle);
        let _ = handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.request_close_tab(ws.tabs.len() - 1, window, cx)));
    }
    let _ = handle.update(cx, |_, _, cx| workspace.update(cx, |ws, _| assert_eq!(ws.tabs.len(), 1)));
    assert!(alive.iter().any(|(name, _)| name.starts_with("Thread of pane")), "no Thread was made, so none was looked at");
    let still = left(cx, &alive);
    assert!(still.is_empty(), "{} of {} entities of closed tabs are still alive: {still:?}", still.len(), alive.len());
}

#[gpui_kit::test]
fn the_panes_that_are_closed_out_of_a_tab_that_stays_are_let_go_of(cx: &mut gpui_kit::TestAppContext) {
    let (_guard, handle, workspace) = a_workspace(cx);
    let _ = handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| attach_tab(ws, 1, false, window, cx)));
    let mut alive: Alive = Vec::new();
    for _ in 0..8 {
        // A split makes a pane that the test server never heard of too: it is told so as the tests of the tabs tell it.
        let _ = handle.update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.split(Axis::Columns, window, cx);
                let leaves = ws.tabs[0].root.leaves();
                for &id in &leaves {
                    ws.session.unregister(id);
                }
                let newest = *leaves.last().expect("a pane");
                watch(ws, newest, &mut alive);
            })
        });
        draw(cx, handle);
        let _ = handle.update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                let newest = *ws.tabs[0].root.leaves().last().expect("a pane");
                ws.request_close_pane(newest, false, window, cx);
                assert_eq!(ws.tabs[0].root.leaves().len(), 1);
            })
        });
    }
    let still = left(cx, &alive);
    assert!(still.is_empty(), "{} of {} entities of closed panes are still alive: {still:?}", still.len(), alive.len());
}

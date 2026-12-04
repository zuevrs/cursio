//! What a pane, a tab or a Thread leaves behind when it is closed: nothing. The entities that a pane is made of (its screen, its
//! terminal, its Thread, its document) are held by the window's pane and by what the pane subscribed to; when the pane is closed the
//! last strong handle of each goes, and a handle that is still good after the window has settled is a cycle or a map that only grows
//! (a closed tab that stays in memory costs its screen for as long as the window lives). A weak handle for each is kept, and asked.

use super::*;
use crate::testkit::wire::pane_info_for_test;
use crate::config::{Config, State};
use crate::session::Session;
use crate::theme::Appearance;
use crate::workspace::popover_kit;
use gpui_kit::test::TestWindowExt as _;

fn pane_info(id: PaneId) -> PaneInfo {
    PaneInfo { pid: id + 100, process: "cursio".to_string(), cwd: Some("/tmp".to_string()), ..pane_info_for_test(id) }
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

#[gpui_kit::test]
fn the_floating_panes_that_are_closed_and_the_tab_that_holds_the_rest_are_let_go_of(cx: &mut gpui_kit::TestAppContext) {
    use super::float_window_tests::{open, run};
    let (_guard, handle, workspace) = open(cx, &[&[1, 2, 3, 4, 5], &[6]]);
    let mut alive: Alive = Vec::new();
    run(cx, handle, &workspace, |ws, window, cx| {
        for pane in [1, 2, 3, 4, 5] {
            watch(ws, pane, &mut alive);
        }
        for pane in [2, 3, 4] {
            assert!(ws.pop_out(pane, window, cx), "pane {pane} floats");
        }
    });
    // Two of the floats are closed one after the other, each by the press that closes a pane; the third goes with the tab that it floats over.
    for pane in [2, 3] {
        run(cx, handle, &workspace, |ws, window, cx| {
            ws.request_close_pane(pane, false, window, cx);
            assert!(ws.float.get(ws.tabs[0].id, pane).is_none(), "the float {pane} is closed");
        });
    }
    run(cx, handle, &workspace, |ws, window, cx| {
        assert_eq!(ws.float.of(ws.tabs[0].id).len(), 1);
        ws.request_close_tab(0, window, cx);
        assert_eq!(ws.tabs.len(), 1);
    });
    let still = left(cx, &alive);
    assert!(still.is_empty(), "{} of {} entities of closed floats and tiles are still alive: {still:?}", still.len(), alive.len());
}

#[gpui_kit::test]
fn the_panes_that_are_parked_and_closed_from_the_pile_are_let_go_of(cx: &mut gpui_kit::TestAppContext) {
    use super::float_window_tests::{open, run};
    let (_guard, handle, workspace) = open(cx, &[&[1, 2, 3, 4, 5, 6, 7, 8, 9]]);
    let mut alive: Alive = Vec::new();
    for pane in [2, 3, 4, 5, 6, 7, 8, 9] {
        run(cx, handle, &workspace, |ws, window, cx| {
            watch(ws, pane, &mut alive);
            assert!(ws.park_pane(pane, window, cx), "pane {pane} is parked");
            assert!(ws.is_parked(pane));
        });
        run(cx, handle, &workspace, |ws, _, cx| {
            assert!(ws.close_parked(pane, cx), "pane {pane} is closed from the pile");
            assert!(!ws.is_parked(pane) && !ws.panes.contains_key(&pane));
        });
    }
    let still = left(cx, &alive);
    assert!(still.is_empty(), "{} of {} entities of parked panes that were closed are still alive: {still:?}", still.len(), alive.len());
}

/// What the side of a Thread needs to be asked for: the words of a Thread that was answered, in a folder that is there, of an agent that can fork its session.
fn a_thread_that_may_have_a_side() -> Vec<crate::chat::Event> {
    use crate::chat::{Event, How};
    let claude = crate::vendors::VendorId::Claude.spec();
    let folder = crate::testkit::scratch::dir("close-leaks-side").to_string_lossy().into_owned();
    vec![
        Event::Reset,
        Event::Hello { who: claude.display_name.into(), cwd: folder, ready: true, session: Some("s1".into()) },
        Event::Forkable { can: true },
        Event::User { text: "what does main do?".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "It starts the app.".into(), fresh: true },
        Event::Done { how: How::Fine, words: String::new(), secs: 1 },
    ]
}

#[gpui_kit::test]
fn the_card_of_a_side_and_its_pane_are_let_go_of_when_the_card_is_closed_and_when_the_tab_of_its_thread_is_closed(cx: &mut gpui_kit::TestAppContext) {
    use std::cell::RefCell;
    use std::rc::Rc;
    let claude = crate::vendors::VendorId::Claude.spec();
    let command = format!("\"$CURSIO_BIN\" acp --name \"{}\" -- {}", claude.display_name, claude.default_acp_command.unwrap_or(claude.tui_binary));
    let events = a_thread_that_may_have_a_side();
    let (_guard, handle, workspace) = a_workspace(cx);
    // One tab stays, so that the window is never emptied.
    let _ = handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| attach_tab(ws, 1, false, window, cx)));
    let mut alive: Alive = Vec::new();
    let sides: Rc<RefCell<Vec<gpui_kit::WeakEntity<crate::terminal::Terminal>>>> = Rc::default();
    for round in 0..6u32 {
        let id = 20 + round;
        let _ = handle.update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                attach_tab(ws, id, false, window, cx);
                let terminal = ws.panes[&id].terminal.clone();
                terminal.update(cx, |terminal, cx| {
                    terminal.started_as(&command);
                    terminal.hears(&events, cx);
                });
                ws.select_tab_at(ws.tabs.len() - 1, window, cx);
            })
        });
        // The window makes the pane's Thread when it has heard of one, and the Thread is given a way to start a side's pane that makes a stand-in.
        cx.run_until_parked();
        cx.update(|cx| {
            let (session, theme) = (workspace.read(cx).session.clone(), workspace.read(cx).theme);
            let chat = workspace.read(cx).panes[&id].chat.clone().expect("the pane has a Thread");
            let sides = sides.clone();
            let maker: crate::chat_ui::side::Maker = Rc::new(move |cx, _start| {
                let info = crate::testkit::wire::pane_info_for_test(200 + round);
                let terminal = cx.new(|cx| crate::terminal::Terminal::attach(&session, &info, theme.term, cx));
                session.unregister(info.id);
                sides.borrow_mut().push(terminal.downgrade());
                Some(crate::chat_ui::side::Made { terminal, mark: Rc::new(|| {}) })
            });
            chat.update(cx, |chat, _| chat.set_side_source(maker));
            watch(workspace.read(cx), id, &mut alive);
        });
        let _ = handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(crate::palette::Command::AskOnTheSide, window, cx)));
        draw(cx, handle);
        let chat = cx.update(|cx| workspace.read(cx).panes[&id].chat.clone().expect("the Thread is there"));
        assert!(cx.update(|cx| chat.read(cx).side_is_open()), "round {round}: the card is open");
        if round % 2 == 0 {
            // The card's own door: it is closed, and the Thread goes on.
            cx.update(|cx| chat.update(cx, |chat, cx| chat.end_side(cx)));
            assert!(!cx.update(|cx| chat.read(cx).side_is_open()), "round {round}: the card is closed");
        }
        drop(chat);
        // The Thread's tab is closed, with the card still open in the odd rounds.
        let _ = handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.request_close_tab(ws.tabs.len() - 1, window, cx)));
    }
    let _ = handle.update(cx, |_, _, cx| workspace.update(cx, |ws, _| assert_eq!(ws.tabs.len(), 1)));
    assert_eq!(sides.borrow().len(), 6, "a side's pane was made for each round");
    let still = left(cx, &alive);
    let sides_left = sides.borrow().iter().filter(|side| side.upgrade().is_some()).count();
    assert!(still.is_empty() && sides_left == 0, "{} of {} entities of closed Threads and {sides_left} of 6 panes of their sides are still alive: {still:?}", still.len(), alive.len());
}

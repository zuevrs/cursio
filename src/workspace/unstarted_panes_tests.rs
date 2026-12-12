//! A window that comes back to the server it left, over a layout that names a Thread that the server never started, makes that Thread again from its record.
//!
//! The Threads of a restart begin one after the other (`carry_on::RESUME_STAGGER`), and the layout is written as soon as the window has its tabs. A window that is cut short in
//! between (a crash, a forced quit, a power cut) leaves a layout that names panes which the server was never asked for. The next start used to let those panes go, and with them
//! the tabs and the records that said which conversation each of them was in; the layout it wrote then was the shorter one, and the Threads were gone for good. Windows are
//! stand-ins and nothing is spawned.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::switch_unwritten_tests::{Scene, command_of, folder, homes_in, stand_in, stand_in_wrote};
use super::*;
use crate::chat::Event;
use crate::sessions::Product;
use crate::testkit::wire::pane_info_for_test;
use gpui_kit::TestAppContext;

/// A window with one Thread of Claude Code in `root` in each of two tabs, the panes 120 and 121, each at its own session that its agent has said.
fn two_threads(cx: &mut TestAppContext, root: &Path, sessions: [&str; 2]) -> Scene {
    let (root, sessions) = (root.to_path_buf(), sessions.map(str::to_string));
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: Product::Claude.name().to_string(), command: stand_in(Product::Claude) });
        for (n, session) in sessions.iter().enumerate() {
            let pane = 120 + n as PaneId;
            tab_of(&mut ws, &[pane], &format!("thread {n}"), window, cx);
            ws.panes[&pane].terminal.update(cx, |terminal, cx| {
                terminal.started_as(&stand_in(Product::Claude));
                terminal.cwd = Some(root.clone());
                let told = [Event::Reset, Event::Hello { who: Product::Claude.name().into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some(session.clone()) }];
                terminal.hears(&told, cx);
            });
        }
        ws.active = 0;
        ws
    })
}

/// A window that restores `state` over the server `kept`, as a window does when it starts.
fn comes_back(cx: &mut TestAppContext, state: State, kept: Session) -> Scene {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.builtin_agents = Some(false);
        // The programs of the agents are there whatever this computer has installed: a Thread is begun again by what its record says, and a program that is not found is not begun at all.
        ws.found = Product::all().iter().map(|product| product.binary().to_string()).collect();
        ws.session = kept;
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        for pane in [120, 121] {
            ws.session.unregister(pane);
        }
        ws
    })
}

/// The layout of a window with two Threads in it, the server it names, and the folder of the test.
fn saved_two(cx: &mut TestAppContext, name: &str, sessions: [&str; 2]) -> (State, u64, PathBuf, PathBuf) {
    let dir = folder(name);
    let root = dir.join("project");
    for session in sessions {
        stand_in_wrote(&homes_in(&dir), &root, Product::Claude, session, 1);
    }
    let (guard, _handle, before) = two_threads(cx, &root, sessions);
    let state = cx.update(|cx| before.read(cx).state(cx));
    let server = state.server_id;
    // The window is closed here: the one that comes back is a window of its own and takes the window lock of its own.
    drop(guard);
    (state, server, root, dir)
}

#[gpui_kit::test]
fn a_thread_that_the_server_never_started_is_made_again_from_its_record_and_the_one_it_runs_is_attached(cx: &mut TestAppContext) {
    let sessions = ["claude-held-1", "claude-unstarted-2"];
    let (state, server, root, dir) = saved_two(cx, "unstarted-one", sessions);
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    // The server runs the first Thread's pane and was never asked for the second's.
    let running = vec![PaneInfo { pid: 101, cwd: Some(root.to_string_lossy().into_owned()), ..pane_info_for_test(120) }];
    let (_guard, _handle, back) = comes_back(cx, state, Session::from_panes_for_test(server, running));
    cx.update(|cx| {
        let ws = back.read(cx);
        assert_eq!(ws.tabs.len(), 2, "the tab of the Thread that was never started is not let go");
        let (held, remade) = (ws.tabs[0].focused, ws.tabs[1].focused);
        assert_eq!(held, 120, "the window attached to the pane that the server runs");
        assert!(command_of(ws, held, cx).is_empty(), "and did not start its program again");
        // The number that a pane is made again with is the server's own, the first that none of its panes has: it may be the very one that the layout named, which the server never had.
        assert_ne!(remade, held, "the pane that the server never had is made again, as a pane of its own and not as the one that was attached");
        let line = command_of(ws, remade, cx);
        assert!(line.contains("--resume claude-unstarted-2"), "the Thread begins again at its session: {line}");
        assert_eq!(ws.tabs[1].name.as_deref(), Some("thread 1"), "and the tab keeps its name");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_pane_that_the_server_lacks_and_the_layout_has_no_record_for_is_a_closed_pane_and_stays_closed(cx: &mut TestAppContext) {
    let sessions = ["claude-held-3", "claude-unstarted-4"];
    let (mut state, server, root, dir) = saved_two(cx, "unstarted-closed", sessions);
    // The second Thread's record is not in the layout: nothing says that there was a program in that pane to start again.
    state.tabs[1].agents.clear();
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let running = vec![PaneInfo { pid: 101, cwd: Some(root.to_string_lossy().into_owned()), ..pane_info_for_test(120) }];
    let (_guard, _handle, back) = comes_back(cx, state, Session::from_panes_for_test(server, running));
    cx.update(|cx| {
        let ws = back.read(cx);
        assert_eq!(ws.tabs.len(), 1, "a pane that the server closed is not made again");
        assert_eq!(ws.tabs[0].focused, 120);
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_thread_that_the_server_never_started_is_made_again_in_the_layout_that_the_window_writes_next(cx: &mut TestAppContext) {
    let sessions = ["claude-held-5", "claude-unstarted-6"];
    let (state, server, _root, dir) = saved_two(cx, "unstarted-saved", sessions);
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    // The server runs neither pane: the window was cut short before the program of the first began as well.
    let (_guard, _handle, back) = comes_back(cx, state, Session::from_panes_for_test(server, Vec::new()));
    let written = cx.update(|cx| back.read(cx).state(cx));
    assert_eq!(written.tabs.len(), 2, "both tabs are in the layout that follows, as the Threads that they were");
    let mut kept: Vec<String> = written.tabs.iter().flat_map(|tab| tab.agents.values().filter_map(|agent| agent.session.clone())).collect();
    kept.sort();
    assert_eq!(kept, sessions.map(str::to_string), "each tab still says which conversation it was in");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_server_that_holds_none_of_the_panes_has_every_pane_of_the_layout_made_again_shells_too(cx: &mut TestAppContext) {
    let sessions = ["claude-held-7", "claude-unstarted-8"];
    let (mut state, server, _root, dir) = saved_two(cx, "unstarted-shells", sessions);
    // The second tab is a plain shell: the layout has no record for it. The server was started and holds nothing: the window before was cut short before it was asked for any pane.
    state.tabs[1].agents.clear();
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (_guard, _handle, back) = comes_back(cx, state, Session::from_panes_for_test(server, Vec::new()));
    cx.update(|cx| {
        let ws = back.read(cx);
        assert_eq!(ws.tabs.len(), 2, "the shell that the server never had is made again: no tab is let go where nothing is running to say that it was closed");
        let (thread, shell) = (ws.tabs[0].focused, ws.tabs[1].focused);
        assert!(command_of(ws, thread, cx).contains("--resume claude-held-7"), "the Thread begins again at its session");
        assert!(command_of(ws, shell, cx).is_empty(), "and the shell is a shell");
        assert_eq!(ws.tabs[1].name.as_deref(), Some("thread 1"), "with the name that its tab had");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_thread_that_a_restart_is_still_starting_is_saved_as_the_thread_it_was_until_it_speaks(cx: &mut TestAppContext) {
    let sessions = ["claude-start-9", "claude-start-10"];
    let (mut state, server, root, dir) = saved_two(cx, "unstarted-starting", sessions);
    // The second Thread was in the middle of a turn that the first restart cut: a second cut must not take that from the layout either.
    for agent in state.tabs[1].agents.values_mut() {
        agent.in_turn = true;
    }
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    // A new server: the Threads begin again one after the other, and none of them has said anything yet.
    let (_guard, _handle, back) = comes_back(cx, state, Session::from_panes_for_test(server.wrapping_add(1), Vec::new()));
    let starting = cx.update(|cx| back.read(cx).state(cx));
    let mut kept: Vec<(String, bool, bool)> = starting.tabs.iter().flat_map(|tab| tab.agents.values().map(|agent| (agent.session.clone().unwrap_or_default(), agent.chat, agent.in_turn))).collect();
    kept.sort();
    assert_eq!(
        kept,
        vec![("claude-start-10".to_string(), true, true), ("claude-start-9".to_string(), true, false)],
        "a layout that is written while the Threads are starting names each as a Thread, at its session, with the turn that was cut"
    );
    // The first Thread speaks: from then on it is saved by what it says, and the record it was made from is let go.
    let first = cx.update(|cx| back.read(cx).tabs[0].focused);
    let terminal = cx.update(|cx| back.read(cx).panes[&first].terminal.clone());
    cx.update(|cx| {
        let told = [Event::Reset, Event::Hello { who: Product::Claude.name().into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some("claude-start-9".to_string()) }];
        terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
    });
    cx.update(|cx| {
        let ws = back.read(cx);
        assert!(ws.panes[&first].terminal.read(cx).starting_record().is_none(), "the record is let go once the Thread has spoken");
        let saved = ws.saved_agent_for(first, cx).expect("a Thread that is up is saved");
        assert!(saved.chat && saved.session.as_deref() == Some("claude-start-9"), "and it is saved by what it said");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_shell_that_the_window_before_held_back_is_made_again_beside_the_pane_that_the_server_runs(cx: &mut TestAppContext) {
    let sessions = ["claude-held-11", "claude-unstarted-12"];
    let (mut state, server, root, dir) = saved_two(cx, "unstarted-held-shell", sessions);
    // The second tab is a plain shell that the window before held back, and the layout says so: the server runs the first Thread's pane and was never asked for the shell.
    state.tabs[1].agents.clear();
    state.unstarted = vec![121];
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let running = vec![PaneInfo { pid: 101, cwd: Some(root.to_string_lossy().into_owned()), ..pane_info_for_test(120) }];
    let (_guard, _handle, back) = comes_back(cx, state, Session::from_panes_for_test(server, running));
    cx.update(|cx| {
        let ws = back.read(cx);
        assert_eq!(ws.tabs.len(), 2, "the tab of a shell that was held back is not let go as the tab of a pane that was closed");
        let (thread, shell) = (ws.tabs[0].focused, ws.tabs[1].focused);
        assert_eq!(thread, 120, "the window attached to the pane that the server runs");
        // As above, the number is the server's own: it may be the one that the layout named for the shell.
        assert_ne!(shell, thread, "the shell that the server never had is made again, as a pane of its own and not as the one that was attached");
        assert!(command_of(ws, shell, cx).is_empty(), "and it is a shell");
        assert_eq!(ws.tabs[1].name.as_deref(), Some("thread 1"), "in the tab that had its name and its place");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_shell_that_is_held_back_is_named_in_the_layout_until_it_is_asked_for(cx: &mut TestAppContext) {
    let sessions = ["claude-held-13", "claude-unstarted-14"];
    let (mut state, server, _root, dir) = saved_two(cx, "unstarted-held-written", sessions);
    state.tabs[1].agents.clear();
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    // A new server: every pane is made again, and the shell of the tab that is not in front waits for its turn behind the window.
    let (_guard, _handle, back) = comes_back(cx, state, Session::from_panes_for_test(server.wrapping_add(1), Vec::new()));
    let (shell, written) = cx.update(|cx| (back.read(cx).tabs[1].focused, back.read(cx).state(cx)));
    assert_eq!(written.unstarted, vec![shell], "the layout names the shell that no program runs in yet, and no pane that has begun");
    // Asked for, it begins on the server, and the layout that follows does not name it any more.
    let terminal = cx.update(|cx| back.read(cx).panes[&shell].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.start_when_wanted(cx)));
    let written = cx.update(|cx| back.read(cx).state(cx));
    assert!(written.unstarted.is_empty(), "a shell that was asked for is a pane of the server: {:?}", written.unstarted);
    let _ = std::fs::remove_dir_all(&dir);
}

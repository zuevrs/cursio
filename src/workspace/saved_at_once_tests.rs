//! A Thread that was opened a moment ago, and whose program has not said a word yet, is saved by the line it was started with, as one that has spoken is. A window that is cut off
//! in that moment (the app and its server killed, a power cut) leaves a layout that names the Thread, and the next start begins it again as a Thread of the same agent, or goes
//! back to the session it was opened on. Before `thread_at_once` the pane was a bare shell until the program wrote its first line, and a layout written then said so.
//!
//! The windows are those of `thread_at_once_tests`; nothing is spawned, and what the program would say is not said.

use super::carry_on::{self, WhatToDo};
use super::door_tests::quiet_workspace;
use super::popover_kit::window;
use super::thread_at_once_tests::{Scene, empty_window, folder, new_tab, with};
use super::{PaneId, PaneInfo, Session, State};
use crate::sessions::Product;
use crate::testkit::wire::pane_info_for_test;
use gpui_kit::TestAppContext;

const PRODUCT: Product = Product::Omp;

/// The line that starts the Thread of `PRODUCT` with a stand-in program, never the agent's own adapter, and goes back to `session` where one is said.
fn line(session: Option<&str>) -> String {
    let resume = session.map(|id| format!(" --resume {id}")).unwrap_or_default();
    format!("\"$CURSIO_BIN\" acp --name \"{}\"{resume} -- /bin/sh\r", PRODUCT.name())
}

#[gpui_kit::test]
fn a_thread_opened_a_moment_ago_is_in_the_layout_as_a_thread_and_a_restart_begins_it_again_by_its_line(cx: &mut TestAppContext) {
    let root = folder("saved-at-once-new");
    let scene = empty_window(cx);
    let pane = new_tab(cx, &scene, &root, &line(None));
    // The layout that the window writes in its first moment, before the program has told anything.
    let (saved, layout) = with(cx, scene.1, &scene.2, move |ws, _, cx| (ws.saved_agent_for(pane, cx), ws.state(cx)));
    let _ = std::fs::remove_dir_all(&root);
    let saved = saved.expect("a Thread that was opened a moment ago is saved, though its program has not said a word");
    assert!(saved.chat && !saved.spoken && saved.session.is_none(), "a Thread nobody spoke in, with no session yet: {saved:?}");
    assert!(saved.command.as_deref().is_some_and(|command| command.contains("acp --name")), "it keeps the line it was started with: {saved:?}");
    let in_layout = layout.tabs[0].agents.get(&pane).expect("the layout that the window writes holds the Thread of the pane");
    assert_eq!((in_layout.chat, in_layout.spoken), (true, false), "{in_layout:?}");
    // The next start begins it again as a Thread of the same agent with the same program: no session was filed, and none is gone.
    let action = carry_on::decide_with_rows(&saved, |_| true, |_, _| false, |_| false);
    let WhatToDo::Blank { command, label } = action else { panic!("{action:?}") };
    assert_eq!(label, PRODUCT.name());
    assert_eq!(command, format!("\"$CURSIO_BIN\" acp --name \"{}\" -- /bin/sh", PRODUCT.name()), "the Thread comes back as a Thread, not as a shell with the line in it");
}

#[gpui_kit::test]
fn a_thread_opened_to_go_back_to_a_session_keeps_it_in_the_layout_before_its_program_says_a_word(cx: &mut TestAppContext) {
    let root = folder("saved-at-once-resume");
    let scene = empty_window(cx);
    let pane = new_tab(cx, &scene, &root, &line(Some("omp-session-1")));
    // What the window tells the pane it resumes, as every way of going back to a session does (`pane_resumes`).
    with(cx, scene.1, &scene.2, move |ws, _, cx| ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.resumes("omp-session-1".to_string())));
    let saved = with(cx, scene.1, &scene.2, move |ws, _, cx| ws.saved_agent_for(pane, cx));
    let _ = std::fs::remove_dir_all(&root);
    let saved = saved.expect("the Thread is saved at once");
    assert_eq!(saved.session.as_deref(), Some("omp-session-1"), "the session that it was opened on is what a restart goes back to: {saved:?}");
    let action = carry_on::decide_with_rows(&saved, |_| true, |_, _| true, |_| false);
    let WhatToDo::Chat { command, session, .. } = action else { panic!("{action:?}") };
    assert_eq!(session, "omp-session-1");
    assert!(command.contains("--resume omp-session-1"), "{command}");
}

#[gpui_kit::test]
fn a_line_that_is_no_thread_leaves_no_record_in_the_layout(cx: &mut TestAppContext) {
    let root = folder("saved-at-once-shell");
    let scene = empty_window(cx);
    let pane = new_tab(cx, &scene, &root, "ls -la\r");
    let layout = with(cx, scene.1, &scene.2, move |ws, _, cx| ws.state(cx));
    let _ = std::fs::remove_dir_all(&root);
    assert!(!layout.tabs[0].agents.contains_key(&pane), "a program in a shell is no Thread: {:?}", layout.tabs[0].agents);
}

/// The Thread of the new tab's pane: its program goes without a word and the shell is back in front, as it is where the folder it was to start in is gone.
fn ended_without_a_word(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) {
    with(cx, scene.1, &scene.2, move |ws, _, cx| {
        ws.panes[&pane].terminal.update(cx, |terminal, cx| {
            terminal.process_is("cursio", cx);
            terminal.process_is("zsh", cx);
        });
        assert!(ws.panes[&pane].terminal.read(cx).ended().is_some(), "the Thread says that it ended");
    });
}

/// A window that restores `state` over the server `kept`, as a window does when it starts.
fn comes_back(cx: &mut TestAppContext, state: State, kept: Session, pane: PaneId) -> Scene {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.builtin_agents = Some(false);
        ws.session = kept;
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        ws.session.unregister(pane);
        ws
    })
}

#[gpui_kit::test]
fn a_thread_whose_program_went_without_a_word_stays_in_the_layout_as_the_thread_it_was(cx: &mut TestAppContext) {
    let root = folder("saved-ended-unheard");
    let scene = empty_window(cx);
    let pane = new_tab(cx, &scene, &root, &line(None));
    ended_without_a_word(cx, &scene, pane);
    let (saved, layout) = with(cx, scene.1, &scene.2, move |ws, _, cx| (ws.saved_agent_for(pane, cx), ws.state(cx)));
    let _ = std::fs::remove_dir_all(&root);
    let saved = saved.expect("a Thread whose program went without a word is kept by the line that began it, and not let go with its program");
    assert!(saved.chat && !saved.spoken && saved.session.is_none(), "a Thread nobody spoke in, with no session: {saved:?}");
    assert!(saved.command.as_deref().is_some_and(|command| command.contains("acp --name")), "{saved:?}");
    assert!(layout.tabs[0].agents.contains_key(&pane), "and the layout that the window writes says so: {:?}", layout.tabs[0].agents);
}

#[gpui_kit::test]
fn a_thread_that_went_without_a_word_while_the_window_was_away_comes_back_as_that_thread_and_names_the_folder_that_is_gone(cx: &mut TestAppContext) {
    let root = folder("saved-ended-attach");
    let scene = empty_window(cx);
    let pane = new_tab(cx, &scene, &root, &line(None));
    ended_without_a_word(cx, &scene, pane);
    let state = with(cx, scene.1, &scene.2, |ws, _, cx| ws.state(cx));
    let server = state.server_id;
    // The window is closed here: the one that comes back is a window of its own and takes the window lock of its own.
    drop(scene);
    // The folder is gone, and the server keeps the pane: its shell is in front, and the screen is the program's last lines.
    let _ = std::fs::remove_dir_all(&root);
    let running = vec![PaneInfo { pid: 101, cwd: Some(root.to_string_lossy().into_owned()), ..pane_info_for_test(pane) }];
    let back = comes_back(cx, state, Session::from_panes_for_test(server, running), pane);
    let (shown, ended, gone) = with(cx, back.1, &back.2, move |ws, _, cx| {
        let terminal = ws.panes[&pane].terminal.read(cx);
        (ws.panes[&pane].shows_chat(), terminal.ended(), crate::chat_states::asked_folder_gone(terminal.asked_in.as_deref(), terminal.program_spoke()))
    });
    assert!(ended.is_some(), "the pane is the Thread that ended, and not the screen of a program that is gone");
    assert!(shown, "and the Thread is what the pane shows");
    assert_eq!(gone.as_deref(), Some(root.as_path()), "its band can say which folder is gone");
}

#[gpui_kit::test]
fn a_thread_whose_program_is_still_in_front_when_the_window_comes_back_tells_its_own_conversation(cx: &mut TestAppContext) {
    let root = folder("saved-still-running");
    let scene = empty_window(cx);
    let pane = new_tab(cx, &scene, &root, &line(None));
    let state = with(cx, scene.1, &scene.2, |ws, _, cx| ws.state(cx));
    let server = state.server_id;
    drop(scene);
    // The program is in front: nothing of it has been heard in this window yet, and it is not ended for that.
    let running = vec![PaneInfo { pid: 101, process: "cursio".into(), cwd: Some(root.to_string_lossy().into_owned()), ..pane_info_for_test(pane) }];
    let back = comes_back(cx, state, Session::from_panes_for_test(server, running), pane);
    let (has_thread, ended) = with(cx, back.1, &back.2, move |ws, _, cx| {
        let terminal = ws.panes[&pane].terminal.read(cx);
        (terminal.chat().is_some(), terminal.ended())
    });
    let _ = std::fs::remove_dir_all(&root);
    assert!(!has_thread && ended.is_none(), "a program that is running is waited for, and not told to be over: a Thread {has_thread}, ended {ended:?}");
}

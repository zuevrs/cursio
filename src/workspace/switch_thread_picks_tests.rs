//! A Thread that is saved in the middle of the switch from the agent's own screen comes back with the picks that were still to be asked of it.
//!
//! A screen that goes to its Thread hands over the options that the Thread had picked (`Terminal::carries_picks`), and the Thread that takes its place is asked for them once its agent is
//! up (`fork_carry::carry_options_into`). The layout named those picks for a screen only: a window that was closed while the Thread was still opening took them away, and the Thread
//! that came back (a restart that makes the pane again, or a window that attaches to the program that the server kept running) held none and asked none, so it stood at the agent's
//! own defaults and the person's model and level were gone. The layout names them for a Thread too, for as long as its agent is not up and the window is still waiting for it
//! (`carry_on::thread_picks`), and a window that restores it holds them again and asks. Windows are stand-ins and nothing is spawned.

use super::carry_on::ASKED_FOR;
use super::door_tests::quiet_workspace;
use super::fork_carry::asked_in_test;
use super::popover_kit::window;
use super::switch_picks_tests::{asked_for, comes_up, option, pair};
use super::switch_quit_tests::{restored, saved_agent_of};
use super::switch_unwritten_tests::{Scene, command_of, folder, homes_in, let_card_in, scene as thread_scene, screen_is_up, session_of, stand_in_wrote, with};
use super::*;
use crate::chat::{Event, Setting};
use crate::sessions::Product;
use crate::testkit::wire::pane_info_for_test;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const LEVELS: [&str; 6] = ["default", "low", "medium", "high", "xhigh", "max"];
const MODELS: [&str; 2] = ["sonnet", "opus"];

/// What the person picked in the Thread: the second model, at the level `xhigh`.
fn picked() -> Vec<Setting> {
    vec![option("model", "model", "opus", &MODELS), option("effort", "thought_level", "xhigh", &LEVELS)]
}

/// What the agent of a Thread that begins says it is at: its own defaults.
fn defaults() -> Vec<Setting> {
    vec![option("model", "model", "sonnet", &MODELS), option("effort", "thought_level", "default", &LEVELS)]
}

/// The picks as the layout names them, by option and value.
fn the_picks() -> Vec<(String, String)> {
    vec![("model".to_string(), "opus".to_string()), ("effort".to_string(), "xhigh".to_string())]
}

/// A Thread of Claude Code in `root` that picked the second model at `xhigh`, went to its screen and is asked back: the window stands in the middle of that switch, the screen's card is
/// gone and the agent of the Thread is not up. The window, and the pane that is the Thread to be.
fn in_the_middle(cx: &mut TestAppContext, root: &Path, session: &str) -> (Scene, PaneId) {
    let (guard, handle, workspace) = thread_scene(cx, 120, Product::Claude, session, root);
    with(cx, handle, &workspace, |ws, _, cx| ws.panes[&120].terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items: picked() }], cx)));
    // Show Terminal: the screen comes up and its card goes.
    let screen = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(120, None, false, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(screen, 120, "the press switched");
    with(cx, handle, &workspace, |ws, _, cx| {
        screen_is_up(ws, screen, "claude", root, cx);
        let_card_in(ws, screen, Duration::from_millis(400));
        ws.watch_switch(screen, cx);
        ws.panes.get_mut(&screen).expect("the pane").switching = None;
    });
    // Show Thread: the Thread takes the screen's place, and what the person picked is to be asked of it once its agent is up.
    let thread = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(screen, None, false, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(thread, screen, "the press switched");
    ((guard, handle, workspace), thread)
}

/// The layout of the window, as it is written to `state.json`.
fn layout_of(workspace: &Entity<Workspace>, cx: &mut TestAppContext) -> serde_json::Value {
    cx.update(|cx| serde_json::to_value(workspace.read(cx).state(cx)).expect("the layout is written as json"))
}

/// The options that a saved agent holds, by id and value.
fn picks_in(saved: &serde_json::Value) -> Vec<(String, String)> {
    let word = |pick: &serde_json::Value, key: &str| pick[key].as_str().unwrap_or_default().to_string();
    saved["picks"].as_array().map(|picks| picks.iter().map(|pick| (word(pick, "id"), word(pick, "current"))).collect()).unwrap_or_default()
}

/// What the agent of a Thread says when it is up, at its own defaults.
fn up(root: &Path, session: &str) -> [Event; 3] {
    [Event::Reset, Event::Settings { items: defaults() }, Event::Hello { who: "Claude Code".into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some(session.to_string()) }]
}

/// The picks that the pane `pane` holds for its other form, with the agent they were made in, by option and value.
fn held_by(workspace: &Entity<Workspace>, pane: PaneId, cx: &mut TestAppContext) -> Option<(String, Vec<(String, String)>)> {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.read(cx);
        terminal.picks().map(|(agent, settings)| (agent.to_string(), settings.iter().map(|setting| (setting.id.clone(), setting.current.clone())).collect()))
    })
}

/// The pane `pane` was made `by` ago, as far as the window knows.
fn made_ago(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, by: Duration) {
    with(cx, handle, workspace, |ws, _, _| ws.panes.get_mut(&pane).expect("the pane").started = Instant::now().checked_sub(by).expect("the clock is older than that"));
}

#[gpui_kit::test]
fn a_thread_is_saved_with_the_picks_it_is_to_be_asked_for_until_its_agent_is_up_and_with_none_after(cx: &mut TestAppContext) {
    let dir = folder("thread-picks-saved");
    let (root, session) = (dir.join("project"), session_of(Product::Claude));
    stand_in_wrote(&homes_in(&dir), &root, Product::Claude, &session, 1);
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let ((_guard, handle, workspace), thread) = in_the_middle(cx, &root, &session);
    // The agent is not up yet: the layout names a Thread, and what is still to be asked of it.
    let saved = saved_agent_of(&workspace, thread, cx);
    assert_eq!(saved["chat"], true, "it is the Thread that is saved: {saved}");
    assert_eq!(picks_in(&saved), the_picks(), "a Thread that is opening is saved with the picks that it is to be asked for: {saved}");
    // Just inside the time that the window waits for the agent they are still saved.
    made_ago(cx, handle, &workspace, thread, ASKED_FOR - Duration::from_secs(5));
    assert_eq!(picks_in(&saved_agent_of(&workspace, thread, cx)), the_picks(), "a Thread whose agent is slow to come up still has them");
    // Past it the window has stopped waiting, and a Thread that is not up so long after it was made (woken from sleep, an agent that went away and came back) holds picks that are
    // no more than a choice that the person may have changed in it since: a restart must not put the old words over that.
    made_ago(cx, handle, &workspace, thread, ASKED_FOR + Duration::from_secs(5));
    let saved = saved_agent_of(&workspace, thread, cx);
    assert_eq!(saved["chat"], true, "it is still the Thread that is saved: {saved}");
    assert!(picks_in(&saved).is_empty(), "a Thread that the window has stopped waiting for is saved with none: {saved}");
    // The agent is up and says its own defaults: the window asks for the person's picks. From then on the Thread has its own options, and a choice made in it since is newer than what a
    // switch carried, so the layout names none, however soon the window is closed.
    made_ago(cx, handle, &workspace, thread, Duration::from_secs(1));
    comes_up(cx, &workspace, handle, thread, &up(&root, &session));
    let saved = saved_agent_of(&workspace, thread, cx);
    assert_eq!(saved["chat"], true, "it is still the Thread that is saved: {saved}");
    assert!(picks_in(&saved).is_empty(), "a Thread that is up is saved with none: {saved}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_thread_saved_in_the_middle_of_the_switch_holds_its_picks_and_is_asked_for_them_when_a_new_server_restores_it(cx: &mut TestAppContext) {
    let dir = folder("thread-picks-new-server");
    let (root, session) = (dir.join("project"), session_of(Product::Claude));
    stand_in_wrote(&homes_in(&dir), &root, Product::Claude, &session, 1);
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let ((guard, _handle, workspace), _thread) = in_the_middle(cx, &root, &session);
    // The window is closed here and the machine is started again: another server has none of the panes, and the layout makes them again.
    let mut layout = layout_of(&workspace, cx);
    layout["server_id"] = serde_json::json!(4_000_000_041_u64);
    let state: State = serde_json::from_value(layout).expect("a layout this build reads");
    // The window that is restored is a window of its own and takes the window lock of its own: the first window's is given back before, or the test waits on itself for ever.
    drop(guard);
    let (_guard2, handle2, back) = restored(cx, state);
    let pane = cx.update(|cx| back.read(cx).tabs[0].focused);
    let line = cx.update(|cx| command_of(back.read(cx), pane, cx));
    assert!(line.contains("--resume claude-session-1"), "the Thread begins again at its session: {line}");
    assert_eq!(held_by(&back, pane, cx), Some(("claude".to_string(), the_picks())), "the Thread that came back holds what it was being asked for");
    // Its agent comes up at its own defaults: it is asked for the person's picks, the model first.
    asked_in_test();
    comes_up(cx, &back, handle2, pane, &up(&root, &session));
    assert_eq!(asked_for(pane, "new server"), [pair("model", "opus"), pair("effort", "xhigh")], "the Thread that the restart made again is asked for the picks");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_thread_saved_in_the_middle_of_the_switch_holds_its_picks_and_is_asked_for_them_when_a_window_attaches_to_it_on_the_same_server(cx: &mut TestAppContext) {
    let dir = folder("thread-picks-same-server");
    let (root, session) = (dir.join("project"), session_of(Product::Claude));
    stand_in_wrote(&homes_in(&dir), &root, Product::Claude, &session, 1);
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let ((guard, _handle, workspace), thread) = in_the_middle(cx, &root, &session);
    // The window is closed here and opened again over the server that went on running the Thread's program: it lists the pane, and the layout is that server's.
    let layout = layout_of(&workspace, cx);
    let server = layout["server_id"].as_u64().expect("the layout says its server");
    let state: State = serde_json::from_value(layout).expect("a layout this build reads");
    drop(guard);
    let running = vec![PaneInfo { pid: 101, cwd: Some(root.to_string_lossy().into_owned()), ..pane_info_for_test(thread) }];
    let kept = Session::from_panes_for_test(server, running);
    let (_guard2, handle2, back) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.session = kept;
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        ws.session.unregister(thread);
        ws
    });
    let pane = cx.update(|cx| back.read(cx).tabs[0].focused);
    assert_eq!(pane, thread, "the window attached to the pane that the server runs");
    assert_eq!(held_by(&back, pane, cx), Some(("claude".to_string(), the_picks())), "the Thread that the window attached to holds what it was being asked for");
    // The program tells the window its state again, at the agent's own defaults (nothing came of the asking of the window that was closed): the picks are asked for.
    asked_in_test();
    comes_up(cx, &back, handle2, pane, &up(&root, &session));
    assert_eq!(asked_for(pane, "same server"), [pair("model", "opus"), pair("effort", "xhigh")], "the Thread that the window attached to is asked for the picks");
    let _ = std::fs::remove_dir_all(&dir);
}

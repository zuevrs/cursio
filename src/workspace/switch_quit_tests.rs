//! A window that is closed, or a server that is started again, while a pane is on the agent's own screen or in the middle of a switch (`build221`, question 5).
//!
//! The layout (`state.json`) names a pane's agent, its session, the line that started it and whether it is a Thread (`SavedAgent`): a window that comes back puts the same form in
//! the same pane (`a_pane_that_is_switching_is_saved_with_its_agent` pins the form). What the layout did NOT name is what makes the next switch right: when the screen's program
//! began (a screen reattached to by a new window began again, as far as the window knew, and everything the person picked on it before the close was older than that and was never
//! read) and the picks that the pane held for its other form (`Terminal::carries_picks`: memory only, so a Thread that went to its screen and back across a close came back with
//! the agent's defaults). Both go with the saved agent now. The words of a Thread kept under the pane that a restart made again are moved to the number the pane has now when the layout is restored
//! (`ChatView::carry_drafts_of_a_restart`), and are found by the Thread that the screen goes to. Windows are stand-ins (`quiet_workspace`), the homes are the test's own, and nothing is spawned.

use super::door_tests::quiet_workspace;
use super::first_thread_tests::first_terminal;
use super::popover_kit::window;
use super::switch_back_tests::scene as claude_screen;
use super::switch_picks_tests::option;
use super::switch_unwritten_tests::{folder, homes_in, let_card_in, scene as thread_scene, screen_is_up, session_of, stand_in_wrote, with};
use super::*;
use crate::chat::{Event, Setting};
use crate::sessions::Product;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::{SystemTime, UNIX_EPOCH};

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window that restores `state` as a window that a new server's layout is restored into does (`Workspace::restore`).
pub(super) fn restored(cx: &mut TestAppContext, state: State) -> Scene {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.builtin_agents = Some(false);
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        ws
    })
}

/// The layout that a window saved with one agent's screen in it, as another server's: `extra` is what else the agent's record says.
fn saved_screen(session: &str, extra: serde_json::Value) -> State {
    let mut agent = serde_json::json!({ "product": "claude", "agent": "Claude Code", "command": format!("claude --resume {session}"), "session": session, "chat": false, "seen_at": 5 });
    if let (Some(into), Some(more)) = (agent.as_object_mut(), extra.as_object()) {
        into.extend(more.clone());
    }
    let text = serde_json::json!({
        "server_id": 4_000_000_022_u64,
        "active": 0,
        "tabs": [{ "root": { "leaf": { "pane": 1, "cwd": null } }, "focused": 1, "name": "work", "agents": { "1": agent } }]
    })
    .to_string();
    serde_json::from_str(&text).expect("a layout this build reads")
}

/// What the layout says of the agent of pane `pane`, as it is written to `state.json`.
pub(super) fn saved_agent_of(workspace: &Entity<Workspace>, pane: PaneId, cx: &mut TestAppContext) -> serde_json::Value {
    let state = cx.update(|cx| serde_json::to_value(workspace.read(cx).state(cx)).expect("the layout is written as json"));
    state["tabs"][0]["agents"][pane.to_string()].clone()
}

/// What the Thread of Claude Code picked: the second model, at the level `xhigh`.
fn picked() -> Vec<Setting> {
    vec![option("model", "model", "opus", &["sonnet", "opus"]), option("effort", "thought_level", "xhigh", &["default", "low", "medium", "high", "xhigh", "max"])]
}

#[gpui_kit::test]
fn a_screen_is_saved_with_the_time_its_program_began(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = claude_screen(cx, 100, Form::Terminal, "saved-screen", false);
    with(cx, handle, &workspace, |ws, _, cx| screen_is_up(ws, 100, "claude", Path::new("/tmp/project"), cx));
    let saved = saved_agent_of(&workspace, 100, cx);
    assert!(saved.is_object(), "the screen of an agent is saved with the tab: {saved}");
    let began = saved["began_at"].as_u64().unwrap_or_else(|| panic!("the layout says when the screen's program began: {saved}"));
    assert!(now_secs().abs_diff(began) < 30, "it began a moment ago, in seconds since the epoch: {began}");
}

#[gpui_kit::test]
fn a_screen_that_began_before_the_window_was_closed_began_then_when_it_is_restored(cx: &mut TestAppContext) {
    let dir = folder("quit-began");
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let began = now_secs() - 3600;
    let (_guard, _handle, workspace) = restored(cx, saved_screen("quit-began-1", serde_json::json!({ "began_at": began })));
    let terminal = first_terminal(&workspace, cx);
    let at = cx.update(|cx| terminal.read(cx).program_began().duration_since(UNIX_EPOCH).unwrap().as_secs());
    assert!(at.abs_diff(began) < crate::testkit::slack_for(std::time::Duration::from_secs(10)).as_secs(), "what the person picked on that screen in the hour before the close is after the start the window now reads: {at} for {began}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_layout_that_says_nothing_of_when_the_screen_began_restores_as_it_did(cx: &mut TestAppContext) {
    let dir = folder("quit-began-none");
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (_guard, _handle, workspace) = restored(cx, saved_screen("quit-began-2", serde_json::json!({})));
    let terminal = first_terminal(&workspace, cx);
    let at = cx.update(|cx| terminal.read(cx).program_began().duration_since(UNIX_EPOCH).unwrap().as_secs());
    assert!(now_secs().abs_diff(at) < crate::testkit::slack_for(std::time::Duration::from_secs(30)).as_secs(), "a file of an older build has no time: the screen began when the window found it ({at})");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn the_picks_a_screen_holds_for_its_thread_are_saved_with_it_and_held_again_when_the_layout_is_restored(cx: &mut TestAppContext) {
    let dir = folder("quit-picks");
    let (root, session) = (dir.join("project"), session_of(Product::Claude));
    stand_in_wrote(&homes_in(&dir), &root, Product::Claude, &session, 1);
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (guard, handle, workspace) = thread_scene(cx, 120, Product::Claude, &session, &root);
    with(cx, handle, &workspace, |ws, _, cx| ws.panes[&120].terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items: picked() }], cx)));
    // Show Terminal: the line that starts the screen carries the picks, and a layout saved NOW (the card is up, the screen is not) names that line.
    let opening = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(120, None, false, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(opening, 120);
    let half = saved_agent_of(&workspace, opening, cx);
    assert!(half["command"].as_str().is_some_and(|line| line.contains("--model opus --effort xhigh")), "the line that starts the screen has the picks, and so has the saved one: {half}");
    // The screen comes up and the card goes: what is saved is the screen, with the picks that it holds for the Thread.
    with(cx, handle, &workspace, |ws, _, cx| {
        screen_is_up(ws, opening, "claude", &root, cx);
        let_card_in(ws, opening, Duration::from_millis(400));
        ws.watch_switch(opening, cx);
        ws.panes.get_mut(&opening).expect("the pane").switching = None;
    });
    let saved = saved_agent_of(&workspace, opening, cx);
    let picks = saved["picks"].as_array().unwrap_or_else(|| panic!("the layout names the picks that the screen holds: {saved}")).clone();
    let wants = |id: &str, current: &str| picks.iter().any(|pick| pick["id"] == id && pick["current"] == current);
    assert!(wants("model", "opus") && wants("effort", "xhigh"), "{picks:?}");
    // A window that restores that layout holds them again, for the agent they were picked in.
    let mut state = cx.update(|cx| serde_json::to_value(workspace.read(cx).state(cx)).expect("the layout is written as json"));
    state["server_id"] = serde_json::json!(4_000_000_023_u64);
    let state: State = serde_json::from_value(state).expect("a layout this build reads");
    // The window that is restored is a window of its own and takes the window lock of its own: the first window's is given back before, or the test waits on itself for ever.
    drop(guard);
    let (_guard2, _handle2, restored_window) = restored(cx, state);
    let terminal = first_terminal(&restored_window, cx);
    cx.update(|cx| {
        let held = terminal.read(cx).picks().map(|(agent, settings)| (agent.to_string(), settings.iter().map(|setting| (setting.id.clone(), setting.current.clone())).collect::<Vec<_>>()));
        assert_eq!(
            held,
            Some(("claude".to_string(), vec![("model".to_string(), "opus".to_string()), ("effort".to_string(), "xhigh".to_string())])),
            "the screen that came back holds what its Thread had picked"
        );
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn the_words_kept_for_the_pane_that_a_restart_made_again_are_in_the_field_of_the_thread_its_screen_goes_to(cx: &mut TestAppContext) {
    use crate::scrollsave::{self, ChatDraft};
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("quit-draft");
    // The Thread that went to its screen left its words under the key of the pane that the screen took (pane 77 of the layout); a restart made that pane again (pane 130 now)
    // and it knows which it was made from.
    let (_guard, handle, workspace) = claude_screen(cx, 130, Form::Terminal, "revived-screen", false);
    // A current draft carries its agent and folder.
    let key = crate::chat_ui::draft_owner::test_key(drafts.path(), "chat-pane::77", "claude", "/tmp/project");
    scrollsave::write_chat_draft_in(drafts.path(), &[key], &ChatDraft { text: "look at this before you begin".into(), ..Default::default() }).unwrap();
    // Mended to the new fact (`build258`): the window moves the words from the key of pane 77 to the key of pane 130 when it restores the layout (`carry_drafts_of_a_restart`),
    // so the switch finds them under the pane's own key and `replace_for_switch` no longer looks under the number the pane was made from.
    ChatView::carry_drafts_of_a_restart("", &[(77, 130)]);
    let thread = with(cx, handle, &workspace, |ws, window, cx| {
        ws.panes[&130].terminal.update(cx, |terminal, _| terminal.revive = Some(77));
        ws.switch_form_with(130, None, false, window, cx);
        let thread = ws.tabs[0].focused;
        ws.panes[&thread].terminal.update(cx, |terminal, cx| {
            let told = [Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/tmp/project".into(), ready: true, session: Some("revived-screen".into()) }];
            terminal.hears(&told, cx);
        });
        thread
    });
    assert_ne!(thread, 130, "the press switched");
    cx.run_until_parked();
    let words = cx.update(|cx| {
        let chat = workspace.read(cx).panes[&thread].chat.clone().expect("the pane shows a Thread");
        chat.read(cx).draft(cx)
    });
    assert_eq!(words, "look at this before you begin", "the words that were kept for the pane it was made again from are in the field");
}

#[gpui_kit::test]
fn a_screen_that_wears_the_name_of_its_thread_is_saved_with_it_and_one_that_wears_none_writes_none(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = claude_screen(cx, 101, Form::Terminal, "saved-name", false);
    with(cx, handle, &workspace, |ws, _, cx| screen_is_up(ws, 101, "claude", Path::new("/tmp/project"), cx));
    let none = saved_agent_of(&workspace, 101, cx);
    assert!(none.is_object() && none.get("worn").is_none(), "a pane that never took the place of the other form of its session wears no name, and the layout says none: {none}");
    with(cx, handle, &workspace, |ws, _, cx| ws.panes[&101].terminal.update(cx, |terminal, _| terminal.wears("Arithmetic".to_string())));
    let saved = saved_agent_of(&workspace, 101, cx);
    assert_eq!(saved["worn"], "Arithmetic", "the layout keeps the name that the screen wears, as the Thread of the session was called by it: {saved}");
}

#[gpui_kit::test]
fn a_screen_that_wore_the_name_of_its_thread_is_still_called_by_it_when_the_layout_is_restored(cx: &mut TestAppContext) {
    let dir = folder("quit-worn");
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (_guard, _handle, workspace) = restored(cx, saved_screen("quit-worn-1", serde_json::json!({ "worn": "Arithmetic" })));
    let terminal = first_terminal(&workspace, cx);
    // The program says what Claude Code says of every session (`tabs::is_default_title`), as the new screen of a restart does until it has a word of its own.
    let path = "/tmp/project".to_string();
    let called = |titles: &[&str], cx: &mut TestAppContext| -> Vec<String> {
        cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.info_is("claude", Some(&path), None, cx)));
        titles
            .iter()
            .map(|title| {
                cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.title_is(title, cx)));
                cx.update(|cx| terminal.read(cx).heading())
            })
            .collect()
    };
    assert_eq!(called(&["✳ Claude Code", "◐ Claude Code"], cx), vec!["Arithmetic"; 2], "the name the person last saw stays through the restart: the mark and the spinner are not a name");
    assert_eq!(called(&["✳ Fix the build"], cx), vec!["✳ Fix the build"], "a title that is a name takes its place");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_layout_that_names_no_worn_name_restores_a_screen_that_is_called_by_its_program(cx: &mut TestAppContext) {
    let dir = folder("quit-worn-none");
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (_guard, _handle, workspace) = restored(cx, saved_screen("quit-worn-2", serde_json::json!({})));
    let terminal = first_terminal(&workspace, cx);
    let path = "/tmp/project".to_string();
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.info_is("claude", Some(&path), None, cx)));
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.title_is("✳ Claude Code", cx)));
    let called = cx.update(|cx| terminal.read(cx).heading());
    assert_eq!(called, "✳ Claude Code", "a layout of an older build wears no name: the screen says what its program says, as it did");
    let _ = std::fs::remove_dir_all(&dir);
}

//! The limit that is known before the first message (`b2853`, his A1011b; the strip is `chat_ui/limit_ahead.rs`). A NEW Thread of an agent whose plan is full has ONE quiet line over
//! its field, in the words of the failure line (`Plan limit reached. Try again in 2h 10m`), with the button of the agent that is ready (`Continue with Codex`); a press goes on in the
//! same pane, as the failure line's does. Nothing starts by itself. Where no agent is ready there is no line, and where the agent is not one that tells its plan (`limits::tells_plan_usage`:
//! Claude Code and Codex) there is nothing either.
//!
//! The scene is `limit_continue_window_tests`': the test's own catalogue (`sh` is here, the other name is not), a store of accounts that holds none, and the plan that an agent told, which is
//! what the test says it told (`limits::told_in_test`). The Thread is told what a session would tell it; no agent runs.

use super::door_tests::{quiet_workspace, tab_of};
use super::limit_continue_window_tests::{NOT_HERE, PANE, Scene, THREE, continue_with, controls, no_accounts, own, settle, thread_now};
use super::popover_kit::{click, window};
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::chat::{Event, Item};
use crate::limits::{Pace, Part, Said};
use gpui_kit::TestAppContext;

/// What an agent told of its plan: the five hours this much used with this long to go, and a week with room.
fn told(five: u32, resets_in: &str) -> Said {
    let part = |percent: u32, resets_in: &str| Part { percent, fill: percent as f32 / 100.0, pace: Pace::On, resets_in: resets_in.into(), at: "17:00".into() };
    Said { five: Some(part(five, resets_in)), week: Some(part(20, "3d 4h")), month: None, resets: Some("17:00".into()), old: None }
}

/// A window with one tab whose pane is a NEW Thread of `who` (it has said hello and nothing else) in the project folder of a made home, with `agents` as the whole catalogue. `far` makes
/// the window the window of a Computer.
fn new_thread(cx: &mut TestAppContext, name: &str, who: &str, agents: &[(&str, &str)], far: bool) -> Scene {
    let home = TestHome::new(name);
    let project = home.project();
    let entries: Vec<crate::config::AcpAgentConfig> = agents.iter().map(|(agent, command)| own(agent, command)).collect();
    let folder = project.clone();
    let (guard, handle, ws) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        if far {
            ws.machine = Some("devbox".to_string());
        }
        ws.config.builtin_agents = Some(false);
        ws.config.own_acp = entries;
        ws.projects.recents = projects::Recents::new(&[]);
        ws.projects.agents = Default::default();
        tab_of(&mut ws, &[PANE], "thread", window, cx);
        ws.active = 0;
        ws.panes[&PANE].terminal.update(cx, |terminal, _| terminal.cwd = Some(folder));
        ws
    });
    let hello = Event::Hello { who: who.into(), cwd: project.to_string_lossy().into_owned(), ready: true, session: Some(format!("{name}-thread")) };
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&PANE].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Reset, hello], cx));
    });
    settle(cx, handle);
    assert!(cx.update(|cx| ws.read(cx).panes[&PANE].shows_chat()), "the pane shows a Thread");
    Scene { _guard: guard, handle, ws, _home: home }
}

/// What the strip over the field says now, as `words | button`, where it is there.
fn ahead(cx: &mut TestAppContext, scene: &Scene) -> Option<String> {
    cx.update(|cx| {
        let ws = scene.ws.read(cx);
        let pane = &ws.panes[&ws.tabs[0].focused];
        pane.chat.as_ref().and_then(|chat| chat.read(cx).limit_ahead_describe(cx))
    })
}

/// How many strips of this line the window draws.
fn strips(seen: &str) -> usize {
    seen.matches("chat-limit-ahead:").count()
}

#[gpui_kit::test]
fn a_new_thread_of_an_agent_whose_plan_is_full_tells_it_in_one_line_with_the_agent_that_is_ready_and_a_press_goes_on_in_the_same_pane(cx: &mut TestAppContext) {
    let _store = no_accounts("limit-ahead-line");
    let _told = crate::testkit::limits::told_in_test("Claude Code", told(100, "2h 10m"));
    let scene = new_thread(cx, "limit-ahead-line", "Claude Code", &THREE, false);
    let seen = controls(cx, &scene);
    assert_eq!(strips(&seen), 1, "one line over the field, before a word was written:\n{seen}");
    assert!(seen.contains("chat-limit-ahead-continue:"), "with the button of the agent that is ready:\n{seen}");
    assert!(!seen.contains("chat-retry:") && !seen.contains("chat-limit-continue:"), "no failure line stands there: nothing failed yet:\n{seen}");
    let words = format!("Plan limit reached. Try again in 2h 10m | {}", continue_with("Codex"));
    assert_eq!(ahead(cx, &scene).as_deref(), Some(words.as_str()), "the words of the failure line and its button, and no other set");

    // Nothing started by itself: the Thread is still Claude Code's, in its pane, with nothing said in it.
    let (pane, rows) = thread_now(cx, &scene);
    let who = cx.update(|cx| scene.ws.read(cx).panes[&pane].terminal.read(cx).chat().map(|log| log.who.clone()));
    assert_eq!((pane, who.as_deref()), (PANE, Some("Claude Code")), "the line told and the button waits");
    assert!(rows.iter().all(|item| !matches!(item, Item::User { .. })), "{rows:?}");

    click(cx, scene.handle, "chat-limit-ahead", "chat-limit-ahead-continue");
    settle(cx, scene.handle);
    settle(cx, scene.handle);
    let (after, rows) = thread_now(cx, &scene);
    let (panes, who) = cx.update(|cx| {
        let ws = scene.ws.read(cx);
        (ws.panes.len(), ws.panes[&after].terminal.read(cx).chat().map(|log| log.who.clone()))
    });
    assert_eq!(panes, 1, "the Thread goes on in its own pane: no tab and no pane is added");
    assert_eq!(who.as_deref(), Some("Codex"), "the Thread is Codex's now");
    assert!(rows.iter().all(|item| !matches!(item, Item::User { .. })), "nothing was said, so nothing is carried over: {rows:?}");
    assert_eq!(strips(&controls(cx, &scene)), 0, "and Codex has room: no line");
}

#[gpui_kit::test]
fn no_line_where_no_agent_is_ready_where_the_plan_has_room_or_where_nothing_was_told(cx: &mut TestAppContext) {
    let _store = no_accounts("limit-ahead-none");
    {
        let _told = crate::testkit::limits::told_in_test("Claude Code", told(100, "2h 10m"));
        let alone = [("Claude Code", crate::testkit::PROGRAM_HERE), ("Gemini CLI", NOT_HERE)];
        let scene = new_thread(cx, "limit-ahead-alone", "Claude Code", &alone, false);
        assert_eq!(ahead(cx, &scene), None, "no other agent is ready: the line would say the way is shut and give no other");
        assert_eq!(strips(&controls(cx, &scene)), 0);
    }
    {
        let _told = crate::testkit::limits::told_in_test("Claude Code", told(40, "2h 10m"));
        let scene = new_thread(cx, "limit-ahead-room", "Claude Code", &THREE, false);
        assert_eq!(ahead(cx, &scene), None, "the plan has room");
        assert_eq!(strips(&controls(cx, &scene)), 0);
    }
    {
        let scene = new_thread(cx, "limit-ahead-silent", "Claude Code", &THREE, false);
        assert_eq!(ahead(cx, &scene), None, "the agent told nothing of its plan");
        assert_eq!(strips(&controls(cx, &scene)), 0);
    }
}

#[gpui_kit::test]
fn no_line_for_an_agent_that_does_not_tell_its_plan_for_a_computer_or_after_the_first_message(cx: &mut TestAppContext) {
    let _store = no_accounts("limit-ahead-others");
    {
        // An agent that limits.rs does not know is nothing, whatever a test says it told.
        let _told = crate::testkit::limits::told_in_test("Gemini CLI", told(100, "2h 10m"));
        let scene = new_thread(cx, "limit-ahead-gemini", "Gemini CLI", &[("Gemini CLI", crate::testkit::PROGRAM_HERE), ("Codex", crate::testkit::PROGRAM_HERE)], false);
        assert_eq!(ahead(cx, &scene), None, "Gemini CLI does not tell its plan");
        assert_eq!(strips(&controls(cx, &scene)), 0);
    }
    let _told = crate::testkit::limits::told_in_test("Claude Code", told(100, "2h 10m"));
    {
        let scene = new_thread(cx, "limit-ahead-far", "Claude Code", &THREE, true);
        assert_eq!(ahead(cx, &scene), None, "the limits that are read here are not those of the agent on a Computer");
        assert_eq!(strips(&controls(cx, &scene)), 0);
    }
    let scene = new_thread(cx, "limit-ahead-said", "Claude Code", &THREE, false);
    assert_eq!(strips(&controls(cx, &scene)), 1, "it is there before the first message");
    cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&PANE].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::User { text: "Fix the loader".into(), queued: false, files: Vec::new() }], cx));
    });
    settle(cx, scene.handle);
    assert_eq!(ahead(cx, &scene), None, "it is gone with the first message");
    assert_eq!(strips(&controls(cx, &scene)), 0);
}

//! A file that every copy of an agent shares is not the record of one screen (`build221`, question 1).
//!
//! OpenCode keeps the model that was picked last in ONE `model.json` for the whole machine, and Cursor Agent keeps its picked model and the parameters of it in ONE `cli-config.json`: each
//! screen of the agent writes them the moment a pick is made in its menu. The window read them for the screen that goes to a Thread, so a model that was picked on ANOTHER screen of the
//! same agent after this one began (a second tab, another project, another day's session left open) was asked of this Thread: the person came back to a Thread on a model they never
//! chose there. Where another screen of the agent is in the window, those two files are left out and only the session's own record is read; a lone screen reads them as it did.
//!
//! The agent is a stand-in: its files are made by the test in a home of its own and what the window would have asked of the Thread is read from `fork_carry::asked_in_test`. No agent runs.

use super::door_tests::{quiet_workspace, tab_of};
use super::fork_carry::asked_in_test;
use super::popover_kit::window;
use super::switch_picks_tests::{asked_for, comes_up, option, pair};
use super::switch_unwritten_tests::{folder, screen_is_up, stand_in, with};
use super::*;
use crate::chat::{Event, Setting};
use crate::cursor_store::Bases;
use crate::sessions::Product;
use crate::testkit::sessions::cursor_live::bases_for_test;
use crate::testkit::vendors::session_picks_fixture::{CursorChat, cursor_base, opencode_home, seconds_ago, seconds_on, user};
use gpui_kit::TestAppContext;
use std::time::SystemTime;

/// The pane of the screen that goes to a Thread, and the pane that stands beside it.
const PANE: PaneId = 774;
const BESIDE: PaneId = 775;
/// The session that both forms work in.
const SESSION: &str = "ses_shared1";
const CHAT: &str = "7a1d9b3c-0e5f-4c2a-8d41-5b6c7d8e9f02";
const SONNET: &str = "anthropic/claude-sonnet-4-5";
const GPT: &str = "openai/gpt-5.2";

/// What stands beside the screen in the window.
#[derive(Clone, Copy, Debug)]
enum Beside {
    /// Nothing: the screen is the only pane.
    Nothing,
    /// Another screen of the same agent, in another project.
    Screen,
    /// A shell, which no agent is in.
    Shell,
    /// A Thread of the same agent (its program is the agent's adapter, which does not write the screen's files).
    Thread,
}

/// OpenCode's own options for a session at `mode`, `model` and `effort`.
fn standing(mode: &str, model: &str, effort: &str) -> Vec<Setting> {
    vec![
        option("mode", "mode", mode, &["build", "plan"]),
        option("model", "model", model, &[SONNET, GPT]),
        option("effort", "thought_level", effort, &["default", "high", "max"]),
    ]
}

/// The window: the screen of `product` in `root` that holds `held`, and what `beside` says stands next to it in its own project.
fn scene(cx: &mut TestAppContext, product: Product, beside: Beside, root: &std::path::Path, held: Vec<Setting>) -> super::switch_unwritten_tests::Scene {
    let (root, other) = (root.to_path_buf(), root.parent().unwrap().join("other-project"));
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: product.name().to_string(), command: stand_in(product) });
        let panes: &[PaneId] = if matches!(beside, Beside::Nothing) { &[PANE] } else { &[PANE, BESIDE] };
        tab_of(&mut ws, panes, "work", window, cx);
        ws.active = 0;
        screen_is_up(&ws, PANE, product.key(), &root, cx);
        // The pane began to go back to the session and holds what its last Thread had picked.
        ws.panes[&PANE].terminal.update(cx, |terminal, _| {
            terminal.resumes(if product == Product::Cursor { CHAT.to_string() } else { SESSION.to_string() });
            terminal.carries_picks(product.key(), held);
        });
        match beside {
            Beside::Nothing | Beside::Shell => {}
            Beside::Screen => screen_is_up(&ws, BESIDE, product.key(), &other, cx),
            Beside::Thread => ws.panes[&BESIDE].terminal.update(cx, |terminal, cx| {
                let said = [Event::Reset, Event::Hello { who: product.name().into(), cwd: other.to_string_lossy().into_owned(), ready: true, session: Some("ses_elsewhere".into()) }];
                terminal.hears(&said, cx);
            }),
        }
        ws
    })
}

/// Show Thread on the screen, and what the window asks of the Thread that comes up when its agent says `answers` of the session.
fn thread_comes_back(cx: &mut TestAppContext, scene: &super::switch_unwritten_tests::Scene, product: Product, root: &std::path::Path, session: &str, answers: Vec<Setting>, label: &str) -> Vec<(String, String)> {
    let (_guard, handle, workspace) = scene;
    asked_in_test();
    let thread = with(cx, *handle, workspace, |ws, window, cx| {
        ws.switch_form_with(PANE, None, false, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(thread, PANE, "{label}: the Thread takes the place of the screen");
    let said = [Event::Reset, Event::Settings { items: answers }, Event::Hello { who: product.name().into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some(session.to_string()) }];
    comes_up(cx, workspace, *handle, thread, &said);
    asked_for(thread, label)
}

/// One message of the session, as the database holds it: when it was written, and the agent, the model and the level it carries.
type Message = (&'static str, SystemTime, String);

/// The screen of OpenCode goes to a Thread; `stored` is written into `model.json` after the screen began (what a pick in a menu of ANY screen does). None where there is no `sqlite3`.
fn opencode_trip(cx: &mut TestAppContext, label: &str, beside: Beside, messages: &[Message], stored: Option<&str>) -> Option<Vec<(String, String)>> {
    let dir = folder(&format!("shared-{label}"));
    let root = dir.join("project");
    let _environment = crate::testkit::vendors::forced_effort::pin_environment_in_test(&[]);
    let (home, _pin) = opencode_home(&format!("shared-{label}"), messages, None)?;
    let scene = scene(cx, Product::OpenCode, beside, &root, standing("build", SONNET, "high"));
    if let Some(stored) = stored {
        let file = home.join(".local/state/opencode/model.json");
        std::fs::write(&file, stored).unwrap();
        std::fs::File::options().write(true).open(&file).unwrap().set_modified(seconds_on(60)).unwrap();
    }
    let asked = thread_comes_back(cx, &scene, Product::OpenCode, &root, SESSION, standing("build", SONNET, "default"), label);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&home);
    Some(asked)
}

/// The person's last message of the session, written before the screen began.
fn before() -> Message {
    (SESSION, seconds_ago(7200), user("build", SONNET, Some("high")))
}

const PICKED_ELSEWHERE: &str = r#"{"recent":[{"providerID":"openai","modelID":"gpt-5.2"}],"favorite":[],"variant":{"openai/gpt-5.2":"max"}}"#;

#[gpui_kit::test]
fn a_model_that_another_screen_of_opencode_picked_is_not_asked_of_the_thread_that_comes_back(cx: &mut TestAppContext) {
    // `model.json` moved after this screen began, and the screen has no word of it: another OpenCode (a second tab, another project) picked that model. The Thread keeps what it had.
    let Some(asked) = opencode_trip(cx, "other-screen", Beside::Screen, &[before()], Some(PICKED_ELSEWHERE)) else { return };
    assert_eq!(asked, [pair("effort", "high")], "the model of the other screen is not this Thread's: only the level that the Thread had is asked for");
}

#[gpui_kit::test]
fn what_the_session_itself_says_is_still_read_beside_another_screen_of_opencode(cx: &mut TestAppContext) {
    // A message that this session's own record holds after the screen began is this screen's, whoever else picks a model on the machine.
    let after: Message = (SESSION, seconds_on(120), user("plan", GPT, Some("max")));
    let Some(asked) = opencode_trip(cx, "own-message", Beside::Screen, &[before(), after], Some(PICKED_ELSEWHERE)) else { return };
    assert_eq!(asked, [pair("model", GPT), pair("mode", "plan"), pair("effort", "max")]);
}

#[gpui_kit::test]
fn a_screen_of_opencode_that_is_alone_still_takes_the_model_it_picked(cx: &mut TestAppContext) {
    // Nothing else of the agent is in the window: the stored picks are this screen's, as they always were.
    let Some(asked) = opencode_trip(cx, "alone", Beside::Nothing, &[before()], Some(PICKED_ELSEWHERE)) else { return };
    assert_eq!(asked, [pair("model", GPT), pair("effort", "max")]);
}

#[gpui_kit::test]
fn a_shell_or_a_thread_beside_the_screen_is_no_other_screen_of_the_agent(cx: &mut TestAppContext) {
    // Only the agent's own screen writes the file of its menu: a shell, and the Thread of the same agent (its program is the adapter), are not another screen.
    for (label, beside) in [("shell", Beside::Shell), ("thread", Beside::Thread)] {
        let Some(asked) = opencode_trip(cx, &format!("beside-{label}"), beside, &[before()], Some(PICKED_ELSEWHERE)) else { return };
        assert_eq!(asked, [pair("model", GPT), pair("effort", "max")], "{label}");
    }
}

/// Cursor Agent's options for a chat.
fn cursor_standing(mode: &str, model: &str, effort: &str) -> Vec<Setting> {
    vec![
        option("mode", "mode", mode, &["agent", "plan", "ask"]),
        option("model", "model", model, &["auto", "claude-opus-4-8", "gpt-5.2"]),
        option("thinking", "thought_level", "false", &["true", "false"]),
        option("effort", "thought_level", effort, &["low", "high", "max"]),
    ]
}

const CURSOR_PICKED: &str = r#"{"version":1,"selectedModel":{"modelId":"gpt-5.2","parameters":[{"id":"effort","value":"max"}]},"modelParameters":{"gpt-5.2":[{"id":"effort","value":"max"}]}}"#;

/// The screen of Cursor Agent goes to a Thread; the config of its menu was written after the screen began. None where there is no `sqlite3`.
fn cursor_trip(cx: &mut TestAppContext, label: &str, beside: Beside) -> Option<Vec<(String, String)>> {
    let dir = folder(&format!("shared-cursor-{label}"));
    let root = dir.join("project");
    let facts = format!(r#"{{"agentId":"{CHAT}","latestRootBlobId":"b1","name":"New Agent","mode":"agent","isRunEverything":false,"createdAt":1,"lastUsedModel":"claude-opus-4-8","blobEncryptionKey":"c2VjcmV0"}}"#);
    let chat = CursorChat { facts: &facts, store_at: seconds_ago(3600), turn_at: Some(seconds_ago(3600)) };
    let base = cursor_base(&format!("shared-cursor-{label}"), &root, CHAT, &chat, Some((CURSOR_PICKED, seconds_on(120))))?;
    let _bases = bases_for_test(Bases::one(&base));
    let _environment = crate::testkit::vendors::forced_effort::pin_environment_in_test(&[]);
    let scene = scene(cx, Product::Cursor, beside, &root, cursor_standing("agent", "claude-opus-4-8", "low"));
    let asked = thread_comes_back(cx, &scene, Product::Cursor, &root, CHAT, cursor_standing("agent", "auto", "high"), label);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(base.parent().unwrap());
    Some(asked)
}

#[gpui_kit::test]
fn a_model_that_another_screen_of_cursor_agent_picked_is_not_asked_of_the_thread_that_comes_back(cx: &mut TestAppContext) {
    // `cli-config.json` is the menu's file for every copy of the agent: it moved after this screen began, and the chat's own store says nothing new.
    let Some(asked) = cursor_trip(cx, "other-screen", Beside::Screen) else { return };
    assert_eq!(asked, [pair("model", "claude-opus-4-8"), pair("effort", "low")], "the Thread keeps what it had, and the mode is the agent's own already");
}

#[gpui_kit::test]
fn a_screen_of_cursor_agent_that_is_alone_still_takes_the_model_it_picked(cx: &mut TestAppContext) {
    let Some(asked) = cursor_trip(cx, "alone", Beside::Nothing) else { return };
    assert_eq!(asked, [pair("model", "gpt-5.2"), pair("effort", "max")]);
}

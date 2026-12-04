//! What a person sets on the agent's own screen is what the Thread shows when it comes back.
//!
//! A person set the model and the level in OpenCode's screen, pressed `Show Thread`, and the Thread had everything as it was before. The Thread that
//! takes a screen's place is a new one on the old session, and the window asked it for the picks that the pane's LAST Thread had (`build176`), over what
//! the agent said of the session; a pane that began as a screen held none, so it showed only the agent's answer. The window now reads what the agent's own
//! files say was set after the screen began (`vendors::session_picks`) and lays it over the held picks: what the screen changed is what the Thread is
//! asked for, and what it left alone stays as the Thread had it.
//!
//! The agent is a stand-in: the files of OpenCode are made by the test, in a home of its own, as the agent writes them (its database of messages, its stored
//! picks), and what the window would have asked of the Thread is read from `fork_carry::asked_in_test`. No agent runs.

use super::door_tests::{quiet_workspace, tab_of};
use super::fork_carry::asked_in_test;
use super::popover_kit::window;
use super::switch_picks_tests::{asked_for, comes_up, option, pair};
use super::switch_unwritten_tests::{folder, screen_is_up, stand_in, with};
use super::*;
use crate::chat::{Event, Setting};
use crate::sessions::Product;
use crate::testkit::vendors::session_picks_fixture::{opencode_home, place, seconds_ago, seconds_on, user};
use gpui_kit::TestAppContext;
use std::time::SystemTime;

/// The pane of the screen that goes to a Thread.
const PANE: PaneId = 772;
/// The session that both forms work in.
const SESSION: &str = "ses_found1";
const SONNET: &str = "anthropic/claude-sonnet-4-5";
const GPT: &str = "openai/gpt-5.2";

/// OpenCode's own options for a session at `mode`, `model` and `effort`, as `fixtures::opencode` lists them.
fn standing(mode: &str, model: &str, effort: &str) -> Vec<Setting> {
    vec![
        option("mode", "mode", mode, &["build", "plan"]),
        option("model", "model", model, &[SONNET, GPT]),
        option("effort", "thought_level", effort, &["default", "high", "max"]),
    ]
}

/// What a trip from the screen to the Thread did: what the window asked of the Thread that came back, in order.
type Asked = Vec<(String, String)>;

/// What happened before the Thread came back, as the stand-in OpenCode left it.
struct Screen<'a> {
    /// What the pane's last Thread had picked (the pane holds it, `Terminal::carries_picks`), or nothing for a pane that began as a screen.
    held: Option<Vec<Setting>>,
    /// The messages that the database holds, when each was written and what it carries.
    messages: &'a [(&'a str, SystemTime, String)],
    /// The file of stored picks, written after the screen began (a pick made in the screen's menus), if any.
    stored_after: Option<&'a str>,
}

/// The screen of OpenCode in a window goes to a Thread, whose agent says `answers` of the session when it is up.
fn screen_to_thread(cx: &mut TestAppContext, label: &str, screen: Screen, answers: Vec<Setting>) -> Option<Asked> {
    let dir = folder(&format!("found-{label}"));
    let root = dir.join("project");
    let _environment = crate::testkit::vendors::forced_effort::pin_environment_in_test(&[]);
    let (home, _pin) = opencode_home(&format!("found-{label}"), screen.messages, None)?;
    let (_guard, handle, workspace) = {
        let (root, held) = (root.clone(), screen.held.clone());
        window(cx, move |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            ws.config.agents.push(crate::config::AgentConfig { name: Product::OpenCode.name().to_string(), command: stand_in(Product::OpenCode) });
            tab_of(&mut ws, &[PANE], "work", window, cx);
            ws.active = 0;
            screen_is_up(&ws, PANE, Product::OpenCode.key(), &root, cx);
            // The pane began to go back to the session (from the card, as a window that was closed and a session chosen again leave it), and holds what its last Thread had.
            ws.panes[&PANE].terminal.update(cx, |terminal, _| {
                terminal.resumes(SESSION.to_string());
                if let Some(held) = held {
                    terminal.carries_picks(Product::OpenCode.key(), held);
                }
            });
            ws
        })
    };
    if let Some(stored) = screen.stored_after {
        // After the screen began (and after the seconds in which a screen that starts up writes its own last model back), as a menu of the screen writes it.
        let file = home.join(".local/state/opencode/model.json");
        std::fs::write(&file, stored).unwrap();
        std::fs::File::options().write(true).open(&file).unwrap().set_modified(seconds_on(60)).unwrap();
    }
    // Show Thread on the screen: a new Thread takes its place, and the agent of it says what it says when it is up.
    asked_in_test();
    let thread = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(PANE, None, false, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(thread, PANE, "{label}: the Thread takes the place of the screen");
    let said = [Event::Reset, Event::Settings { items: answers }, Event::Hello { who: Product::OpenCode.name().into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some(SESSION.to_string()) }];
    comes_up(cx, &workspace, handle, thread, &said);
    let asked = asked_for(thread, label);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&home);
    Some(asked)
}

/// The Thread's own last message (before the screen began) and the screen's (after it).
fn messages(before: (&str, &str, &str), after: Option<(&str, &str, &str)>) -> Vec<(&'static str, SystemTime, String)> {
    let mut all = vec![(SESSION, seconds_ago(7200), user(before.0, before.1, Some(before.2)))];
    if let Some((agent, model, variant)) = after {
        all.push((SESSION, seconds_on(120), user(agent, model, Some(variant))));
    }
    all
}

#[gpui_kit::test]
fn what_the_person_set_on_the_screen_is_asked_of_the_thread_that_comes_back_and_not_what_the_thread_had(cx: &mut TestAppContext) {
    // The Thread had the build agent on Claude at the high level; on the screen the person went to the plan agent, the other model and the highest level.
    // The agent of the Thread that comes back says its defaults (the worst it can say): the window asks for what the SCREEN left the session on, the model first.
    let written = messages((("build"), SONNET, "high"), Some(("plan", GPT, "max")));
    let screen = Screen { held: Some(standing("build", SONNET, "high")), messages: &written, stored_after: None };
    let Some(asked) = screen_to_thread(cx, "changed", screen, standing("build", SONNET, "default")) else { return };
    assert_eq!(asked, [pair("model", GPT), pair("mode", "plan"), pair("effort", "max")]);
}

#[gpui_kit::test]
fn a_screen_that_changed_nothing_leaves_the_thread_what_it_had(cx: &mut TestAppContext) {
    // Nothing was written after the screen began: the Thread's picks are still the person's (build176), and only what the new Thread does not have is asked.
    let written = messages(("build", GPT, "max"), None);
    let screen = Screen { held: Some(standing("build", GPT, "max")), messages: &written, stored_after: None };
    let Some(asked) = screen_to_thread(cx, "unchanged", screen, standing("build", SONNET, "default")) else { return };
    assert_eq!(asked, [pair("model", GPT), pair("effort", "max")], "the mode is the agent's own already");
}

#[gpui_kit::test]
fn a_pane_that_began_as_a_screen_shows_what_was_done_on_it(cx: &mut TestAppContext) {
    // A pane that began as a screen holds no picks: the Thread that comes back had nothing but the agent's own answer, and that is the bug that was reported.
    let written = messages(("build", SONNET, "default"), Some(("plan", GPT, "max")));
    let screen = Screen { held: None, messages: &written, stored_after: None };
    let Some(asked) = screen_to_thread(cx, "began-as-screen", screen, standing("build", SONNET, "default")) else { return };
    assert_eq!(asked.first(), Some(&pair("model", GPT)), "the model is asked for first");
    let mut rest: Vec<_> = asked[1..].to_vec();
    rest.sort();
    assert_eq!(rest, [pair("effort", "max"), pair("mode", "plan")], "{asked:?}");
}

#[gpui_kit::test]
fn what_the_agent_already_says_of_the_loaded_session_is_not_asked_again(cx: &mut TestAppContext) {
    // The agent's own answer is the session as it stands: the screen's picks and the answer agree, so nothing is asked of the Thread.
    let written = messages(("build", SONNET, "high"), Some(("plan", GPT, "max")));
    let screen = Screen { held: Some(standing("build", SONNET, "high")), messages: &written, stored_after: None };
    let Some(asked) = screen_to_thread(cx, "agrees", screen, standing("plan", GPT, "max")) else { return };
    assert_eq!(asked, [], "the Thread already shows what the screen left");
}

#[gpui_kit::test]
fn a_model_picked_on_the_screen_before_any_message_is_read_from_the_stored_picks(cx: &mut TestAppContext) {
    // The person picked the model and its level in the screen's menu and pressed Show Thread before sending anything: the only trace is the file of stored picks.
    let written = messages(("build", SONNET, "high"), None);
    let stored = r#"{"recent":[{"providerID":"openai","modelID":"gpt-5.2"}],"favorite":[],"variant":{"openai/gpt-5.2":"max"}}"#;
    let screen = Screen { held: Some(standing("build", SONNET, "high")), messages: &written, stored_after: Some(stored) };
    let Some(asked) = screen_to_thread(cx, "stored", screen, standing("build", SONNET, "default")) else { return };
    assert_eq!(asked, [pair("model", GPT), pair("effort", "max")], "the mode is not in that file, so the Thread keeps its own");
}

#[gpui_kit::test]
fn an_agent_that_has_no_reader_is_asked_for_what_the_thread_had_and_nothing_else(cx: &mut TestAppContext) {
    // Mended to the new fact (the records of the six newer agents were seen, 2026-12-04): this used Gemini CLI, which has a reader since its card names one. Antigravity is the agent that has none (its record of a
    // conversation is protobuf in BLOBs and is not decoded), and a switch of it is what it was before the readers were built.
    let dir = place("found-none");
    let (_guard, handle, workspace) = {
        let root = dir.join("project");
        window(cx, move |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            ws.config.agents.push(crate::config::AgentConfig { name: Product::Antigravity.name().to_string(), command: stand_in(Product::Antigravity) });
            tab_of(&mut ws, &[PANE], "work", window, cx);
            ws.active = 0;
            screen_is_up(&ws, PANE, Product::Antigravity.key(), &root, cx);
            ws.panes[&PANE].terminal.update(cx, |terminal, _| {
                terminal.resumes(SESSION.to_string());
                terminal.carries_picks(Product::Antigravity.key(), vec![option("model", "model", "gpt-5.2", &["auto", "gpt-5.2"])]);
            });
            ws
        })
    };
    asked_in_test();
    let thread = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(PANE, None, false, window, cx);
        ws.tabs[0].focused
    });
    let said = [Event::Reset, Event::Settings { items: vec![option("model", "model", "auto", &["auto", "gpt-5.2"])] }, Event::Hello { who: Product::Antigravity.name().into(), cwd: dir.join("project").to_string_lossy().into_owned(), ready: true, session: Some(SESSION.to_string()) }];
    comes_up(cx, &workspace, handle, thread, &said);
    assert_eq!(asked_for(thread, "none"), [pair("model", "gpt-5.2")]);
    let _ = std::fs::remove_dir_all(&dir);
}

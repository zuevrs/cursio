//! `Resume Thread` (and `Continue in a copy`) begin a Thread again by the line that began it, with its custom adapter, its words and its tools, and by no other.
//!
//! A Thread that a server began (`cursio spawn --run`, `agent start`) is a pane that this window attached to and never typed a line for. The window used to begin such a Thread again by the name of its agent,
//! which is the agent's configured line or its own program: another adapter, other words and none of the tools that the Thread was given, so that a guarded link came back as a plain one, or as the real
//! provider's. Where the window does not have the line it now begins nothing and says so, and where it has one (it typed it) the Thread comes back by exactly that line. Windows are stand-ins and nothing is
//! spawned; the agent is a stand-in too, a program that is there and is never run.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{self, window};
use super::switch_unwritten_tests::{Scene, folder, goes_back_to, homes_in, session_of, stand_in_wrote, thread_ended, with};
use super::*;
use crate::chat;
use crate::sessions::Product;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::path::Path;

const PRODUCT: Product = Product::Claude;

/// The program of the stand-in agent: one that is there (`/bin/sh` on a Unix and `cmd` on Windows), because the band of a Thread whose program is not there has no way to the screen.
fn program() -> &'static str {
    if cfg!(windows) { "cmd" } else { "/bin/sh" }
}

/// What follows the ` -- ` of the line that began the Thread: the adapter, with words of its own.
fn adapter() -> String {
    format!("-- {} -U /tmp/stand-in/socket", program())
}

/// The line that began the Thread: Cursio's own words (the name of the agent, and the tools that its Thread may use) and then the adapter that the test makes up.
fn line() -> String {
    format!("\"$CURSIO_BIN\" acp --name \"{}\" --tools attended {}", PRODUCT.name(), adapter())
}

/// What a configured agent of the same name would be started by, were the Thread begun by the name of its agent: another scope and another program, which the test must never see typed.
fn configured() -> String {
    format!("\"$CURSIO_BIN\" acp --name \"{}\" --tools panes -- /tmp/other-adapter", PRODUCT.name())
}

/// A window with one tab and one pane in it, `pane`, that this window attached to and did not make (`tab_of`: a stand-in pane that the server knows, and that no line was typed for): the Thread of Claude Code in
/// `root` at `session`, which the stand-in has said. The agent is configured as `configured()`. Where `typed` is a line, the pane has it as a pane that this window began does (`Terminal::started_as`).
fn attached(cx: &mut TestAppContext, pane: PaneId, typed: Option<&str>, session: &str, root: &Path) -> Scene {
    let (typed, session, root) = (typed.map(str::to_string), session.to_string(), root.to_path_buf());
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: PRODUCT.name().to_string(), command: configured() });
        ws.candidates = vec![Agent { name: PRODUCT.name().to_string(), command: configured(), listed: true, twin: None }];
        tab_of(&mut ws, &[pane], "work", window, cx);
        ws.active = 0;
        ws.panes[&pane].terminal.update(cx, |terminal, cx| {
            if let Some(line) = &typed {
                terminal.started_as(line);
            }
            terminal.cwd = Some(root.clone());
            let heard = [
                chat::Event::Reset,
                chat::Event::Hello { who: PRODUCT.name().into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some(session) },
            ];
            terminal.hears(&heard, cx);
        });
        ws
    })
}

/// What the window is after a press.
#[derive(Debug)]
struct After {
    /// The pane in front of the tab.
    front: PaneId,
    /// How many panes the window holds.
    panes: usize,
    /// What was typed into the shell of the pane in front, where the window typed anything there.
    typed: Option<String>,
    /// Whether the Thread that was pressed on says, in a red line, that it was not begun again because the window does not know how.
    refused: bool,
    /// Whether that Thread is still over, so that its band is still up.
    over: bool,
}

impl After {
    fn of(ws: &Workspace, pane: PaneId, cx: &gpui_kit::App) -> After {
        let old = ws.panes.get(&pane).map(|pane| pane.terminal.read(cx));
        let front = ws.tabs[0].focused;
        After {
            front,
            panes: ws.panes.len(),
            typed: ws.panes.get(&front).and_then(|pane| pane.terminal.read(cx).initial_command()).map(str::to_string),
            refused: old.is_some_and(|terminal| {
                terminal.chat().is_some_and(|log| log.items.iter().any(|item| matches!(item, chat::Item::Note { text, bad: true } if text == crate::chat_states::NOT_RESUMED_UNKNOWN)))
            }),
            over: old.is_some_and(|terminal| terminal.ended().is_some()),
        }
    }
}

/// The Thread of the pane `pane`, over (its program is gone), begun by `typed` where the window typed a line for it, over a session that the agent has written `messages` messages into (none: no file at
/// all), and what the window is after `press`.
fn pressed(cx: &mut TestAppContext, pane: PaneId, typed: Option<&str>, messages: usize, press: impl FnOnce(&mut TestAppContext, AnyWindowHandle, &Entity<Workspace>, &str)) -> After {
    let dir = folder(&format!("resume-line-{pane}"));
    let (root, session) = (dir.join("project"), session_of(PRODUCT));
    stand_in_wrote(&homes_in(&dir), &root, PRODUCT, &session, messages);
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = attached(cx, pane, typed, &session, &root);
    with(cx, handle, &workspace, |ws, _, cx| thread_ended(ws, pane, &root, cx));
    cx.update(|cx| assert!(workspace.read(cx).panes[&pane].terminal.read(cx).ended().is_some(), "the Thread is over"));
    press(cx, handle, &workspace, &session);
    let after = cx.update(|cx| After::of(workspace.read(cx), pane, cx));
    let _ = std::fs::remove_dir_all(&dir);
    after
}

/// A press of `Resume Thread` in the band of the Thread that ended.
fn resume(cx: &mut TestAppContext, handle: AnyWindowHandle, _: &Entity<Workspace>, _: &str) {
    popover_kit::click(cx, handle, "chat-ended", "chat-ended-resume");
}

/// A press of `Continue in a copy` on the Thread: a fork of its session in the place of its pane.
fn copy(pane: PaneId) -> impl FnOnce(&mut TestAppContext, AnyWindowHandle, &Entity<Workspace>, &str) {
    move |cx, handle, workspace, session| {
        let session = session.to_string();
        with(cx, handle, workspace, move |ws, window, cx| ws.fork_thread_here(pane, Some(session), window, cx));
    }
}

#[gpui_kit::test]
fn resume_thread_on_a_thread_whose_line_the_window_does_not_have_begins_nothing_and_says_so(cx: &mut TestAppContext) {
    // Either the agent wrote its session or it did not: the answer is the same, for the line is what is missing. The agent is configured, and a retry by the name of the agent would have found that line.
    for (pane, messages) in [(8871, 0), (8872, 1)] {
        let after = pressed(cx, pane, None, messages, resume);
        assert_eq!(after.front, pane, "{messages} written: the pane is not replaced: {after:?}");
        assert_eq!(after.panes, 1, "and no pane is begun by the name of the agent: {after:?}");
        assert_eq!(after.typed, None, "nothing is typed: {after:?}");
        assert!(after.refused, "one red line says that Cursio does not know how to start this agent again: {after:?}");
        assert!(after.over, "and the band is still up, for the Thread is still over: {after:?}");
    }
}

#[gpui_kit::test]
fn a_copy_of_a_thread_whose_line_the_window_does_not_have_is_not_begun_by_the_name_of_its_agent(cx: &mut TestAppContext) {
    let after = pressed(cx, 8873, None, 1, copy(8873));
    assert_eq!((after.front, after.panes, after.typed, after.refused), (8873, 1, None, true), "nothing is begun, and the Thread says so");
}

#[gpui_kit::test]
fn resume_thread_begins_a_thread_that_the_window_began_by_its_own_line_and_by_no_other(cx: &mut TestAppContext) {
    let typed = line();
    // The agent wrote nothing: a new Thread in the place, begun by the same line.
    let anew = pressed(cx, 8874, Some(&typed), 0, resume);
    assert_ne!(anew.front, 8874, "the pane is replaced: {anew:?}");
    let begun = anew.typed.clone().expect("a line was typed into the pane that took the place");
    assert!(begun.contains(" --tools attended ") && begun.trim_end().ends_with(&adapter()), "by the line that began it, with its adapter, its words and its tools: {begun}");
    assert!(!begun.contains("--resume") && !begun.contains("--fork"), "and no session is asked for, for there is none: {begun}");
    // The agent wrote the session: the same line, back to it.
    let back = pressed(cx, 8875, Some(&typed), 1, resume);
    assert_ne!(back.front, 8875, "the pane is replaced: {back:?}");
    let again = back.typed.expect("a line was typed into the pane that took the place");
    assert!(goes_back_to(&again, &session_of(PRODUCT)), "it goes back to the session: {again}");
    assert!(again.contains(" --tools attended "), "with the tools that it had and no others: {again}");
    assert!(again.trim_end().ends_with(&adapter()), "by the adapter that it had, with its words: {again}");
    for line in [anew.typed.unwrap_or_default(), again] {
        assert!(!line.contains("/tmp/other-adapter") && !line.contains("--tools panes"), "never by what the agent is configured as: {line}");
        assert!(!line.contains("npx"), "and never by the agent's own program: {line}");
    }
}

#[gpui_kit::test]
fn a_copy_of_a_thread_that_the_window_began_is_begun_by_its_own_line(cx: &mut TestAppContext) {
    let typed = line();
    let forked = pressed(cx, 8876, Some(&typed), 1, copy(8876));
    assert_ne!(forked.front, 8876, "the pane is replaced: {forked:?}");
    let line = forked.typed.expect("a line was typed into the pane that took the place");
    assert!(line.contains(&format!(" --fork {} ", session_of(PRODUCT))) && !line.contains("--resume"), "a fork of the session, not the session: {line}");
    assert!(line.contains(" --tools attended ") && line.trim_end().ends_with(&adapter()), "by the line that began the Thread: {line}");
}

#[gpui_kit::test]
fn resume_thread_does_not_begin_a_thread_by_the_line_of_another_agent_nor_by_the_configured_one(cx: &mut TestAppContext) {
    // The window holds a line, but it is the line of another agent (a pane that went on with another one still holds the line of the one before): it is no line of this Thread, and the agent that the
    // Thread is of is configured, so that a retry by its name would have found a line to type. It begins nothing.
    let other = format!("\"$CURSIO_BIN\" acp --name \"{}\" --tools attended {}", Product::Codex.name(), adapter());
    let after = pressed(cx, 8877, Some(&other), 0, resume);
    assert_eq!((after.front, after.panes, after.typed, after.refused, after.over), (8877, 1, None, true, true), "nothing is begun, and the Thread says so: the line is not this agent's");
}

#[test]
fn only_a_line_that_is_this_agents_is_begun_again_and_none_is_picked_by_the_agents_name() {
    let typed = line();
    assert_eq!(exact_chat_command(PRODUCT, Some(&typed)).as_deref(), Some(typed.as_str()), "the line that began the Thread, as it was");
    // What a fresh start does not carry is left out and nothing is added: a session to go back to, and the folders that a person added.
    let words = format!("\"$CURSIO_BIN\" acp --name \"{}\" --tools attended --resume old-1 --add-dir /tmp/more {}", PRODUCT.name(), adapter());
    assert_eq!(exact_chat_command(PRODUCT, Some(&words)).as_deref(), Some(typed.as_str()));
    // Where the window has no line, the agent's name finds one (the configured line, else its own program), and a retry does not ask the name.
    let mut config = Config::default();
    config.agents.push(crate::config::AgentConfig { name: PRODUCT.name().to_string(), command: configured() });
    let candidates = agents::candidates(&config);
    assert!(chat_command_for_product(PRODUCT, None, &candidates, None).is_some(), "by the name of the agent a line is always found");
    assert_eq!(exact_chat_command(PRODUCT, None), None, "and a retry has none");
    // A line that is another agent's, or that begins no Thread of Cursio's, is no line of this Thread.
    let other = format!("\"$CURSIO_BIN\" acp --name \"{}\" -- {}", Product::Codex.name(), program());
    assert_eq!(exact_chat_command(PRODUCT, Some(&other)), None);
    assert_eq!(exact_chat_command(PRODUCT, Some("claude")), None);
    assert_eq!(exact_chat_command(PRODUCT, Some("")), None);
}

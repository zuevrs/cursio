//! The window's side of the first Thread (`warm_watch.rs`, b2408): a window that has opened no Thread holds one adapter, from a moment after it is first in front, for the agent
//! that a press of New Thread would take, in the folder it would start in; the press takes that adapter; and the limits of every other adapter hold (the setting that turns them
//! off, a window that is away, one for each agent). The rule that says WHEN is `warm_first_tests` (data in, actions out). Time is the window's own clock (`widgets::advance_clock`),
//! and no holder is started here: a test's start of one is a slot that has no process. The agents are stand-ins whose programs are named as Claude Code's and OpenCode's are, and
//! the only agents of the catalogue, so what this computer has installed is not what the tests are about. They are for unix, where a holder is held (`warm_on`).
#![cfg(unix)]

use crate::catalogue;
use crate::config::AcpAgentConfig;
use crate::sessions::Product;
use crate::workspace::agent_switch::LastAgents;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use crate::workspace::warm_watch::thread_line;
use crate::workspace::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::path::{Path, PathBuf};
use std::time::Duration;

const FOLDER: &str = "/w/one";
const ELSEWHERE: &str = "/w/two";

/// The agents of these windows: a name, the program that runs it (named as the real agent's is, so that the rule takes it for Claude Code and for OpenCode), and which agent it is.
const AGENTS: [(&str, &str, Product); 2] = [("Claude Stand-in", "claude", Product::Claude), ("OpenCode Stand-in", "opencode", Product::OpenCode)];

/// The window is the one in front for as long as this lives.
struct Front;

impl Front {
    fn is_here() -> Front {
        crate::notify::pretend_active(Some(true));
        Front
    }
}

impl Drop for Front {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

/// What the catalogue calls an agent of these windows.
fn id_of(product: Product) -> String {
    let (name, _, _) = AGENTS.iter().find(|(_, _, which)| *which == product).expect("an agent of the windows");
    catalogue::slug(name)
}

/// A window of one tab with one shell in `FOLDER`, so that no pane shows an agent, which said `warm yes`, has the two stand-in agents (and no other) and remembers `last` as the
/// agent used last in the folder.
fn shell_window(cx: &mut TestAppContext, last: Option<Product>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let memory: Vec<(String, String)> = last.into_iter().map(|product| (FOLDER.to_string(), id_of(product))).collect();
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[91], "first-thread", window, cx);
        ws.focus_current(window, cx);
        ws.in_front = true;
        ws.ask_for_warm_adapters(true);
        ws.config.builtin_agents = Some(false);
        ws.config.own_acp = AGENTS.iter().map(|(name, program, _)| AcpAgentConfig { name: name.to_string(), command: program.to_string(), ..Default::default() }).collect();
        ws.found = AGENTS.iter().map(|(_, program, _)| program.to_string()).collect();
        // What the computer the test runs on remembers of its own projects is not what the test is about.
        ws.projects.recents = projects::Recents::new(&[]);
        ws.projects.agents = LastAgents::from_saved(&memory);
        ws
    });
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&91].terminal.clone();
        terminal.update(cx, |terminal, _| {
            terminal.process = Some("zsh".to_string());
            terminal.cwd = Some(PathBuf::from(FOLDER));
        });
    });
    (guard, handle, workspace)
}

/// One look, as the timer makes it.
fn look(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.look_after_warm_adapters(window, cx))).expect("the window is open");
}

/// What the window holds, as `(agent, answered)`, and the agents whose holders Threads were told to take.
type Held = (Vec<(Product, bool)>, Vec<Product>);

fn held(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Held {
    cx.update(|cx| workspace.read(cx).warm.held_and_lent())
}

/// The line that a press of New Thread types for `product` in this window, as the window makes it (`start_thread_in` types it with the Enter that runs it).
fn press_line(cx: &mut TestAppContext, workspace: &Entity<Workspace>, product: Product) -> String {
    let id = id_of(product);
    let entry = cx.update(|cx| catalogue::merged(&workspace.read(cx).config).entries.into_iter().find(|entry| entry.id == id)).expect("an agent of the windows");
    format!("{}\r", entry.start_line())
}

/// What the window does with the line of a new pane in `folder`: where an adapter that stands ready is taken for it, and where it is noted as the Thread opened last.
fn typed(cx: &mut TestAppContext, workspace: &Entity<Workspace>, line: &str, folder: &str) -> String {
    let folder = PathBuf::from(folder);
    workspace.update(cx, |ws, _| ws.line_for_new_pane(line.to_string(), Some(folder.as_path())))
}

/// The window seen at its first look, a second after, and a second and a half after that: the moments at which a window that has just come up is not yet asked of, and is.
fn looked_at_for_the_first_thread(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> [Held; 3] {
    look(cx, handle, workspace);
    let at_once = held(cx, workspace);
    widgets::advance_clock(Duration::from_secs(1));
    look(cx, handle, workspace);
    let after_a_second = held(cx, workspace);
    widgets::advance_clock(Duration::from_millis(1500));
    look(cx, handle, workspace);
    [at_once, after_a_second, held(cx, workspace)]
}

#[gpui_kit::test]
fn a_window_that_has_opened_no_thread_holds_an_adapter_for_the_agent_that_a_press_of_new_thread_takes_and_the_press_takes_it(cx: &mut TestAppContext) {
    let _front = Front::is_here();
    let (_guard, handle, workspace) = shell_window(cx, Some(Product::OpenCode));
    let [at_once, after_a_second, after_the_wait] = looked_at_for_the_first_thread(cx, handle, &workspace);
    assert_eq!(at_once, (Vec::new(), Vec::new()), "the window has only just been in front");
    assert_eq!(after_a_second, (Vec::new(), Vec::new()), "a second on, the window is still busy");
    assert_eq!(after_the_wait.0, [(Product::OpenCode, false)], "two seconds on, one is started for the agent used last, which has not answered yet: not the first agent of the list");
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace).0.len(), 1, "one for the agent, however often it is looked at");
    // What it is held for is what the press types: the same agent, folder and line.
    let line = press_line(cx, &workspace, Product::OpenCode);
    let chosen = cx.update(|cx| workspace.read(cx).agent_for_a_new_thread_in(Some(Path::new(FOLDER)), cx)).expect("an agent can be started");
    assert_eq!(chosen.id, id_of(Product::OpenCode), "a press of New Thread takes the agent used last");
    let tools = crate::config::Config::default().chat_tools();
    let wanted = thread_line(&line, tools).expect("a Thread's line");
    assert_eq!(cx.update(|cx| workspace.read(cx).warm.held_for()), [(Product::OpenCode, PathBuf::from(FOLDER), wanted, true)]);
    // Once it has answered, the press takes it, and it is the Thread's.
    workspace.update(cx, |ws, _| ws.warm.answered(Product::OpenCode));
    let pressed = typed(cx, &workspace, &line, FOLDER);
    assert!(pressed.contains("--warm-take"), "the press takes the adapter that was held for it: {pressed}");
    assert_eq!(held(cx, &workspace), (Vec::new(), vec![Product::OpenCode]), "the holder is the Thread's now");
}

#[gpui_kit::test]
fn it_is_the_agent_used_last_that_is_held_for_whichever_it_is_and_not_the_slowest_or_the_first(cx: &mut TestAppContext) {
    let _front = Front::is_here();
    for (last, held_for) in [(Product::Claude, Product::Claude), (Product::OpenCode, Product::OpenCode)] {
        let (_guard, handle, workspace) = shell_window(cx, Some(last));
        let [_, _, after_the_wait] = looked_at_for_the_first_thread(cx, handle, &workspace);
        assert_eq!(after_the_wait.0, [(held_for, false)], "the agent used last was {last:?}");
    }
}

/// A window that may lend a window to a Thread of Claude Code (window control is offered to it and the strip is joined) holds no adapter for its first Thread of that agent: the Thread would
/// not take it, and starts its own. An agent that window control is not offered to is held for as it was, and so is Claude Code's where the strip is not joined.
#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn a_window_that_may_lend_a_window_to_a_thread_holds_no_adapter_for_its_first_thread_of_that_agent_and_one_for_another(cx: &mut TestAppContext) {
    let _front = Front::is_here();
    for (last, held_for) in [(Product::Claude, Vec::new()), (Product::OpenCode, vec![(Product::OpenCode, false)])] {
        let (_guard, handle, workspace) = shell_window(cx, Some(last));
        workspace.update(cx, |ws, _| ws.warm.join_strip(true));
        let [_, _, after_the_wait] = looked_at_for_the_first_thread(cx, handle, &workspace);
        assert_eq!(after_the_wait.0, held_for, "the agent used last was {last:?}");
    }
    let (_guard, handle, workspace) = shell_window(cx, Some(Product::Claude));
    let [_, _, after_the_wait] = looked_at_for_the_first_thread(cx, handle, &workspace);
    assert_eq!(after_the_wait.0, [(Product::Claude, false)], "no door stands for the tool's calls: nothing can be lent, and an adapter is held for the first Thread as it was");
}

#[gpui_kit::test]
fn a_press_in_another_folder_or_of_another_agent_does_not_take_what_is_held_and_it_stays_for_the_one_it_was_held_for(cx: &mut TestAppContext) {
    let _front = Front::is_here();
    let (_guard, handle, workspace) = shell_window(cx, Some(Product::Claude));
    looked_at_for_the_first_thread(cx, handle, &workspace);
    workspace.update(cx, |ws, _| ws.warm.answered(Product::Claude));
    let line = press_line(cx, &workspace, Product::Claude);
    // The Thread opened elsewhere is a Thread opened: what is held was for the press that would have been in the other folder.
    let elsewhere = typed(cx, &workspace, &line, ELSEWHERE);
    assert!(!elsewhere.contains("--warm-take"), "another folder: {elsewhere}");
    assert_eq!(held(cx, &workspace), (vec![(Product::Claude, true)], Vec::new()), "and nothing of it was lent");
}

#[gpui_kit::test]
fn a_window_that_has_the_setting_off_holds_none_for_its_first_thread_and_begins_to_wait_when_it_is_on(cx: &mut TestAppContext) {
    let _front = Front::is_here();
    let (_guard, handle, workspace) = shell_window(cx, Some(Product::Claude));
    workspace.update(cx, |ws, _| ws.config.warm_adapters = Some(false));
    let [_, _, after_the_wait] = looked_at_for_the_first_thread(cx, handle, &workspace);
    assert_eq!(after_the_wait, (Vec::new(), Vec::new()), "warm_adapters = false");
    // On again: the wait begins at the first look that finds it on, as it does for a window that opens with it on.
    workspace.update(cx, |ws, _| ws.config.warm_adapters = None);
    let [at_once, _, after_the_wait] = looked_at_for_the_first_thread(cx, handle, &workspace);
    assert_eq!(at_once, (Vec::new(), Vec::new()));
    assert_eq!(after_the_wait.0, [(Product::Claude, false)]);
}

#[gpui_kit::test]
fn a_window_that_is_not_in_front_holds_none_and_its_wait_begins_when_it_comes_to_the_front(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = shell_window(cx, Some(Product::Claude));
    crate::notify::pretend_active(Some(false));
    look(cx, handle, &workspace);
    widgets::advance_clock(Duration::from_secs(200));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace), (Vec::new(), Vec::new()), "a window behind another program is not where a person is about to press New Thread");
    // It comes to the front: three minutes of waiting are all it has from now on, and not from when it was opened.
    let _front = Front::is_here();
    let [at_once, _, after_the_wait] = looked_at_for_the_first_thread(cx, handle, &workspace);
    assert_eq!(at_once, (Vec::new(), Vec::new()));
    assert_eq!(after_the_wait.0, [(Product::Claude, false)], "two seconds after it came");
}

#[gpui_kit::test]
fn the_adapter_is_let_go_of_three_minutes_after_the_window_was_first_in_front_and_none_is_started_again(cx: &mut TestAppContext) {
    let _front = Front::is_here();
    let (_guard, handle, workspace) = shell_window(cx, Some(Product::Claude));
    let [_, _, after_the_wait] = looked_at_for_the_first_thread(cx, handle, &workspace);
    assert_eq!(after_the_wait.0.len(), 1);
    // 2.5 s after the first look; three minutes and a half second after it, nobody has pressed New Thread.
    widgets::advance_clock(Duration::from_secs(178));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace), (Vec::new(), Vec::new()), "a person who has not opened a Thread in three minutes is not about to");
    assert!(!cx.update(|cx| workspace.read(cx).warm.is_cool(Product::Claude)), "it did nothing wrong");
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace), (Vec::new(), Vec::new()), "and it is not started again for the same wait");
}

#[gpui_kit::test]
fn once_a_thread_is_opened_the_adapter_is_for_the_agent_of_that_thread_and_not_for_the_press_of_new_thread(cx: &mut TestAppContext) {
    let _front = Front::is_here();
    // The memory says OpenCode; the Thread that is opened is Claude Code's.
    let (_guard, handle, workspace) = shell_window(cx, Some(Product::OpenCode));
    let line = press_line(cx, &workspace, Product::Claude);
    typed(cx, &workspace, &line, FOLDER);
    assert_eq!(cx.update(|cx| workspace.read(cx).warm.last_agent()), Some((Product::Claude, PathBuf::from(FOLDER))));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace), (Vec::new(), Vec::new()), "a Thread that has only just opened is starting its own adapter");
    widgets::advance_clock(Duration::from_secs(3));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace).0, [(Product::Claude, false)], "the adapter is for the Thread after the one that was opened, as it was before the first Thread was waited for");
}

#[gpui_kit::test]
fn what_was_held_for_the_first_thread_goes_when_a_thread_of_another_agent_is_opened_and_the_agent_is_not_cooled_for_it(cx: &mut TestAppContext) {
    let _front = Front::is_here();
    let (_guard, handle, workspace) = shell_window(cx, Some(Product::Claude));
    looked_at_for_the_first_thread(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace).0, [(Product::Claude, false)]);
    let line = press_line(cx, &workspace, Product::OpenCode);
    let pressed = typed(cx, &workspace, &line, FOLDER);
    assert!(!pressed.contains("--warm-take"), "the adapter held was for another agent: {pressed}");
    widgets::advance_clock(Duration::from_secs(3));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace).0, [(Product::OpenCode, false)], "the adapter of the first agent is let go of, and one is held for the agent used last");
    assert!(!cx.update(|cx| workspace.read(cx).warm.is_cool(Product::Claude)), "it did nothing wrong");
}

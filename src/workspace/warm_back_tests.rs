//! The way back from an agent's own screen to its Thread takes the adapter that was held for it, for each agent whose card holds one (`warm_initialize`: Claude Code's `initialize` takes 0.5 s and
//! OpenCode's 2.5 s, which the press would pay after it): the line of the switch (`Workspace::warm_take`) says to take the holder that stands ready for that agent in that folder, whatever session
//! the Thread goes back to, and takes it once. `warm_watch_tests` tries the rule for Claude Code; this is the same for OpenCode, the other agent that a screen holds an adapter for from the moment it is up.
//! No holder is started here: a test's holder is a slot that has no process.

use crate::sessions::Product;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use crate::workspace::warm_watch::thread_line;
use crate::workspace::*;
use gpui_kit::TestAppContext;
use std::path::Path;

const SOCKET: &str = "/tmp/cursio-warm-test/back-77.sock";
const FOLDER: &str = "/w/one";

/// The lines that start a Thread of each agent, as a pane's shell is typed them.
const CLAUDE: &str = r#""$CURSIO_BIN" acp --name "Claude Code" -- npx -y @agentclientprotocol/claude-agent-acp@0.99.0"#;
const OPENCODE: &str = r#""$CURSIO_BIN" acp --name "OpenCode" -- opencode acp"#;

/// A holder of `product` stands ready for `line` in the folder; the switch of a screen of that agent goes back to session `s1`, and a second switch follows it.
fn the_way_back_takes_the_holder(cx: &mut TestAppContext, product: Product, program: &'static str, line: &str) {
    let (_guard, _handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[91], "warm-back", window, cx);
        ws.focus_current(window, cx);
        ws.in_front = true;
        ws.ask_for_warm_adapters(true);
        ws.warm.settle_first_thread();
        ws
    });
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&91].terminal.clone();
        terminal.update(cx, |terminal, _| {
            terminal.process = Some(program.to_string());
            terminal.cwd = Some(Path::new(FOLDER).to_path_buf());
        });
    });
    let held = thread_line(line, crate::config::Config::default().chat_tools()).expect("a Thread's line");
    workspace.update(cx, |ws, _| {
        let now = widgets::clock_elapsed();
        ws.warm.seed(product, Path::new(FOLDER), &held, Path::new(SOCKET), now, Some(now));
    });

    let back = line.replacen(" -- ", " --resume s1 -- ", 1);
    let taken = workspace.update(cx, |ws, _| ws.warm_take(back.clone(), Some(Path::new(FOLDER))));
    assert!(taken.contains(&format!(" --warm-take '{SOCKET}' -- ")), "the line of the way back says to take the holder, before the dashes: {taken}");
    assert!(taken.contains(" --resume s1 "), "and the Thread goes back to its own session: {taken}");
    assert_eq!(workspace.read_with(cx, |ws, _| ws.warm.held_and_lent()), (Vec::new(), vec![product]), "the holder is the Thread's now");
    let second = workspace.update(cx, |ws, _| ws.warm_take(back.clone(), Some(Path::new(FOLDER))));
    assert_eq!(second, back, "a second switch finds none, and starts cold");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_way_back_to_a_thread_of_claude_code_takes_the_adapter_that_its_screen_held(cx: &mut TestAppContext) {
    the_way_back_takes_the_holder(cx, Product::Claude, "claude", CLAUDE);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_way_back_to_a_thread_of_opencode_takes_the_adapter_that_its_screen_held(cx: &mut TestAppContext) {
    the_way_back_takes_the_holder(cx, Product::OpenCode, "opencode", OPENCODE);
}

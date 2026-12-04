//! A shortcut of the window never acts behind an open menu (b4778). The menu of the model, the levels of effort in it and the menu of the mode have the keyboard while they are open, and a key that is
//! bound to the window as a whole (the next tab, the close of a pane, the number of a tab, the switch between a Thread and the agent's own screen) used to reach the window through them: the tab
//! changed or the pane closed behind a menu that a person was choosing in. Behind the palette those keys are quiet (`keymap::bindings`), and behind a menu they are quiet the same way.
//!
//! Each key is pressed behind each menu in a window of its own, through the real keys of the app, and what a key could have done to the window (the tab in front, the tabs and panes there are, the pane
//! that has the keyboard) is read before and after. The panes are stand-ins (a closed session, nothing is spawned).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::switch_back_tests::Scene;
use super::*;
use crate::chat::Event;
use crate::testkit::chat_options::fixtures;
use crate::controls::dropdown::DROPDOWN;
use crate::testkit::steps::settle;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The tab before the Thread's, the Thread's, and the tab after it: the Thread is in the middle so that the next tab, the previous one and the first are all places to go to.
const BEFORE: PaneId = 47_781;
const THREAD: PaneId = 47_782;
const AFTER: PaneId = 47_783;
const SESSION: &str = "menu-keys-session";

/// What the Thread of Claude Code is configured to be here: a stand-in, never `npx`, never the real agent (a press of the switch starts the other form of the pane, and this is what it would start).
const STAND_IN: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- /tmp/standin-claude-acp";

/// The keys that act on the window as a whole: the next tab, the previous tab, Close pane, Go to tab 1 and Switch Thread and Terminal, as the table writes them.
const CHORDS: [&str; 5] = ["cmd-shift-]", "cmd-shift-[", "cmd-w", "cmd-1", "ctrl-cmd-t"];

/// The menus of a Thread's foot line that a key could be pressed behind.
#[derive(Clone, Copy, Debug)]
enum Menu {
    /// The first menu of the model's chip.
    Model,
    /// The block of the levels of effort inside it, with the keyboard on it (arrows walk there from the rows).
    Levels,
    /// The drop-down of the mode's chip, which is the library's own menu.
    Mode,
}

/// A window of three tabs, the middle one a Thread of Claude Code that has said what it can be set to (a model, a mode and levels of effort) and has had a message, so that its foot line has the chips.
fn open(cx: &mut TestAppContext) -> Scene {
    let items = fixtures::learned(&fixtures::claude_code());
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: "Claude Code".to_string(), command: STAND_IN.to_string() });
        tab_of(&mut ws, &[BEFORE], "before", window, cx);
        tab_of(&mut ws, &[THREAD], "thread", window, cx);
        tab_of(&mut ws, &[AFTER], "after", window, cx);
        ws.active = 1;
        ws.panes[&THREAD].terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Event::Reset,
                    Event::Hello { who: "Claude Code".into(), cwd: "/tmp/project".into(), ready: true, session: Some(SESSION.into()) },
                    Event::User { text: "Which file calls new()?".into(), queued: false, files: Vec::new() },
                    Event::Said { text: "It is in `src/main.rs`.".into(), fresh: true },
                    Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
                    Event::Settings { items },
                ],
                cx,
            );
        });
        ws.focus_current(window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(900.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
    (guard, handle, workspace)
}

/// The path of the keyboard through the window, as the keymap sees it.
fn path_of(cx: &mut TestAppContext, handle: AnyWindowHandle) -> String {
    cx.update_window(handle, |_, window, _| window.context_stack().iter().map(|context| format!("{context:?}")).collect::<Vec<_>>().join(" > ")).expect("the window is open")
}

/// What a key of the window could have changed: the tab in front, how many tabs and panes there are, and the pane that has the keyboard in the tab in front.
fn state(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (usize, usize, usize, PaneId) {
    workspace.read_with(cx, |ws, _| (ws.active, ws.tabs.len(), ws.panes.len(), ws.tabs.get(ws.active).map_or(0, |tab| tab.focused)))
}

/// The menu is opened as a hand opens it (a press on the chip), and its place in the window and the keyboard being in it are looked at: a key that is pressed behind a menu that is not open or that has
/// not got the keyboard says nothing, so what is not so is told as a problem of the test and not left to pass.
fn open_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, menu: Menu) -> Result<(), String> {
    let chip = if matches!(menu, Menu::Mode) { "chat-setting-mode" } else { "chat-setting-model" };
    super::popover_kit::click(cx, handle, "chat-", chip);
    settle(cx, handle);
    if matches!(menu, Menu::Levels) {
        // With no row lit, Up goes to the last place that the arrows walk to, which is the block of the levels, and the block takes the keyboard.
        cx.simulate_keystrokes(handle, "up");
        settle(cx, handle);
    }
    let (prefix, name, context) = match menu {
        Menu::Model => ("chat-model-", "chat-model-menu", "PopupMenu"),
        Menu::Levels => ("chat-effort-", "chat-effort-card", "EffortCard"),
        Menu::Mode => ("dropdown-", DROPDOWN, "PopupMenu"),
    };
    let drawn = spots(cx, handle, prefix);
    if !drawn.contains_key(name) {
        return Err(format!("{menu:?}: the menu is not open, there is no {name} among what is drawn: {:?}", drawn.keys().collect::<Vec<_>>()));
    }
    let path = path_of(cx, handle);
    if !path.contains(context) {
        return Err(format!("{menu:?}: the keyboard is not in the menu that was opened: [{path}]"));
    }
    Ok(())
}

#[gpui_kit::test]
fn no_key_of_the_window_acts_behind_the_menu_of_the_model_the_levels_in_it_or_the_menu_of_the_mode(cx: &mut TestAppContext) {
    let mut acted = Vec::new();
    let mut problems = std::collections::BTreeSet::new();
    for menu in [Menu::Model, Menu::Levels, Menu::Mode] {
        for chord in CHORDS {
            let (_guard, handle, workspace) = open(cx);
            let before = state(cx, &workspace);
            assert!(before.0 == 1 && before.1 == 3 && before.3 == THREAD, "the window begins with the Thread in the middle of three tabs and the keyboard in it: {before:?}");
            match open_menu(cx, handle, menu) {
                Ok(()) => {
                    cx.simulate_keystrokes(handle, chord);
                    settle(cx, handle);
                    let after = state(cx, &workspace);
                    if after != before {
                        acted.push(format!("{chord} behind {menu:?}: (tab in front, tabs, panes, pane with the keyboard) {before:?} became {after:?}"));
                    }
                }
                Err(why) => {
                    problems.insert(why);
                }
            }
            cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
        }
    }
    let problems = problems.into_iter().collect::<Vec<_>>().join("\n");
    assert!(problems.is_empty() && acted.is_empty(), "menus that could not be opened for the keys to be pressed behind them:\n{problems}\nkeys of the window that acted behind an open menu:\n{}", acted.join("\n"));
}

#[gpui_kit::test]
fn the_same_keys_act_when_no_menu_is_open_so_that_the_test_above_is_not_asked_of_keys_that_do_nothing(cx: &mut TestAppContext) {
    let mut idle = Vec::new();
    for chord in CHORDS {
        let (_guard, handle, workspace) = open(cx);
        let before = state(cx, &workspace);
        let path = path_of(cx, handle);
        assert!(!path.contains("PopupMenu") && !path.contains("EffortCard"), "no menu is open: [{path}]");
        cx.simulate_keystrokes(handle, chord);
        settle(cx, handle);
        if state(cx, &workspace) == before {
            idle.push(chord);
        }
        cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    }
    assert!(idle.is_empty(), "keys that do nothing to the window where no menu is open: {idle:?}");
}
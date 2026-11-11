//! The row of agents under the field of an empty Thread (`chat_ui::start_row`, `design28_new_tab_choice`) as the window gives it and acts on it: the tiles are the agents
//! that are here in an order that stays, a press on one switches THIS empty Thread in its place and the window remembers the agent for the next Thread (in any folder),
//! the Terminal tile makes the tab a shell, and a Thread that has said something, a Manager and a Thread on another computer have no row. No agent runs: the panes are
//! stand-ins whose session is closed, and the catalogue is the config's own (`own_catalogue`: Alpha and Beta, whose program is `sh`, and Delta, whose program is nowhere).

use super::agent_door_tests::{begins_a_thread, window_of};
use super::agent_switch_tests::own_catalogue;
use super::popover_kit::{click, spots};
use super::*;
use crate::agent_sheet::test_home::TestHome;
use crate::chat::{Event as Said, How};
use gpui_kit::{AnyWindowHandle, TestAppContext};

const THREAD: PaneId = 74;

/// A window with one Thread of the agent `Alpha`, that has said nothing, in the project of `home`.
fn empty_thread(cx: &mut TestAppContext, home: &TestHome, machine: bool) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, ws) = window_of(cx, home, &[(THREAD, "claude")], machine);
    cx.update(|cx| ws.update(cx, |ws, _| own_catalogue(ws)));
    begins_a_thread(&ws, THREAD, "Alpha", home, cx);
    (guard, handle, ws)
}

fn leaves(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<PaneId> {
    cx.update(|cx| ws.read(cx).tabs[0].root.leaves())
}

/// The tiles as the window gives them: the names in order, and which one is the Thread's own.
fn tiles_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, id: PaneId) -> Option<(Vec<(String, bool)>, bool)> {
    cx.update(|cx| ws.read(cx).start_list_for(id, cx).map(|list| (list.rows.iter().map(|row| (row.name.clone(), row.in_use)).collect(), list.terminal)))
}

/// The Thread said something and is at rest: a message of the person's, the agent's answer, and the end of the turn.
fn says_something(cx: &mut TestAppContext, ws: &Entity<Workspace>) {
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&THREAD].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Said::User { text: "Refactor the parser".to_string(), queued: false, files: Vec::new() },
                    Said::Said { text: "Done.".to_string(), fresh: true },
                    Said::Done { how: How::Fine, words: "Done".to_string(), secs: 3 },
                ],
                cx,
            );
        });
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_tiles_of_an_empty_thread_are_the_agents_that_are_here_then_the_terminal_and_are_drawn_in_that_order(cx: &mut TestAppContext) {
    let home = TestHome::new("start-row-tiles");
    let (_guard, handle, ws) = empty_thread(cx, &home, false);
    let (tiles, terminal) = tiles_of(cx, &ws, THREAD).expect("an empty Thread on this computer has the tiles");
    assert_eq!(tiles, [("Alpha".to_string(), true), ("Beta".to_string(), false)], "the agents that are here, the Thread's own marked: Delta's program is nowhere");
    assert!(terminal, "and the Terminal after them");
    let drawn = spots(cx, handle, "chat-start-");
    let at = |name: &str| drawn.get(name).copied().unwrap_or_else(|| panic!("{name} is drawn: {:?}", drawn.keys().collect::<Vec<_>>()));
    let (row, alpha, beta, shell) = (at("chat-start-row"), at("chat-start-tile-alpha"), at("chat-start-tile-beta"), at("chat-start-tile-terminal"));
    assert!(alpha[0] + alpha[2] <= beta[0] + 0.5 && beta[0] + beta[2] <= shell[0] + 0.5, "Alpha, Beta, Terminal, in one line: {alpha:?} {beta:?} {shell:?}");
    assert!(alpha[1] == beta[1] && beta[1] == shell[1] && alpha[1] >= row[1] - 0.5, "{row:?} {alpha:?} {beta:?} {shell:?}");
    assert!(!drawn.contains_key("chat-start-tile-delta"), "an agent that is not here has no tile");
}

#[gpui_kit::test]
fn a_press_on_a_tile_switches_this_empty_thread_in_its_place_and_the_window_remembers_the_agent(cx: &mut TestAppContext) {
    let home = TestHome::new("start-row-press");
    let (_guard, handle, ws) = empty_thread(cx, &home, false);
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.agents = Default::default()));
    assert_eq!(leaves(cx, &ws), [THREAD]);
    click(cx, handle, "chat-start-tile-beta", "chat-start-tile-beta");
    cx.run_until_parked();
    let now = leaves(cx, &ws);
    assert_eq!(now.len(), 1, "the same pane, in the same place: {now:?}");
    assert_ne!(now[0], THREAD, "the Thread that was there is gone and one with the other agent stands where it stood");
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!(ws.tabs.len(), 1, "no tab was made");
        let line = ws.panes[&now[0]].terminal.read(cx).initial_command().map(str::to_string).unwrap_or_default();
        assert!(line.contains("--name \"Beta\""), "the pane starts Beta: {line}");
        // The window remembers it: the folder's own memory and the one that any other folder and the next window take (`agent_for_new_thread`).
        assert_eq!(ws.projects.agents.latest(), Some("beta"), "the agent used last anywhere is Beta now");
        assert!(ws.projects.agents.saved().iter().any(|(_, agent)| agent == "beta"), "and it is in what the state file keeps");
    });
    // The row of the new Thread is the same row in the same order, with the lit tile moved: a tile never moves under the pointer when another is pressed.
    let (tiles, terminal) = tiles_of(cx, &ws, now[0]).expect("the new Thread is empty and has the tiles too");
    assert_eq!(tiles, [("Alpha".to_string(), false), ("Beta".to_string(), true)]);
    assert!(terminal);
}

#[gpui_kit::test]
fn the_lit_tile_is_the_threads_own_agent_and_a_press_on_it_changes_nothing(cx: &mut TestAppContext) {
    let home = TestHome::new("start-row-lit");
    let (_guard, handle, ws) = empty_thread(cx, &home, false);
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.agents = Default::default()));
    click(cx, handle, "chat-start-tile-alpha", "chat-start-tile-alpha");
    cx.run_until_parked();
    assert_eq!(leaves(cx, &ws), [THREAD], "the Thread is the same one");
    cx.update(|cx| assert_eq!(ws.read(cx).projects.agents.latest(), None, "nothing was chosen, so nothing is remembered"));
}

#[gpui_kit::test]
fn the_terminal_tile_makes_this_tab_a_shell_in_the_same_pane_and_folder(cx: &mut TestAppContext) {
    let home = TestHome::new("start-row-terminal");
    let (_guard, handle, ws) = empty_thread(cx, &home, false);
    click(cx, handle, "chat-start-tile-terminal", "chat-start-tile-terminal");
    cx.run_until_parked();
    let now = leaves(cx, &ws);
    assert_eq!(now.len(), 1, "the same pane, in the same place: {now:?}");
    let folder = home.project();
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!(ws.tabs.len(), 1, "no tab was made");
        assert!(!ws.panes.contains_key(&THREAD), "the old pane is gone");
        let terminal = ws.panes[&now[0]].terminal.read(cx);
        assert!(terminal.chat().is_none(), "a shell has no conversation");
        assert_eq!(terminal.cwd.as_deref(), Some(folder.as_path()), "the same folder");
    });
}

#[gpui_kit::test]
fn a_thread_that_has_said_something_has_no_row_and_nothing_is_drawn(cx: &mut TestAppContext) {
    let home = TestHome::new("start-row-said");
    let (_guard, handle, ws) = empty_thread(cx, &home, false);
    assert!(tiles_of(cx, &ws, THREAD).is_some());
    assert!(!spots(cx, handle, "chat-start-").is_empty(), "the empty Thread draws the row");
    says_something(cx, &ws);
    assert_eq!(tiles_of(cx, &ws, THREAD), None, "a Thread that has said something is no first screen: its list is the way, from the head and the model's menu");
    let drawn = spots(cx, handle, "chat-start-");
    assert!(drawn.is_empty(), "nothing is drawn: {:?}", drawn.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_manager_has_no_row(cx: &mut TestAppContext) {
    let home = TestHome::new("start-row-manager");
    let (_guard, _handle, ws) = empty_thread(cx, &home, false);
    cx.update(|cx| ws.update(cx, |ws, _| ws.session.set_manager(THREAD, true)));
    assert_eq!(tiles_of(cx, &ws, THREAD), None, "a Manager stays what it is: a choice for it is only ever answered with a line");
}

#[gpui_kit::test]
fn a_thread_on_another_computer_has_no_row(cx: &mut TestAppContext) {
    let home = TestHome::new("start-row-computer");
    let (_guard, _handle, ws) = empty_thread(cx, &home, true);
    assert_eq!(tiles_of(cx, &ws, THREAD), None, "a Thread on another computer is not switched from here");
}

#[gpui_kit::test]
fn the_row_keeps_what_it_found_of_the_agents_for_a_moment_and_looks_again_after_it(cx: &mut TestAppContext) {
    let home = TestHome::new("start-row-kept");
    let (_guard, _handle, ws) = empty_thread(cx, &home, false);
    let names = |cx: &mut TestAppContext| tiles_of(cx, &ws, THREAD).expect("the tiles").0.into_iter().map(|(name, _)| name).collect::<Vec<_>>();
    assert_eq!(names(cx), ["Alpha", "Beta"]);
    // The row is asked for at every frame, and the look at the agents is a few `stat` calls for each program of each of them: not made at every frame.
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.own_acp[1].command = "no-such-agent-anywhere-1f3a".to_string()));
    assert_eq!(names(cx), ["Alpha", "Beta"], "what was found a moment ago is kept");
    cx.update(|cx| ws.update(cx, |ws, _| ws.start_kept.borrow_mut().age(Duration::from_secs(2))));
    assert_eq!(names(cx), ["Alpha"], "and when the moment is over the row looks again: Beta's program is nowhere now and it has no tile");
}

//! The grid of agents in the room of an empty Thread (`chat_ui::start_grid`, `design29_new_tab_start_screen`, which took the place of design28's row) as the window gives it
//! and acts on it: the tiles are the agents that are here in an order that stays, a press on one, or Return on the one that has the ring, or a first letter typed with
//! the ring moved, switches THIS empty Thread in its place and the window remembers the agent for the next Thread (in any folder), the Terminal tile makes the tab a
//! shell, and a Thread that has said something, a Manager and a Thread on another computer have no grid. No agent runs: the panes are stand-ins whose session is closed,
//! and the catalogue is the config's own (`own_catalogue`: Alpha and Beta, whose program is `sh`, and Delta, whose program is nowhere).

use super::agent_door_tests::{begins_a_thread, window_of};
use super::agent_switch_tests::own_catalogue;
use super::popover_kit::{click, spots};
use super::*;
use crate::agent_sheet::test_home::TestHome;
use crate::chat::{Event as Said, How};
use gpui_kit::test::TestWindowExt as _;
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

/// What the grid of the Thread in `pane` says of itself (`grid | alpha lit ring | beta | terminal`), as a script reads it.
fn grid_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> Option<String> {
    cx.update(|cx| ws.read(cx).panes[&pane].chat.as_ref().and_then(|chat| chat.read(cx).start_describe(cx)))
}

/// What is in the field of the Thread in `pane`.
fn field_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> String {
    cx.update(|cx| ws.read(cx).panes[&pane].chat.as_ref().map(|chat| chat.read(cx).draft(cx)).unwrap_or_default())
}

/// The keyboard is in the field of the Thread that stands in `pane`, as it is the moment a new tab opens, and the frames are drawn.
fn keyboard_in(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, pane: PaneId) {
    cx.update_window(handle, |_, window, cx| {
        ws.update(cx, |ws, cx| ws.focus_pane(pane, window, cx));
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_tiles_of_an_empty_thread_are_the_agents_that_are_here_then_the_terminal_and_are_drawn_in_that_order(cx: &mut TestAppContext) {
    let home = TestHome::new("start-grid-tiles");
    let (_guard, handle, ws) = empty_thread(cx, &home, false);
    let (tiles, terminal) = tiles_of(cx, &ws, THREAD).expect("an empty Thread on this computer has the tiles");
    assert_eq!(tiles, [("Alpha".to_string(), true), ("Beta".to_string(), false)], "the agents that are here, the Thread's own marked: Delta's program is nowhere");
    assert!(terminal, "and the Terminal after them");
    let drawn = spots(cx, handle, "chat-start-");
    let at = |name: &str| drawn.get(name).copied().unwrap_or_else(|| panic!("{name} is drawn: {:?}", drawn.keys().collect::<Vec<_>>()));
    let (grid, alpha, beta, shell) = (at("chat-start-grid"), at("chat-start-tile-alpha"), at("chat-start-tile-beta"), at("chat-start-tile-terminal"));
    assert!(alpha[0] + alpha[2] <= beta[0] + 0.5 && beta[0] + beta[2] <= shell[0] + 0.5, "Alpha, Beta, Terminal, in one line: {alpha:?} {beta:?} {shell:?}");
    assert!(alpha[1] == beta[1] && beta[1] == shell[1] && alpha[1] >= grid[1] - 0.5, "{grid:?} {alpha:?} {beta:?} {shell:?}");
    assert!([alpha, beta, shell].iter().all(|tile| (tile[2] - 112.0).abs() <= 0.5 && (tile[3] - 96.0).abs() <= 0.5), "tiles of 112 by 96 where the window has room: {alpha:?}");
    assert!(!drawn.contains_key("chat-start-tile-delta"), "an agent that is not here has no tile");
    assert_eq!(grid_of(cx, &ws, THREAD).as_deref(), Some("grid | alpha lit ring | beta | terminal"), "the ring is on the Thread's own agent");
}

#[gpui_kit::test]
fn a_press_on_a_tile_switches_this_empty_thread_in_its_place_and_the_window_remembers_the_agent(cx: &mut TestAppContext) {
    let home = TestHome::new("start-grid-press");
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
    // The grid of the new Thread is the same grid in the same order, with the lit tile and the ring moved: a tile never moves under the pointer when another is pressed.
    let (tiles, terminal) = tiles_of(cx, &ws, now[0]).expect("the new Thread is empty and has the tiles too");
    assert_eq!(tiles, [("Alpha".to_string(), false), ("Beta".to_string(), true)]);
    assert!(terminal);
    assert_eq!(grid_of(cx, &ws, now[0]).as_deref(), Some("grid | alpha | beta lit ring | terminal"), "and the ring is on the new Thread's own agent, not where it was");
}

#[gpui_kit::test]
fn the_lit_tile_is_the_threads_own_agent_and_a_press_on_it_changes_nothing(cx: &mut TestAppContext) {
    let home = TestHome::new("start-grid-lit");
    let (_guard, handle, ws) = empty_thread(cx, &home, false);
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.agents = Default::default()));
    click(cx, handle, "chat-start-tile-alpha", "chat-start-tile-alpha");
    cx.run_until_parked();
    assert_eq!(leaves(cx, &ws), [THREAD], "the Thread is the same one");
    cx.update(|cx| assert_eq!(ws.read(cx).projects.agents.latest(), None, "nothing was chosen, so nothing is remembered"));
}

#[gpui_kit::test]
fn the_terminal_tile_makes_this_tab_a_shell_in_the_same_pane_and_folder(cx: &mut TestAppContext) {
    let home = TestHome::new("start-grid-terminal");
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
fn the_arrows_and_return_choose_with_the_keyboard_the_moment_a_tab_opens(cx: &mut TestAppContext) {
    let home = TestHome::new("start-grid-return");
    let (_guard, handle, ws) = empty_thread(cx, &home, false);
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.agents = Default::default()));
    keyboard_in(cx, handle, &ws, THREAD);
    // The ring starts on the Thread's agent, an arrow moves it and nothing is chosen yet: no Thread was made, nothing is remembered.
    assert_eq!(grid_of(cx, &ws, THREAD).as_deref(), Some("grid | alpha lit ring | beta | terminal"));
    cx.simulate_keystrokes(handle, "right");
    assert_eq!(grid_of(cx, &ws, THREAD).as_deref(), Some("grid | alpha lit | beta ring | terminal"));
    assert_eq!(leaves(cx, &ws), [THREAD]);
    cx.update(|cx| assert_eq!(ws.read(cx).projects.agents.latest(), None, "moving the ring chooses nothing"));
    // Return is the choice of the tile that has the ring, as a press on it is: this Thread, in its place, with the other agent, and the window remembers it.
    cx.simulate_keystrokes(handle, "enter");
    cx.run_until_parked();
    let now = leaves(cx, &ws);
    assert_eq!(now.len(), 1, "the same pane, in the same place: {now:?}");
    assert_ne!(now[0], THREAD, "the Thread is Beta's now");
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!(ws.tabs.len(), 1, "no tab was made");
        assert_eq!(ws.projects.agents.latest(), Some("beta"));
        assert!(ws.panes[&now[0]].terminal.read(cx).initial_command().is_some_and(|line| line.contains("--name \"Beta\"")), "the pane starts Beta");
    });
    assert_eq!(grid_of(cx, &ws, now[0]).as_deref(), Some("grid | alpha | beta lit ring | terminal"));
}

#[gpui_kit::test]
fn the_first_letter_goes_to_the_field_and_starts_the_thread_with_the_agent_that_has_the_ring(cx: &mut TestAppContext) {
    let _drafts = crate::scrollsave::use_test_draft_dir("start-grid-letter");
    let home = TestHome::new("start-grid-letter");
    let (_guard, handle, ws) = empty_thread(cx, &home, false);
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.agents = Default::default()));
    keyboard_in(cx, handle, &ws, THREAD);
    cx.simulate_keystrokes(handle, "right");
    assert_eq!(grid_of(cx, &ws, THREAD).as_deref(), Some("grid | alpha lit | beta ring | terminal"));
    // With the ring on Beta, a first letter starts the Thread with Beta: the Thread that stands there now has the letter in its field (what was in the old one is carried
    // over) and the keyboard, so the next letter is typed as ever.
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.type_text("f", window, cx))).unwrap();
    cx.run_until_parked();
    let now = leaves(cx, &ws);
    assert_eq!(now.len(), 1, "the same pane, in the same place: {now:?}");
    assert_ne!(now[0], THREAD, "the Thread is Beta's now");
    assert_eq!(field_of(cx, &ws, now[0]), "f", "the letter that began it is in the field of the new Thread, and is not lost");
    cx.update(|cx| assert_eq!(ws.read(cx).projects.agents.latest(), Some("beta"), "and it is remembered as a press would"));
    let keyboard = cx.update_window(handle, |_, window, cx| ws.read(cx).panes[&now[0]].chat.as_ref().is_some_and(|chat| chat.read(cx).focus.is_focused(window))).unwrap();
    assert!(keyboard, "the keyboard is in the new field");
}

#[gpui_kit::test]
fn a_letter_with_the_ring_where_it_began_is_only_a_letter(cx: &mut TestAppContext) {
    let _drafts = crate::scrollsave::use_test_draft_dir("start-grid-letter-same");
    let home = TestHome::new("start-grid-letter-same");
    let (_guard, handle, ws) = empty_thread(cx, &home, false);
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.agents = Default::default()));
    keyboard_in(cx, handle, &ws, THREAD);
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.type_text("h", window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(leaves(cx, &ws), [THREAD], "the ring is on the Thread's own agent: the Thread is the same one");
    assert_eq!(field_of(cx, &ws, THREAD), "h", "and the letter is in its field");
    cx.update(|cx| assert_eq!(ws.read(cx).projects.agents.latest(), None, "nothing was chosen, so nothing is remembered"));
}

#[gpui_kit::test]
fn a_thread_that_has_said_something_has_no_grid_and_nothing_is_drawn(cx: &mut TestAppContext) {
    let home = TestHome::new("start-grid-said");
    let (_guard, handle, ws) = empty_thread(cx, &home, false);
    assert!(tiles_of(cx, &ws, THREAD).is_some());
    assert!(!spots(cx, handle, "chat-start-").is_empty(), "the empty Thread draws the grid");
    says_something(cx, &ws);
    assert_eq!(tiles_of(cx, &ws, THREAD), None, "a Thread that has said something is no first screen: its list is the way, from the head and the model's menu");
    let drawn = spots(cx, handle, "chat-start-");
    assert!(drawn.is_empty(), "nothing is drawn: {:?}", drawn.keys().collect::<Vec<_>>());
    assert_eq!(grid_of(cx, &ws, THREAD), None, "and a script reads none");
}

#[gpui_kit::test]
fn a_manager_has_no_grid(cx: &mut TestAppContext) {
    let home = TestHome::new("start-grid-manager");
    let (_guard, _handle, ws) = empty_thread(cx, &home, false);
    cx.update(|cx| ws.update(cx, |ws, _| ws.session.set_manager(THREAD, true)));
    assert_eq!(tiles_of(cx, &ws, THREAD), None, "a Manager stays what it is: a choice for it is only ever answered with a line");
}

#[gpui_kit::test]
fn a_thread_on_another_computer_has_no_grid(cx: &mut TestAppContext) {
    let home = TestHome::new("start-grid-computer");
    let (_guard, _handle, ws) = empty_thread(cx, &home, true);
    assert_eq!(tiles_of(cx, &ws, THREAD), None, "a Thread on another computer is not switched from here");
}

#[gpui_kit::test]
fn the_grid_keeps_what_it_found_of_the_agents_for_a_moment_and_looks_again_after_it(cx: &mut TestAppContext) {
    let home = TestHome::new("start-grid-kept");
    let (_guard, _handle, ws) = empty_thread(cx, &home, false);
    let names = |cx: &mut TestAppContext| tiles_of(cx, &ws, THREAD).expect("the tiles").0.into_iter().map(|(name, _)| name).collect::<Vec<_>>();
    assert_eq!(names(cx), ["Alpha", "Beta"]);
    // The grid is asked for at every frame, and the look at the agents is a few `stat` calls for each program of each of them: not made at every frame.
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.own_acp[1].command = "no-such-agent-anywhere-1f3a".to_string()));
    assert_eq!(names(cx), ["Alpha", "Beta"], "what was found a moment ago is kept");
    cx.update(|cx| ws.update(cx, |ws, _| ws.start_kept.borrow_mut().age(Duration::from_secs(2))));
    assert_eq!(names(cx), ["Alpha"], "and when the moment is over the grid looks again: Beta's program is nowhere now and it has no tile");
}

//! The way back from the agent's own screen never takes a file that is not the Thread's (`fix333_walk_faults_and_wider_walks`, item 2: rows 4 and 5 of the report of
//! `build229_switch_random_walks`, `walk_found_04_gui.sh` and `walk_found_05_gui.sh`).
//!
//! The hooks of an agent name the session of its screen with the person's first word and never at its start, so a screen that was spoken in and has no session known is
//! looked for in the agent's files when it is switched to a Thread: the newest session of that agent in the folder, written to since the screen began. The random walks found
//! that guess taking a file that the person had never spoken in on that screen: the file of a side that was asked on the Thread, the Thread's own earlier session. What is
//! pinned here is what the guess leaves out, through a switch made as a person makes it: every session that a pane of the window was told of, and, in the matrix, a screen
//! that nothing was sent into (`switch_matrix_tests`, i3b). The file that was made before the program began is pinned in `sessions::live`'s tests (every file of a window
//! test is made within a moment of the others). The agent is a stand-in: the file is written by the test, as Claude Code writes it, into homes made for the test.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::switch_unwritten_tests::{Scene, command_of, folder, goes_back_to, homes_in, let_card_in, scene, screen_is_up, session_of, stand_in, stand_in_wrote, with};
use super::*;
use crate::chat;
use crate::sessions::{self, Product};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::path::Path;

/// The id of the fork that a side made: the stand-in's own name for it.
const FORK: &str = "claude-session-1-fork";

/// A window with two tabs: the screen of Claude Code in `root` in the first, as `pane`, that the person spoke in (a line was sent into it after it was in front) and that
/// nothing told the session of (its hooks are off); and an empty one in the second, `other`, which stands in for a side's Terminal, that no tab holds.
fn screen_and_a_tab(cx: &mut TestAppContext, pane: PaneId, other: PaneId, root: &Path) -> Scene {
    let root = root.to_path_buf();
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        let product = Product::Claude;
        ws.config.agents.push(crate::config::AgentConfig { name: product.name().to_string(), command: stand_in(product) });
        tab_of(&mut ws, &[pane], "work", window, cx);
        tab_of(&mut ws, &[other], "side", window, cx);
        ws.active = 0;
        screen_is_up(&ws, pane, product.key(), &root, cx);
        ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.sent_for_test(Duration::ZERO));
        ws
    })
}

/// The screen of `pane` is switched to a Thread: what was typed to start the Thread, and whether it says that it began anew.
fn show_thread(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) -> (String, bool) {
    with(cx, handle, workspace, |ws, window, cx| {
        ws.switch_form_with(pane, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        (command_of(ws, opening, cx), ws.panes[&opening].terminal.read(cx).began_anew())
    })
}

/// A screen that was spoken in, and the folder's only file is the fork of a side that was asked on the Thread, written after the screen began. `side_said_it`: the side's
/// Terminal said the fork's id (the `Hello` that every Thread says), and went away with its tab.
fn back_with_a_fork(cx: &mut TestAppContext, name: &str, pane: PaneId, side_said_it: bool) -> (String, bool) {
    let dir = folder(name);
    let (root, homes) = (dir.join("project"), homes_in(&dir));
    let _homes = sessions::homes_for_test(homes.clone());
    let (_guard, handle, workspace) = screen_and_a_tab(cx, pane, pane + 1, &root);
    with(cx, handle, &workspace, |ws, window, cx| {
        if side_said_it {
            ws.panes[&(pane + 1)].terminal.update(cx, |terminal, cx| {
                let hello = chat::Event::Hello { who: "Claude Code".into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some(FORK.to_string()) };
                terminal.hears(&[chat::Event::Reset, hello], cx);
            });
            ws.close_pane_of_test(pane + 1, window, cx);
        }
    });
    stand_in_wrote(&homes, &root, Product::Claude, FORK, 1);
    let found = show_thread(cx, handle, &workspace, pane);
    let _ = std::fs::remove_dir_all(&dir);
    found
}

#[gpui_kit::test]
fn a_file_that_a_side_made_is_not_the_screens_though_it_is_the_newest_and_one_that_nobody_said_is(cx: &mut TestAppContext) {
    // The side was asked on the Thread, its fork wrote a file, and the Thread was switched to the agent's screen and spoken in: the Thread that comes back begins anew.
    let (typed, anew) = back_with_a_fork(cx, "guess-fork-said", 2100, true);
    assert!(!goes_back_to(&typed, FORK) && anew, "the side's fork was taken for the screen's session: typed {typed:?}, and begins anew: {anew}");
    // The same file that no Thread said is the screen's own, as it was before: it is the one that the agent made when the person spoke.
    let (typed, anew) = back_with_a_fork(cx, "guess-fork-unsaid", 2200, false);
    assert!(goes_back_to(&typed, FORK) && !anew, "a file that nobody said was not found: typed {typed:?}, and begins anew: {anew}");
}

#[gpui_kit::test]
fn the_tabs_earlier_session_is_not_the_screens_though_the_agent_filed_it_while_the_screen_was_up(cx: &mut TestAppContext) {
    let dir = folder("guess-earlier");
    let (root, homes) = (dir.join("project"), homes_in(&dir));
    let _homes = sessions::homes_for_test(homes.clone());
    let session = session_of(Product::Claude);
    // The Thread of the tab, in a session that the agent has filed no file of (nothing was asked in it): the Thread said it, so it is noted.
    let (_guard, handle, workspace) = scene(cx, 2300, Product::Claude, &session, &root);
    assert!(sessions::said_ids().contains(&session), "the Thread said its session, and it is not noted");
    // Show Terminal: the screen begins anew, and the person speaks in it.
    let screen = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(2300, None, false, window, cx);
        let screen = ws.tabs[0].focused;
        screen_is_up(ws, screen, Product::Claude.key(), &root, cx);
        let_card_in(ws, screen, Duration::from_millis(400));
        ws.watch_switch(screen, cx);
        ws.panes.get_mut(&screen).expect("the pane").switching = None;
        ws.panes[&screen].terminal.update(cx, |terminal, _| terminal.sent_for_test(Duration::ZERO));
        screen
    });
    // The agent of the first Thread files its session now, a turn that went on in it, and the screen has no file that anybody knows: the folder holds the tab's earlier
    // session only, and that is not the screen's.
    stand_in_wrote(&homes, &root, Product::Claude, &session, 1);
    let (typed, anew) = show_thread(cx, handle, &workspace, screen);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!goes_back_to(&typed, &session) && anew, "the tab's earlier session was taken for the screen's: typed {typed:?}, and begins anew: {anew}");
}

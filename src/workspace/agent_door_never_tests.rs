//! What the doors to the settings of an agent, over the agent's own screen, must NEVER do (a door only asks for the page: the owner chose that way, 2026-10-21; Codex's page has controls
//! that write since his later word, and a door never presses one): write a byte of a file of any agent or make a folder for it, add a pane or a tab, run a program in a pane, or ask for
//! anything over a pane that has no agent in front of it. The Thread's side is `chat_ui::window_tests::agent_sheet_never`, and the readers' is `agent_sheet::never_tests`. The files are a
//! throwaway home's; the panes are stand-ins whose session is closed.

use super::agent_door_tests::{menu_of, press_settings_line, screen_sheet, settings_asked, window_of};
use super::*;
use crate::agent_sheet::test_home::TestHome;
use gpui_kit::TestAppContext;

const PANE: PaneId = 81;

#[gpui_kit::test]
fn the_line_over_the_screen_of_each_agent_that_has_one_asks_for_its_page_writes_nothing_starts_nothing_and_adds_no_pane_or_tab(cx: &mut TestAppContext) {
    let home = TestHome::of_all_seven("door-never");
    let before = home.snapshot();
    // The program that runs in the pane, as its own name says it, and the key of the agent whose page is asked for: Claude Code, Codex, Cursor Agent, OpenCode and pi have a screen.
    for (program, key) in [("claude", "claude"), ("codex", "codex"), ("cursor-agent", "cursor"), ("opencode", "opencode"), ("pi", "pi")] {
        let (_guard, handle, workspace) = window_of(cx, &home, &[(PANE, program)], false);
        let (asked, _listening) = settings_asked(cx, &workspace);
        let counts = |cx: &mut TestAppContext| {
            cx.update_window(handle, |_, _, cx| {
                let ws = workspace.read(cx);
                (ws.panes.len(), ws.tabs.len(), ws.panes[&PANE].terminal.read(cx).process.clone())
            })
            .unwrap()
        };
        let at_first = counts(cx);
        assert_eq!(at_first, (1, 1, Some(program.to_string())));

        press_settings_line(cx, handle, &workspace, PANE);
        assert_eq!(*asked.borrow(), [key], "{program}: the line asked for the page of its agent, and for nothing else");
        assert!(screen_sheet(cx, handle, &workspace, PANE).is_none(), "{program}: and no sheet opened over the screen");

        assert_eq!(counts(cx), at_first, "{program}: no pane was added, no tab, and the program in the pane is the one that was there");
        assert_eq!(home.snapshot(), before, "{program}: a file or a folder of the home was written, made or taken away");
    }
}

#[gpui_kit::test]
fn a_pane_that_has_no_agent_in_front_of_it_has_no_line_to_press_and_no_page_is_asked_for_it(cx: &mut TestAppContext) {
    let home = TestHome::of_all_seven("door-never-none");
    let before = home.snapshot();
    // A shell, a program that is not an agent, and an agent of the catalogue that is not one of the nine that have a card (Goose). Gemini CLI and
    // dsh were the example here before `fix16_agent_dsh_gemini` gave them a screen of their own: their screens have the line now.
    for program in ["zsh", "vim", "goose"] {
        let (_guard, handle, workspace) = window_of(cx, &home, &[(PANE, program)], false);
        let (asked, _listening) = settings_asked(cx, &workspace);
        cx.update_window(handle, |_, _, cx| {
            let ws = workspace.read(cx);
            let (says, keys) = menu_of(ws, PANE, cx);
            assert!(!keys.contains(&"agent-settings".to_string()), "{program}: no line: {says} {keys:?}");
            // The way in that is left is a call that the window does not make for a pane like this, and it opens nothing.
            assert_eq!(ws.omp_screen_door(PANE, cx), None, "{program}: no door");
        })
        .unwrap();
        cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.toggle_omp_door(PANE, window, cx))).unwrap();
        assert!(screen_sheet(cx, handle, &workspace, PANE).is_none(), "{program}: nothing opened");
        assert!(asked.borrow().is_empty(), "{program}: and no page was asked for: {:?}", asked.borrow());
        cx.update_window(handle, |_, _, cx| assert_eq!(workspace.read(cx).panes.len(), 1)).unwrap();
    }
    assert_eq!(home.snapshot(), before);
}

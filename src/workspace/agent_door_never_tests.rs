//! What the doors to the sheet of an agent's settings, over the agent's own screen, must NEVER do (the sheet only reads: the owner chose
//! that way, 2026-10-21; Codex's page has controls that write since his later word, and a door never presses one): write a byte of a file
//! of any agent or make a folder for it, add a pane or a tab, run a program in a pane, or open a sheet over a pane that has no agent in front
//! of it. The Thread's side is `chat_ui::window_tests::agent_sheet_never`, and the
//! readers' is `agent_sheet::never_tests`. The files are a throwaway home's; the panes are stand-ins whose session is closed.

use super::agent_door_tests::{esc, menu_of, press_settings_line, screen_sheet, window_of};
use super::popover_kit::click;
use super::*;
use crate::agent_sheet::test_home::TestHome;
use gpui_kit::TestAppContext;

const PANE: PaneId = 81;

#[gpui_kit::test]
fn the_sheet_over_the_screen_of_each_agent_that_has_one_writes_nothing_starts_nothing_and_adds_no_pane_or_tab(cx: &mut TestAppContext) {
    let home = TestHome::of_all_seven("door-never");
    let before = home.snapshot();
    // The program that runs in the pane, as its own name says it: Claude Code, Codex, Cursor Agent, OpenCode and pi have a screen.
    for program in ["claude", "codex", "cursor-agent", "opencode", "pi"] {
        let (_guard, handle, workspace) = window_of(cx, &home, &[(PANE, program)], false);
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
        assert!(screen_sheet(cx, handle, &workspace, PANE).is_some(), "{program}: the line opened the sheet");
        // The folder is shown by the Finder and the sheet stays; the file is opened by the Mac and the sheet goes.
        click(cx, handle, "agent-open-", "agent-open-folder");
        assert!(screen_sheet(cx, handle, &workspace, PANE).is_some(), "{program}: the sheet stays while the Finder shows the folder");
        click(cx, handle, "agent-open-", "agent-open-file");
        assert!(screen_sheet(cx, handle, &workspace, PANE).is_none(), "{program}: the sheet goes when the file is opened");
        press_settings_line(cx, handle, &workspace, PANE);
        assert!(screen_sheet(cx, handle, &workspace, PANE).is_some(), "{program}: and it opens again");
        esc(cx, handle);
        assert!(screen_sheet(cx, handle, &workspace, PANE).is_none(), "{program}: Esc puts it away");

        assert_eq!(counts(cx), at_first, "{program}: no pane was added, no tab, and the program in the pane is the one that was there");
        assert_eq!(home.snapshot(), before, "{program}: a file or a folder of the home was written, made or taken away");
    }
}

#[gpui_kit::test]
fn a_pane_that_has_no_agent_in_front_of_it_has_no_line_to_press_and_no_sheet_is_made_for_it(cx: &mut TestAppContext) {
    let home = TestHome::of_all_seven("door-never-none");
    let before = home.snapshot();
    // A shell, a program that is not an agent, and an agent of the catalogue that is not one of the nine that have a card (Goose). Gemini CLI and
    // dsh were the example here before `fix16_agent_dsh_gemini` gave them a screen of their own: their screens have the line now.
    for program in ["zsh", "vim", "goose"] {
        let (_guard, handle, workspace) = window_of(cx, &home, &[(PANE, program)], false);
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
        cx.update_window(handle, |_, _, cx| assert_eq!(workspace.read(cx).panes.len(), 1)).unwrap();
    }
    assert_eq!(home.snapshot(), before);
}

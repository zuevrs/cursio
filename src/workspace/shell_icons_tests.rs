//! The strip and the list of tabs draw a pane that has no agent in it as the picture of its program or, with `shell_icons = plain`, as one quiet
//! prompt (`build117` t5): what the setting changes in a window, what it leaves (an agent's logo, a mark a person gave, the pane that has an agent
//! beside one that has none), and that a change of the file while the window is open is followed. The table of the pictures is
//! `program_tiles_tests.rs` and the tile as a function is `mark/shell_icons_tests.rs`. A window of GPUI's test platform with stand-in panes.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::config::ShellIcons;
use crate::mark::programs;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::{AnyWindowHandle, TestAppContext};

// Numbers that no other test gives a pane: what the window knows of an agent is kept for each number for the whole run.
const PANE: PaneId = 9601;
const OTHER: PaneId = 9602;

/// Puts the setting back to what a window that has been told nothing has, whatever happens in the test.
struct Drawn;

impl Drop for Drawn {
    fn drop(&mut self) {
        mark::set_shell_icons(ShellIcons::Drawn);
    }
}

fn picture(face: &widgets::Face) -> String {
    match face {
        widgets::Face::Glyph(path) | widgets::Face::Logo(path) => path.to_string(),
        widgets::Face::Initials(letters) => format!("initials {letters}"),
    }
}

fn tab_with(cx: &mut TestAppContext, panes: &'static [PaneId]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, panes, "work", window, cx);
        ws
    })
}

fn run_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, program: Option<&str>) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.process = program.map(str::to_string));
    });
}

fn with_an_agent(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, _| {
            terminal.status = Some(PaneStatus {
                state: AgentState::Working,
                message: None,
                serial: 1,
                task: None,
                activity: None,
                agent: Some("claude".to_string()),
                subagents: Vec::new(),
                session: None,
                doing: None,
            })
        });
    });
}

fn list_picture(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    cx.update(|cx| picture(&workspace.read(cx).sidebar_rows(cx).remove(0).face))
}

fn strip_pictures(cx: &mut TestAppContext, workspace: &Entity<Workspace>, leaves: &[PaneId]) -> Vec<String> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.badges_told_by_program(leaves, &ws.agents(cx), cx).iter().map(|badge| picture(&badge.face)).collect()
    })
}

#[gpui_kit::test]
fn a_window_that_has_been_told_nothing_draws_the_program_and_plain_draws_the_prompt_in_the_strip_and_in_the_list(cx: &mut TestAppContext) {
    let _back = Drawn;
    let (_guard, _handle, workspace) = tab_with(cx, &[PANE]);
    for (program, drawn) in [("cargo", programs::CRATE), ("tmux", programs::PANES), ("kubectl", programs::HELM), ("node", assets::HEXAGON), ("nvim", assets::FILE_CODE)] {
        run_in(cx, &workspace, PANE, Some(program));
        assert_eq!(list_picture(cx, &workspace), drawn, "{program}: the list, as it always was");
        assert_eq!(strip_pictures(cx, &workspace, &[PANE]), [drawn], "{program}: the strip");
        mark::set_shell_icons(ShellIcons::Plain);
        assert_eq!(list_picture(cx, &workspace), assets::PROMPT, "{program}: the list with plain");
        assert_eq!(strip_pictures(cx, &workspace, &[PANE]), [assets::PROMPT], "{program}: the strip with plain");
        mark::set_shell_icons(ShellIcons::Drawn);
    }
}

#[gpui_kit::test]
fn plain_leaves_the_logo_of_an_agent_and_a_mark_a_person_gave_and_is_the_prompt_for_the_pane_beside_them(cx: &mut TestAppContext) {
    let _back = Drawn;
    let (_guard, _handle, workspace) = tab_with(cx, &[PANE, OTHER]);
    run_in(cx, &workspace, PANE, Some("kubectl"));
    with_an_agent(cx, &workspace, PANE);
    run_in(cx, &workspace, OTHER, Some("cargo"));
    let drawn = strip_pictures(cx, &workspace, &[PANE, OTHER]);
    assert!(drawn[0].contains("logo-claude") && drawn[1] == programs::CRATE, "{drawn:?}");
    mark::set_shell_icons(ShellIcons::Plain);
    let plain = strip_pictures(cx, &workspace, &[PANE, OTHER]);
    assert_eq!(plain, [drawn[0].clone(), assets::PROMPT.to_string()], "the agent keeps its logo and the other pane has the prompt");
    // A person marked the second pane: its picture is its own, with either setting.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.panes.get_mut(&OTHER).expect("the pane").mark = crate::mark::Mark::parse("coral:rocket")));
    let marked = strip_pictures(cx, &workspace, &[OTHER]);
    assert_ne!(marked, [assets::PROMPT], "the mark has a picture of its own");
    mark::set_shell_icons(ShellIcons::Drawn);
    assert_eq!(strip_pictures(cx, &workspace, &[OTHER]), marked, "the same with drawn");
}

#[gpui_kit::test]
fn the_head_of_a_pane_and_the_tab_agree_with_either_setting(cx: &mut TestAppContext) {
    let _back = Drawn;
    let (_guard, _handle, workspace) = tab_with(cx, &[PANE]);
    run_in(cx, &workspace, PANE, Some("cargo"));
    for icons in [ShellIcons::Drawn, ShellIcons::Plain] {
        mark::set_shell_icons(icons);
        cx.update(|cx| {
            let ws = workspace.read(cx);
            let agents = ws.agents(cx);
            let process = ws.panes[&PANE].terminal.read(cx).process.clone();
            let head = mark::head_tile(ws.badges(&[PANE], &agents).first(), process.as_deref()).face;
            let strip = ws.badges_told_by_program(&[PANE], &agents, cx);
            assert_eq!(picture(&head), picture(&strip[0].face), "{icons:?}");
        });
    }
}

#[gpui_kit::test]
fn a_file_that_changes_while_the_window_is_open_changes_what_the_tab_draws(cx: &mut TestAppContext) {
    let _back = Drawn;
    let (_guard, _handle, workspace) = tab_with(cx, &[PANE]);
    run_in(cx, &workspace, PANE, Some("cargo"));
    assert_eq!(list_picture(cx, &workspace), programs::CRATE);
    // The shell, which reads the file, tells the marks first and the window after it, as `Shell::apply_config` does.
    let plain = crate::config::Config { shell_icons: ShellIcons::Plain, ..crate::config::Config::default() };
    mark::set_shell_icons(plain.shell_icons);
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&plain, cx)));
    assert_eq!(list_picture(cx, &workspace), assets::PROMPT, "the row shows the prompt as the file now says");
    let back = crate::config::Config::default();
    mark::set_shell_icons(back.shell_icons);
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&back, cx)));
    assert_eq!(list_picture(cx, &workspace), programs::CRATE, "and the program again when it says drawn");
}

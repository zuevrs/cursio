//! The tile of a tab for a pane that has no agent in it is the picture of the program in front of the pane, in the vertical list and for the
//! strip (build101 t1), and a tile that an agent or a person gave to the pane stays whatever runs in front. A window of GPUI's test platform
//! with stand-in panes; the program of a pane is set as the terminal hears it from the system.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::mark::programs;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::{AnyWindowHandle, TestAppContext};

const PANE: PaneId = 61;
const OTHER: PaneId = 62;

fn picture(face: &widgets::Face) -> String {
    match face {
        widgets::Face::Glyph(path) | widgets::Face::Logo(path) => path.to_string(),
        widgets::Face::Initials(letters) => format!("initials {letters}"),
    }
}

/// A window with one tab of these stand-in panes.
fn tab_with(cx: &mut TestAppContext, panes: &'static [PaneId]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, panes, "work", window, cx);
        ws
    })
}

/// The program of a pane changes, as the terminal learns it from the system.
fn run_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, program: Option<&str>) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.process = program.map(str::to_string));
    });
}

/// The picture that the first row of the vertical list draws.
fn list_picture(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    cx.update(|cx| picture(&workspace.read(cx).sidebar_rows(cx).remove(0).face))
}

/// The pictures that the strip asks for, the first pane first.
fn strip_pictures(cx: &mut TestAppContext, workspace: &Entity<Workspace>, leaves: &[PaneId]) -> Vec<String> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.badges_told_by_program(leaves, &ws.agents(cx), cx).iter().map(|badge| picture(&badge.face)).collect()
    })
}

fn at_work() -> PaneStatus {
    PaneStatus {
        state: AgentState::Working,
        message: None,
        serial: 1,
        task: None,
        activity: None,
        agent: Some("claude".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

#[gpui_kit::test]
fn the_list_tells_a_pane_by_the_program_in_front_of_it_and_goes_back_to_the_prompt_when_it_ends(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = tab_with(cx, &[PANE]);
    // Nothing is known of the pane yet, and a shell is no program of the table: the prompt, as every tab had.
    assert_eq!(list_picture(cx, &workspace), assets::PROMPT);
    run_in(cx, &workspace, PANE, Some("zsh"));
    assert_eq!(list_picture(cx, &workspace), assets::PROMPT);
    // A program of the table, as it is typed: its name, a capital, a path, a wrapper in front.
    for (program, want) in [
        ("kubectl", programs::HELM),
        ("tmux", programs::PANES),
        ("Docker", programs::CONTAINER),
        ("/usr/local/bin/cargo", programs::CRATE),
        ("sudo make", programs::HAMMER),
        ("htop", programs::BARS),
        // What had a picture before the table is still the same.
        ("nvim", assets::FILE_CODE),
        ("git", assets::GIT_BRANCH),
    ] {
        run_in(cx, &workspace, PANE, Some(program));
        assert_eq!(list_picture(cx, &workspace), want, "{program}");
    }
    // The program ends, and a name that no table has is the prompt again.
    run_in(cx, &workspace, PANE, Some("ls"));
    assert_eq!(list_picture(cx, &workspace), assets::PROMPT);
    run_in(cx, &workspace, PANE, Some("tmux"));
    run_in(cx, &workspace, PANE, None);
    assert_eq!(list_picture(cx, &workspace), assets::PROMPT, "nothing in front is the prompt");
}

/// The name that a pane holds is what `procinfo::friendly_name` makes of the arguments of its program, and the tile looks its picture up by that
/// name: a program that only passes a command through has to reach the tile as the command (b542). The test above gives the tile a whole line
/// (`sudo make`), which no system gives; this one gives it what the system's own reading of the arguments makes.
#[gpui_kit::test]
fn the_tile_of_a_pane_that_runs_a_command_through_a_wrapper_is_the_commands_when_the_name_is_read_from_its_arguments(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = tab_with(cx, &[PANE]);
    for (line, want) in [
        (&["sudo", "kubectl", "get", "pods"][..], programs::HELM),
        (&["sudo", "-u", "root", "tmux"], programs::PANES),
        (&["env", "FOO=1", "cargo", "build"], programs::CRATE),
        (&["caffeinate", "-i", "make"], programs::HAMMER),
        (&["sudo", "-E", "nvim", "notes.md"], assets::FILE_CODE),
        // A wrapper that has nothing after it (`sudo -i`), and one with an option that is not known, are what they were: no picture of the table.
        (&["sudo", "-i"], assets::PROMPT),
        (&["sudo", "--strange", "root", "kubectl"], assets::PROMPT),
    ] {
        let args: Vec<String> = line.iter().map(|word| (*word).to_string()).collect();
        let name = crate::procinfo::friendly_name(&args, line[0]);
        run_in(cx, &workspace, PANE, Some(&name));
        assert_eq!(list_picture(cx, &workspace), want, "{line:?} is held as {name:?}");
        // The strip asks for the same picture, and the head of the pane draws it.
        assert_eq!(strip_pictures(cx, &workspace, &[PANE]), [want], "{line:?}");
    }
}

#[gpui_kit::test]
fn the_strip_asks_for_the_picture_of_each_pane_of_a_tab_and_the_head_of_the_pane_says_the_same(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = tab_with(cx, &[PANE, OTHER]);
    run_in(cx, &workspace, PANE, Some("kubectl"));
    run_in(cx, &workspace, OTHER, Some("terraform"));
    assert_eq!(strip_pictures(cx, &workspace, &[PANE, OTHER]), [programs::HELM, programs::BLOCKS]);
    run_in(cx, &workspace, OTHER, Some("zsh"));
    assert_eq!(strip_pictures(cx, &workspace, &[PANE, OTHER]), [programs::HELM, assets::PROMPT]);
    // The tile that the head of a pane draws is made from the same badge and the same program: the strip and the head agree.
    cx.update(|cx| {
        let ws = workspace.read(cx);
        let agents = ws.agents(cx);
        for pane in [PANE, OTHER] {
            let process = ws.panes[&pane].terminal.read(cx).process.clone();
            let head = mark::head_tile(ws.badges(&[pane], &agents).first(), process.as_deref()).face;
            let strip = ws.badges_told_by_program(&[pane], &agents, cx);
            assert_eq!(picture(&head), picture(&strip[0].face), "pane {pane}");
        }
    });
    // A pane that is not in the window has no tile, and nothing is asked of it.
    assert_eq!(strip_pictures(cx, &workspace, &[PANE, 999]), [programs::HELM]);
}

#[gpui_kit::test]
fn a_tile_that_a_person_gave_or_an_agent_has_stays_whatever_runs_in_front(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = tab_with(cx, &[PANE, OTHER]);
    // A person marked the first pane: its picture and its colour are the pane's, and a program that has a picture of its own does not take them.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.panes.get_mut(&PANE).expect("the pane").mark = crate::mark::Mark::parse("coral:rocket")));
    let marked = strip_pictures(cx, &workspace, &[PANE]);
    assert_ne!(marked, [assets::PROMPT], "the mark has a picture of its own");
    for program in ["kubectl", "tmux", "zsh"] {
        run_in(cx, &workspace, PANE, Some(program));
        assert_eq!(strip_pictures(cx, &workspace, &[PANE]), marked, "{program}");
    }
    // An agent is in the second: it has its logo, and kubectl in front of it does not change that, for the mark belongs to the pane.
    run_in(cx, &workspace, OTHER, Some("claude"));
    cx.update(|cx| workspace.read(cx).panes[&OTHER].terminal.clone().update(cx, |terminal, _| terminal.status = Some(at_work())));
    let logo = strip_pictures(cx, &workspace, &[OTHER]);
    assert!(logo[0].contains("logo-claude"), "{logo:?}");
    run_in(cx, &workspace, OTHER, Some("kubectl"));
    assert_eq!(strip_pictures(cx, &workspace, &[OTHER]), logo);
    // Both in one tab, as the strip asks for them: the program of the one does not leak into the other.
    assert_eq!(strip_pictures(cx, &workspace, &[PANE, OTHER]), [marked[0].clone(), logo[0].clone()]);
}

//! dsh's row in the palette and in the door of a hand-off, in a window on this Mac and in one on another Computer
//! (`fix25_dsh_palette_remote`). `agents::available` is told where the window is (`Workspace::machine`): dsh's screen is the `tui` profile,
//! a folder on the disk of the computer where dsh runs, and a window on another Computer cannot look into that disk from here. So the
//! palette offers dsh's Terminal (`⌥↵`) only in a window on this Mac, where this Mac's profile is made, and a window on
//! another Computer offers its Thread only, whatever this Mac has; every other agent is as it was in both, the form that its row opens in apart
//! (a window on this Mac lists it in the form its person chose, `agents::opening_in`, and one on another Computer keeps the table's). The home of dsh is a folder made
//! for the test (`vendors::dsh::TestHome`), never the home of the person who runs it, and the programs of this Mac are given, never read.

use super::*;
use crate::palette::Choice;
use crate::sessions::Product;
use crate::vendors::dsh::screen_command;
use crate::testkit::vendors::dsh::TestHome;
use gpui_kit::{AnyWindowHandle, TestAppContext};

use super::super::door_tests::{quiet_workspace, tab_of};
use super::super::popover_kit::window;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window on this Mac with one tab, whose Mac has these programs (or all that any agent needs, when `programs` is empty).
fn scene(cx: &mut TestAppContext, programs: &[&str]) -> Scene {
    let programs: Vec<String> = programs.iter().map(|program| program.to_string()).collect();
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[81], "dsh", window, cx);
        ws.active = 0;
        ws.found = if programs.is_empty() {
            ws.candidates.iter().flat_map(|agent| agent.programs()).map(str::to_string).collect()
        } else {
            programs.into_iter().collect()
        };
        ws
    })
}

/// The window is on another computer (its panes are over there; this Mac's `profiles/` says nothing of its dsh).
fn is_far(cx: &mut TestAppContext, workspace: &Entity<Workspace>) {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.machine = Some("devbox".to_string());
            cx.notify();
        })
    });
}

/// The rows of the agents that the palette of the window lists, in its order.
fn agent_rows(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<Agent> {
    cx.update(|cx| workspace.read(cx).palette_entries(cx))
        .into_iter()
        .filter_map(|entry| match entry.choice {
            Choice::Agent(agent) => Some(agent),
            _ => None,
        })
        .collect()
}

fn dsh_row(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Agent {
    agent_rows(cx, workspace).into_iter().find(|agent| agent.name == "dsh").expect("dsh is in the palette")
}

#[gpui_kit::test]
fn the_palette_of_a_window_on_this_mac_offers_dsh_with_its_screen_and_one_on_another_computer_offers_its_thread_only(cx: &mut TestAppContext) {
    let home = TestHome::new("palette-far");
    home.make_the_screen();
    let (_guard, _handle, workspace) = scene(cx, &["dsh", "npx"]);
    // On this Mac, where the profile is made: `↵` starts the Thread, and `⌥↵` (the other form of the row, `run_choice`) types the screen,
    // which is `dsh --profile tui` and never the bare program.
    let here = dsh_row(cx, &workspace);
    assert_eq!(here.other_form().map(|other| other.command), Some(screen_command()));
    assert_eq!(here.shown(), "Thread  \u{b7}  dsh --profile acp");
    // On another Computer, whatever this Mac has: its Thread, and no other form to go to.
    is_far(cx, &workspace);
    let there = dsh_row(cx, &workspace);
    assert_eq!(there.other_form(), None, "no screen is typed on a computer whose profile is not seen");
    assert_eq!((there.twin.as_deref(), there.shown()), (None, "Thread  \u{b7}  dsh --profile acp".to_string()));
    assert_eq!(there.command, here.command, "the Thread is the same");
}

#[gpui_kit::test]
fn where_this_mac_has_no_profile_the_palette_offers_dsh_as_its_thread_only_in_both_windows(cx: &mut TestAppContext) {
    let _home = TestHome::new("palette-far-none");
    let (_guard, _handle, workspace) = scene(cx, &["dsh", "npx"]);
    assert_eq!(dsh_row(cx, &workspace).other_form(), None);
    is_far(cx, &workspace);
    assert_eq!(dsh_row(cx, &workspace).other_form(), None);
}

#[gpui_kit::test]
fn every_other_agent_of_the_palette_is_the_same_in_a_window_on_another_computer_and_only_dsh_differs(cx: &mut TestAppContext) {
    let home = TestHome::new("palette-far-others");
    home.make_the_screen();
    let (_guard, _handle, workspace) = scene(cx, &[]);
    let here = agent_rows(cx, &workspace);
    is_far(cx, &workspace);
    let there = agent_rows(cx, &workspace);
    assert!(here.len() > 10 && here.iter().any(|agent| agent.name == "Claude Code" && agent.twin.is_some()), "{}", here.len());
    assert_eq!(here.iter().map(|agent| &agent.name).collect::<Vec<_>>(), there.iter().map(|agent| &agent.name).collect::<Vec<_>>());
    // A window on this Mac lists each agent in the form its person chose for it to open in (`agents::opening_in`), and one on another computer keeps the table's form, which that person chose
    // nothing for. The far rows are put in the person's form before they are compared, and then only dsh differs, by its screen.
    let config = cx.update(|cx| workspace.read(cx).config.clone());
    let differ: Vec<&str> = here
        .iter()
        .zip(&there)
        .filter(|(mine, far)| **mine != crate::agents::opening_in(&config, (**far).clone()))
        .map(|(mine, _)| mine.name.as_str())
        .collect();
    assert_eq!(differ, ["dsh"]);
}

#[gpui_kit::test]
fn the_door_of_a_hand_off_lists_the_same_agents_in_a_window_on_another_computer_and_hands_to_dsh_as_its_thread(cx: &mut TestAppContext) {
    let home = TestHome::new("handoff-far");
    home.make_the_screen();
    let (_guard, _handle, workspace) = scene(cx, &[]);
    let targets = |cx: &mut TestAppContext, workspace: &Entity<Workspace>| cx.update(|cx| workspace.read(cx).hand_off_targets(None));
    let here = targets(cx, &workspace);
    is_far(cx, &workspace);
    let there = targets(cx, &workspace);
    assert_eq!(here, there, "what a session is handed to does not change with where the window is: dsh is given its Thread in both");
    let dsh = there.iter().find(|target| target.product == Product::Dsh).expect("dsh is a target");
    assert!(dsh.chat && dsh.command.ends_with("-- dsh --profile acp"), "{dsh:?}");
}

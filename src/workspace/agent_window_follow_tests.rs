//! A window that holds an agent taken out of another window is a window of the app: what the settings say, and the side the system is on, reach it as they reach the first window. The shell
//! tells the windows it holds, and these are no part of its list (`Workspace::follow_in_agent_windows`), so a look that was changed while an agent was out stood as it was in the window of
//! the agent until the agent came back. The size of the letters (a zoom) is the same: it goes to the other windows of the shell's list, and to the windows of agents by the window they
//! came from.

use super::agent_window_move_tests::{five_tabs, move_it, seat_of, three_tabs};
use super::*;
use crate::config::ThemeChoice;
use crate::theme::Appearance;
use gpui_kit::TestAppContext;

fn worn(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> &'static str {
    workspace.read_with(cx, |ws, _| ws.theme.scheme)
}

#[gpui_kit::test]
fn a_theme_chosen_while_an_agent_is_out_in_a_window_of_its_own_is_worn_there_too(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    assert!(move_it(cx, handle, &first, 2), "the agent is out");
    let (_agent_handle, agent) = seat_of(cx, &first, 2);
    let old = first.read_with(cx, |ws, _| ws.config.clone());
    let new = Config { theme: ThemeChoice::from_word("nord"), tabs_fill: !old.tabs_fill, ..old.clone() };
    // What the shell does when the settings changed: the window that it holds takes them up, and then the windows that hold an agent of it.
    handle
        .update(cx, |_, window, cx| {
            first.update(cx, |ws, cx| {
                ws.apply_config(&new, cx);
                ws.choose_theme(new.theme, window, cx);
                ws.follow_in_agent_windows(&old, &new, cx);
            })
        })
        .expect("the first window is open");
    cx.run_until_parked();
    assert_eq!(worn(cx, &first), "nord");
    assert_eq!(worn(cx, &agent), "nord", "the window of the agent wears the look that was chosen");
    assert_eq!(agent.read_with(cx, |ws, _| ws.config.tabs_fill), new.tabs_fill, "and keeps the options that were changed");
}

#[gpui_kit::test]
fn the_system_turning_dark_while_an_agent_is_out_reaches_the_window_of_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    assert!(move_it(cx, handle, &first, 2), "the agent is out");
    let (agent_handle, agent) = seat_of(cx, &first, 2);
    let config = Config { theme_light: ThemeChoice::from_word("solarized-light"), theme_dark: ThemeChoice::from_word("nord"), ..Config::default() };
    // Both windows are in `auto` with the person's two looks, as the shell leaves a window after the file said so.
    for (window_handle, workspace) in [(handle, &first), (agent_handle, &agent)] {
        workspace.update(cx, |ws, cx| ws.apply_config(&config, cx));
        window_handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.choose_theme(config.theme, window, cx))).expect("the window is open");
    }
    assert_eq!(worn(cx, &agent), "solarized-light", "the system of a test is light");
    let changed = handle
        .update(cx, |_, window, cx| {
            first.update(cx, |ws, cx| {
                ws.follow_system(Appearance::Dark, window, cx);
                ws.follow_system_in_agent_windows(Appearance::Dark, cx)
            })
        })
        .expect("the first window is open");
    assert!(changed, "the window of the agent put on the look of the dark side");
    assert_eq!(worn(cx, &first), "nord");
    assert_eq!(worn(cx, &agent), "nord");
}

fn letters(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> f32 {
    workspace.read_with(cx, |ws, _| ws.font_size)
}

#[gpui_kit::test]
fn a_zoom_of_the_first_window_reaches_the_windows_of_the_agents_that_are_out(cx: &mut TestAppContext) {
    let (_guard, handle, first) = five_tabs(cx);
    assert!(move_it(cx, handle, &first, 2), "the first agent is out");
    assert!(move_it(cx, handle, &first, 4), "and so is the second");
    let ((_, two), (_, four)) = (seat_of(cx, &first, 2), seat_of(cx, &first, 4));
    let wanted = letters(cx, &first) + 3.0;
    cx.update(|cx| first.update(cx, |ws, cx| ws.apply_font_size(wanted, cx)));
    cx.run_until_parked();
    assert_eq!(letters(cx, &two), wanted, "the window of the first agent wears the size that the first window was zoomed to");
    assert_eq!(letters(cx, &four), wanted, "and so does the window of the second");
}

#[gpui_kit::test]
fn a_zoom_in_the_window_of_an_agent_reaches_the_first_window_and_the_window_of_another_agent(cx: &mut TestAppContext) {
    let (_guard, handle, first) = five_tabs(cx);
    assert!(move_it(cx, handle, &first, 2), "the first agent is out");
    assert!(move_it(cx, handle, &first, 4), "and so is the second");
    let ((_, two), (_, four)) = (seat_of(cx, &first, 2), seat_of(cx, &first, 4));
    let wanted = letters(cx, &two) - 2.0;
    cx.update(|cx| two.update(cx, |ws, cx| ws.apply_font_size(wanted, cx)));
    cx.run_until_parked();
    assert_eq!(letters(cx, &first), wanted, "the first window takes the size that the window of an agent was zoomed to");
    assert_eq!(letters(cx, &four), wanted, "and so does the window of the other agent, which the shell does not tell");
}

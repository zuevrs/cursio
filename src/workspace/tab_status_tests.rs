//! `tab_status` (b3179, Rex Beta's `Show activity in tabs`, the row `Activity in tabs` of Settings) in a window. With the switch off no tab draws the mark of how its agent stands (neither the still dot of the tab in front nor the turning dots of a tab
//! behind, `work_motion::dots`), the head of a pane, which is no tab, still does, and turned on again every tab has its mark as it always had. The palette's one command flips the same switch and says the state
//! it goes to. What a mark is made of is read in `one_working_window_tests`, which this file borrows its window from.

use super::one_working_window_tests::{FRONT, frame, head_mark, open, tab_mark};
use super::sidebar_hide_tests::{listen, open as open_window, run};
use crate::config::{Config, TabsHide, TabsLayout};
use crate::config_edit::Pick;
use crate::notify::marks;
use crate::palette::{Choice, Command};
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn with_the_switch_off_no_tab_draws_the_mark_of_its_agent_at_work_and_the_head_of_the_pane_still_does(cx: &mut TestAppContext) {
    let scene = open(cx, true);
    // On, as every tab has always been: the tab in front stands still (its Thread has its live line up) and the tab behind turns.
    let seen = frame(cx, &scene);
    assert!(seen.draws(&tab_mark(&scene, 0, "still")) && seen.draws(&tab_mark(&scene, 1, "turning")), "each tab has its mark: {}", seen.names);
    marks::set(&Config { tab_status: false, ..Config::default() });
    let seen = frame(cx, &scene);
    for ix in 0..2 {
        for way in ["still", "turning"] {
            assert!(!seen.draws(&tab_mark(&scene, ix, way)), "tab {ix} draws no {way} mark with the switch off: {}", seen.names);
        }
    }
    assert!(seen.draws(&head_mark(FRONT, "still")), "the head of the pane is no tab and keeps its mark: {}", seen.names);
    marks::set(&Config::default());
    let seen = frame(cx, &scene);
    assert!(seen.draws(&tab_mark(&scene, 0, "still")) && seen.draws(&tab_mark(&scene, 1, "turning")), "turned on again the marks are back: {}", seen.names);
}

#[gpui_kit::test]
fn the_palette_command_flips_the_switch_and_says_the_state_it_goes_to(cx: &mut TestAppContext) {
    let (_held, handle, view) = open_window(cx, 1000.0, TabsLayout::Horizontal, TabsHide::Never);
    let picks = listen(cx, &view);
    let title = |cx: &mut TestAppContext| {
        cx.update(|cx| view.read(cx).palette_entries(cx).into_iter().find(|entry| entry.choice == Choice::Command(Command::ToggleTabStatus)).map(|entry| entry.title))
    };
    // Every tab has its mark until the file says otherwise, so the command offers to take it away.
    assert_eq!(title(cx).as_deref(), Command::ToggleTabStatus.title_while_on(), "the command is in the palette with the words of what a press does");
    run(cx, handle, &view, Command::ToggleTabStatus);
    assert_eq!(*picks.borrow(), [Pick::TabStatus(false)], "a press asks the shell to save the switch off, as the switch of Settings does");
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.config.tab_status = false;
            cx.notify();
        })
    });
    assert_eq!(title(cx).as_deref(), Some(Command::ToggleTabStatus.title()), "the title says the other state while the switch is off");
    run(cx, handle, &view, Command::ToggleTabStatus);
    assert_eq!(*picks.borrow(), [Pick::TabStatus(false), Pick::TabStatus(true)]);
}

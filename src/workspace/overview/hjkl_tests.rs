//! h, j, k and l move through the overview as the arrows do (`build96`, t6; Tern 0.9.8). They are the overview's own keys only while it has
//! the keyboard and only bare: a held Cmd, Ctrl or Alt makes them other keys (Cmd-H hides the app). The palette that opens over the overview
//! closes it, so its field never competes for the letters. Real keys through GPUI's input path, in the Grid (a card for each tab and one for
//! the new tab). The windows are of GPUI's test platform, with plain panes (no program starts).

use super::trays::names_tests::{Opened, attach_tab, open, pane_info, quiet_workspace, status_of};
use super::*;
use crate::wire::AgentState;
use crate::workspace::popover_kit;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;

/// A window of five tabs, drawn once, with the Grid open: the cursor is on the tab in front.
fn grid_of_five(cx: &mut TestAppContext) -> Opened {
    let opened = popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for n in 0..5_u32 {
            let info = pane_info(n + 1, "claude", Some(status_of(AgentState::Working, "Working", "a task", 1)));
            attach_tab(&mut ws, &info, Some(&format!("tab {n}")), window, cx);
        }
        ws.active = 0;
        ws
    });
    open(cx, &opened, ViewMode::Grid);
    settle(cx, &opened);
    opened
}

fn settle(cx: &mut TestAppContext, (_, handle, _): &Opened) {
    cx.executor().advance_clock(std::time::Duration::from_millis(600));
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    cx.run_until_parked();
    cx.update_window(*handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

fn cursor(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> usize {
    cx.update(|cx| workspace.read(cx).overview.as_ref().map(|overview| overview.cursor).expect("the overview is open"))
}

fn put_cursor(cx: &mut TestAppContext, (_, _, workspace): &Opened, at: usize) {
    cx.update(|cx| workspace.update(cx, |ws, _| ws.overview.as_mut().expect("the overview is open").cursor = at));
}

fn press(cx: &mut TestAppContext, opened: &Opened, keys: &str) {
    cx.simulate_keystrokes(opened.1, keys);
    settle(cx, opened);
}

#[gpui_kit::test]
fn each_letter_goes_where_its_arrow_goes(cx: &mut TestAppContext) {
    let opened = grid_of_five(cx);
    for (letter, arrow) in [("h", "left"), ("j", "down"), ("k", "up"), ("l", "right")] {
        for start in [1, 2, 4] {
            put_cursor(cx, &opened, start);
            press(cx, &opened, arrow);
            let by_arrow = cursor(cx, &opened);
            put_cursor(cx, &opened, start);
            press(cx, &opened, letter);
            assert_eq!(cursor(cx, &opened), by_arrow, "{letter} from card {start} goes where {arrow} goes");
        }
    }
    // And they did move: the right one from the middle goes on by a card.
    put_cursor(cx, &opened, 1);
    press(cx, &opened, "l");
    assert_eq!(cursor(cx, &opened), 2, "l is a step to the right");
    press(cx, &opened, "h");
    assert_eq!(cursor(cx, &opened), 1, "and h is a step back");
}

#[gpui_kit::test]
fn a_letter_with_a_modifier_held_is_not_one_of_the_overviews_keys(cx: &mut TestAppContext) {
    let opened = grid_of_five(cx);
    put_cursor(cx, &opened, 2);
    for chord in ["ctrl-l", "alt-l", "ctrl-h", "alt-j", "ctrl-k"] {
        press(cx, &opened, chord);
        assert_eq!(cursor(cx, &opened), 2, "{chord} is another key");
    }
}

/// The palette that opens over the overview puts the overview away at the next frame (`overview_left`: the overview has no field of its own),
/// and the letters typed in it go to its field: they neither come back to the overview nor change the tab in front.
#[gpui_kit::test]
fn the_palette_that_opens_over_the_overview_closes_it_and_the_letters_typed_in_it_are_the_palettes(cx: &mut TestAppContext) {
    let opened = grid_of_five(cx);
    cx.update_window(opened.1, |_, window, cx| opened.2.update(cx, |ws, cx| ws.toggle_palette(window, cx))).expect("the window is open");
    settle(cx, &opened);
    let (overview, palette) = cx.update(|cx| {
        let ws = opened.2.read(cx);
        (ws.overview.is_some(), ws.palette.is_some())
    });
    assert!(palette, "the palette is open");
    assert!(!overview, "and the overview is put away by it");
    press(cx, &opened, "h j k l");
    let (overview, palette, front) = cx.update(|cx| {
        let ws = opened.2.read(cx);
        (ws.overview.is_some(), ws.palette.is_some(), ws.active)
    });
    assert!(palette, "four letters typed in the palette leave it open");
    assert!(!overview, "and the overview away");
    assert_eq!(front, 0, "and the tab in front is the one that was");
}

/// A tab whose program ends while the overview is open: closing a tab ends in `focus_current`, the keyboard goes to the pane in front, and the
/// overview reads that as the person having moved on and goes (`overview_left`). Pinned as it is today, so that the letters that follow are
/// known to be the pane's and never a stale overview's (whether the overview should stay open for a tab that ends behind it is not decided
/// here: the report says it).
#[gpui_kit::test]
fn a_tab_that_ends_while_the_overview_is_open_puts_it_away_and_the_letters_after_are_not_its_keys(cx: &mut TestAppContext) {
    let opened = grid_of_five(cx);
    put_cursor(cx, &opened, 5);
    cx.update_window(opened.1, |_, window, cx| opened.2.update(cx, |ws, cx| ws.close_pane_by_id(5, window, cx))).expect("the window is open");
    settle(cx, &opened);
    let state = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let ws = opened.2.read(cx);
            (ws.overview.is_some(), ws.tabs.len(), ws.active)
        })
    };
    assert_eq!(state(cx), (false, 4, 0), "the tab is gone, the tab in front is the one that was, and the overview went with the keyboard");
    press(cx, &opened, "l j k h");
    assert_eq!(state(cx), (false, 4, 0), "four letters after it change neither the tabs nor the one in front, and no overview comes back");
}

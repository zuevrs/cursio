//! One height for every row that has a second line (S2-8 of the audit of 2026-10-19): a vertical tab with a line of facts under its name is
//! a row of two lines, 36 points, as a row of two lines is in every list. It was 47, so the sidebar showed nine tabs where the rule shows
//! twelve.

use crate::scale::{self, Row};
use crate::workspace::door_tests::{pane_info, quiet_workspace};
use crate::workspace::popover_kit::{spots, window};
use crate::workspace::sidebar::row_height;
use crate::workspace::*;
use gpui_kit::TestAppContext;

#[test]
fn a_vertical_tab_with_facts_is_a_two_line_row_and_not_a_third_line_taller() {
    // With its name alone a tab is a row of one line; with the line of facts a person asked the list for (`tab_facts` named in the file), it is a row of two.
    // The eye's row is its own, 46 (`build130_tab_list_one_list`: it was the row of two lines, 36, with the state at 11.5).
    assert_eq!(row_height(false, false), scale::row_height(Row::Tab));
    assert_eq!(row_height(false, true), scale::row_height(Row::Two), "the facts are the second line");
    assert_eq!(row_height(true, false), scale::row_height(Row::Agent));
    assert_eq!(row_height(true, true), scale::row_height(Row::Agent), "what the agent does is the second line, and the facts are in the card of the row");
    assert_eq!((row_height(false, false), row_height(false, true)), (controls::ROW, controls::ROW_TWO));
    assert_eq!(row_height(false, true), 36.0);
}

#[test]
fn a_sidebar_of_twenty_tabs_shows_as_many_rows_as_the_sessions_list_of_two_lines_at_the_same_height() {
    let column = 600.0;
    let rows_in = |height: f32| (column / height).floor() as usize;
    let sessions = rows_in(scale::row_height(Row::Two));
    assert_eq!(rows_in(row_height(false, true)), sessions);
    assert_eq!(sessions, 16, "a column of 600 points shows sixteen rows of two lines");
    // At 47 points it showed twelve.
    assert!(rows_in(47.0) < sessions);
}

/// Twenty shells, each with a port that something listens on (a fact of the tab) and the facts on.
fn twenty_tabs_with_facts(ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    ws.config.tabs = crate::config::TabsLayout::Vertical;
    ws.config.tab_facts = crate::facts::Shown::all();
    // The list says the facts only for a person who named the key (`build130_tab_list_one_list`).
    ws.config.tab_facts_named = true;
    for n in 1..=20u32 {
        let mut info = pane_info(n);
        info.ports = vec![3000 + n as u16];
        let id = ws.attach_pane(&info, window, cx);
        ws.session.unregister(id);
        let tab = ws.next_tab;
        ws.next_tab += 1;
        ws.tabs.push(Tab { id: tab, root: Node::Leaf(id), focused: id, name: Some(format!("tab {n}")), kept_with: None, pinned: false, zoomed: None });
    }
    ws.active = 0;
}

#[gpui_kit::test]
fn a_vertical_tab_with_facts_is_drawn_36_high_and_the_tabs_stand_36_apart(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        twenty_tabs_with_facts(&mut ws, window, cx);
        ws
    });
    cx.update_window(handle, |_, window, _| window.resize(gpui_kit::size(gpui_kit::px(1280.0), gpui_kit::px(800.0)))).unwrap();
    let boxes = spots(cx, handle, "side-tab-");
    assert!(boxes.len() >= 12, "the tabs are drawn: {boxes:?}");
    let two = scale::row_height(Row::Two);
    for ix in 0..12 {
        let [_, y, _, height] = boxes[&format!("side-tab-{ix}")];
        assert_eq!(height, two, "tab {ix} has a line of facts under its name and is a row of two lines: {boxes:?}");
        if ix > 0 {
            let above = boxes[&format!("side-tab-{}", ix - 1)][1];
            assert_eq!(y - above, two, "tab {ix} stands one row under the one above it");
        }
    }
}

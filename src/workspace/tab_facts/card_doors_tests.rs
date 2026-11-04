//! The rows of a tab's card that list its programs are the doors to the panes (`build133`, t1). The strip draws ONE tile for a tab, so the card that comes
//! when the chip is rested on is where the other panes are reached: a press on the row of a pane of the same tab brings that pane in front, as a press on
//! the tile behind the front one did (it was a link only for a pane of another tab, since the panes of a tab were all in view).

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::TestAppContext;

// Numbers that no other test gives a pane.
const FIRST: PaneId = 9960;

#[gpui_kit::test]
fn every_program_row_of_a_tab_is_a_door_to_its_pane_in_the_tab_and_in_another(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[FIRST, FIRST + 1, FIRST + 2], "three", window, cx);
        tab_of(&mut ws, &[FIRST + 3], "elsewhere", window, cx);
        for (pane, program) in [(FIRST + 1, "opencode"), (FIRST + 2, "omp")] {
            ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.process = Some(program.to_string()));
        }
        ws
    });
    let state = cx.update(|cx| {
        let ws = view.read(cx);
        ws.card_state(ws.tabs[0].id, cx)
    });
    let state = state.expect("a tab with programs in it has a card");
    let doors: Vec<(PaneId, bool)> = state.programs.iter().map(|listed| (listed.row.pane, listed.link)).collect();
    assert_eq!(doors, vec![(FIRST + 1, true), (FIRST + 2, true)], "the programs of the tab, OpenCode and omp, each open its pane");
}

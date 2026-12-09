//! A tab that is closed and brought back stands in the section it stood in (`ClosedTab::section`, `list_memory`, b3798). The list lets go of a tab that is gone (`forget_gone_list`), and
//! the tab that came back is a new one, so it stood among the projects and its section was left empty. The panes are stand-ins (`door_tests`): nothing is started.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::switch_back_tests::with;
use super::*;
use gpui_kit::TestAppContext;

// Numbers that no other test gives a pane.
const FIRST: PaneId = 9871;

#[gpui_kit::test]
fn the_last_tab_of_a_section_that_is_closed_and_brought_back_stands_in_its_section_again(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (n, title) in ["alpha", "bravo"].iter().enumerate() {
            tab_of(&mut ws, &[FIRST + n as PaneId], title, window, cx);
        }
        ws.active = 1;
        // The folder it stands in is one that is there: a tab whose folder is gone is not brought back (`reopen_closed_tab`).
        ws.panes[&FIRST].terminal.update(cx, |terminal, _| terminal.cwd = Some(std::env::temp_dir()));
        ws.list.add("Review").expect("a section");
        ws.list.add("Later").expect("a section after it");
        let only = ws.tabs[0].id;
        assert!(ws.list.put(only, Some("Review")), "the first tab is the only one in Review");
        ws
    });
    with(cx, handle, &workspace, |ws, window, cx| {
        let only = ws.tabs[0].id;
        ws.request_close_tab(0, window, cx);
        assert_eq!(ws.tabs.len(), 1, "the tab is closed");
        assert_eq!(ws.list.section_of(only), None, "the list lets go of a tab that is gone, as it did");
        assert_eq!(ws.list.names(), ["Review", "Later"], "the section stays, empty, where it stood");
        assert_eq!(ws.closed.first().and_then(|closed| closed.section.as_deref()), Some("Review"), "and the record of the closed tab keeps it");

        // The section is called another name before the tab comes back: the record follows it.
        ws.section_renamed("Review", "Reviews", cx);
        ws.reopen_closed_tab(0, window, cx);
        // Mended to the new fact (`ClosedTab::at`): the tab comes back where it stood, the first of the row, and not at its end.
        let back = ws.tabs.first().map(|tab| tab.id).expect("the tab is back");
        assert_eq!(ws.list.section_of(back), Some("Reviews"), "the tab that comes back is in its section again");
        assert_eq!(ws.list.names(), ["Reviews", "Later"], "and the section is where it was in the order");

        // A section that was taken away before the tab came back puts it in none.
        let back_ix = ws.tabs.iter().position(|tab| tab.id == back).expect("the tab is there");
        ws.request_close_tab(back_ix, window, cx);
        ws.section_delete("Reviews", cx);
        ws.reopen_closed_tab(0, window, cx);
        let again = ws.tabs.first().map(|tab| tab.id).expect("the tab is back again");
        assert_eq!(ws.list.section_of(again), None, "no section is left to put it in");
    });
}

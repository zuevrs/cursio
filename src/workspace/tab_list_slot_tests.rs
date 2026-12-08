//! The right end of a row of the list at rest (`build131_tab_list_computers_and_eye`, t3): nothing is laid out there until the pointer is on the row, except the count of helpers that a
//! Manager's row ends with (`nest_rows`). The rows are a tab with no agent (a line), an agent at work in the eye's list (the state under the name and its age at the end of THAT line), a tab
//! that another pane began (it stands under its Manager's row, with no branch sign: nothing after its name), and the Manager that began it. The pins of how far a long name runs towards the end
//! of its row (the padding of the end, the gap before the count of helpers, the 32 points that the pointer takes for the close) are DELETED (rule 8, pins of look: the end of a row was drawn
//! again with the list and its gaps are other numbers now); the close is still pinned by `tab_list_rows_tests`. A window of GPUI's test platform with stand-in panes.

use super::popover_kit::spots;
use super::tab_list_rows_tests::{agent, open, set};
use super::*;
use crate::wire::AgentState;
use gpui_kit::{AnyWindowHandle, TestAppContext};

// Numbers that no other test gives a pane.
const PLAIN: PaneId = 9980;
const WORKS: PaneId = 9981;
const HELPER: PaneId = 9982;

/// A name that is far too long for the row. Each tab has a first word of its own: a name that two tabs share is told apart by a place after it (`name_and_rest`).
fn long(first: &str) -> String {
    format!("{first}: a name that wants all the room the row has to give it and then some more of it")
}

/// Where the count of helpers that a Manager's row ends with stands, for a row that has one (`nest_rows`, `side-nest-count-N`).
fn count_at(cx: &mut TestAppContext, handle: AnyWindowHandle, place: usize) -> Option<[f32; 4]> {
    spots(cx, handle, "side-nest-count-").get(&format!("side-nest-count-{place}")).copied()
}

#[gpui_kit::test]
fn only_the_manager_of_a_helper_ends_its_row_with_the_count_of_its_helpers_at_rest_in_both_lists(cx: &mut TestAppContext) {
    let (plain, works, helper) = (long("plain"), long("works"), long("helper"));
    let (_guard, handle, view, _clock) = open(cx, &[(PLAIN, &plain), (WORKS, &works), (HELPER, &helper)], false);
    set(cx, &view, PLAIN, agent(AgentState::Done, None));
    set(cx, &view, WORKS, agent(AgentState::Working, Some("Reading src/lib.rs and a good many more files than will ever fit on one line of this list")));
    set(cx, &view, HELPER, agent(AgentState::Working, Some("Running the tests")));
    // The third tab was begun by the first: it stands under its Manager's row, and the first row, its Manager, ends with the count of its helpers (something at the RIGHT).
    cx.update(|cx| {
        view.read(cx).session.set_parent_for_test(HELPER, Some(PLAIN));
        view.update(cx, |_, cx| cx.notify());
    });
    let started_by = cx.update(|cx| view.read(cx).sidebar_rows(cx).iter().map(|row| row.started_by.is_some()).collect::<Vec<_>>());
    assert_eq!(started_by, [false, false, true], "only the helper's row knows who began it");
    assert!(count_at(cx, handle, 0).is_some() && count_at(cx, handle, 1).is_none() && count_at(cx, handle, 2).is_none(), "eye off: only the Manager's row ends with a count of helpers");
    // The eye's list: two lines each, the state under the name with the age at the end of that line.
    cx.update(|cx| view.update(cx, |ws, cx| ws.toggle_activity(cx)));
    assert!(count_at(cx, handle, 0).is_some() && count_at(cx, handle, 1).is_none() && count_at(cx, handle, 2).is_none(), "eye on: only the Manager's row ends with a count of helpers");
}

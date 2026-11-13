//! The right end of a row of the list at rest (`build131_tab_list_computers_and_eye`, t3): nothing is laid out there until the pointer is on the row. A long name runs to the
//! padding of the row's end whatever the row is: a tab with no agent (a line), an agent at work in the eye's list (the state under the name and its age at the end of THAT line,
//! not of the name's), a tab that another pane began (it stands under its Manager's row, 16 points in, with no branch sign: nothing after its name), and the Manager that began
//! it, which ends with how many helpers it has (`nest_rows`: the name runs to that count and the count to the padding). The close is the 32 points that the name gives way by
//! while the pointer is on the row (`tab_list_rows_tests`); this pins the other rows too. A window of GPUI's test platform with stand-in panes.

use super::popover_kit::spots;
use super::tab_list_rows_tests::{agent, middle_of, open, point_at, set};
use super::*;
use crate::wire::AgentState;
use gpui_kit::{AnyWindowHandle, TestAppContext};

// Numbers that no other test gives a pane.
const PLAIN: PaneId = 9980;
const WORKS: PaneId = 9981;
const HELPER: PaneId = 9982;

/// A name that is far too long for the row. Each tab has a first word of its own: a name that two tabs share is told apart by a place after it (`name_and_rest`), which
/// is something at the right of the name and not what is measured here.
fn long(first: &str) -> String {
    format!("{first}: a name that wants all the room the row has to give it and then some more of it")
}

/// How far before the end of the row the name of the row at `place` ends: what is laid out at the right of the name.
fn gap(cx: &mut TestAppContext, handle: AnyWindowHandle, place: usize) -> f32 {
    let seen = spots(cx, handle, "side-");
    let row = seen[&format!("side-tab-{place}")];
    let name = seen[&format!("side-title-name-{place}")];
    row[0] + row[2] - (name[0] + name[2])
}

/// Where the count of helpers that a Manager's row ends with stands, for a row that has one (`nest_rows`, `side-nest-count-N`).
fn count_at(cx: &mut TestAppContext, handle: AnyWindowHandle, place: usize) -> Option<[f32; 4]> {
    spots(cx, handle, "side-nest-count-").get(&format!("side-nest-count-{place}")).copied()
}

/// What every row of the window reads at rest, in the eye's mode or not: a name runs to the padding of the row's end, and a Manager's row (the first tab, which began the
/// third) runs it to its count of helpers, which stands at that padding.
fn ends_at_rest(cx: &mut TestAppContext, handle: AnyWindowHandle, which: &str) {
    // The row's own gap between its name and what stands after it is 10 points; the padding of its end is `controls::SM`.
    let (rest, between) = (controls::SM + 0.5, 10.5);
    for place in 0..3 {
        let end = gap(cx, handle, place);
        match count_at(cx, handle, place) {
            Some(count) => {
                let seen = spots(cx, handle, "side-");
                let (row, name) = (seen[&format!("side-tab-{place}")], seen[&format!("side-title-name-{place}")]);
                let before = count[0] - (name[0] + name[2]);
                assert!(before <= between, "{which}, row {place}: the name ends {before} points before the count of helpers that its row ends with (the row's gap is 10)");
                let after = row[0] + row[2] - (count[0] + count[2]);
                assert!(after <= rest, "{which}, row {place}: the count ends {after} points before the end of the row at rest (the padding is {})", controls::SM);
            }
            None => assert!(end <= rest, "{which}, row {place}: the name ends {end} points before the end of the row at rest (the padding is {})", controls::SM),
        }
    }
}

#[gpui_kit::test]
fn a_long_name_runs_to_the_padding_of_the_end_of_the_row_at_rest_in_every_kind_of_row(cx: &mut TestAppContext) {
    let (plain, works, helper) = (long("plain"), long("works"), long("helper"));
    let (_guard, handle, view, _clock) = open(cx, &[(PLAIN, &plain), (WORKS, &works), (HELPER, &helper)], false);
    set(cx, &view, PLAIN, agent(AgentState::Done, None));
    set(cx, &view, WORKS, agent(AgentState::Working, Some("Reading src/lib.rs and a good many more files than will ever fit on one line of this list")));
    set(cx, &view, HELPER, agent(AgentState::Working, Some("Running the tests")));
    // The third tab was begun by the first: it stands under its Manager's row, 16 points in. It has no branch sign before its name (that is something at the LEFT that the
    // nest took away), and the first row, its Manager, ends with the count of its helpers (something at the RIGHT).
    cx.update(|cx| {
        view.read(cx).session.set_parent_for_test(HELPER, Some(PLAIN));
        view.update(cx, |_, cx| cx.notify());
    });
    let started_by = cx.update(|cx| view.read(cx).sidebar_rows(cx).iter().map(|row| row.started_by.is_some()).collect::<Vec<_>>());
    assert_eq!(started_by, [false, false, true], "only the helper's row knows who began it");
    let rest = controls::SM + 0.5;
    assert!(count_at(cx, handle, 0).is_some() && count_at(cx, handle, 1).is_none() && count_at(cx, handle, 2).is_none(), "only the Manager's row ends with a count of helpers");
    ends_at_rest(cx, handle, "eye off");
    // The eye's list: two lines each, the state under the name with the age at the end of that line.
    cx.update(|cx| view.update(cx, |ws, cx| ws.toggle_activity(cx)));
    ends_at_rest(cx, handle, "eye on");
    // Under the pointer the box of the x is laid out and the name gives way by it: the rest is not the same thing as the pointed.
    let (x, y) = middle_of(cx, handle, "side-tab-1");
    point_at(cx, handle, x, y);
    assert!(gap(cx, handle, 1) > rest + 20.0, "while the pointer is on the row the x takes its 32 points: {}", gap(cx, handle, 1));
}

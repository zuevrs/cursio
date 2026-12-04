//! The arrow of a project's heading decides for the whole group, its tabs and its past sessions together, and every project of the list has the same under its tabs (his A1234b, 2026-12-03:
//! the fold did not fold the sessions, and the project in front showed all of its rows where the others showed one tab). Folded, the heading alone; open, the tabs, the three newest sessions of
//! the project and one row `More (N)` that lists the rest in place; the project in front has no more than the others, and a project whose sessions are not known yet shows no session row
//! rather than a wrong count.

use super::past_rows_tests::{described, keyboard_in_the_pane, press, rows, sessions_of};
use super::session_archive_tests::{ROOT, settle};
use super::*;
use crate::workspace::popover_kit::{click, click_left_end, spots};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// A folder of another project than the one the sessions are of.
const OTHER: &str = "/tmp/some-other-project";

/// A window of three Terminals, the first two in the project of the sessions `front` (the one in front) and the third in another project, whose sessions are `others` when it has been read
/// (`set_test_glimpse`, as a read of them would have told) and unknown when it has not.
fn two_projects(
    cx: &mut TestAppContext,
    front: Vec<sessions::Past>,
    others: Option<Vec<sessions::Past>>,
) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = super::past_rows_tests::column(cx, false, front);
    // The first frames have the folders of the panes looked at (`follow_projects`), out of the way of the window: let that read end before the projects are set by hand, or its answer (none: the
    // folders of the panes are no project's) comes after them and puts them away again at the next press.
    cx.run_until_parked();
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            for (pane, root) in [(1, ROOT), (2, ROOT), (3, OTHER)] {
                let pane = ws.panes.get_mut(&pane).expect("the pane");
                pane.project = Some(crate::projects::Found::new(PathBuf::from(root), Some("main".to_string())));
                // A pane that has no folder is looked at for nothing, so nothing that a later frame reads (every 1.5 s of the machine's own clock, whatever the test does) puts the project back to none.
                pane.terminal.update(cx, |terminal, _| terminal.cwd = None);
            }
            if let Some(list) = others {
                ws.files.card.set_test_glimpse(Path::new(OTHER), list);
            }
            cx.notify();
        })
    });
    settle(cx, handle);
    (guard, handle, view)
}

/// The press on the arrow of the heading of the project at `root`.
fn press_arrow(cx: &mut TestAppContext, view: &Entity<Workspace>, root: &str) {
    cx.update(|cx| view.update(cx, |ws, cx| ws.toggle_list_fold(Path::new(root), cx)));
}

#[gpui_kit::test]
fn the_arrow_of_the_heading_of_the_project_in_front_puts_its_sessions_away_with_its_tabs(cx: &mut TestAppContext) {
    let (_guard, handle, view) = two_projects(cx, sessions_of("front", 6), None);
    assert_eq!(rows(cx, handle).len(), 3, "open: the tabs and the three newest sessions of the project");
    assert!(spots(cx, handle, "session-").contains_key("session-more"), "and the row that lists the rest");

    press_arrow(cx, &view, ROOT);
    settle(cx, handle);
    assert!(rows(cx, handle).is_empty(), "folded: no session row of the project is drawn: {:?}", rows(cx, handle));
    assert!(!spots(cx, handle, "session-").contains_key("session-more"), "nor the line that lists the rest");
    assert!(described(cx, &view).contains("past: on | folded"), "{}", described(cx, &view));

    press_arrow(cx, &view, ROOT);
    settle(cx, handle);
    assert_eq!(rows(cx, handle).len(), 3, "open again: the three rows are back");
}

#[gpui_kit::test]
fn a_project_that_is_not_in_front_lists_the_same_rows_as_the_one_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, view) = two_projects(cx, sessions_of("front", 6), Some(sessions_of("other", 6)));
    let text = described(cx, &view);
    assert_eq!(text.matches("3 rows | 3 more").count(), 2, "three rows and `More (3)` under the tabs of each of the two projects: {text}");
    assert_eq!(rows(cx, handle).len(), 6, "and the six rows are drawn");
    let all = spots(cx, handle, "session-");
    assert!(all.contains_key("session-more") && all.contains_key("session-more-3"), "each with its own line: {:?}", all.keys().collect::<Vec<_>>());

    // The heading of the project that is not in front puts away what is its own, and what is the other's stays.
    press_arrow(cx, &view, OTHER);
    settle(cx, handle);
    assert_eq!(rows(cx, handle).len(), 3, "folded: only the three of the project in front are drawn");
    assert!(!described(cx, &view).contains("past of"), "{}", described(cx, &view));
    press_arrow(cx, &view, OTHER);
    settle(cx, handle);
    assert_eq!(rows(cx, handle).len(), 6, "open again: both are there");
}

#[gpui_kit::test]
fn a_project_whose_sessions_are_not_known_yet_shows_no_session_row_and_no_count(cx: &mut TestAppContext) {
    let (_guard, handle, view) = two_projects(cx, sessions_of("front", 6), None);
    assert_eq!(rows(cx, handle).len(), 3, "only the rows of the project that is known");
    let text = described(cx, &view);
    assert!(!text.contains("past of"), "no line, so no wrong count, for the project that has not been read: {text}");
    assert!(!spots(cx, handle, "session-").contains_key("session-more-3"), "and no line that lists the rest of it");
}

#[gpui_kit::test]
fn more_of_a_project_that_is_not_in_front_lists_its_rest_in_place_and_leaves_the_others_as_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, view) = two_projects(cx, sessions_of("front", 6), Some(sessions_of("other", 6)));
    // At the left end, where the words of `More (N)` are: its middle is the button `Archive these N`.
    click_left_end(cx, handle, "session-", "session-more-3");
    settle(cx, handle);
    let text = described(cx, &view);
    assert!(text.contains("past: on | 3 rows | 3 more"), "the project in front is as it was: {text}");
    assert!(text.contains("rows | fewer"), "and the other lists all six, with the way back as its line: {text}");
    assert_eq!(rows(cx, handle).len(), 9, "three and six rows are drawn");
    assert!(spots(cx, handle, "session-").contains_key("session-fewer-3"), "the way back is the line of that project");

    click(cx, handle, "session-", "session-fewer-3");
    settle(cx, handle);
    assert_eq!(described(cx, &view).matches("3 rows | 3 more").count(), 2, "and it goes back to its three: {}", described(cx, &view));
}

#[gpui_kit::test]
fn the_door_to_the_sessions_opens_a_heading_that_was_folded_for_the_rows_are_what_it_asks_to_see(cx: &mut TestAppContext) {
    let (_guard, handle, view) = two_projects(cx, sessions_of("front", 6), None);
    press_arrow(cx, &view, ROOT);
    settle(cx, handle);
    assert!(rows(cx, handle).is_empty(), "the heading is folded and its rows are put away");
    keyboard_in_the_pane(cx, handle, &view);
    press(cx, handle, "cmd-alt-s");
    settle(cx, handle);
    assert!(!view.read_with(cx, |ws, _| ws.folded.contains(Path::new(ROOT))), "the door opened the heading");
    assert_eq!(rows(cx, handle).len(), 3, "and the rows are there to be seen");
}

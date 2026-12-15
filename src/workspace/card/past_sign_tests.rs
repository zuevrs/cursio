//! The sign of the border over a project's past rows (his A1396, «не понятно вот граница сессий и просто табов»): one quiet line, `Past sessions`, between the last tab of a group and the first of its
//! past rows. The tests are of where it stands and how often, never of how it looks: it is there once for a block that lists a row, under a live row and over a session row, never over a live
//! row, and it goes with its block when the block is put away.

use crate::workspace::card::past_rows::{Sign, border_sign};
use super::past_rows_tests::{column, described, sessions_of};
use super::session_archive_tests::{ROOT, settle};
use super::*;
use crate::workspace::popover_kit::spots;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// A folder of another project than the one the sessions are of.
const OTHER: &str = "/tmp/some-other-project";

/// Every sign of a frame, by name, top first: `[x, y, w, h]`.
fn signs(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<(String, [f32; 4])> {
    let mut found: Vec<(String, [f32; 4])> = spots(cx, handle, "").into_iter().filter(|(name, _)| name.starts_with("side-past-sign")).collect();
    found.sort_by(|a, b| a.1[1].total_cmp(&b.1[1]));
    found
}

/// What stands right over the box and right under it, by name, among the rows of the list (a tab or a session row): the sign is between a live row and a past one.
fn neighbours(cx: &mut TestAppContext, handle: AnyWindowHandle, sign: [f32; 4]) -> (Option<String>, Option<String>) {
    let all = spots(cx, handle, "");
    let rows = all.iter().filter(|(name, _)| {
        let numbered = |prefix: &str| name.strip_prefix(prefix).is_some_and(|rest| !rest.is_empty() && rest.chars().all(|letter| letter.is_ascii_digit()));
        numbered("side-tab-") || numbered("session-row-")
    });
    let above = rows.clone().filter(|(_, row)| row[1] + row[3] <= sign[1] + 0.5).max_by(|a, b| (a.1[1] + a.1[3]).total_cmp(&(b.1[1] + b.1[3]))).map(|(name, _)| name.clone());
    let below = rows.filter(|(_, row)| row[1] >= sign[1] + sign[3] - 0.5).min_by(|a, b| a.1[1].total_cmp(&b.1[1])).map(|(name, _)| name.clone());
    (above, below)
}

/// A window of three Terminals, the first two in the project of the sessions `front` and the third in another project, whose sessions are `others` (as `past_fold_tests` sets it up).
fn two_projects(cx: &mut TestAppContext, front: Vec<sessions::Past>, others: Vec<sessions::Past>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = column(cx, false, front);
    cx.run_until_parked();
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            for (pane, root) in [(1, ROOT), (2, ROOT), (3, OTHER)] {
                let pane = ws.panes.get_mut(&pane).expect("the pane");
                pane.project = Some(crate::projects::Found::new(PathBuf::from(root), Some("main".to_string())));
                pane.terminal.update(cx, |terminal, _| terminal.cwd = None);
            }
            ws.files.card.set_test_glimpse(Path::new(OTHER), others);
            cx.notify();
        })
    });
    settle(cx, handle);
    (guard, handle, view)
}

/// The table of the rule, for a block that lists `rows` past rows: no row, no sign; a row, one sign; and where the project has no group of its own the sign says whose the rows are.
#[test]
fn a_block_has_one_sign_where_it_lists_a_row_and_names_its_project_only_where_it_has_no_group() {
    // (past rows listed, the project has a group of its own, what stands over the rows)
    let table = [
        (0, true, Sign::None),
        (0, false, Sign::None),
        (1, true, Sign::Plain),
        (3, true, Sign::Plain),
        (50, true, Sign::Plain),
        (1, false, Sign::Of("alpha".to_string())),
        (3, false, Sign::Of("alpha".to_string())),
    ];
    for (rows, own_group, want) in table {
        assert_eq!(border_sign(rows, own_group, "alpha"), want, "{rows} past rows, own group {own_group}");
    }
    assert_eq!(Sign::None.words(), None, "no sign says nothing");
    assert_eq!(Sign::Plain.words().as_deref(), Some(tr!("Past sessions")));
    let named = Sign::Of("alpha".to_string()).words().expect("a named sign says words");
    assert!(named.contains("alpha"), "{named}");
}

/// The line between the kinds, in a window: the tabs of a group, then ONE sign, then the sessions. It is between a live row and a past one, and the dump says it is there.
#[gpui_kit::test]
fn the_sign_stands_between_the_last_tab_and_the_first_past_row_once(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, false, sessions_of("sign", 3));
    settle(cx, handle);
    let found = signs(cx, handle);
    assert_eq!(found.len(), 1, "one block, one sign: {found:?}");
    let (above, below) = neighbours(cx, handle, found[0].1);
    assert!(above.as_deref().is_some_and(|name| name.starts_with("side-tab-")), "a live row is right over it: {above:?}");
    assert!(below.as_deref().is_some_and(|name| name.starts_with("session-row-")), "and a past row right under it: {below:?}");
    let text = described(cx, &view);
    assert!(text.contains("past: on | 3 rows") && text.contains(" | sign"), "the dump of the past rows says there is a sign: {text}");
}

/// Two projects, each with its tabs and its rows: each block has its own sign and the two are never one over the other.
#[gpui_kit::test]
fn two_projects_have_a_sign_each_and_neither_is_over_a_live_row(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = two_projects(cx, sessions_of("front", 6), sessions_of("other", 6));
    let found = signs(cx, handle);
    assert_eq!(found.len(), 2, "two blocks, two signs: {found:?}");
    assert!(found[1].1[1] >= found[0].1[1] + found[0].1[3], "the second stands under the first: {found:?}");
    for (name, sign) in &found {
        let (above, below) = neighbours(cx, handle, *sign);
        assert!(above.as_deref().is_some_and(|row| row.starts_with("side-tab-")), "{name}: a live row is right over it: {above:?}");
        assert!(below.as_deref().is_some_and(|row| row.starts_with("session-row-")), "{name}: a past row is right under it: {below:?}");
    }
    let tabs: Vec<[f32; 4]> = spots(cx, handle, "side-tab-").into_values().collect();
    for (name, sign) in &found {
        assert!(tabs.iter().all(|tab| tab[1] + tab[3] <= sign[1] + 0.5 || tab[1] >= sign[1] + sign[3] - 0.5), "{name} is over no tab");
    }
}

/// No row, no sign: a project that has no past session has none.
#[gpui_kit::test]
fn there_is_no_sign_where_there_is_no_row(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = column(cx, false, Vec::new());
    settle(cx, handle);
    assert!(signs(cx, handle).is_empty(), "no session, no sign: {:?}", signs(cx, handle));
}

/// The sign is part of its block: the heading folded puts the block of its project away with the sign, and the switch put off puts them all away.
#[gpui_kit::test]
fn the_sign_goes_with_its_block_when_the_heading_folds_or_the_switch_is_off(cx: &mut TestAppContext) {
    let (_guard, handle, view) = two_projects(cx, sessions_of("front", 4), sessions_of("other", 4));
    assert_eq!(signs(cx, handle).len(), 2);
    cx.update(|cx| view.update(cx, |ws, cx| ws.toggle_list_fold(Path::new(OTHER), cx)));
    settle(cx, handle);
    assert_eq!(signs(cx, handle).len(), 1, "the project that is folded has no rows and no sign: {:?}", signs(cx, handle));
    cx.update(|cx| view.update(cx, |ws, _cx| ws.sidebar.past = false));
    settle(cx, handle);
    assert!(signs(cx, handle).is_empty(), "the switch is off: no past row, no sign: {:?}", signs(cx, handle));
}

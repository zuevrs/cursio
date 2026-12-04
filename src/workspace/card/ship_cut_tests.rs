//! The counts of the Changes view where git's answer was cut to the most that are kept (b52): the foot says `3,000+ files staged` and not
//! `3000 files staged` as if that were all there are, the words over a section and the count beside Changes say at least too, and where
//! the list is whole each says its count in the same writing, the thousands told apart from 1,000 (b205: `2,999`, as the Branch view says
//! it, and not `2999`). The line over the list says `3,000 of 20,000 files` of its own (`ship_head_tests`) and is not written twice.

use super::*;
use crate::disk::Change;
use crate::gitops::{Branch, File, Kind, Status};
use crate::workspace::door_tests::quiet_workspace;
use crate::workspace::popover_kit::window;
use gpui_kit::TestAppContext;

/// What git said of a project in which `kept` files are staged and listed, and `more` were past the last of them.
fn staged(kept: usize, more: usize) -> Status {
    let file = |ix: usize| File { path: format!("src/file_{ix:05}.rs"), from: None, index: Some(Kind::Modified), worktree: None, conflict: None, untracked: false };
    Status { branch: Branch::default(), files: (0..kept).map(file).collect(), more }
}

#[gpui_kit::test]
fn the_foot_says_at_least_how_many_files_are_staged_where_git_left_some_out_and_as_it_did_where_it_did_not(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = window(cx, quiet_workspace);
    // The line over the list, and the line of the foot that a script reads (`ship commit: ...`), which is made of the same words as the
    // foot is.
    let mut lines = |status: Status| {
        view.update(cx, |ws, cx| {
            ws.files.card.changes_scope = ReviewScope::Uncommitted;
            ws.files.card.ship.read = Some(ship::Read {
                root: PathBuf::from("/tmp/ship-cut"),
                status,
                branch_changes: None,
                at: Instant::now(),
                of: Vec::new(),
                settled: Vec::new(),
            });
            let mut out = String::new();
            ws.ship_describe(&mut out, cx);
            let foot = out.lines().find(|line| line.starts_with("ship commit: ")).unwrap_or_default().to_string();
            (ws.changes_head_now(0).0, foot)
        })
    };
    // 20,000 files are staged and git's answer was cut to the 3,000 that are kept: there are at least that many at the foot, and the line
    // over the list says what it said (b20) and is not given a plus as well.
    let (head, cut) = lines(staged(3000, 17_000));
    assert!(cut.starts_with("ship commit: 3,000+ files staged, "), "{cut}");
    assert_eq!(head, "3,000 of 20,000 files", "the line over the list says its own words, and says them once");
    let (_, past_by_one) = lines(staged(3000, 1));
    assert!(past_by_one.starts_with("ship commit: 3,000+ files staged, "), "{past_by_one}");
    // Whole: exactly as many as are kept is not cut, and a short list is told as it always was. Mended to the new fact of b205 over these
    // two lines: a whole count from 1,000 has its thousands told apart (they said `3000 files staged` and `3000 files`).
    let (head, whole) = lines(staged(3000, 0));
    assert!(whole.starts_with("ship commit: 3,000 files staged, "), "{whole}");
    assert_eq!(head, "3,000 files");
    let (head, some) = lines(staged(1234, 0));
    assert!(some.starts_with("ship commit: 1,234 files staged, "), "{some}");
    assert_eq!(head, "1,234 files");
    let (head, short) = lines(staged(40, 0));
    assert!(short.starts_with("ship commit: 40 files staged, "), "{short}");
    assert_eq!(head, "40 files");
    let (_, one) = lines(staged(1, 0));
    assert!(one.starts_with("ship commit: 1 file staged, "), "{one}");
}

#[test]
fn the_words_of_a_section_the_foot_and_what_is_in_conflict_say_at_least_where_the_list_was_cut_and_the_same_where_it_is_whole() {
    // Over a section of files: its name and how many of the files it holds.
    assert_eq!(group_words("Changes", 40, false), "Changes \u{b7} 40");
    // Mended to the new fact of b205: a whole count has its thousands told apart (it said `Changes \u{b7} 3000`).
    assert_eq!(group_words("Changes", 999, false), "Changes \u{b7} 999");
    assert_eq!(group_words("Changes", 1234, false), "Changes \u{b7} 1,234");
    assert_eq!(group_words("Changes", 3000, false), "Changes \u{b7} 3,000");
    assert_eq!(group_words("Changes", 2400, true), "Changes \u{b7} 2,400+");
    assert_eq!(group_words("Untracked", 12, true), "Untracked \u{b7} 12+");
    // What is staged, at the foot.
    assert_eq!(ship::staged_said(0, false), "nothing staged");
    assert_eq!(ship::staged_said(1, false), "1 file staged");
    assert_eq!(ship::staged_said(40, false), "40 files staged");
    assert_eq!(ship::staged_said(1234, false), "1,234 files staged", "b205: a whole count has its thousands told apart");
    assert_eq!(ship::staged_said(3000, true), "3,000+ files staged");
    assert_eq!(ship::staged_said(1, true), "1+ files staged", "of a cut list there may be more, so it is not said in the singular");
    assert_eq!(ship::staged_said(0, true), "nothing staged", "no count is said, so no plus is");
    // What is in conflict, at the foot.
    assert_eq!(ship::conflicts_to_settle(1, false), "1 conflict to settle first");
    assert_eq!(ship::conflicts_to_settle(3, false), "3 conflicts to settle first");
    assert_eq!(ship::conflicts_to_settle(1234, false), "1,234 conflicts to settle first", "b205: the same for a whole count of conflicts");
    assert_eq!(ship::conflicts_to_settle(3, true), "3+ conflicts to settle first");
    assert_eq!(ship::conflicts_to_settle(1, true), "1+ conflicts to settle first");
}

#[gpui_kit::test]
fn the_count_beside_changes_says_at_least_where_the_list_was_cut_and_the_number_where_it_is_whole(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = window(cx, quiet_workspace);
    let mut badge = |count: usize| {
        view.update(cx, |ws, _| {
            let mut tree = files::Tree::far(PathBuf::from("/tmp/ship-cut-badge"));
            tree.set_changes((0..count).map(|ix| Change { path: format!("src/file_{ix:05}.rs"), mark: files::Mark::Modified, from: None }).collect());
            ws.files.tree = Some(tree);
            ws.changes_badge()
        })
    };
    assert_eq!(badge(0), None, "nothing changed, no count");
    assert_eq!(badge(1).as_deref(), Some("1"));
    assert_eq!(badge(40).as_deref(), Some("40"));
    assert_eq!(badge(999).as_deref(), Some("999"), "under a thousand there is nothing to tell apart");
    assert_eq!(badge(1000).as_deref(), Some("1,000"));
    // Mended to the new fact of b205 over this line: it pinned `Some("2999")`, a second writing of the number that the Branch view says
    // `2,999`. A list that is whole has its thousands told apart, as every count of the window has.
    assert_eq!(badge(2999).as_deref(), Some("2,999"), "one short of the most that are kept is whole");
    // 3,000 are the most that are kept: a list as long as that was cut.
    assert_eq!(badge(3000).as_deref(), Some("3,000+"));
}

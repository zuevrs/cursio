//! The line over the list of changes (`ship_view::changes_count_words`, `Workspace::changes_head_now`): a whole list says its count and
//! nothing else, and a list that git's answer was cut to says how many of how many there are.

use super::*;
use crate::gitops::{Branch, File, Kind, Status};
use crate::workspace::door_tests::quiet_workspace;
use crate::workspace::popover_kit::window;
use gpui_kit::TestAppContext;

#[test]
fn a_whole_list_says_its_count_and_a_cut_one_says_how_many_of_how_many() {
    // Nothing is said beyond the count while the list is whole, however long it is.
    assert_eq!(changes_count_words(0, 0), "0 files");
    assert_eq!(changes_count_words(1, 0), "1 file");
    assert_eq!(changes_count_words(2, 0), "2 files");
    // Mended to the new fact of b205 over these lines: a whole count from 1,000 has its thousands told apart, as the cut one below does (they
    // pinned `3000 files`, and the count beside Changes said `2999` where the Branch view said `2,999`).
    assert_eq!(changes_count_words(999, 0), "999 files");
    assert_eq!(changes_count_words(1000, 0), "1,000 files");
    assert_eq!(changes_count_words(2999, 0), "2,999 files");
    assert_eq!(changes_count_words(3000, 0), "3,000 files");
    // A cut one says what is kept of all there are, the numbers with their thousands told apart as the rest of the window writes them.
    assert_eq!(changes_count_words(3000, 1), "3,000 of 3,001 files");
    assert_eq!(changes_count_words(3000, 17_000), "3,000 of 20,000 files");
}

/// What git said of a project in which `kept` files are listed and `more` were past the last of them.
fn said(kept: usize, more: usize) -> Status {
    let file = |ix: usize| File { path: format!("src/file_{ix:05}.rs"), from: None, index: None, worktree: Some(Kind::Modified), conflict: None, untracked: false };
    Status { branch: Branch::default(), files: (0..kept).map(file).collect(), more }
}

#[gpui_kit::test]
fn the_line_over_the_list_of_uncommitted_changes_says_what_git_left_out_and_the_other_scopes_say_their_own_count(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = window(cx, quiet_workspace);
    let mut head = |scope: ReviewScope, status: Status, listed: usize| {
        view.update(cx, |ws, _| {
            ws.files.card.changes_scope = scope;
            ws.files.card.ship.read = Some(ship::Read {
                root: PathBuf::from("/tmp/ship-head"),
                status,
                branch_changes: None,
                at: Instant::now(),
                of: Vec::new(),
                settled: Vec::new(),
            });
            ws.changes_head_now(listed)
        })
    };
    // 20,000 files changed and git's answer was cut to the 3,000 that are kept: the line says so, and says that it is a cut one.
    assert_eq!(head(ReviewScope::Uncommitted, said(3000, 17_000), 0), ("3,000 of 20,000 files".to_string(), true));
    assert_eq!(head(ReviewScope::Uncommitted, said(3000, 1), 0), ("3,000 of 3,001 files".to_string(), true));
    // Whole: exactly as many as are kept is not cut, and a short list is told as it always was.
    assert_eq!(head(ReviewScope::Uncommitted, said(3000, 0), 0), ("3,000 files".to_string(), false));
    assert_eq!(head(ReviewScope::Uncommitted, said(1, 0), 0), ("1 file".to_string(), false));
    // The staged files and the files of the branch are the rows that were made of them: their count is the rows'.
    assert_eq!(head(ReviewScope::StagedOnly, said(3000, 17_000), 12), ("12 files".to_string(), false));
    assert_eq!(head(ReviewScope::StagedOnly, said(3000, 17_000), 1500), ("1,500 files".to_string(), false), "b205: and a whole count of them has its thousands told apart");
    assert_eq!(head(ReviewScope::BranchVsBase, said(3000, 17_000), 1), ("1 file".to_string(), false));
}

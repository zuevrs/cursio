//! The request to the agent where git's answer was cut to the most that are kept (b52): the agent is told that there are at least that
//! many files and not that there are that many, and a list that is whole is asked for in the words it always was.

use super::*;
use crate::gitops::{Branch, File, Kind, Status};
use crate::workspace::door_tests::quiet_workspace;
use crate::workspace::popover_kit::window;
use gpui_kit::TestAppContext;

/// What git said of a project in which `kept` files are changed and listed, and `more` were past the last of them.
fn said(kept: usize, more: usize) -> Status {
    let file = |ix: usize| File { path: format!("src/file_{ix:05}.rs"), from: None, index: None, worktree: Some(Kind::Modified), conflict: None, untracked: false };
    Status { branch: Branch::default(), files: (0..kept).map(file).collect(), more }
}

#[gpui_kit::test]
fn the_request_says_at_least_how_many_files_changed_where_git_left_some_out_and_as_it_did_where_it_did_not(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = window(cx, quiet_workspace);
    let mut request = |scope: ReviewScope, status: Status| {
        view.update(cx, |ws, _| {
            let root = PathBuf::from("/tmp/cut-ask");
            ws.files.tree = Some(files::Tree::far(root.clone()));
            ws.files.card.changes_scope = scope;
            ws.files.card.ship.read = Some(ship::Read { root, status, branch_changes: None, at: Instant::now(), of: Vec::new(), settled: Vec::new() });
            ws.review_request_now()
        })
    };
    // 20,000 files changed and git's answer was cut to the 3,000 that are kept: the agent is told that there are at least that many, in
    // the sentence that says what is to be reviewed, and again where the files that are not named are counted.
    let cut = request(ReviewScope::Uncommitted, said(3000, 17_000)).expect("a request for what is listed");
    assert_eq!(
        cut.lines().next(),
        Some("Review the changes that are not committed yet, staged or not in `cut-ask`: 3,000+ changed files."),
        "the whole sentence"
    );
    assert!(cut.contains("\n- and 2,960+ more files that are not named here\n"), "{cut}");
    // Whole: exactly as many as are kept is not cut, and a short list is asked for in the words it always had. Mended to the new fact of b205
    // over these two lines: a whole count from 1,000 has its thousands told apart, as the cut one above has (they pinned `3000 files.` and
    // `2960 more files`).
    let whole = request(ReviewScope::Uncommitted, said(3000, 0)).expect("a request for what is listed");
    assert_eq!(
        whole.lines().next(),
        Some("Review the changes that are not committed yet, staged or not in `cut-ask`: 3,000 files."),
        "the whole sentence"
    );
    assert!(whole.contains("\n- and 2,960 more files that are not named here\n"), "{whole}");
    let short = request(ReviewScope::Uncommitted, said(40, 0)).expect("a request for what is listed");
    assert_eq!(short.lines().next(), Some("Review the changes that are not committed yet, staged or not in `cut-ask`: 40 files."));
    assert!(!short.contains("more files that are not named"), "{short}");
    let one = request(ReviewScope::Uncommitted, said(1, 0)).expect("a request for what is listed");
    assert_eq!(one.lines().next(), Some("Review the changes that are not committed yet, staged or not in `cut-ask`: 1 file."));
    // The other scopes are made of rows that are kept as they are, and ask for their own count (as the line over the list says it).
    let staged = request(ReviewScope::StagedOnly, Status { files: said(40, 0).files.into_iter().map(|file| File { index: Some(Kind::Modified), ..file }).collect(), ..said(40, 17_000) });
    assert_eq!(staged.expect("a request").lines().next(), Some("Review the changes that are staged, what the next commit would hold in `cut-ask`: 40 files."));
}

#[test]
fn the_whole_request_for_a_cut_list_counts_the_files_it_names_and_the_rest_as_at_least() {
    let asked = |ix: usize| Asked { letter: "M", path: format!("src/f{ix}.rs"), said: String::new(), counts: Some((ix, 1)) };
    let files: Vec<Asked> = (0..MOST_NAMED + 2).map(asked).collect();
    let (added, removed) = (files.iter().map(|file| file.counts.unwrap().0).sum::<usize>(), files.len());
    let cut = review_request(ReviewScope::Uncommitted, "p", Some("main"), &files, true);
    // The sentence that says what is to be reviewed, and the line that counts the files that are not named, are the two that count.
    let head = format!("Review the changes that are not committed yet, staged or not in `p` (branch `main`): 42+ changed files, +{added} -{removed}.");
    assert_eq!(cut.lines().next(), Some(head.as_str()));
    assert_eq!(cut.lines().filter(|line| line.starts_with("- and ")).collect::<Vec<_>>(), ["- and 2+ more files that are not named here"]);
    // The rest is as the request of a whole list has it, word for word.
    let whole = review_request(ReviewScope::Uncommitted, "p", Some("main"), &files, false);
    let after = |text: &str| text.split_once("\n\nFiles:\n").map(|(_, rest)| rest.replace("2+ more", "2 more")).unwrap();
    assert_eq!(after(&cut), after(&whole));
}

/// b205: every number that the request says has its thousands told apart from 1,000 where the list is whole, as the window says every count:
/// the sentence, the lines put in and taken out in all, a file's own pair, and the files that are not named. The request is the person's own
/// message in the Thread, and it said `1234 files, +2733 -2468000` where the panel it came from says `1,234`.
#[test]
fn a_request_for_a_long_whole_list_tells_the_thousands_of_every_number_apart() {
    let asked = |ix: usize| Asked { letter: "M", path: format!("src/f{ix}.rs"), said: String::new(), counts: Some((if ix == 0 { 1500 } else { 1 }, 2000)) };
    let files: Vec<Asked> = (0..1234).map(asked).collect();
    let request = review_request(ReviewScope::Uncommitted, "p", None, &files, false);
    assert_eq!(
        request.lines().next(),
        Some("Review the changes that are not committed yet, staged or not in `p`: 1,234 files, +2,733 -2,468,000."),
        "the sentence and the total"
    );
    assert!(request.contains("\n- M src/f0.rs (+1,500 -2,000)\n"), "a file's own pair: {request}");
    assert!(request.contains("\n- M src/f1.rs (+1 -2,000)\n"), "a pair under a thousand is as it was on each side: {request}");
    assert!(request.contains("\n- and 1,194 more files that are not named here\n"), "{request}");
    // A short one, of small counts, is as it always was.
    let small: Vec<Asked> = (0..3).map(|ix| Asked { counts: Some((ix, 1)), ..asked(ix) }).collect();
    let short = review_request(ReviewScope::Uncommitted, "p", None, &small, false);
    assert_eq!(short.lines().next(), Some("Review the changes that are not committed yet, staged or not in `p`: 3 files, +3 -3."));
}

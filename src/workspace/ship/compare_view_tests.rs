//! What the comparison of two commits asks of `cursio git`, and how what git said of them is read: plain values, no window.

use super::*;

const FIRST: &str = "0123456789abcdef0123456789abcdef01234567";
const SECOND: &str = "89abcdef0123456789abcdef0123456789abcdef";

fn commit(oid: &str, subject: &str) -> gitops::Commit {
    gitops::Commit { oid: oid.to_string(), short: oid[..7].to_string(), subject: subject.to_string(), author: "Ana".to_string(), time: 0 }
}

#[test]
fn the_comparison_asks_for_diff_from_and_to_in_the_order_the_commits_were_picked_and_for_no_other_verb() {
    assert_eq!(Do::CompareChanges { from: FIRST.into(), to: SECOND.into() }.words(), ["diff", "--from", FIRST, "--to", SECOND, "--stat"]);
    assert_eq!(Do::ComparePatch { from: FIRST.into(), to: SECOND.into(), path: "src/a.rs".into() }.words(), ["diff", "--from", FIRST, "--to", SECOND, "--", "src/a.rs"]);
    // The same two commits the other way round are another question, and are asked as one.
    assert_ne!(Do::CompareChanges { from: SECOND.into(), to: FIRST.into() }.words(), Do::CompareChanges { from: FIRST.into(), to: SECOND.into() }.words());
    // A file whose name begins with a dash is a path and never an option.
    assert_eq!(
        Do::ComparePatch { from: FIRST.into(), to: SECOND.into(), path: "-odd.rs".into() }.words(),
        ["diff", "--from", FIRST, "--to", SECOND, "--", "./-odd.rs"]
    );
}

#[test]
fn what_git_says_of_two_commits_is_read_whole_and_a_reply_that_is_not_one_is_an_error_and_never_an_empty_answer() {
    let made = gitops::Compare { from: commit(FIRST, "Older"), to: commit(SECOND, "Newer"), standing: gitops::Standing::After, files: Vec::new(), more: 0 };
    let said = serde_json::json!({ "compare_changes": made.clone() });
    assert_eq!(compare_of(Ok(said)).expect("a reply that holds the comparison"), made);
    assert!(compare_of(Ok(serde_json::json!({ "nothing": 1 }))).is_err(), "a reply that says nothing of the two is not an empty list of files");
    let gone = compare_of(Err(gitops::Error::NoSuchCommit { name: SECOND.to_string() }));
    assert!(matches!(gone, Err(gitops::Error::NoSuchCommit { .. })), "what git said is what the page says: {gone:?}");
}

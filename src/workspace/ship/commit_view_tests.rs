//! What the page of a commit and the base picker ask of `cursio git`, and which branches the menu of the base lists: plain values, no window.

use super::*;

const OID: &str = "0123456789abcdef0123456789abcdef01234567";

fn branch(name: &str, remote: bool, current: bool) -> gitops::BranchRef {
    gitops::BranchRef { name: name.into(), current, remote, upstream: None, ahead: 0, behind: 0, oid: "a".into(), subject: String::new(), time: 0, past_remote: None }
}

#[test]
fn the_page_of_a_commit_and_the_base_picker_ask_for_diff_commit_and_branch_status_against_and_for_no_other_verb() {
    assert_eq!(Do::CommitChanges(OID.into()).words(), ["diff", "--commit", OID, "--stat"]);
    assert_eq!(Do::CommitPatch { oid: OID.into(), path: "src/a.rs".into() }.words(), ["diff", "--commit", OID, "--", "src/a.rs"]);
    // A file whose name begins with a dash is a path and never an option.
    assert_eq!(Do::CommitPatch { oid: OID.into(), path: "-odd.rs".into() }.words(), ["diff", "--commit", OID, "--", "./-odd.rs"]);
    assert_eq!(Do::BranchStatusAgainst("develop".into()).words(), ["branch-status", "--against", "develop"]);
    // A base that begins with a dash is the value of the flag, never a flag of its own.
    assert_eq!(Do::BranchStatusAgainst("-x".into()).words(), ["branch-status", "--against=-x"]);
}

#[test]
fn the_branches_a_base_can_be_picked_from_are_those_a_pull_request_goes_into_then_the_projects_own_and_never_the_one_checked_out_or_a_name_twice() {
    let found = [
        branch("feature", false, true),
        branch("develop", false, false),
        branch("scratch", false, false),
        branch("origin/feature", true, false),
        branch("origin/main", true, false),
        branch("origin/develop", true, false),
        branch("origin/HEAD", true, false),
        branch("-odd", false, false),
    ];
    // The remotes' own with the trunk first, then the project's own that are not there yet; the one that is checked out is none of them and a name that git could read as an option is left out.
    assert_eq!(compared_with(&found, Some("feature")), ["main", "develop", "scratch"]);
    assert!(compared_with(&[], None).is_empty());
    let many: Vec<_> = (0..30).map(|n| branch(&format!("b{n}"), false, false)).collect();
    assert_eq!(compared_with(&many, None).len(), MOST_COMPARED, "the menu is never longer than it holds");
}

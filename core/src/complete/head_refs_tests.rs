//! The refs that sit as files in `.git/refs` (a repository that never packed them): a branch that is called `HEAD` at the end of a longer name is a branch, and only the
//! `HEAD` that a remote points with is none (the packed refs say the same, `gitops::is_remote_head`).

use super::*;
use crate::testkit::scratch::Scratch;

fn ref_file(git_dir: &Path, name: &str) {
    let file = git_dir.join("refs").join(name);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, "0000000000000000000000000000000000000000\n").unwrap();
}

#[test]
fn a_loose_branch_that_is_called_head_at_the_end_of_a_longer_name_is_offered_and_the_head_of_a_remote_is_not() {
    let scratch = Scratch::new("loose-heads");
    let root = scratch.create();
    let git_dir = root.join(".git");
    std::fs::create_dir_all(&git_dir).unwrap();
    std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    for name in ["heads/main", "heads/team/HEAD", "remotes/origin/HEAD", "remotes/origin/main", "remotes/origin/team/HEAD", "tags/v1"] {
        ref_file(&git_dir, name);
    }
    let found = git_refs_in(root);
    let names = |group: &str| -> Vec<&str> { found.iter().filter(|candidate| candidate.group == group).map(|candidate| candidate.word.as_str()).collect() };
    let branches = names("branches");
    let remotes = names("remotes");
    assert!(branches.contains(&"main") && branches.contains(&"team/HEAD"), "a branch of the project that is called `team/HEAD` is a branch: {branches:?}");
    assert!(remotes.contains(&"origin/main") && remotes.contains(&"origin/team/HEAD"), "so is one of a remote: {remotes:?}");
    assert!(!remotes.contains(&"origin/HEAD"), "the head of the remote is the branch that it points at, offered under its own name: {remotes:?}");
    assert_eq!(names("tags"), ["v1"]);
    // `HEAD` itself is the one word of the group `refs`, once.
    assert_eq!(found.iter().filter(|candidate| candidate.word == "HEAD").count(), 1, "{:?}", words(&found));
}

fn words(list: &[Candidate]) -> Vec<&str> {
    list.iter().map(|candidate| candidate.word.as_str()).collect()
}

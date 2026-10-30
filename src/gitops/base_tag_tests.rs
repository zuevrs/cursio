//! A tag that is named like the base branch (b439; T3 #24258, Orca #34997). Git reads a short name through `refs/tags` before `refs/heads`
//! (`git help revisions`), so with a branch `dev` and a tag `dev` on another commit, `dev...HEAD`, `dev^{commit}` and `merge-base dev HEAD`
//! are all the TAG's, and the Branch view drew, probed and worded a base that the pull request does not go into. Every test runs real git on
//! a throwaway repository whose base branch has a tag of its own name on its first commit.

use super::tests::Place;
use super::*;
use std::path::PathBuf;

/// What a scene made: where the project is and its four commits. The tag of the base's name is on `start`.
struct Scene {
    repo: PathBuf,
    start: Oid,
    fork: Oid,
    base_tip: Oid,
    branch_tip: Oid,
}

/// A project whose base branch is `base`, with a tag of that name on its first commit, and a branch `feat` that left the base at `fork` and
/// is the one the folder is on. The base went on after that (`base_tip`) and changed the line that `feat` changed: so the base's branch
/// clashes with `feat`, and the tag, which `feat` has already, does not.
fn scene(place: &Place, base: &str) -> Scene {
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\ntwo\nthree\n");
    let start = place.save(&repo, "Start");
    place.git(&repo, &["tag", base]);
    if base != "main" {
        place.git(&repo, &["checkout", "-q", "-b", base]);
    }
    place.write(&repo, "a.txt", "one\ntwo base\nthree\n");
    let fork = place.save(&repo, "On the base");
    place.git(&repo, &["checkout", "-q", "-b", "feat"]);
    place.write(&repo, "a.txt", "one\ntwo feat\nthree\n");
    let branch_tip = place.save(&repo, "On the branch");
    // `switch` goes to a branch whatever a tag is called; `checkout` of an ambiguous name is not what this setup is about.
    place.git(&repo, &["switch", "-q", base]);
    place.write(&repo, "a.txt", "one\ntwo base again\nthree\n");
    let base_tip = place.save(&repo, "More on the base");
    place.git(&repo, &["switch", "-q", "feat"]);
    Scene { repo, start, fork, base_tip, branch_tip }
}

#[test]
fn the_graph_of_a_base_that_has_a_tag_of_its_name_is_drawn_from_the_branch() {
    let Some(place) = Place::new("base_tag_graph") else { return };
    let scene = scene(&place, "dev");
    // Both of the names are there, and they are two commits: the setup is what it says it is.
    assert_eq!(place.git(&scene.repo, &["rev-parse", "refs/tags/dev"]), scene.start);
    assert_eq!(place.git(&scene.repo, &["rev-parse", "refs/heads/dev"]), scene.base_tip);
    let found = graph(&scene.repo, "dev").unwrap();
    let place_of = |oid: &str| found.rows.iter().find(|row| row.commit.oid == oid).map(|row| (row.lane, row.fork));
    assert_eq!(place_of(&scene.base_tip), Some((Lane::Base, false)), "the base's newest commit is a row of the base's lane: {:?}", found.rows);
    assert_eq!(place_of(&scene.fork), Some((Lane::Base, true)), "the commit where the two parted is the fork");
    assert_eq!(place_of(&scene.branch_tip), Some((Lane::Branch, false)));
    assert_eq!(found.rows.len(), 3, "nothing of the tag's reading is a row: {:?}", found.rows);
    let tip = found.rows.iter().find(|row| row.commit.oid == scene.base_tip).unwrap();
    assert_eq!(tip.refs, ["dev"], "the base is told by the name it was asked for");
    assert_eq!(found.base, "dev");
}

#[test]
fn a_base_that_has_a_tag_of_its_name_is_probed_as_the_branch_and_not_as_the_tag() {
    let Some(place) = Place::new("base_tag_probe") else { return };
    let scene = scene(&place, "dev");
    let found = probe(&scene.repo, "dev").unwrap();
    // The tag's commit is one that `feat` has already: merged with it there is nothing to settle, and the card would say that it merges
    // cleanly with a base that it does not go into. The branch changed the line that `feat` changed.
    assert_eq!(found.line(), "1 conflict with dev", "{found:?}");
    match found {
        Probe::Conflicts { files, .. } => {
            assert_eq!(files[0].path, "a.txt");
            assert_eq!(files[0].by.as_ref().map(|commit| commit.oid.as_str()), Some(scene.base_tip.as_str()), "the commit that made it is the base's own");
        }
        other => panic!("not conflicts: {other:?}"),
    }
}

#[test]
fn the_base_that_the_branch_view_finds_is_the_branch_of_the_usual_name_and_not_a_tag_of_it() {
    let Some(place) = Place::new("base_tag_found") else { return };
    let scene = scene(&place, "main");
    assert_eq!(place.git(&scene.repo, &["rev-parse", "refs/tags/main"]), scene.start);
    let (name, merge_base) = base_merge_oid(&scene.repo).unwrap();
    assert_eq!((name.as_str(), merge_base.as_str()), ("main", scene.fork.as_str()), "the branch left main at `fork`; the tag is older");
    let standing = base_standing(&scene.repo).unwrap().expect("main is a base");
    assert_eq!((standing.name.as_str(), standing.behind), ("main", 1), "main has one commit that the folder has not");
    let changes = branch_changes(&scene.repo).unwrap();
    assert_eq!(changes.merge_base, scene.fork);
}

#[test]
fn two_worktrees_are_read_against_the_trunk_branch_and_not_against_a_tag_of_its_name() {
    let Some(place) = Place::new("base_tag_overlap") else { return };
    let repo = place.repo("r");
    for file in ["a.txt", "b.txt", "c.txt"] {
        place.write(&repo, file, "start\n");
    }
    place.save(&repo, "Start");
    place.git(&repo, &["tag", "main"]);
    // `main` goes on, and the two Worktrees leave it at two different commits: neither of them changed a.txt itself, so they do not clash on it.
    place.write(&repo, "a.txt", "once\n");
    let first = place.save(&repo, "main, once");
    let (one, two) = (place.dir.join("one"), place.dir.join("two"));
    place.git(&repo, &["worktree", "add", "-q", "-b", "one", one.to_str().unwrap(), &first]);
    place.write(&repo, "a.txt", "twice\n");
    place.save(&repo, "main, twice");
    place.git(&repo, &["worktree", "add", "-q", "-b", "two", two.to_str().unwrap(), "refs/heads/main"]);
    place.write(&one, "b.txt", "b, one's way\n");
    place.write(&two, "c.txt", "c, two's way\n");
    let folders = [one.clone(), two.clone()];
    let overlap = super::overlap::find_with(&disk::git().unwrap(), &folders, Duration::from_secs(60)).expect("git answered");
    assert_eq!(overlap.worktrees.len(), 2, "both are Worktrees of one repository: {overlap:?}");
    assert!(overlap.clashes.is_empty(), "a.txt is what main changed, not what either Worktree did: {overlap:?}");
}

#[cfg(feature = "gui")]
#[test]
fn what_a_branch_adds_is_read_against_the_base_branch_and_not_against_a_tag_of_its_name() {
    let Some(place) = Place::new("base_tag_range") else { return };
    let scene = scene(&place, "dev");
    let diff = branch_diff(&scene.repo, "dev").unwrap();
    // From where `feat` left `dev`: the line is changed from what the base had then, not from what the tag's commit had.
    assert!(diff.contains("-two base\n") && diff.contains("+two feat\n"), "{diff}");
    assert!(!diff.contains("-two\n"), "the tag's commit is not what the branch is read against: {diff}");
    let added = branch_commits(&scene.repo, "dev", 10).unwrap();
    assert_eq!((added.count, added.subjects), (1, vec!["On the branch".to_string()]));
    assert_eq!(base_subjects(&scene.repo, "dev", 5).unwrap(), ["More on the base", "On the base", "Start"]);
}

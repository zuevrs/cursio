//! Whether two Worktrees of one repository clash (b28): a clash for one file and none for two, none for the same change made twice, the
//! changes that are not committed and the files that git does not know yet, a set that is cut, and what is said when git cannot answer. Real
//! repositories in temporary folders, never a network and never a real agent.

use super::overlap::{MOST_PATHS, find_with};
use super::tests::Place;
use super::*;
use std::fs;
use std::path::PathBuf;

/// The time that the code is given to find the clashes: the end of a hang, and no pace that is pinned (the cases where it runs out give a time of their own). A Windows laptop where
/// other runs hold every thread takes more than a minute for the calls of git of one case (b2715), so it goes through the slack like every wait of a test.
fn in_time() -> Duration {
    crate::testkit::slack_for(Duration::from_secs(180))
}

/// A repository with `main` holding `a.txt`, `b.txt` and `src/x.rs`, and two Worktrees `one` and `two` cut from it, all in the test's place.
fn two(place: &Place) -> (PathBuf, PathBuf, PathBuf) {
    let repo = place.repo("r");
    place.write(&repo, "a.txt", "alpha\n");
    place.write(&repo, "b.txt", "beta\n");
    place.write(&repo, "src/x.rs", "fn x() {}\n");
    place.save(&repo, "base");
    let (one, two) = (place.dir.join("one"), place.dir.join("two"));
    place.git(&repo, &["worktree", "add", "-q", "-b", "one", one.to_str().unwrap()]);
    place.git(&repo, &["worktree", "add", "-q", "-b", "two", two.to_str().unwrap()]);
    (repo, one, two)
}

fn found(folders: &[&Path]) -> super::overlap::Overlap {
    let folders: Vec<PathBuf> = folders.iter().map(|folder| folder.to_path_buf()).collect();
    find_with(&disk::git().unwrap(), &folders, in_time()).expect("git answered")
}

fn clashes(overlap: &super::overlap::Overlap) -> Vec<Vec<&str>> {
    overlap.clashes.iter().map(|clash| clash.paths.iter().map(String::as_str).collect()).collect()
}

fn inside(overlap: &super::overlap::Overlap) -> Vec<Vec<usize>> {
    overlap.worktrees.iter().map(|tree| tree.inside.clone()).collect()
}

fn commit(place: &Place, tree: &Path, message: &str) {
    place.git(tree, &["add", "-A"]);
    place.git(tree, &["commit", "-q", "-m", message]);
}

#[test]
fn two_worktrees_that_changed_different_files_do_not_clash() {
    let Some(place) = Place::new("overlap-different") else { return };
    let (_repo, one, two) = two(&place);
    place.write(&one, "a.txt", "alpha, one's way\n");
    place.write(&two, "b.txt", "beta, two's way\n");
    commit(&place, &one, "one");

    let overlap = found(&[&one, &two]);

    assert_eq!(inside(&overlap), [vec![0], vec![1]], "both are Worktrees of one repository");
    assert!(overlap.clashes.is_empty(), "{overlap:?}");
}

#[test]
fn one_file_that_both_changed_differently_is_a_clash_committed_or_not() {
    let Some(place) = Place::new("overlap-one-file") else { return };
    let (_repo, one, two) = two(&place);
    // One committed it, the other has not yet: the second is a change of a tracked file that is not committed.
    place.write(&one, "src/x.rs", "fn x() { one() }\n");
    commit(&place, &one, "one");
    place.write(&two, "src/x.rs", "fn x() { two() }\n");
    place.write(&two, "b.txt", "beta, two's way\n");

    let overlap = found(&[&one, &two]);

    assert_eq!(clashes(&overlap), [["src/x.rs"]]);
    assert_eq!((overlap.clashes[0].a, overlap.clashes[0].b, overlap.clashes[0].many), (0, 1, false));
}

#[test]
fn files_that_git_does_not_know_yet_count_and_a_change_that_is_the_same_in_both_does_not() {
    let Some(place) = Place::new("overlap-untracked") else { return };
    let (_repo, one, two) = two(&place);
    // A new file in both with different words: a clash. The same new file in both, and the same edit in both: they will merge.
    place.write(&one, "notes.md", "one wrote this\n");
    place.write(&two, "notes.md", "two wrote this\n");
    place.write(&one, "same.md", "the same\n");
    place.write(&two, "same.md", "the same\n");
    place.write(&one, "a.txt", "alpha, edited\n");
    place.write(&two, "a.txt", "alpha, edited\n");
    commit(&place, &one, "one");

    let overlap = found(&[&one, &two]);

    assert_eq!(clashes(&overlap), [["notes.md"]], "only the file that differs");
}

#[test]
fn a_delete_in_one_and_an_edit_in_the_other_clash_and_a_delete_in_both_does_not() {
    let Some(place) = Place::new("overlap-delete") else { return };
    let (_repo, one, two) = two(&place);
    fs::remove_file(one.join("a.txt")).unwrap();
    place.write(&two, "a.txt", "alpha, edited\n");
    fs::remove_file(one.join("b.txt")).unwrap();
    fs::remove_file(two.join("b.txt")).unwrap();

    let overlap = found(&[&one, &two]);

    assert_eq!(clashes(&overlap), [["a.txt"]]);
}

#[test]
fn a_rename_counts_as_its_old_path_and_its_new_one() {
    let Some(place) = Place::new("overlap-rename") else { return };
    let (_repo, one, two) = two(&place);
    place.git(&one, &["mv", "b.txt", "c.txt"]);
    place.write(&two, "b.txt", "beta, edited\n");

    let overlap = found(&[&one, &two]);

    assert_eq!(clashes(&overlap), [["b.txt"]], "one took it away and the other changed it");
}

#[test]
fn a_worktree_that_is_put_back_has_no_clash_any_more() {
    let Some(place) = Place::new("overlap-reset") else { return };
    let (_repo, one, two) = two(&place);
    place.write(&one, "a.txt", "alpha, one\n");
    place.write(&two, "a.txt", "alpha, two\n");
    assert_eq!(found(&[&one, &two]).clashes.len(), 1);

    place.git(&two, &["checkout", "-q", "--", "a.txt"]);

    assert!(found(&[&one, &two]).clashes.is_empty());
}

/// `one` has changed `a.txt` in two commits and added `c.txt`, and `two` has changed `a.txt` in its own way and not committed it: they clash.
/// Then the pull request of `one` is squash-merged, which puts ONE commit with all of its work on the trunk and none of its own commits, so
/// the base that `git merge-base` finds for `one` is still where it was cut. Returns the commit that the squash made.
fn squashed(place: &Place) -> (PathBuf, PathBuf, PathBuf, String) {
    let (repo, one, two) = two(place);
    place.write(&one, "a.txt", "alpha, one's way\n");
    commit(place, &one, "one: first");
    place.write(&one, "a.txt", "alpha, one's way, mended\n");
    place.write(&one, "c.txt", "gamma\n");
    commit(place, &one, "one: second");
    place.write(&two, "a.txt", "alpha, two's way\n");
    assert_eq!(clashes(&found(&[&one, &two])), [["a.txt"]], "not merged yet: they clash");
    place.git(&repo, &["merge", "-q", "--squash", "one"]);
    place.git(&repo, &["commit", "-q", "-m", "one (#1)"]);
    let squash = place.git(&repo, &["rev-parse", "main"]);
    assert_ne!(place.git(&repo, &["merge-base", "main", "one"]), squash, "a squash leaves the branch out of the trunk's history");
    (repo, one, two, squash)
}

#[test]
fn a_worktree_whose_work_the_trunk_took_as_a_squash_is_no_clash_and_is_one_again_when_it_has_more() {
    let Some(place) = Place::new("overlap-squashed") else { return };
    let (_repo, one, two, _squash) = squashed(&place);

    let overlap = found(&[&one, &two]);

    assert!(overlap.clashes.is_empty(), "the work of `one` is on the trunk and nothing of it is left to merge: {overlap:?}");
    // The files of `two` are still its changes, and `one` meets it again where it goes on past the merge.
    place.write(&one, "a.txt", "alpha, one's way, after the merge\n");
    assert_eq!(clashes(&found(&[&one, &two])), [["a.txt"]], "a change that is not on the trunk counts, committed or not");
    place.git(&one, &["checkout", "-q", "--", "a.txt"]);
    place.write(&one, "d.txt", "delta\n");
    place.write(&two, "d.txt", "delta, two's way\n");
    assert_eq!(clashes(&found(&[&one, &two])), [["d.txt"]], "a new file that git does not know yet is not on the trunk either");
}

#[test]
fn a_squash_that_is_only_in_the_remotes_trunk_leaves_the_worktree_out_too() {
    let Some(place) = Place::new("overlap-squashed-remote") else { return };
    let (repo, one, two, squash) = squashed(&place);
    // The squash was made on GitHub and the folder has fetched and not pulled: the remote's trunk has it and the local one does not.
    place.git(&repo, &["reset", "-q", "--hard", "HEAD~1"]);
    place.git(&repo, &["update-ref", "refs/remotes/origin/main", &squash]);
    let overlap = found(&[&one, &two]);
    assert!(overlap.clashes.is_empty(), "the work of `one` is on origin/main: {overlap:?}");
}

#[cfg(unix)]
#[test]
fn a_path_with_odd_letters_is_told_as_a_line_shows_it() {
    let Some(place) = Place::new("overlap-odd") else { return };
    let (_repo, one, two) = two(&place);
    let name = "docs/\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466} line\nbreak.md";
    place.write(&one, name, "one\n");
    place.write(&two, name, "two\n");

    let overlap = found(&[&one, &two]);

    assert_eq!(clashes(&overlap), [["docs/\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466} line?break.md"]]);
}

#[test]
fn a_set_cut_at_the_most_says_many_and_a_whole_one_does_not() {
    let Some(place) = Place::new("overlap-many") else { return };
    let (_repo, one, two) = two(&place);
    for at in 0..=MOST_PATHS {
        place.write(&one, &format!("gen/f{at:05}.txt"), "one\n");
        place.write(&two, &format!("gen/f{at:05}.txt"), "two\n");
    }

    let overlap = found(&[&one, &two]);

    assert_eq!(overlap.clashes.len(), 1);
    assert!(overlap.clashes[0].many, "3,001 paths are one more than a set is read for");
    assert_eq!(overlap.clashes[0].paths.len(), MOST_PATHS);
    // Exactly the most is a whole set.
    fs::remove_file(one.join(format!("gen/f{MOST_PATHS:05}.txt"))).unwrap();
    fs::remove_file(two.join(format!("gen/f{MOST_PATHS:05}.txt"))).unwrap();
    let whole = found(&[&one, &two]);
    assert!(!whole.clashes[0].many && whole.clashes[0].paths.len() == MOST_PATHS, "{}", whole.clashes[0].paths.len());
}

#[test]
fn two_helpers_in_one_worktree_are_one_and_the_persons_own_checkout_is_not_a_worktree() {
    let Some(place) = Place::new("overlap-same") else { return };
    let (repo, one, two) = two(&place);
    fs::create_dir_all(one.join("src")).unwrap();
    let outside = place.dir.join("not-a-repo");
    fs::create_dir_all(&outside).unwrap();

    let overlap = found(&[&one, &one.join("src"), &repo, &outside, &two]);

    assert_eq!(inside(&overlap), [vec![0, 1], vec![4]], "the checkout and a folder with no repository are in none");
}

/// A `git` that says what it was asked and ends as told: for the cases where git is old, late or not there.
#[cfg(unix)]
fn stand_in(place: &Place, body: &str) -> PathBuf {
    crate::testkit::stage::executable(&place.dir.join("bin-git"), format!("#!/bin/sh\n{body}\n"))
}

#[cfg(unix)]
#[test]
fn fewer_than_two_worktrees_run_no_git_at_all() {
    let Some(place) = Place::new("overlap-no-git") else { return };
    let (repo, one, _two) = two(&place);
    let marker = place.dir.join("git-was-run");
    let git = stand_in(&place, &format!("echo run >> {}\nexit 0", marker.display()));
    let (outside, solo) = (place.dir.join("outside"), vec![one.clone(), repo.clone()]);
    fs::create_dir_all(&outside).unwrap();

    let said = find_with(&git, &solo, in_time()).expect("nothing to ask is no failure");

    assert!(said.worktrees.is_empty() && said.clashes.is_empty(), "{said:?}");
    assert!(!marker.exists(), "one Worktree and the person's checkout: git was not run");
}

#[cfg(unix)]
#[test]
fn a_git_that_is_old_or_absent_says_nothing_and_never_a_wrong_thing() {
    let Some(place) = Place::new("overlap-old-git") else { return };
    let (_repo, one, two) = two(&place);
    place.write(&one, "a.txt", "one\n");
    place.write(&two, "a.txt", "two\n");
    let folders = vec![one.clone(), two.clone()];

    // An old git does not know `--no-optional-locks`: it ends with a usage error, and every call says what was given to it.
    let log = place.dir.join("calls");
    let old = stand_in(&place, &format!("echo \"$GIT_OPTIONAL_LOCKS $GIT_NO_LAZY_FETCH $*\" >> {}\necho 'unknown option: --no-optional-locks' >&2\nexit 129", log.display()));
    let said = find_with(&old, &folders, in_time()).expect("an old git is not a late one");
    assert!(said.clashes.is_empty(), "{said:?}");
    let calls = fs::read_to_string(&log).unwrap();
    assert!(calls.lines().all(|call| call.starts_with("0 1 --no-optional-locks ")), "no lock is asked for, and no fetch is made: {calls}");

    // No git at all.
    let said = find_with(Path::new("/nonexistent/git"), &folders, in_time()).expect("absent is not late");
    assert!(said.clashes.is_empty());

    // A git that answers late says nothing and is not told as an answer.
    let slow = stand_in(&place, "sleep 5");
    assert!(find_with(&slow, &folders, Duration::from_millis(300)).is_none());
}

#[test]
fn a_repository_with_no_trunk_of_the_usual_names_says_nothing() {
    let Some(place) = Place::new("overlap-no-trunk") else { return };
    let (repo, one, two) = two(&place);
    place.write(&one, "a.txt", "one\n");
    place.write(&two, "a.txt", "two\n");
    place.git(&repo, &["checkout", "-q", "-b", "develop"]);
    place.git(&repo, &["branch", "-q", "-D", "main"]);

    let overlap = found(&[&one, &two]);

    assert!(overlap.clashes.is_empty(), "{overlap:?}");
}

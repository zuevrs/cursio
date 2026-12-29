//! `Clean up branches` (`gitops::branches`): what is offered, what is never offered, and that a batch that was deleted comes back whole. Every
//! test runs real git on throwaway repositories, and a remote that is a folder, so that what git thinks of a branch (merged, gone, refused by
//! `-d`) is git's and not a guess of ours.

use super::branches::{self, Cleaned, KEEP_SECS, Selection, Why};
use super::branches::Because;
use super::tests::Place;
use super::*;
use serde_json::Value;
use std::fs;
use std::path::PathBuf;

const NOW: i64 = 1_800_000_000;

/// A commit on the branch the folder is on, and its name.
fn commit(place: &Place, repo: &Path, file: &str, text: &str) -> String {
    fs::write(repo.join(file), text).unwrap();
    place.git(repo, &["add", "-A"]);
    place.git(repo, &["commit", "-q", "-m", &format!("write {file}")]);
    place.git(repo, &["rev-parse", "HEAD"])
}

/// A repository on `main` with one commit.
fn start(place: &Place, name: &str) -> PathBuf {
    let repo = place.repo(name);
    commit(place, &repo, "a.txt", "a\n");
    repo
}

/// The branch `name` with one commit of its own, and the folder on `main` again.
fn side(place: &Place, repo: &Path, name: &str) -> String {
    place.git(repo, &["checkout", "-q", "-b", name]);
    let oid = commit(place, repo, &format!("{}.txt", name.replace('/', "_")), name);
    place.git(repo, &["checkout", "-q", "main"]);
    oid
}

/// The branch `name`, merged into `main` with a merge commit, and the folder on `main`.
fn merged(place: &Place, repo: &Path, name: &str) {
    side(place, repo, name);
    place.git(repo, &["merge", "-q", "--no-ff", "-m", &format!("merge {name}"), name]);
}

fn names(found: &branches::Cleanup) -> Vec<&str> {
    found.candidates.iter().map(|branch| branch.name.as_str()).collect()
}

fn exists(place: &Place, repo: &Path, name: &str) -> bool {
    place.raw(repo, &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{name}")]).status.success()
}

fn undo_refs(place: &Place, repo: &Path) -> Vec<String> {
    place.git(repo, &["for-each-ref", "--format=%(refname)", "refs/cursio/undo"]).lines().map(str::to_string).collect()
}

/// A remote that is a folder, with the branches of the project pushed to it and followed.
fn with_remote(place: &Place, repo: &Path, pushed: &[&str]) -> PathBuf {
    let remote = place.init("origin.git", true);
    place.git(repo, &["remote", "add", "origin", &remote.display().to_string()]);
    place.git(repo, &["push", "-q", "-u", "origin", "main"]);
    for name in pushed {
        place.git(repo, &["push", "-q", "-u", "origin", name]);
    }
    remote
}

fn all(kind_gone: bool, kind_merged: bool) -> Selection {
    Selection { gone: kind_gone, merged: kind_merged, names: Vec::new() }
}

fn named(list: &[&str]) -> Selection {
    Selection { names: list.iter().map(|name| name.to_string()).collect(), ..Selection::default() }
}

#[test]
fn a_branch_that_is_in_main_is_offered_and_one_with_work_of_its_own_is_not() {
    let Some(place) = Place::new("br_merged") else { return };
    let repo = start(&place, "p");
    merged(&place, &repo, "done");
    side(&place, &repo, "busy");
    // A branch that was cut from main and has nothing yet is in main, too.
    place.git(&repo, &["branch", "fresh"]);
    let found = branches::cleanup(&repo).unwrap();
    assert_eq!(found.default.as_deref(), Some("main"));
    let mut offered = names(&found);
    offered.sort_unstable();
    assert_eq!(offered, ["done", "fresh"], "busy has a commit that main has not");
    assert!(found.candidates.iter().all(|branch| branch.merged && !branch.gone));
    assert_eq!(found.left_alone, [branches::LeftAlone { name: "main".into(), why: Why::Default, path: None }], "main is in main, and is never offered");
    let done = found.candidates.iter().find(|branch| branch.name == "done").unwrap();
    assert_eq!(done.oid, place.git(&repo, &["rev-parse", "done"]));
    assert_eq!(done.subject, "write done.txt");
    assert!(done.time > 0);
}

#[test]
fn the_branch_the_folder_is_on_is_left_alone_even_when_it_is_merged() {
    let Some(place) = Place::new("br_current") else { return };
    let repo = start(&place, "p");
    merged(&place, &repo, "done");
    merged(&place, &repo, "other");
    place.git(&repo, &["checkout", "-q", "done"]);
    let found = branches::cleanup(&repo).unwrap();
    assert_eq!(names(&found), ["other"]);
    let alone: Vec<(&str, Why)> = found.left_alone.iter().map(|alone| (alone.name.as_str(), alone.why)).collect();
    assert!(alone.contains(&("done", Why::Current)) && alone.contains(&("main", Why::Default)), "{alone:?}");
    assert_eq!(
        branches::left_alone_line(&found.left_alone).unwrap(),
        format!("left alone: {}", found.left_alone.iter().map(|alone| alone.words()).collect::<Vec<_>>().join(", "))
    );
}

#[test]
fn a_branch_with_a_worktree_is_left_alone_and_the_folder_is_named() {
    let Some(place) = Place::new("br_worktree") else { return };
    let repo = start(&place, "p");
    merged(&place, &repo, "task");
    merged(&place, &repo, "loose");
    let folder = place.dir.join("task-folder");
    place.git(&repo, &["worktree", "add", "-q", &folder.display().to_string(), "task"]);
    let found = branches::cleanup(&repo).unwrap();
    assert_eq!(names(&found), ["loose"], "the branch of the worktree is not offered");
    let task = found.left_alone.iter().find(|alone| alone.name == "task").expect("it is named");
    assert_eq!(task.why, Why::Worktree);
    assert!(task.path.as_deref().is_some_and(|path| path.ends_with("task-folder")), "{task:?}");
    assert!(task.words().contains("task-folder"));
    assert_eq!(task.words(), format!("task (checked out in {})", task.path.as_deref().unwrap()), "the name, and what keeps it in brackets");
    // From inside the worktree the same is told: main's folder has main, and the worktree is on its own.
    let from_there = branches::cleanup(&folder).unwrap();
    assert_eq!(names(&from_there), ["loose"]);
    assert!(from_there.left_alone.iter().any(|alone| alone.name == "task" && alone.why == Why::Current));
    // A name that a worktree has is not deleted, even when it is asked for by name.
    let said = branches::delete(&repo, &named(&["task"]), false, NOW).unwrap();
    assert!(said.deleted.is_empty() && said.batch.is_none());
    assert_eq!(said.kept[0].because, Because::LeftAlone);
    assert!(said.kept[0].said.starts_with("it is never deleted from here: checked out in ") && !said.kept[0].said.contains("task (") && said.kept[0].said.matches("task").count() == 1, "the reason does not say the name again: {}", said.kept[0].said);
    assert!(exists(&place, &repo, "task"));
}

#[test]
fn a_branch_whose_upstream_is_gone_is_offered_and_one_whose_upstream_is_there_is_not() {
    let Some(place) = Place::new("br_gone") else { return };
    let repo = start(&place, "p");
    side(&place, &repo, "squashed");
    side(&place, &repo, "alive");
    with_remote(&place, &repo, &["squashed", "alive"]);
    // The pull request of `squashed` was merged on GitHub as one commit, and its branch was deleted there.
    place.git(&repo, &["push", "-q", "origin", "--delete", "squashed"]);
    let found = branches::cleanup(&repo).unwrap();
    assert_eq!(names(&found), ["squashed"], "alive follows a branch that is still there");
    let squashed = &found.candidates[0];
    assert!(squashed.gone && !squashed.merged, "its commit is not in main: that is what a squash merge looks like to git");
    assert_eq!(squashed.upstream.as_deref(), Some("origin/squashed"));
}

#[test]
fn the_gone_ones_come_first_and_each_kind_is_the_newest_first() {
    let Some(place) = Place::new("br_order") else { return };
    let repo = start(&place, "p");
    // The tip of each branch has a date of its own, so that the order is the same on every machine and every second.
    let side_at = |name: &str, when: i64| {
        place.git(&repo, &["checkout", "-q", "-b", name]);
        fs::write(repo.join(format!("{name}.txt")), name).unwrap();
        place.git(&repo, &["add", "-A"]);
        let stamp = format!("{when} +0000");
        let made = super::run(
            &disk::git().unwrap(),
            &repo,
            &["commit", "-q", "-m", name],
            &[("GIT_COMMITTER_DATE", &stamp), ("GIT_AUTHOR_DATE", &stamp)],
            None,
            Duration::from_secs(60),
        )
        .unwrap();
        assert!(made.ok(), "{}", made.said());
        place.git(&repo, &["checkout", "-q", "main"]);
    };
    for (name, when) in [("merged-old", 1_000_000_100), ("merged-new", 1_000_000_900)] {
        side_at(name, when);
        place.git(&repo, &["merge", "-q", "--no-ff", "-m", name, name]);
    }
    side_at("gone-old", 1_000_000_200);
    side_at("gone-new", 1_000_000_800);
    with_remote(&place, &repo, &["gone-old", "gone-new"]);
    place.git(&repo, &["push", "-q", "origin", "--delete", "gone-old", "gone-new"]);
    let found = branches::cleanup(&repo).unwrap();
    assert_eq!(names(&found), ["gone-new", "gone-old", "merged-new", "merged-old"]);
    assert_eq!(found.candidates[0].time, 1_000_000_800);
}

#[test]
fn with_no_default_branch_only_the_gone_ones_are_offered_and_nothing_fails() {
    let Some(place) = Place::new("br_nodefault") else { return };
    let repo = start(&place, "p");
    place.git(&repo, &["branch", "-m", "main", "trunk"]);
    place.git(&repo, &["branch", "kept"]);
    let found = branches::cleanup(&repo).unwrap();
    assert_eq!(found.default, None);
    assert!(found.candidates.is_empty(), "nothing can be merged into a default that is not there");
    assert!(branches::cleanup_text(&found).contains("no default branch"));
}

#[test]
fn the_default_branch_is_the_one_the_remote_says_before_main() {
    let Some(place) = Place::new("br_originhead") else { return };
    let repo = start(&place, "p");
    place.git(&repo, &["branch", "develop"]);
    with_remote(&place, &repo, &["develop"]);
    place.git(&repo, &["remote", "set-head", "origin", "develop"]);
    let found = branches::cleanup(&repo).unwrap();
    assert_eq!(found.default.as_deref(), Some("develop"));
    assert!(found.left_alone.iter().any(|alone| alone.name == "develop" && alone.why == Why::Default));
}

#[test]
fn the_default_branch_is_read_from_the_only_remote_whatever_it_is_called() {
    let Some(place) = Place::new("br_up_head") else { return };
    let repo = start(&place, "p");
    place.git(&repo, &["branch", "develop"]);
    with_remote(&place, &repo, &["develop"]);
    place.git(&repo, &["remote", "set-head", "origin", "develop"]);
    place.git(&repo, &["remote", "rename", "origin", "up"]);
    let found = branches::cleanup(&repo).unwrap();
    assert_eq!(found.default.as_deref(), Some("develop"), "the head of `up` says so, as the head of `origin` would");
    assert!(found.left_alone.iter().any(|alone| alone.name == "develop" && alone.why == Why::Default));
}

#[test]
fn a_default_branch_that_only_the_remote_has_is_what_merged_is_read_against_whatever_the_remote_is_called() {
    let Some(place) = Place::new("br_up_trunk") else { return };
    let repo = start(&place, "p");
    merged(&place, &repo, "done");
    side(&place, &repo, "busy");
    let remote = place.init("up.git", true);
    place.git(&repo, &["remote", "add", "up", &remote.display().to_string()]);
    place.git(&repo, &["push", "-q", "up", "main:trunk"]);
    place.git(&repo, &["remote", "set-head", "up", "trunk"]);
    // No branch of the project is called `trunk`, `main` or `master`: the default is the remote's.
    place.git(&repo, &["branch", "-m", "main", "work"]);
    let found = branches::cleanup(&repo).unwrap();
    assert_eq!(found.default.as_deref(), Some("trunk"));
    assert_eq!(names(&found), ["done"], "done is in trunk and busy has a commit that trunk has not");
}

#[test]
fn a_remote_with_a_slash_in_its_name_is_cut_where_its_name_ends_and_its_own_head_is_no_branch() {
    let Some(place) = Place::new("br_slash_remote") else { return };
    let repo = start(&place, "p");
    let remote = place.init("team-origin.git", true);
    let added = place.raw(&repo, &["remote", "add", "team/origin", &remote.display().to_string()]);
    if !added.status.success() {
        println!("SKIPPED: this git does not take a slash in the name of a remote: {}", String::from_utf8_lossy(&added.stderr).trim());
        return;
    }
    place.git(&repo, &["push", "-q", "team/origin", "main:main"]);
    place.git(&repo, &["remote", "set-head", "team/origin", "main"]);
    let found = super::branches(&repo).unwrap();
    let theirs: Vec<(&str, &str)> = found.iter().filter(|branch| branch.remote).map(|branch| (branch.name.as_str(), branch.switch_name())).collect();
    assert_eq!(theirs, [("team/origin/main", "main")], "{found:?}");
}

#[test]
fn a_remotes_branch_is_cut_by_the_longest_remote_name_that_begins_it() {
    let remotes: Vec<String> = ["team", "team/origin", "up"].iter().map(|name| name.to_string()).collect();
    for (name, want) in [
        ("team/origin/main", Some("main")),
        ("team/main", Some("main")),
        ("team/origin2/x", Some("origin2/x")),
        ("up/feature/x", Some("feature/x")),
        ("other/main", None),
        ("up", None),
        ("upx/y", None),
    ] {
        assert_eq!(past_remote(name, &remotes).as_deref(), want, "{name}");
    }
    // Where the remotes were not asked, or a server from before the field sent the branch, the name is cut at its first slash.
    let old = r#"{"name":"origin/feature/x","current":false,"remote":true,"upstream":null,"ahead":0,"behind":0,"oid":"a","subject":"","time":0}"#;
    let branch: BranchRef = serde_json::from_str(old).unwrap();
    assert_eq!((branch.past_remote.as_deref(), branch.switch_name()), (None, "feature/x"));
    assert_eq!(BranchRef { past_remote: Some("main".into()), name: "team/origin/main".into(), ..branch }.switch_name(), "main");
}

#[test]
fn a_dry_run_changes_nothing_and_names_what_would_go() {
    let Some(place) = Place::new("br_dry") else { return };
    let repo = start(&place, "p");
    merged(&place, &repo, "one");
    merged(&place, &repo, "two");
    let before = place.git(&repo, &["for-each-ref"]);
    let plan = branches::plan(&repo, &all(false, true)).unwrap();
    assert!(plan.dry_run && plan.batch.is_none() && plan.deleted.is_empty());
    let mut would: Vec<&str> = plan.names();
    would.sort_unstable();
    assert_eq!(would, ["one", "two"]);
    assert_eq!(place.git(&repo, &["for-each-ref"]), before, "not a ref moved, none was written");
    let text = branches::cleaned_text(&plan);
    assert!(text.contains("would delete 2 branches (nothing is done without --yes)"), "{text}");
}

#[test]
fn a_delete_keeps_each_tip_first_and_one_restore_brings_the_whole_batch_back() {
    let Some(place) = Place::new("br_restore") else { return };
    let repo = start(&place, "p");
    merged(&place, &repo, "one");
    merged(&place, &repo, "feature/two");
    let tips = [("one", place.git(&repo, &["rev-parse", "one"])), ("feature/two", place.git(&repo, &["rev-parse", "feature/two"]))];
    let done = branches::delete(&repo, &all(false, true), false, NOW).unwrap();
    assert!(!done.dry_run && done.kept.is_empty(), "{done:?}");
    assert_eq!(done.batch.as_deref(), Some("1800000000"));
    let mut deleted = done.names();
    deleted.sort_unstable();
    assert_eq!(deleted, ["feature/two", "one"]);
    assert!(!exists(&place, &repo, "one") && !exists(&place, &repo, "feature/two"));
    let mut kept = undo_refs(&place, &repo);
    kept.sort();
    assert_eq!(kept, ["refs/cursio/undo/1800000000/feature/two", "refs/cursio/undo/1800000000/one"]);
    for (name, oid) in &tips {
        assert_eq!(&place.git(&repo, &["rev-parse", &format!("refs/cursio/undo/1800000000/{name}")]), oid, "the tip that was deleted");
    }
    // The commits are still there after a collection: they are reached from the kept tips.
    place.git(&repo, &["gc", "-q", "--prune=now"]);
    let back = branches::restore(&repo, Some("1800000000"), NOW + 60).unwrap();
    let mut restored = back.restored.clone();
    restored.sort();
    assert_eq!(restored, ["feature/two", "one"], "{back:?}");
    for (name, oid) in &tips {
        assert_eq!(&place.git(&repo, &["rev-parse", &format!("refs/heads/{name}")]), oid, "{name} is back at its tip");
    }
    assert!(undo_refs(&place, &repo).is_empty(), "what is back is not kept twice");
    assert_eq!(branches::restore(&repo, Some("1800000000"), NOW + 61), Err(Error::NothingToRestore), "and it comes back once");
    assert_eq!(branches::restore(&repo, None, NOW + 62), Err(Error::NothingToRestore));
}

#[test]
fn a_restore_without_a_batch_takes_the_newest_and_a_name_in_use_again_is_left_as_it_is() {
    let Some(place) = Place::new("br_newest") else { return };
    let repo = start(&place, "p");
    merged(&place, &repo, "first");
    merged(&place, &repo, "second");
    let one = branches::delete(&repo, &named(&["first"]), false, NOW).unwrap();
    let two = branches::delete(&repo, &named(&["second"]), false, NOW + 5).unwrap();
    assert_eq!((one.batch.as_deref(), two.batch.as_deref()), (Some("1800000000"), Some("1800000005")));
    // `second` is made again, by someone, with other work in it.
    place.git(&repo, &["checkout", "-q", "-b", "second"]);
    commit(&place, &repo, "x.txt", "x");
    place.git(&repo, &["checkout", "-q", "main"]);
    let mine = place.git(&repo, &["rev-parse", "second"]);
    let back = branches::restore(&repo, None, NOW + 10).unwrap();
    assert_eq!((back.batch.as_str(), back.restored.as_slice(), back.taken.as_slice()), ("1800000005", &[][..], &["second".to_string()][..]));
    assert_eq!(place.git(&repo, &["rev-parse", "second"]), mine, "not written over");
    assert!(branches::restored_text(&back).contains("the name is in use again: second"));
    assert_eq!(undo_refs(&place, &repo).len(), 2, "its tip is still kept, and the first batch too");
    let back = branches::restore(&repo, None, NOW + 11).unwrap();
    assert_eq!(back.batch, "1800000005", "the newest still holds the name that is taken");
}

#[test]
fn two_clean_ups_in_one_second_are_two_batches() {
    let Some(place) = Place::new("br_batch_ids") else { return };
    let repo = start(&place, "p");
    merged(&place, &repo, "a");
    merged(&place, &repo, "b");
    let first = branches::delete(&repo, &named(&["a"]), false, NOW).unwrap();
    let second = branches::delete(&repo, &named(&["b"]), false, NOW).unwrap();
    assert_eq!((first.batch.as_deref(), second.batch.as_deref()), (Some("1800000000"), Some("1800000001")));
    let back = branches::restore(&repo, Some("1800000000"), NOW).unwrap();
    assert_eq!(back.restored, ["a"], "the other batch is not touched");
    assert!(!exists(&place, &repo, "b"));
}

#[test]
fn a_merged_branch_goes_even_when_git_checks_it_against_a_branch_that_does_not_hold_it() {
    let Some(place) = Place::new("br_head_elsewhere") else { return };
    let repo = start(&place, "p");
    // `side` is cut before `old` is merged into main, so `old` is in main and is not in the branch the folder is on.
    place.git(&repo, &["branch", "side"]);
    merged(&place, &repo, "old");
    place.git(&repo, &["checkout", "-q", "side"]);
    let refused = place.raw(&repo, &["branch", "-d", "old"]);
    assert!(!refused.status.success(), "the premise: git alone would not delete it from here");
    let done = branches::delete(&repo, &all(false, true), false, NOW).unwrap();
    assert_eq!(done.names(), ["old"], "{done:?}");
    assert!(done.kept.is_empty());
    assert!(!exists(&place, &repo, "old"));
    assert!(exists(&place, &repo, "side"), "and the branch the folder is on is the one that stayed");
}

#[test]
fn a_gone_branch_that_git_does_not_see_as_merged_stays_until_the_second_confirmation() {
    let Some(place) = Place::new("br_force") else { return };
    let repo = start(&place, "p");
    let tip = side(&place, &repo, "squashed");
    with_remote(&place, &repo, &["squashed"]);
    place.git(&repo, &["push", "-q", "origin", "--delete", "squashed"]);
    let refused = branches::delete(&repo, &all(true, false), false, NOW).unwrap();
    assert!(refused.deleted.is_empty() && refused.batch.is_none(), "{refused:?}");
    assert_eq!(refused.kept.len(), 1);
    assert_eq!((refused.kept[0].name.as_str(), refused.kept[0].because), ("squashed", Because::NotMerged));
    assert!(exists(&place, &repo, "squashed"), "nothing was deleted");
    assert!(undo_refs(&place, &repo).is_empty(), "and no tip is kept for what stayed");
    let text = branches::cleaned_text(&refused);
    assert!(text.contains("say --force"), "{text}");
    // The second confirmation is a call of its own that says so.
    let done = branches::delete(&repo, &all(true, false), true, NOW).unwrap();
    assert_eq!(done.names(), ["squashed"], "{done:?}");
    assert!(!exists(&place, &repo, "squashed"));
    let back = branches::restore(&repo, done.batch.as_deref(), NOW).unwrap();
    assert_eq!(back.restored, ["squashed"]);
    assert_eq!(place.git(&repo, &["rev-parse", "squashed"]), tip, "its own commit was never lost");
}

#[test]
fn force_does_not_reach_a_branch_that_is_not_gone_and_not_merged() {
    let Some(place) = Place::new("br_force_scope") else { return };
    let repo = start(&place, "p");
    side(&place, &repo, "busy");
    let said = branches::delete(&repo, &named(&["busy"]), true, NOW).unwrap();
    assert!(said.deleted.is_empty());
    assert_eq!((said.kept[0].name.as_str(), said.kept[0].because), ("busy", Because::NotOffered));
    assert!(said.kept[0].said.contains("not merged into main"), "{}", said.kept[0].said);
    assert!(exists(&place, &repo, "busy"));
}

#[test]
fn only_what_is_offered_can_be_named_and_the_others_are_told_why() {
    let Some(place) = Place::new("br_named") else { return };
    let repo = start(&place, "p");
    merged(&place, &repo, "done");
    side(&place, &repo, "busy");
    let said = branches::delete(&repo, &named(&["main", "busy", "nothing-here", "done"]), false, NOW).unwrap();
    assert_eq!(said.names(), ["done"]);
    let why: Vec<(&str, Because)> = said.kept.iter().map(|kept| (kept.name.as_str(), kept.because)).collect();
    assert_eq!(why, [("main", Because::LeftAlone), ("busy", Because::NotOffered), ("nothing-here", Because::NotOffered)]);
    assert_eq!(said.kept[0].said, "it is never deleted from here: the default branch", "the name is in the line that the verb makes of it, not in the reason");
    assert!(exists(&place, &repo, "main") && exists(&place, &repo, "busy"));
    // A name that git does not take as a branch is refused whole, and nothing at all is done.
    merged(&place, &repo, "other");
    for bad in ["--force", "a..b", "x y", "", "-d"] {
        assert!(matches!(branches::delete(&repo, &named(&["other", bad]), false, NOW), Err(Error::BadName { .. })), "{bad:?}");
    }
    assert!(exists(&place, &repo, "other"));
}

#[test]
fn a_branch_that_is_named_like_a_tag_or_with_a_dash_is_found_and_deleted_by_its_own_name() {
    let Some(place) = Place::new("br_hostile") else { return };
    let repo = start(&place, "p");
    // A tag and a branch with one name: git writes the branch as `heads/v1` when it shortens, so the full name is what is read.
    place.git(&repo, &["tag", "v1"]);
    place.git(&repo, &["branch", "v1"]);
    // A branch that begins with a dash cannot be made by `git branch`, and can be by a script: it is deleted after `--`.
    let head = place.git(&repo, &["rev-parse", "HEAD"]);
    place.git(&repo, &["update-ref", "refs/heads/-odd", &head]);
    place.git(&repo, &["branch", "caf\u{e9}-\u{1f600}"]);
    let found = branches::cleanup(&repo).unwrap();
    let mut offered = names(&found);
    offered.sort_unstable();
    assert_eq!(offered, ["-odd", "caf\u{e9}-\u{1f600}", "v1"]);
    let done = branches::delete(&repo, &all(false, true), false, NOW).unwrap();
    assert_eq!(done.deleted.len(), 3, "{done:?}");
    assert!(!exists(&place, &repo, "v1") && !exists(&place, &repo, "-odd"));
    assert!(place.raw(&repo, &["rev-parse", "--verify", "--quiet", "refs/tags/v1"]).status.success(), "the tag is not a branch and stays");
    let back = branches::restore(&repo, None, NOW).unwrap();
    assert_eq!(back.restored.len(), 3);
}

#[test]
fn tips_that_are_older_than_seven_days_are_let_go_and_newer_ones_are_kept() {
    let Some(place) = Place::new("br_prune") else { return };
    let repo = start(&place, "p");
    let head = place.git(&repo, &["rev-parse", "HEAD"]);
    let (old, fresh) = (NOW - KEEP_SECS - 1, NOW - KEEP_SECS + 60);
    for (time, name) in [(old, "gone-by-now"), (fresh, "still-kept")] {
        place.git(&repo, &["update-ref", &format!("refs/cursio/undo/{time}/{name}"), &head]);
    }
    // Something else under the same refs is not ours to touch, and is not read as a batch.
    place.git(&repo, &["update-ref", "refs/cursio/undo/not-a-time/x", &head]);
    assert_eq!(branches::prune(&repo, NOW).unwrap(), 1);
    let left = undo_refs(&place, &repo);
    assert_eq!(left.len(), 2, "{left:?}");
    assert!(left.iter().any(|name| name.ends_with("still-kept")) && left.iter().any(|name| name.ends_with("not-a-time/x")));
    // A delete and a restore do the same on their way: the old batch cannot be asked for.
    place.git(&repo, &["update-ref", &format!("refs/cursio/undo/{old}/again"), &head]);
    assert_eq!(branches::restore(&repo, Some(&old.to_string()), NOW), Err(Error::NothingToRestore));
    merged(&place, &repo, "x");
    place.git(&repo, &["update-ref", &format!("refs/cursio/undo/{old}/once-more"), &head]);
    branches::delete(&repo, &named(&["x"]), false, NOW).unwrap();
    assert!(!undo_refs(&place, &repo).iter().any(|name| name.contains(&old.to_string())), "{:?}", undo_refs(&place, &repo));
}

#[test]
fn the_kept_tip_keeps_the_commits_of_a_branch_that_nothing_else_has() {
    let Some(place) = Place::new("br_keeps_commits") else { return };
    let repo = start(&place, "p");
    side(&place, &repo, "squashed");
    let tip = place.git(&repo, &["rev-parse", "squashed"]);
    with_remote(&place, &repo, &["squashed"]);
    place.git(&repo, &["push", "-q", "origin", "--delete", "squashed"]);
    branches::delete(&repo, &all(true, false), true, NOW).unwrap();
    place.git(&repo, &["reflog", "expire", "--expire=now", "--all"]);
    place.git(&repo, &["gc", "-q", "--prune=now"]);
    assert_eq!(place.git(&repo, &["cat-file", "-t", &tip]), "commit", "after the reflog is gone and the objects are collected");
}

#[cfg_attr(windows, ignore = "two hundred branches take 2.2 seconds to list on Windows where the test allows one second (git starts slowly here)")]
#[test]
fn two_hundred_branches_are_listed_in_less_than_a_second() {
    let Some(place) = Place::new("br_two_hundred") else { return };
    let repo = start(&place, "p");
    // What the same listing costs here and now with the one branch that there is to list. It is five calls of git, however many branches there are, and the
    // start of a program is what a machine that is busy makes slow (the listing was told too slow now and then in a run of thousands of tests at once, and was
    // quick again when it was run alone): the line "a second" is where it is on a quiet machine, and ten times this is where it is on one that is not. A call of git
    // for each branch would be two hundred of them, forty times as many as the line allows for.
    let mut unit = Duration::MAX;
    for _ in 0..5 {
        let started = Instant::now();
        branches::cleanup(&repo).unwrap();
        unit = unit.min(started.elapsed());
    }
    let head = place.git(&repo, &["rev-parse", "HEAD"]);
    let script: String = (0..200).map(|n| format!("create refs/heads/topic/{n:03} {head}\n")).collect();
    let made = super::run(&disk::git().unwrap(), &repo, &["update-ref", "--stdin"], &[], Some(script.as_bytes()), Duration::from_secs(60));
    assert!(made.is_ok());
    // The best of five: a machine that is busy can make one look slow, and what is asked is that it can be done in a second.
    let mut best = Duration::MAX;
    let mut found = branches::Cleanup::default();
    for _ in 0..5 {
        let started = Instant::now();
        found = branches::cleanup(&repo).unwrap();
        best = best.min(started.elapsed());
    }
    assert_eq!(found.candidates.len(), 200);
    let bound = crate::testkit::slack_for(Duration::from_secs(1)).max(unit * 10);
    assert!(best < bound, "{best:?} to list 200 branches, where one took {unit:?}: the line is {bound:?}");
}

#[test]
fn the_command_line_lists_asks_and_deletes_only_with_a_yes() {
    let Some(place) = Place::new("br_cli") else { return };
    let repo = start(&place, "p");
    merged(&place, &repo, "done");
    side(&place, &repo, "squashed");
    with_remote(&place, &repo, &["squashed"]);
    place.git(&repo, &["push", "-q", "origin", "--delete", "squashed"]);
    let run = |words: &[&str]| -> (i32, Value) {
        let mut line = vec!["--root".to_string(), repo.display().to_string(), "--json".to_string()];
        line.extend(words.iter().map(|word| word.to_string()));
        let (code, out, _) = cli::answer(&line);
        (code, serde_json::from_str::<Value>(&out).unwrap_or_else(|error| panic!("{words:?}: {error}: {out}")))
    };
    let (code, listed) = run(&["branches", "--gone", "--merged"]);
    assert_eq!(code, 0, "{listed}");
    let names: Vec<&str> = listed["cleanup"]["candidates"].as_array().unwrap().iter().map(|branch| branch["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["squashed", "done"]);
    assert_eq!(listed["cleanup"]["default"], "main");
    assert_eq!(listed["cleanup"]["left_alone"][0]["name"], "main");
    let (_, only_gone) = run(&["branches", "--gone"]);
    assert_eq!(only_gone["cleanup"]["candidates"].as_array().unwrap().len(), 1);
    let (_, only_merged) = run(&["branches", "--merged"]);
    assert_eq!(only_merged["cleanup"]["candidates"][0]["name"], "done");
    // No flag: the old list of every branch, untouched.
    let (_, every) = run(&["branches"]);
    assert!(every["branches"].is_array());
    // A dry run until --yes.
    let (code, dry) = run(&["branches", "delete", "--gone", "--merged"]);
    assert_eq!((code, &dry["cleaned"]["dry_run"]), (0, &Value::Bool(true)), "{dry}");
    assert_eq!(dry["cleaned"]["would_delete"].as_array().unwrap().len(), 2);
    // Mended to the new fact (audit night_cli_contract): the document has one key set, so a dry run says what it did not do as `[]` and `null`,
    // where it used to leave the keys out (`cli_contract_tests::keys_tests` pins the whole set).
    assert!(dry["cleaned"]["deleted"].as_array().unwrap().is_empty() && dry["cleaned"]["batch"].is_null(), "{dry}");
    assert!(exists(&place, &repo, "done") && exists(&place, &repo, "squashed"));
    let (_, force_alone) = run(&["branches", "delete", "--gone", "--force"]);
    assert_eq!(force_alone["cleaned"]["dry_run"], true, "--force is not a yes");
    // With --yes, and no --force: what git sees as merged goes and the other stays.
    let (code, yes) = run(&["branches", "delete", "--gone", "--merged", "--yes"]);
    assert_eq!(code, 0, "{yes}");
    assert_eq!(yes["cleaned"]["dry_run"], false);
    assert_eq!(yes["cleaned"]["deleted"][0]["name"], "done");
    assert_eq!(yes["cleaned"]["kept"][0]["because"], "not_merged");
    let batch = yes["cleaned"]["batch"].as_str().unwrap().to_string();
    assert!(!exists(&place, &repo, "done") && exists(&place, &repo, "squashed"));
    let (code, back) = run(&["branches", "restore", &batch]);
    assert_eq!((code, &back["restored"]["restored"][0]), (0, &Value::String("done".into())), "{back}");
    assert!(exists(&place, &repo, "done"));
    let (code, nothing) = run(&["branches", "restore"]);
    assert_eq!((code, nothing["error"]["kind"].as_str()), (1, Some("nothing_to_restore")), "{nothing}");
    // Nothing named is a command that does not know what to delete.
    let (code, usage) = run(&["branches", "delete", "--yes"]);
    assert_eq!(code, 2, "{usage}");
    assert!(usage["message"].as_str().unwrap().contains("--gone, --merged"), "{usage}");
    let (code, _) = run(&["branches", "delete", "--merged", "--nonsense"]);
    assert_eq!(code, 2);
    let (code, _) = run(&["branches", "restore", "a", "b"]);
    assert_eq!(code, 2);
    // The text for a person says the same in words, and the help says all three verbs.
    let (code, text, _) = cli::answer(&["--root".to_string(), repo.display().to_string(), "branches".into(), "delete".into(), "--merged".into()]);
    assert_eq!(code, 0);
    assert!(text.contains("would delete 1 branch (nothing is done without --yes)"), "{text}");
    let (_, help, _) = cli::answer(&["--help".to_string()]);
    for words in ["branches --gone --merged", "branches delete [--gone] [--merged] [NAME...] [--yes] [--force]", "branches restore [BATCH]"] {
        assert!(help.contains(words), "{words}");
    }
}

#[test]
fn a_clean_up_is_done_in_a_project_with_nothing_to_clean_and_says_so() {
    let Some(place) = Place::new("br_nothing") else { return };
    let repo = start(&place, "p");
    let found = branches::cleanup(&repo).unwrap();
    assert!(found.candidates.is_empty());
    assert_eq!(branches::cleanup_text(&found), "nothing to clean up\nleft alone: main (the default branch)\n");
    let done: Cleaned = branches::delete(&repo, &all(true, true), false, NOW).unwrap();
    assert!(done.deleted.is_empty() && done.batch.is_none() && done.kept.is_empty());
    assert_eq!(branches::cleaned_text(&done), "nothing was deleted\nleft alone: main (the default branch)\n");
    assert!(undo_refs(&place, &repo).is_empty(), "no batch is made for nothing");
    // A folder that is not a repository is the usual error.
    let bare = place.dir.join("not-a-repo");
    fs::create_dir_all(&bare).unwrap();
    assert!(matches!(branches::cleanup(&bare), Err(Error::NotARepo)));
}

#[test]
fn an_agent_has_no_tool_that_deletes_a_branch() {
    // `cursio mcp` is what an agent reaches Cursio's git through: its tools may look at the project and publish what is done, and none of
    // them is named for a branch or a clean-up. The clean-up is a person's, in the window or on the command line.
    let options = crate::mcp::Options::parse(&["--all".to_string()]).unwrap();
    for tool in crate::mcp::all_tools(&options) {
        let said = format!("{} {} {}", tool.name, tool.title, tool.about).to_lowercase();
        assert!(!tool.name.contains("branch") && !tool.name.contains("clean") && !tool.name.contains("prune"), "{}", tool.name);
        assert!(!said.contains("delete a branch") && !said.contains("branches delete") && !said.contains("branch -d"), "{}", tool.name);
    }
    // And no source of the agent's side names the verb.
    let text = crate::testkit::tree::read("core/src/mcp.rs");
    assert!(!text.contains("branches\", \"delete") && !text.contains("\"delete\", \"--merged\"") && !text.contains("branches::delete"), "mcp.rs names a branch delete");
}

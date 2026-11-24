//! What one commit changed (`commit_changes`, `commit_patch`, and `cursio git diff --commit`), read in throwaway repositories whose history is made here: a
//! root commit, a commit that changes, adds and deletes, and a merge. Nothing is written by any of the reads.

use super::*;
use crate::gitops::tests::Place;
use serde_json::Value;
use std::fs;
use std::path::PathBuf;

/// The history of the tests: `first` (a.txt and dir/b.txt, the root), `second` (a.txt gets a line, c.txt is new, dir/b.txt goes), then a branch from `first`
/// with `side` (s.txt) and a merge of it into `main` (`merged`).
struct History {
    repo: PathBuf,
    first: Oid,
    second: Oid,
    side: Oid,
    merged: Oid,
}

fn history(place: &Place) -> History {
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    place.write(&repo, "dir/b.txt", "b\n");
    let first = place.save(&repo, "First");
    place.git(&repo, &["switch", "-q", "-c", "side"]);
    place.write(&repo, "s.txt", "s\n");
    let side = place.save(&repo, "Side");
    place.git(&repo, &["switch", "-q", "main"]);
    place.write(&repo, "a.txt", "one\ntwo\n");
    place.write(&repo, "c.txt", "c1\nc2\n");
    fs::remove_file(repo.join("dir/b.txt")).unwrap();
    let second = place.save(&repo, "Second");
    place.git(&repo, &["merge", "-q", "--no-ff", "-m", "Merge side", "side"]);
    let merged = place.git(&repo, &["rev-parse", "HEAD"]);
    History { repo, first, second, side, merged }
}

fn names(changes: &Changes) -> Vec<(&str, Kind)> {
    changes.files.iter().map(|file| (file.path.as_str(), file.kind)).collect()
}

#[test]
fn the_files_of_a_commit_are_listed_by_name_with_what_was_done_to_each_and_the_lines_it_put_in_and_took_out() {
    let Some(place) = Place::new("commit_files") else { return };
    let h = history(&place);
    let changes = commit_changes(&h.repo, &h.second).unwrap();
    assert_eq!((changes.commit.oid.as_str(), changes.commit.subject.as_str(), changes.merge, changes.more), (h.second.as_str(), "Second", false, 0));
    assert_eq!(changes.commit.short, h.second[..changes.commit.short.len()], "the short name is the start of the whole one");
    assert_eq!(names(&changes), [("a.txt", Kind::Modified), ("c.txt", Kind::Added), ("dir/b.txt", Kind::Deleted)], "by name, each with what was done to it");
    let counts: Vec<(usize, usize)> = changes.files.iter().map(|file| file.count.map(|count| (count.added, count.removed)).unwrap()).collect();
    assert_eq!(counts, [(1, 0), (2, 0), (0, 1)], "the lines each of them took in and let go");
}

#[test]
fn a_commit_with_no_parent_is_compared_with_nothing_and_a_merge_with_its_first_parent() {
    let Some(place) = Place::new("commit_parents") else { return };
    let h = history(&place);
    let root = commit_changes(&h.repo, &h.first).unwrap();
    assert_eq!((names(&root), root.merge), (vec![("a.txt", Kind::Added), ("dir/b.txt", Kind::Added)], false), "everything the root commit holds is new in it");
    // The merge brought in what `side` had and `main` had not: against the first parent, which is `second`, that is `s.txt` alone.
    let merge = commit_changes(&h.repo, &h.merged).unwrap();
    assert_eq!((names(&merge), merge.merge), (vec![("s.txt", Kind::Added)], true), "what the merge brought in, and it says it is a merge");
    // A commit of the side branch is compared with its own parent, not with where `main` is.
    assert_eq!(names(&commit_changes(&h.repo, &h.side).unwrap()), [("s.txt", Kind::Added)]);
}

#[test]
fn a_short_hash_is_made_whole_and_what_is_not_a_hash_of_a_commit_is_refused_before_git_is_given_it() {
    let Some(place) = Place::new("commit_names") else { return };
    let h = history(&place);
    let whole = commit_changes(&h.repo, &h.second[..9]).unwrap();
    assert_eq!(whole.commit.oid, h.second, "nine letters name it, and what comes back is the hash in full");
    let blob = place.git(&h.repo, &["rev-parse", "HEAD:a.txt"]);
    let range = format!("{}..{}", h.first, h.second);
    let stranger = "0123456789abcdef0123456789abcdef01234567";
    for words in ["", "main", "HEAD", "HEAD~1", "-p", "--output=x", "abc", "zzzzzzz", "side", range.as_str(), blob.as_str(), stranger, "abc def", "abcdef0\n"] {
        assert!(matches!(commit_changes(&h.repo, words), Err(Error::NoSuchCommit { .. })), "{words:?}");
        assert!(matches!(commit_patch(&h.repo, words, None), Err(Error::NoSuchCommit { .. })), "{words:?}");
    }
    assert!(!h.repo.join("x").exists() && !h.repo.join("--output=x").exists(), "nothing was written by any of this");
}

#[test]
fn the_patch_of_a_commit_is_what_it_did_to_the_file_in_the_form_that_diff_parse_reads_and_to_every_file_when_none_is_named() {
    let Some(place) = Place::new("commit_patch") else { return };
    let h = history(&place);
    let one = commit_patch(&h.repo, &h.second, Some("a.txt")).unwrap();
    assert!(one.contains("diff --git a/a.txt b/a.txt") && one.contains("+two\n"), "{one}");
    assert!(!one.contains("c.txt") && !one.contains("b.txt"), "only the file that was asked for: {one}");
    let parsed = crate::diff::parse(&one);
    assert_eq!(parsed.counts(), (1, 0), "the hunk that git wrote is read as one line put in");
    let all = commit_patch(&h.repo, &h.second, None).unwrap();
    for file in ["a.txt", "c.txt", "dir/b.txt"] {
        assert!(all.contains(&format!("diff --git a/{file} b/{file}")), "{file}: {all}");
    }
    // The root commit has a parent that is nothing: its file is all new, with the names a person's `diff.noprefix` could not take away.
    let root = commit_patch(&h.repo, &h.first, Some("a.txt")).unwrap();
    assert!(root.contains("new file mode") && root.contains("--- /dev/null") && root.contains("+++ b/a.txt"), "{root}");
    // A file that the commit did not touch has no patch, and a name that is not a file of the project is refused.
    assert_eq!(commit_patch(&h.repo, &h.second, Some("s.txt")).unwrap(), "");
    assert!(matches!(commit_patch(&h.repo, &h.second, Some("../x")), Err(Error::BadPath { .. })));
}

#[test]
fn a_commit_that_changed_more_files_than_are_listed_says_how_many_it_left_out() {
    let Some(place) = Place::new("commit_cut") else { return };
    let repo = place.repo("p");
    place.write(&repo, "keep.txt", "k\n");
    place.save(&repo, "Start");
    for name in ["e.txt", "d.txt", "c.txt", "b.txt", "a.txt"] {
        place.write(&repo, name, "x\n");
    }
    let big = place.save(&repo, "Five files");
    let cut = changes_within(&repo, &big, 2).unwrap();
    assert_eq!((names(&cut), cut.more), (vec![("a.txt", Kind::Added), ("b.txt", Kind::Added)], 3), "the first two by name, and three left out");
    let whole = changes_within(&repo, &big, 5).unwrap();
    assert_eq!((whole.files.len(), whole.more), (5, 0));
}

#[test]
fn the_command_line_says_the_files_of_a_commit_and_its_diff_and_takes_nothing_it_was_not_asked_to() {
    let Some(place) = Place::new("commit_cli") else { return };
    let h = history(&place);
    let git_in = |words: &[&str]| {
        let mut all = vec!["--root".to_string(), h.repo.display().to_string()];
        all.extend(words.iter().map(|word| word.to_string()));
        crate::gitops::cli::answer(&all)
    };
    let (code, out, err) = git_in(&["--json", "diff", "--commit", &h.second, "--stat"]);
    let said: Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, err.as_str(), said["ok"].clone()), (0, "", true.into()), "{said}");
    assert_eq!(said["commit_changes"]["commit"]["oid"], h.second.as_str(), "{said}");
    assert_eq!(said["commit_changes"]["files"].as_array().map(Vec::len), Some(3), "{said}");
    let (code, out, _) = git_in(&["diff", "--commit", &h.second, "a.txt"]);
    assert!(code == 0 && out.contains("+two\n") && !out.contains("c.txt"), "{out}");
    let (code, out, _) = git_in(&["--json", "diff", "--commit", &h.second, "a.txt"]);
    let said: Value = serde_json::from_str(&out).unwrap();
    assert!(code == 0 && said["diff"].as_str().is_some_and(|text| text.contains("+two\n")), "{said}");
    // It is for a commit alone: not beside what is staged or the base, and not for a name that is no hash.
    for words in [&["diff", "--commit", "abc1234", "--staged"][..], &["diff", "--commit", "abc1234", "--head"], &["diff", "--commit", "abc1234", "--base"], &["diff", "--commit"]] {
        assert_eq!(git_in(words).0, 2, "{words:?}");
    }
    let (code, out, _) = git_in(&["--json", "diff", "--commit", "main"]);
    let said: Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, said["error"]["kind"].clone()), (1, "no_such_commit".into()), "{said}");
    // `--stat` is for a commit's files only, and it takes no path.
    assert_eq!(git_in(&["diff", "--stat"]).0, 2);
    assert_eq!(git_in(&["diff", "--commit", &h.second, "--stat", "a.txt"]).0, 2);
}

/// A row of the files of a commit as a test reads it: the path, the kind, the path it came from, and the lines added and removed.
type Seen<'a> = (&'a str, Kind, Option<&'a str>, Option<(usize, usize)>);

#[test]
fn a_file_that_moved_is_one_row_that_says_where_it_came_from_with_the_lines_that_changed_in_it_and_its_patch_is_the_move() {
    let Some(place) = Place::new("commit_moved") else { return };
    let repo = place.repo("p");
    let text = |third: &str| format!("alpha\nbeta\n{third}\ndelta\nepsilon\nzeta\neta\ntheta\n");
    place.write(&repo, "old/name.txt", &text("gamma"));
    place.write(&repo, "keep.txt", "k\n");
    place.save(&repo, "Start");
    // The file goes to another folder with one line changed, and another file gets a line.
    fs::remove_file(repo.join("old/name.txt")).unwrap();
    place.write(&repo, "new/name.txt", &text("GAMMA"));
    place.write(&repo, "keep.txt", "k\nk2\n");
    let moved = place.save(&repo, "Move it");
    let changes = commit_changes(&repo, &moved).unwrap();
    let rows: Vec<Seen<'_>> =
        changes.files.iter().map(|file| (file.path.as_str(), file.kind, file.from.as_deref(), file.count.map(|count| (count.added, count.removed)))).collect();
    assert_eq!(
        rows,
        [("keep.txt", Kind::Modified, None, Some((1, 0))), ("new/name.txt", Kind::Renamed, Some("old/name.txt"), Some((1, 1)))],
        "one row for the file that moved, naming where it came from, with the one line that changed in it and not the eight it holds"
    );
    assert_eq!(changes.more, 0);
    // What the row opens is the move and the one line, not a new file of eight lines.
    let patch = commit_patch(&repo, &moved, Some("new/name.txt")).unwrap();
    assert!(patch.contains("rename from old/name.txt") && patch.contains("rename to new/name.txt"), "{patch}");
    assert_eq!(crate::diff::parse(&patch).counts(), (1, 1), "{patch}");
    // A file that is only a name away is a move with no line in it.
    place.git(&repo, &["mv", "keep.txt", "kept.txt"]);
    let only = place.save(&repo, "Only the name");
    let only = commit_changes(&repo, &only).unwrap();
    assert_eq!(names(&only), [("kept.txt", Kind::Renamed)]);
    assert_eq!((only.files[0].from.as_deref(), only.files[0].count.map(|count| (count.added, count.removed))), (Some("keep.txt"), Some((0, 0))));
    // The command line says it the same way, with both names on the one line.
    let mut all = vec!["--root".to_string(), repo.display().to_string()];
    all.extend(["diff", "--commit", moved.as_str(), "--stat"].map(str::to_string));
    let (code, out, _) = crate::gitops::cli::answer(&all);
    assert!(code == 0 && out.contains("R old/name.txt -> new/name.txt +1 -1\n") && out.contains("M keep.txt +1 -0\n"), "{out}");
}

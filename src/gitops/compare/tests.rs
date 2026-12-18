//! How one commit differs from another (`compare_changes`, `compare_patch`, and `cursio git diff --from A --to B`), read in throwaway repositories whose history is
//! made here: commits in a line, two that have parted, a merge, a file that moved, a file that is not text, and a change longer than a read is given. What a read
//! leaves behind is looked at too: the folder, the index, HEAD and the refs are the same after it as before.

use super::*;
use crate::gitops::tests::Place;
use serde_json::Value;
use std::fs;
use std::path::PathBuf;

/// The history of the tests: `first` (a.txt and dir/b.txt, the root), `second` (a.txt gets a line, c.txt is new, dir/b.txt goes), then a branch from `first` with
/// `side` (s.txt) and a merge of it into `main` (`merged`).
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

/// A row of the files as a test reads it: the path, the kind, and the path it came from.
fn rows(compare: &Compare) -> Vec<(&str, Kind, Option<&str>)> {
    compare.files.iter().map(|file| (file.path.as_str(), file.kind, file.from.as_deref())).collect()
}

fn counts(compare: &Compare) -> Vec<(usize, usize)> {
    compare.files.iter().map(|file| file.count.map(|count| (count.added, count.removed)).unwrap()).collect()
}

/// What a read must leave as it found it: where HEAD is, every ref, the index as bytes, and what `status` says of the folder.
fn left_alone(place: &Place, repo: &Path) -> (String, String, Vec<u8>, String) {
    (
        place.git(repo, &["rev-parse", "HEAD"]),
        place.git(repo, &["for-each-ref"]),
        fs::read(repo.join(".git/index")).unwrap_or_default(),
        // Looking is not to touch the index either (git refreshes it when it is not told otherwise).
        place.git(repo, &["--no-optional-locks", "status", "--porcelain=v1", "--untracked-files=all"]),
    )
}

#[test]
fn two_commits_are_compared_tree_to_tree_in_the_order_they_are_given_and_swapped_they_say_the_opposite() {
    let Some(place) = Place::new("compare_order") else { return };
    let h = history(&place);
    let forward = compare_changes(&h.repo, &h.first, &h.second).unwrap();
    assert_eq!((forward.from.oid.as_str(), forward.to.oid.as_str()), (h.first.as_str(), h.second.as_str()), "the first is where the change is from");
    assert_eq!((forward.from.subject.as_str(), forward.to.subject.as_str()), ("First", "Second"));
    assert_eq!(forward.standing, Standing::After);
    assert_eq!(rows(&forward), [("a.txt", Kind::Modified, None), ("c.txt", Kind::Added, None), ("dir/b.txt", Kind::Deleted, None)]);
    assert_eq!(counts(&forward), [(1, 0), (2, 0), (0, 1)]);
    assert_eq!(forward.more, 0);
    // The same two the other way round: what was added is deleted, what was deleted is added, and the lines put in are the lines taken out.
    let back = compare_changes(&h.repo, &h.second, &h.first).unwrap();
    assert_eq!((back.from.oid.as_str(), back.to.oid.as_str()), (h.second.as_str(), h.first.as_str()));
    assert_eq!(back.standing, Standing::Before);
    assert_eq!(rows(&back), [("a.txt", Kind::Modified, None), ("c.txt", Kind::Deleted, None), ("dir/b.txt", Kind::Added, None)]);
    assert_eq!(counts(&back), [(0, 1), (0, 2), (1, 0)]);
    // A commit with itself is the same commit: no difference, and git is not asked for one.
    let same = compare_changes(&h.repo, &h.second, &h.second).unwrap();
    assert_eq!((same.standing, same.files.len(), same.more), (Standing::Same, 0, 0));
    assert_eq!(compare_patch(&h.repo, &h.second, &h.second, None).unwrap(), "");
    // The names may be short: what comes back is whole.
    let short = compare_changes(&h.repo, &h.first[..9], &h.second[..12]).unwrap();
    assert_eq!((short.from.oid.as_str(), short.to.oid.as_str()), (h.first.as_str(), h.second.as_str()));
}

#[test]
fn two_commits_that_have_parted_differ_by_their_two_trees_and_not_by_what_one_of_them_added() {
    let Some(place) = Place::new("compare_parted") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    place.write(&repo, "shared.txt", "same\n");
    let base = place.save(&repo, "Base");
    place.git(&repo, &["switch", "-q", "-c", "left"]);
    place.write(&repo, "l.txt", "left only\n");
    let left = place.save(&repo, "Left");
    place.git(&repo, &["switch", "-q", "main"]);
    place.write(&repo, "r.txt", "right only\n");
    place.write(&repo, "a.txt", "one\nright\n");
    let right = place.save(&repo, "Right");
    let parted = compare_changes(&repo, &left, &right).unwrap();
    assert_eq!(parted.standing, Standing::Parted { base: Some(base.clone()) }, "they parted at the commit both have");
    // What only the left has is, going to the right, a file that is gone: the two trees are what is compared, not what the right added since they parted.
    assert_eq!(rows(&parted), [("a.txt", Kind::Modified, None), ("l.txt", Kind::Deleted, None), ("r.txt", Kind::Added, None)]);
    assert!(parted.files.iter().all(|file| file.path != "shared.txt"), "a file that is the same in both is not a difference");
    let patch = compare_patch(&repo, &left, &right, None).unwrap();
    assert!(patch.contains("deleted file mode") && patch.contains("--- a/l.txt") && patch.contains("+++ b/r.txt"), "{patch}");
    // Swapped, it is the other change: the left's file is new and the right's is gone.
    let swapped = compare_changes(&repo, &right, &left).unwrap();
    assert_eq!(rows(&swapped), [("a.txt", Kind::Modified, None), ("l.txt", Kind::Added, None), ("r.txt", Kind::Deleted, None)]);
    // Two histories that share nothing are told so, and still differ by their trees.
    place.git(&repo, &["switch", "-q", "--orphan", "other"]);
    place.write(&repo, "o.txt", "other\n");
    let other = place.save(&repo, "Other");
    let strangers = compare_changes(&repo, &right, &other).unwrap();
    assert_eq!(strangers.standing, Standing::Parted { base: None });
    assert!(strangers.files.iter().any(|file| file.path == "o.txt" && file.kind == Kind::Added), "{:?}", rows(&strangers));
}

#[test]
fn a_merge_is_compared_by_its_tree_whichever_end_of_the_pair_it_is_at() {
    let Some(place) = Place::new("compare_merge") else { return };
    let h = history(&place);
    // Against the commit it parted from, the merge is everything the line brought and the side brought.
    let up = compare_changes(&h.repo, &h.first, &h.merged).unwrap();
    assert_eq!(up.standing, Standing::After);
    assert_eq!(
        rows(&up),
        [("a.txt", Kind::Modified, None), ("c.txt", Kind::Added, None), ("dir/b.txt", Kind::Deleted, None), ("s.txt", Kind::Added, None)]
    );
    // Against its first parent it is what the merge brought in: the side's file alone, and a page of a single commit says the same.
    let brought = compare_changes(&h.repo, &h.second, &h.merged).unwrap();
    assert_eq!(rows(&brought), [("s.txt", Kind::Added, None)]);
    assert_eq!(rows(&brought).len(), commit_changes(&h.repo, &h.merged).unwrap().files.len());
    // Against its second parent it is what the merge took from the line that the side did not have, and it works the other way round too.
    let taken = compare_changes(&h.repo, &h.side, &h.merged).unwrap();
    assert_eq!(rows(&taken), [("a.txt", Kind::Modified, None), ("c.txt", Kind::Added, None), ("dir/b.txt", Kind::Deleted, None)]);
    let down = compare_changes(&h.repo, &h.merged, &h.second).unwrap();
    assert_eq!(down.standing, Standing::Before);
    assert_eq!(rows(&down), [("s.txt", Kind::Deleted, None)]);
    // Two commits that stand on two sides of a merge have parted.
    let across = compare_changes(&h.repo, &h.side, &h.second).unwrap();
    assert_eq!(across.standing, Standing::Parted { base: Some(h.first.clone()) });
    assert!(rows(&across).contains(&("s.txt", Kind::Deleted, None)), "{:?}", rows(&across));
}

#[test]
fn a_file_that_moved_between_two_commits_that_are_not_next_to_each_other_is_one_row_and_its_patch_is_the_move() {
    let Some(place) = Place::new("compare_moved") else { return };
    let repo = place.repo("p");
    let text = |third: &str| format!("alpha\nbeta\n{third}\ndelta\nepsilon\nzeta\neta\ntheta\n");
    place.write(&repo, "old/name.txt", &text("gamma"));
    place.write(&repo, "keep.txt", "k\n");
    let start = place.save(&repo, "Start");
    // The file goes to another folder in one commit, and in the next a line of it changes: the pair is the two ends, with nothing between them said.
    fs::create_dir_all(repo.join("new")).unwrap();
    place.git(&repo, &["mv", "old/name.txt", "new/name.txt"]);
    place.save(&repo, "Move it");
    place.write(&repo, "new/name.txt", &text("GAMMA"));
    place.write(&repo, "keep.txt", "k\nk2\n");
    let end = place.save(&repo, "Change it");
    let compare = compare_changes(&repo, &start, &end).unwrap();
    assert_eq!(rows(&compare), [("keep.txt", Kind::Modified, None), ("new/name.txt", Kind::Renamed, Some("old/name.txt"))]);
    assert_eq!(counts(&compare), [(1, 0), (1, 1)], "the one line that changed in the moved file, and not the eight it holds");
    let patch = compare_patch(&repo, &start, &end, Some("new/name.txt")).unwrap();
    assert!(patch.contains("rename from old/name.txt") && patch.contains("rename to new/name.txt"), "{patch}");
    assert_eq!(crate::diff::parse(&patch).counts(), (1, 1), "{patch}");
    // Swapped, the file moves back.
    let back = compare_changes(&repo, &end, &start).unwrap();
    assert_eq!(rows(&back)[1], ("old/name.txt", Kind::Renamed, Some("new/name.txt")));
    let patch = compare_patch(&repo, &end, &start, Some("old/name.txt")).unwrap();
    assert!(patch.contains("rename from new/name.txt") && patch.contains("rename to old/name.txt"), "{patch}");
    // The whole patch holds both files, once.
    let all = compare_patch(&repo, &start, &end, None).unwrap();
    assert_eq!(all.matches("diff --git").count(), 2, "{all}");
}

#[test]
fn a_comparison_checks_nothing_out_and_the_folder_the_index_head_and_the_refs_are_as_they_were() {
    let Some(place) = Place::new("compare_clean") else { return };
    let h = history(&place);
    // The folder is on `main` at the merge, with a file changed and staged, another changed and not staged, and a new one: none of it may reach the answer.
    place.write(&h.repo, "a.txt", "one\ntwo\nstaged\n");
    place.git(&h.repo, &["add", "a.txt"]);
    place.write(&h.repo, "c.txt", "c1\nc2\nunstaged\n");
    place.write(&h.repo, "new.txt", "untracked\n");
    let before = left_alone(&place, &h.repo);
    let files = |dir: &Path| {
        let mut found: Vec<(String, Vec<u8>)> = Vec::new();
        for name in ["a.txt", "c.txt", "new.txt", "s.txt"] {
            found.push((name.to_string(), fs::read(dir.join(name)).unwrap_or_default()));
        }
        found
    };
    let held = files(&h.repo);
    let compare = compare_changes(&h.repo, &h.first, &h.side).unwrap();
    assert_eq!(rows(&compare), [("s.txt", Kind::Added, None)], "only what the two commits hold: not the staged, the changed or the new files of the folder");
    compare_patch(&h.repo, &h.first, &h.second, None).unwrap();
    compare_patch(&h.repo, &h.side, &h.merged, Some("a.txt")).unwrap();
    assert_eq!(left_alone(&place, &h.repo), before, "HEAD, the refs, the index and the status of the folder");
    assert_eq!(files(&h.repo), held, "the files of the folder");
    assert_eq!(place.git(&h.repo, &["branch", "--show-current"]), "main");
    assert!(place.git(&h.repo, &["stash", "list"]).is_empty());
}

#[test]
fn a_commit_that_is_not_there_is_refused_and_never_read_as_head_or_as_the_files_of_the_folder() {
    let Some(place) = Place::new("compare_missing") else { return };
    let h = history(&place);
    place.write(&h.repo, "a.txt", "changed in the folder\n");
    let before = left_alone(&place, &h.repo);
    let stranger = "0123456789abcdef0123456789abcdef01234567";
    // Either end that the project does not have leaves nothing to compare, and the error names the one that is missing.
    for (from, to) in [(h.first.as_str(), stranger), (stranger, h.second.as_str()), (stranger, stranger)] {
        match compare_changes(&h.repo, from, to) {
            Err(Error::NoSuchCommit { name }) => assert_eq!(name, stranger),
            other => panic!("{from} to {to}: {other:?}"),
        }
        assert!(matches!(compare_patch(&h.repo, from, to, None), Err(Error::NoSuchCommit { .. })), "{from} to {to}");
        assert!(matches!(compare_patch(&h.repo, from, to, Some("a.txt")), Err(Error::NoSuchCommit { .. })), "{from} to {to}");
    }
    // A name that git would read as the current commit, a branch, a range or an option is no hash, and neither is the hash of a file or a folder.
    let blob = place.git(&h.repo, &["rev-parse", "HEAD:a.txt"]);
    let tree = place.git(&h.repo, &["rev-parse", "HEAD^{tree}"]);
    let range = format!("{}..{}", h.first, h.second);
    for words in ["", "HEAD", "main", "HEAD~1", "@", "-p", "--output=x", "abc", "zzzzzzz", range.as_str(), blob.as_str(), tree.as_str(), "abc def", "abcdef0\n"] {
        assert!(matches!(compare_changes(&h.repo, &h.first, words), Err(Error::NoSuchCommit { .. })), "to {words:?}");
        assert!(matches!(compare_changes(&h.repo, words, &h.first), Err(Error::NoSuchCommit { .. })), "from {words:?}");
        assert!(matches!(compare_patch(&h.repo, words, &h.first, None), Err(Error::NoSuchCommit { .. })), "{words:?}");
    }
    assert_eq!(left_alone(&place, &h.repo), before);
    assert!(!h.repo.join("x").exists() && !h.repo.join("--output=x").exists(), "nothing was written by any of this");
    // A path that is no file of the project is refused as it is for a commit.
    assert!(matches!(compare_patch(&h.repo, &h.first, &h.second, Some("../x")), Err(Error::BadPath { .. })));
}

#[test]
fn a_file_that_is_not_text_is_a_row_that_says_so_and_a_patch_that_says_only_that_it_differs() {
    let Some(place) = Place::new("compare_binary") else { return };
    let repo = place.repo("p");
    fs::write(repo.join("pic.bin"), [0u8, 1, 2, 255, 0, 7]).unwrap();
    place.write(&repo, "t.txt", "text\n");
    let first = place.save(&repo, "Start");
    fs::write(repo.join("pic.bin"), [0u8, 9, 9, 9, 0, 255, 254]).unwrap();
    place.write(&repo, "t.txt", "text\nmore\n");
    let second = place.save(&repo, "Change");
    let compare = compare_changes(&repo, &first, &second).unwrap();
    assert_eq!(rows(&compare), [("pic.bin", Kind::Modified, None), ("t.txt", Kind::Modified, None)]);
    assert!(compare.files[0].count.is_some_and(|count| count.binary), "the picture is told as one that is not text: {:?}", compare.files[0].count);
    assert!(compare.files[1].count.is_some_and(|count| !count.binary && count.added == 1));
    let patch = compare_patch(&repo, &first, &second, Some("pic.bin")).unwrap();
    assert!(patch.contains("Binary files"), "{patch}");
    let parsed = crate::diff::parse(&patch);
    assert!(parsed.binary && parsed.hunks.is_empty(), "no lines of it are read: {patch}");
}

#[test]
fn more_files_than_are_listed_are_counted_and_a_change_longer_than_a_read_comes_cut_and_is_known_for_it() {
    let Some(place) = Place::new("compare_huge") else { return };
    let repo = place.repo("p");
    place.write(&repo, "keep.txt", "k\n");
    place.write(&repo, "big.log", "start\n");
    let first = place.save(&repo, "Start");
    for name in ["e.txt", "d.txt", "c.txt", "b.txt", "a.txt"] {
        place.write(&repo, name, "x\n");
    }
    // A hundred and twenty thousand lines of 38 bytes are more than the 4 MiB that a read is given.
    let lines: String = (0..120_000).map(|number| format!("line {number:0>32}\n")).collect();
    place.write(&repo, "big.log", &format!("start\n{lines}"));
    let second = place.save(&repo, "Many files and a long one");
    let cut = compare_within(&repo, &first, &second, 2).unwrap();
    assert_eq!((rows(&cut), cut.more), (vec![("a.txt", Kind::Added, None), ("b.txt", Kind::Added, None)], 4), "the first two by name, and four left out");
    let whole = compare_within(&repo, &first, &second, 10).unwrap();
    assert_eq!((whole.files.len(), whole.more), (6, 0));
    let big = whole.files.iter().find(|file| file.path == "big.log").unwrap();
    assert_eq!(big.count.map(|count| (count.added, count.removed)), Some((120_000, 0)), "the number of lines is what git counted, not what was read of the patch");
    let patch = crate::diff::parse(&compare_patch(&repo, &first, &second, Some("big.log")).unwrap());
    assert!(patch.is_cut(), "the first part of it comes, and says it is only that");
    let shown = patch.counts().0;
    assert!(shown > 0 && shown < 120_000, "{shown}");
    assert_eq!(patch.cut_at(big.count.as_ref()), Some((shown, 120_000)));
}

#[test]
fn the_command_line_says_the_files_of_two_commits_and_their_diff_and_takes_no_one_commit_alone() {
    let Some(place) = Place::new("compare_cli") else { return };
    let h = history(&place);
    let git_in = |words: &[&str]| {
        let mut all = vec!["--root".to_string(), h.repo.display().to_string()];
        all.extend(words.iter().map(|word| word.to_string()));
        crate::gitops::cli::answer(&all)
    };
    let (code, out, err) = git_in(&["--json", "diff", "--from", &h.first, "--to", &h.second, "--stat"]);
    let said: Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, err.as_str(), said["ok"].clone()), (0, "", true.into()), "{said}");
    assert_eq!((said["compare_changes"]["from"]["oid"].clone(), said["compare_changes"]["to"]["oid"].clone()), (h.first.as_str().into(), h.second.as_str().into()), "{said}");
    assert_eq!(said["compare_changes"]["standing"]["kind"], "after", "{said}");
    assert_eq!(said["compare_changes"]["files"].as_array().map(Vec::len), Some(3), "{said}");
    let (code, out, _) = git_in(&["diff", "--from", &h.first, "--to", &h.second, "--stat"]);
    assert!(code == 0 && out.contains("M a.txt +1 -0\n") && out.contains("A c.txt +2 -0\n") && out.contains("D dir/b.txt +0 -1\n"), "{out}");
    let (code, out, _) = git_in(&["diff", "--from", &h.second, "--to", &h.first, "a.txt"]);
    assert!(code == 0 && out.contains("-two\n") && !out.contains("c.txt"), "swapped, the line that was put in is taken out: {out}");
    let (code, out, _) = git_in(&["--json", "diff", "--from", &h.first, "--to", &h.second, "a.txt"]);
    let said: Value = serde_json::from_str(&out).unwrap();
    assert!(code == 0 && said["diff"].as_str().is_some_and(|text| text.contains("+two\n")), "{said}");
    // Both are named, or it is not a question for this: one alone is never answered with HEAD or the folder, and no other part of `diff` goes with it.
    for words in [
        &["diff", "--from", "abc1234"][..],
        &["diff", "--to", "abc1234"],
        &["diff", "--from", "abc1234", "--to", "abc5678", "--staged"],
        &["diff", "--from", "abc1234", "--to", "abc5678", "--head"],
        &["diff", "--from", "abc1234", "--to", "abc5678", "--base"],
        &["diff", "--from", "abc1234", "--to", "abc5678", "--commit", "abc1234"],
        &["diff", "--from", "abc1234", "--to", "abc5678", "--stat", "a.txt"],
        &["diff", "--from"],
    ] {
        let (code, out, _) = git_in(words);
        assert_eq!((code, out.as_str()), (2, ""), "{words:?}");
    }
    // A commit that is not there is the error of that name, and no diff.
    let (code, out, _) = git_in(&["--json", "diff", "--from", &h.first, "--to", "0123456789abcdef0123456789abcdef01234567"]);
    let said: Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, said["error"]["kind"].clone()), (1, "no_such_commit".into()), "{said}");
    let (code, out, _) = git_in(&["--json", "diff", "--from", "main", "--to", &h.second, "--stat"]);
    let said: Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, said["error"]["kind"].clone()), (1, "no_such_commit".into()), "{said}");
}

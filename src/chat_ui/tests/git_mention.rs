//! What `@git:` reads: the rows of its list from what git said, the text that a commit and a branch go along as, and the pill and the file that they stand under.

use super::*;
use crate::chat_offer::{GitKind, GitRef};
use crate::gitops::{self, Beyond};
use context::{branch_snapshot, commit_snapshot, git_refs_of, kind_of_file, Kind, Want, MOST_PATCH};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const NOW: i64 = 1_800_000_000;

fn now() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(NOW as u64)
}

/// What `git log` said, in the format that `gitops::log` asks for: oid, short, author, time, subject.
fn log(rows: &[(&str, &str, i64, &str)]) -> Vec<gitops::Commit> {
    let said: String = rows.iter().map(|(oid, author, ago, subject)| format!("{oid}\x1f{}\x1f{author}\x1f{}\x1f{subject}\x1e\n", &oid[..7], NOW - ago)).collect();
    gitops::parse_log(&said)
}

/// What `git for-each-ref` said, in the format that `gitops::branches` asks for: `*` or a space, the whole name, the short name, nothing for the upstream and its
/// track, the oid, the time and the subject.
fn refs(rows: &[(&str, &str, &str, i64, &str)]) -> Vec<gitops::BranchRef> {
    let said: String = rows.iter().map(|(head, full, short, ago, subject)| format!("{head}\x1f{full}\x1f{short}\x1f\x1f\x1f0123456789abcdef\x1f{}\x1f{subject}\x1e\n", NOW - ago)).collect();
    gitops::parse_branches(&said)
}

fn a_commit() -> GitRef {
    GitRef { kind: GitKind::Commit, rev: "abc1234".repeat(6)[..40].to_string(), name: "abc1234".into(), subject: "Fix the loader".into(), about: "Ada \u{b7} 2h ago".into(), current: false }
}

fn a_branch(name: &str) -> GitRef {
    GitRef { kind: GitKind::Branch, rev: name.into(), name: name.into(), subject: "Work".into(), about: "2d ago".into(), current: false }
}

const SHOWN: &str = "commit abc1234abc1234abc1234abc1234abc1234abc1\nAuthor: Ada <ada@example.invalid>\n\n    Fix the loader\n\n src/loader.rs | 3 ++-\n src/parser.rs | 1 +\n 2 files changed, 3 insertions(+), 1 deletion(-)\n\ndiff --git a/src/loader.rs b/src/loader.rs\n--- a/src/loader.rs\n+++ b/src/loader.rs\n@@ -1,2 +1,4 @@\n-old\n+new\n+newer\n keep\ndiff --git a/src/parser.rs b/src/parser.rs\n--- a/src/parser.rs\n+++ b/src/parser.rs\n@@ -1 +1,2 @@\n keep\n+more\n";

#[test]
fn the_rows_are_the_commits_newest_first_and_then_the_branches_the_current_one_first_each_with_how_long_ago() {
    let commits = log(&[("a1b2c3d4e5f60718293a4b5c6d7e8f9012345678", "Ada", 2 * 3600, "Fix the loader"), ("b2c3d4e5f60718293a4b5c6d7e8f9012345678a1", "Grace", 3 * 86_400, "Add the parser")]);
    let branches = refs(&[
        (" ", "refs/heads/main", "main", 86_400, "Add the parser"),
        ("*", "refs/heads/feature/x", "feature/x", 30 * 60, "Fix the loader"),
        (" ", "refs/remotes/origin/main", "origin/main", 5 * 86_400, "Older"),
        (" ", "refs/remotes/origin/HEAD", "origin/HEAD", 5 * 86_400, "Older"),
    ]);
    let rows = git_refs_of(&commits, &branches, now());
    let shown: Vec<(GitKind, &str, &str, &str, bool)> = rows.iter().map(|row| (row.kind, row.name.as_str(), row.subject.as_str(), row.about.as_str(), row.current)).collect();
    assert_eq!(
        shown,
        [
            (GitKind::Commit, "a1b2c3d", "Fix the loader", "Ada \u{b7} 2h ago", false),
            (GitKind::Commit, "b2c3d4e", "Add the parser", "Grace \u{b7} 3d ago", false),
            (GitKind::Branch, "feature/x", "Fix the loader", "30m ago", true),
            (GitKind::Branch, "main", "Add the parser", "yesterday", false),
            (GitKind::Branch, "origin/main", "Older", "5d ago", false),
        ],
        "what a remote's HEAD points at is no branch of its own"
    );
    assert_eq!(rows[0].rev, "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678", "git is asked for the whole hash");
    assert_eq!(rows[2].rev, "feature/x");
}

#[test]
fn what_git_said_is_one_clean_line_and_a_name_that_cannot_be_typed_is_no_row() {
    let long = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}".repeat(200);
    let commits = log(&[
        ("a1b2c3d4e5f60718293a4b5c6d7e8f9012345678", "Ada\u{1b}[31m", 60, "Fix\tthe\n loader \u{202e}live\u{202c}  now"),
        ("b2c3d4e5f60718293a4b5c6d7e8f9012345678a1", "", NOW, long.as_str()),
    ]);
    let branches = refs(&[(" ", "refs/heads/has space", "has space", 60, "x"), (" ", "refs/heads/tab\there", "tab\there", 60, "x"), (" ", "refs/heads/fine", "fine", 60, "x")]);
    let rows = git_refs_of(&commits, &branches, now());
    assert_eq!(rows[0].subject, "Fix the loader live now", "whitespace runs are one space and the marks that turn the text round are gone");
    assert_eq!(rows[0].about, "Ada[31m \u{b7} 1m ago", "a control character is gone from a name too");
    assert_eq!(rows[1].about, "", "no author and no time: nothing to say");
    assert!(rows[1].subject.chars().count() <= 120 && rows[1].subject.chars().count().is_multiple_of(5), "cut only between whole families of emoji: {} chars", rows[1].subject.chars().count());
    let names: Vec<&str> = rows.iter().filter(|row| row.kind == GitKind::Branch).map(|row| row.name.as_str()).collect();
    assert_eq!(names, ["fine"], "a name with a space or a tab in it is not one that can be typed after `@git:`");
}

#[test]
fn a_commit_goes_along_as_what_git_showed_of_it_under_a_line_that_names_it_and_a_line_that_counts() {
    let snapshot = commit_snapshot(&a_commit(), SHOWN).unwrap();
    assert_eq!((snapshot.kind, snapshot.label.as_str()), (Kind::Git, "abc1234"));
    assert!(snapshot.text.starts_with("# Commit abc1234: Fix the loader\n# 2 files, +3 -1\n\ncommit abc1234abc1234"), "{}", snapshot.text);
    assert!(snapshot.text.ends_with("+more\n"), "all of the patch is there");
    // One file is `1 file`.
    let one = commit_snapshot(&a_commit(), "commit x\n\ndiff --git a/a b/a\n@@ -1 +1 @@\n-a\n+b\n").unwrap();
    assert!(one.text.starts_with("# Commit abc1234: Fix the loader\n# 1 file, +1 -1\n"), "{}", one.text);
    // A commit with nothing to show is told, not kept as an empty pill.
    assert_eq!(commit_snapshot(&a_commit(), " \n").err().as_deref(), Some("the commit abc1234 has nothing to show"));
    // A patch that is too long is cut where a line ends, and says so.
    let huge = format!("{SHOWN}{}", "+x\n".repeat(MOST_PATCH));
    let cut = commit_snapshot(&a_commit(), &huge).unwrap();
    assert!(cut.text.len() < MOST_PATCH + 1024 && cut.text.contains("the patch goes on: it was cut at 200 KB"), "{}", cut.text.len());
}

#[test]
fn a_branch_goes_along_as_the_commits_it_has_that_the_trunk_has_not_and_the_change_they_make() {
    let beyond = Beyond {
        base: Some("main".into()),
        commits: vec!["a1b2c3d Fix the loader (Ada, 2 hours ago)".into(), "b2c3d4e Add the parser (Ada, 3 hours ago)".into()],
        patch: "diff --git a/a b/a\n@@ -1 +1,2 @@\n a\n+b\n+c\n".into(),
    };
    let snapshot = branch_snapshot(&a_branch("feature/x"), &beyond).unwrap();
    assert_eq!((snapshot.kind, snapshot.label.as_str()), (Kind::Git, "feature/x"));
    assert_eq!(
        snapshot.text,
        "# Branch feature/x: what it has that main has not\n# 1 file, +2 -0\n\n## Commits, newest first\n\na1b2c3d Fix the loader (Ada, 2 hours ago)\nb2c3d4e Add the parser (Ada, 3 hours ago)\n\n## Changes\n\ndiff --git a/a b/a\n@@ -1 +1,2 @@\n a\n+b\n+c\n"
    );
    // No trunk of the usual names, or the branch is the trunk: its newest commits and no change.
    let alone = Beyond { base: None, commits: vec!["a1b2c3d Fix the loader (Ada, 2 hours ago)".into()], patch: String::new() };
    assert_eq!(
        branch_snapshot(&a_branch("dev"), &alone).unwrap().text,
        "# Branch dev: its newest commits\n\n## Commits, newest first\n\na1b2c3d Fix the loader (Ada, 2 hours ago)\n"
    );
    // A list at the limit may go on.
    let many = Beyond { base: None, commits: vec!["a1b2c3d x (Ada, now)".to_string(); gitops::MOST_BRANCH_COMMITS], patch: String::new() };
    assert!(branch_snapshot(&a_branch("dev"), &many).unwrap().text.ends_with("... and perhaps more: only the newest are listed\n"));
    // A branch with nothing beyond the trunk, and one with no commit at all, are told and not kept as an empty pill.
    let merged = Beyond { base: Some("main".into()), ..Beyond::default() };
    assert_eq!(branch_snapshot(&a_branch("old"), &merged).err().as_deref(), Some("the branch old has nothing that main has not"));
    assert_eq!(branch_snapshot(&a_branch("old"), &Beyond::default()).err().as_deref(), Some("the branch old has no commits"));
}

#[test]
fn a_git_mention_is_one_kind_with_its_own_word_file_and_what_it_says_when_it_cannot_be_read() {
    assert_eq!((Kind::Git.word(), Kind::Git.title(), Kind::Git.extension(), Kind::Git.lead()), ("git", "Git", "diff", "@git".to_string()));
    assert!(Kind::ALL.contains(&Kind::Git));
    assert_eq!(Kind::Git.tip("anything"), None);
    let dir = std::path::Path::new("/tmp/context");
    assert_eq!(kind_of_file("/tmp/context/git-3fa2.diff", dir), Some(Kind::Git));
    assert_eq!(kind_of_file("/tmp/context/diff-3fa2.diff", dir), Some(Kind::Diff), "the changes keep their own");
    let want = Want::Git(a_commit());
    assert_eq!((want.kind(), want.words()), (Kind::Git, a_commit().rev), "a commit is told apart from another by its whole hash");
    assert_eq!(Want::Git(a_branch("feature/x")).words(), "feature/x");
}

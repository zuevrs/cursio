//! A person who has set `log.showSignature` and signs their commits: git then prints the check of each signature into the log, before the words of the commit
//! (`gpg: Good signature from ...`), and what reads that log as records or as lines must not take such a line for a part of a commit. Each test makes a repository
//! with a commit that is signed in the way git reads (a `gpgsig` header), a stand-in for `gpg` that says the signature is good, and the person's option.

use super::*;
use crate::gitops::tests::Place;
use std::path::PathBuf;

/// The name of a file with slashes, as a config file of git has it (on Windows too: a backslash there starts an escape).
fn slashed(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

/// Sets `log.showSignature` in the repository at `repo`, with a stand-in for `gpg` that says a signature is good and leaves a mark in a file each time git runs it, and
/// signs the commit that HEAD is on: the same tree, parents, person and words, with a signature header, so that the commits made after it are on a signed one. What it gives
/// back is that file: it is there once git has run the stand-in.
pub(in crate::gitops) fn sign_the_tip(repo: &Path) -> PathBuf {
    let inside = repo.join(".git");
    let ran = inside.join("stand-in-gpg-ran");
    let program = inside.join("stand-in-gpg");
    // What `gpg` says of a good signature goes to its error stream, and git prints it as it is.
    let script = format!("#!/bin/sh\necho ran >> \"{}\"\necho 'gpg: Good signature from \"A Stand-In\"' >&2\nexit 0\n", slashed(&ran));
    #[cfg(unix)]
    crate::testkit::stage::executable(&program, script);
    // Git for Windows runs a file that begins with `#!` through its shell, and a file has no mode to ask for there.
    #[cfg(not(unix))]
    std::fs::write(&program, script).unwrap();
    let say = |args: &[&str], input: Option<&[u8]>| git_ok(repo, args, QUICK, false, input).unwrap().out().trim_end().to_string();
    say(&["config", "log.showSignature", "true"], None);
    say(&["config", "gpg.program", &slashed(&program)], None);
    let raw = say(&["cat-file", "commit", "HEAD"], None);
    let (head, words) = raw.split_once("\n\n").expect("a commit has its headers, a blank line and its words");
    let signed = format!("{head}\ngpgsig -----BEGIN PGP SIGNATURE-----\n \n AAAA\n -----END PGP SIGNATURE-----\n\n{words}\n");
    let oid = say(&["hash-object", "-t", "commit", "-w", "--stdin"], Some(signed.as_bytes()));
    say(&["update-ref", "HEAD", &oid], None);
    // The stand-in has to be one that git runs and prints, or a test that goes on from here could not fail: what it says is in the log now. Asked as the person's own git
    // would be, without the settings that every call of `git` here carries (`log.showSignature=false`, b3057: they are what keeps it out of what is read).
    let own = disk::git().expect("a git to ask");
    let log = run(&own, repo, &["log", "-1", "--format=%s"], &[], None, Duration::from_secs(60)).unwrap().out().trim_end().to_string();
    assert!(log.contains("Good signature"), "git prints what the stand-in says of the signature into the log: {log:?}");
    let _ = std::fs::remove_file(&ran);
    ran
}

fn subjects(commits: &[FileCommit]) -> Vec<&str> {
    commits.iter().map(|found| found.commit.subject.as_str()).collect()
}

fn paths(commits: &[FileCommit]) -> Vec<&str> {
    commits.iter().map(|found| found.path.as_str()).collect()
}

#[test]
fn the_check_of_a_signature_that_git_prints_into_the_log_is_no_part_of_a_commit_in_the_history_of_a_file_or_a_folder() {
    let Some(place) = Place::new("history_signed") else { return };
    let repo = place.repo("p");
    place.write(&repo, "src/a.rs", "one\n");
    place.save(&repo, "One");
    place.write(&repo, "src/a.rs", "one\ntwo\n");
    place.save(&repo, "Two");
    let ran = sign_the_tip(&repo);
    place.write(&repo, "src/a.rs", "one\ntwo\nthree\n");
    place.save(&repo, "Three");

    let file = file_log(&repo, "src/a.rs", 50).unwrap();
    assert_eq!(subjects(&file), ["Three", "Two", "One"]);
    assert_eq!(paths(&file), ["src/a.rs", "src/a.rs", "src/a.rs"], "{file:?}");
    // A folder has no names of files after each commit, and what comes after one is the check of the signature of the next.
    let folder = file_log(&repo, "src/", 50).unwrap();
    assert_eq!(subjects(&folder), ["Three", "Two", "One"]);
    assert_eq!(paths(&folder), ["src/", "src/", "src/"], "{folder:?}");
    assert!(!ran.exists(), "git has not been made to run gpg for a log that has no use for what it says");
}

#[test]
fn a_log_that_is_read_for_what_a_turn_made_is_not_made_to_check_the_signature_of_each_commit_in_it() {
    use crate::gitops::turn::made_since;
    let Some(place) = Place::new("turn_signed") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    let base = place.save(&repo, "Start");
    place.write(&repo, "a.txt", "two\n");
    place.save(&repo, "Two");
    let ran = sign_the_tip(&repo);
    place.write(&repo, "a.txt", "three\n");
    place.save(&repo, "Three");

    let turn = made_since(&repo, &base).unwrap().expect("commits were made");
    assert_eq!(turn.commits.first().map(|made| made.subject.as_str()), Some("Three"), "{turn:?}");
    // The log of HEAD holds the signed commit, and the line for each of its entries has no use for a check of it: a program is run for each signed commit that git is asked to say.
    assert!(!ran.exists(), "git has not been made to run gpg for a log that has no use for what it says");
}

#[test]
fn a_signed_commit_is_a_row_of_the_graph_with_its_own_hash_and_words_and_so_is_the_one_before_it() {
    use crate::gitops::graph::{graph, is_oid};
    let Some(place) = Place::new("graph_signed") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "base\n");
    place.save(&repo, "Base");
    place.git(&repo, &["checkout", "-q", "-b", "feat"]);
    place.write(&repo, "b.txt", "b\n");
    place.save(&repo, "Add b");
    let ran = sign_the_tip(&repo);
    place.write(&repo, "c.txt", "c\n");
    place.save(&repo, "Add c");

    let found = graph(&repo, "main").unwrap();
    let rows: Vec<&str> = found.rows.iter().take(2).map(|row| row.commit.subject.as_str()).collect();
    assert_eq!(rows, ["Add c", "Add b"], "{:?}", found.rows);
    assert!(found.rows.iter().all(|row| is_oid(&row.commit.oid)), "{:?}", found.rows);
    assert!(!ran.exists(), "git has not been made to run gpg for a log that has no use for what it says");
}

#[cfg(feature = "gui")]
#[test]
fn the_check_of_a_signature_that_git_prints_into_the_log_is_no_part_of_a_revision_offered_for_a_file() {
    use crate::gitops::show::revisions_of;
    let Some(place) = Place::new("show_signed") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    place.save(&repo, "One");
    place.write(&repo, "a.txt", "two\n");
    place.save(&repo, "Two");
    let ran = sign_the_tip(&repo);
    place.write(&repo, "a.txt", "three\n");
    place.save(&repo, "Three");

    let found = revisions_of(&repo, "a.txt").unwrap();
    let details: Vec<&str> = found[1..].iter().map(|revision| revision.detail.as_str()).collect();
    assert_eq!(details, ["Three", "Two", "One"], "{found:?}");
    for revision in &found[1..] {
        assert!(crate::gitops::graph::is_oid(&revision.rev), "a revision is a hash: {revision:?}");
    }
    assert!(!ran.exists(), "git has not been made to run gpg for a log that has no use for what it says");
}

#[cfg(feature = "gui")]
#[test]
fn the_check_of_a_signature_that_git_prints_into_the_log_is_no_subject_of_a_branch_or_of_its_base() {
    use crate::gitops::range::{base_subjects, branch_commits};
    let Some(place) = Place::new("range_signed") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "base\n");
    place.save(&repo, "Base");
    place.write(&repo, "a.txt", "base two\n");
    place.save(&repo, "Base two");
    let on_base = sign_the_tip(&repo);
    place.git(&repo, &["checkout", "-q", "-b", "feature"]);
    place.write(&repo, "b.txt", "b\n");
    place.save(&repo, "Add b");
    let on_branch = sign_the_tip(&repo);
    place.write(&repo, "c.txt", "c\n");
    place.save(&repo, "Add c");

    let added = branch_commits(&repo, "main", 10).unwrap();
    assert_eq!(added.count, 2);
    assert_eq!(added.subjects, ["Add c", "Add b"], "{added:?}");
    assert_eq!(base_subjects(&repo, "main", 5).unwrap(), ["Base two", "Base"]);
    assert!(!on_base.exists() && !on_branch.exists(), "git has not been made to run gpg for a log that has no use for what it says");
}

#[cfg(feature = "gui")]
#[test]
fn the_check_of_a_signature_that_git_prints_into_the_log_is_no_commit_of_a_branch_told_to_an_agent() {
    use crate::gitops::mention::branch_beyond;
    let Some(place) = Place::new("mention_signed") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "base\n");
    place.save(&repo, "Base");
    place.write(&repo, "a.txt", "base two\n");
    place.save(&repo, "Base two");
    let on_trunk = sign_the_tip(&repo);
    place.git(&repo, &["checkout", "-q", "-b", "feature"]);
    place.write(&repo, "b.txt", "b\n");
    place.save(&repo, "Add b");
    let on_branch = sign_the_tip(&repo);
    place.write(&repo, "c.txt", "c\n");
    place.save(&repo, "Add c");

    let beyond = branch_beyond(&repo, "feature").unwrap();
    assert_eq!(beyond.base.as_deref(), Some("main"));
    assert_eq!(beyond.commits.len(), 2, "{:?}", beyond.commits);
    assert!(beyond.commits[0].contains("Add c") && beyond.commits[1].contains("Add b"), "{:?}", beyond.commits);
    // The trunk has no trunk to be compared with: it is told as its own newest commits.
    let trunk = branch_beyond(&repo, "main").unwrap();
    assert_eq!(trunk.base, None);
    assert_eq!(trunk.commits.len(), 2, "{:?}", trunk.commits);
    assert!(trunk.commits[0].contains("Base two") && trunk.commits[1].contains("Base"), "{:?}", trunk.commits);
    assert!(!on_trunk.exists() && !on_branch.exists(), "git has not been made to run gpg for a log that has no use for what it says");
}

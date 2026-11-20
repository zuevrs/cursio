//! The history of one file (`history`): each test runs real git on a throwaway repository that the test makes, with a person of its own to commit as.

use super::tests::Place;
use super::*;

fn subjects(commits: &[FileCommit]) -> Vec<&str> {
    commits.iter().map(|found| found.commit.subject.as_str()).collect()
}

fn paths(commits: &[FileCommit]) -> Vec<&str> {
    commits.iter().map(|found| found.path.as_str()).collect()
}

#[test]
fn the_commits_that_touched_a_file_are_listed_newest_first_and_the_ones_before_a_rename_come_with_them() {
    let Some(place) = Place::new("history_follow") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\ntwo\nthree\nfour\nfive\n");
    place.save(&repo, "Add a");
    place.write(&repo, "b.txt", "other\n");
    place.save(&repo, "Add b");
    place.write(&repo, "a.txt", "one\ntwo\nthree\nfour\nfive\nsix\n");
    place.save(&repo, "Edit a");
    place.git(&repo, &["mv", "a.txt", "c.txt"]);
    place.save(&repo, "Rename a to c");
    place.write(&repo, "c.txt", "one\ntwo\nthree\nfour\nfive\nsix\nseven\n");
    place.save(&repo, "Edit c");

    let found = file_log(&repo, "c.txt", 50).unwrap();
    assert_eq!(subjects(&found), ["Edit c", "Rename a to c", "Edit a", "Add a"], "renames are followed");
    assert_eq!(paths(&found), ["c.txt", "c.txt", "a.txt", "a.txt"], "each commit has the name that the file had in it");
    assert_eq!(found[0].commit.author, "Test Person");
    assert_eq!(found[0].commit.short, found[0].commit.oid[..7]);
    assert!(found[0].commit.time > 1_600_000_000, "{:?}", found[0]);
    assert_eq!(subjects(&file_log(&repo, "b.txt", 50).unwrap()), ["Add b"], "what touched another file is not here");
    assert_eq!(subjects(&file_log(&repo, "c.txt", 2).unwrap()), ["Edit c", "Rename a to c"], "as many as were asked for");
    assert_eq!(subjects(&file_log(&repo, "./c.txt", 1).unwrap()), ["Edit c"], "a path is cleaned as everywhere here");
    // A path that no commit touched has no history, and that is not a failure.
    assert_eq!(file_log(&repo, "nothing.txt", 50).unwrap(), []);
}

#[test]
fn a_path_is_read_as_a_name_and_never_as_a_pattern_a_flag_or_a_way_out_of_the_project() {
    let Some(place) = Place::new("history_names") else { return };
    let repo = place.repo("p");
    // A name that is a pattern for `x.rs` too: a star where a file can have one in its name, and where it cannot (Windows) a pair of brackets.
    let patterned = if cfg!(windows) { "[x].rs" } else { "*.rs" };
    place.write(&repo, "x.rs", "x\n");
    place.save(&repo, "Add x");
    place.write(&repo, patterned, "star\n");
    place.save(&repo, "Add the file that is called star dot rs");
    place.write(&repo, "src/deep/y.txt", "y\n");
    place.save(&repo, "Add y");
    // A file that is called like a pattern is not every file that the pattern takes.
    assert_eq!(subjects(&file_log(&repo, patterned, 50).unwrap()), ["Add the file that is called star dot rs"]);
    for path in ["", "-x", "--all", "../outside.txt", "/etc/passwd", "a/../../b"] {
        assert!(matches!(file_log(&repo, path, 50), Err(Error::BadPath { .. })), "{path:?} is no path of the project");
    }
    // From a folder inside the project the path is still from the root.
    assert_eq!(subjects(&file_log(&repo.join("src"), "src/deep/y.txt", 50).unwrap()), ["Add y"]);
    // A folder is read by what touched anything in it, and has its own name in each.
    let folder = file_log(&repo, "src/", 50).unwrap();
    assert_eq!((subjects(&folder), paths(&folder)), (vec!["Add y"], vec!["src/"]));
}

#[test]
fn what_git_said_is_read_into_commits_and_a_name_that_is_not_read_is_the_name_that_was_asked_for() {
    let said = "\x1eaaaa\x1fa\x1fAnn<5\x1fOne\x1f\nsrc/b.rs\n\n\x1ebbbb\x1fb\x1fBob<6\x1fTwo\x1f\n\"odd\\\"name.rs\"\n\n\x1ecccc\x1fc\x1fCy<7\x1fThree\x1f\n";
    let found = history::parse(said, "asked.rs");
    assert_eq!(subjects(&found), ["One", "Two", "Three"]);
    assert_eq!(paths(&found), ["src/b.rs", "asked.rs", "asked.rs"], "a quoted name and no name are left to the one asked for");
    assert_eq!((found[1].commit.author.as_str(), found[1].commit.time), ("Bob", 6));
    assert_eq!(history::parse("", "x"), []);
    assert_eq!(history::parse("not a record", "x"), []);
}

#[test]
fn a_subject_that_holds_the_unit_separator_is_the_subject_and_the_name_is_still_the_name_of_the_file() {
    let said = "\x1eaaaa\x1fa\x1fAnn<5\x1fFix\x1fthe parser\x1f\nsrc/b.rs\n\n\x1ebbbb\x1fb\x1fBob<6\x1fPlain\x1f\nsrc/b.rs\n\n";
    let found = history::parse(said, "asked.rs");
    assert_eq!((subjects(&found), paths(&found)), (vec!["Fix\u{1f}the parser", "Plain"], vec!["src/b.rs", "src/b.rs"]));
}

#[test]
fn a_commit_with_the_unit_separator_in_its_subject_is_listed_with_its_subject_and_the_name_of_the_file() {
    let Some(place) = Place::new("history_separator") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    place.save(&repo, "Fix\u{1f}the parser");
    let found = file_log(&repo, "a.txt", 50).unwrap();
    assert_eq!((subjects(&found), paths(&found)), (vec!["Fix\u{1f}the parser"], vec!["a.txt"]));
}

#[test]
fn a_project_with_no_commit_has_no_history_and_a_folder_that_is_no_repository_says_so() {
    let Some(place) = Place::new("history_empty") else { return };
    let repo = place.repo("empty");
    assert_eq!(file_log(&repo, "a.txt", 50).unwrap(), []);
    assert_eq!(file_log(&place.dir.join("nowhere"), "a.txt", 50), Err(Error::NotARepo));
}

/// The command line, in a project: `(how it ended, out, err)`.
fn git_in(root: &Path, words: &[&str]) -> (i32, String, String) {
    let mut all = vec!["--root".to_string(), root.display().to_string()];
    all.extend(words.iter().map(|word| word.to_string()));
    super::cli::answer(&all)
}

/// The same as one line of JSON.
fn json_in(root: &Path, words: &[&str]) -> (i32, serde_json::Value) {
    let mut all = vec!["--json"];
    all.extend_from_slice(words);
    let (code, out, err) = git_in(root, &all);
    assert!(err.is_empty(), "{err}");
    assert_eq!(out.lines().count(), 1, "one line of JSON: {out:?}");
    (code, serde_json::from_str(&out).unwrap())
}

#[test]
fn the_command_line_gives_the_history_of_a_file_with_the_name_it_had_and_the_log_of_the_branch_is_as_it_was() {
    let Some(place) = Place::new("history_cli") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\ntwo\nthree\nfour\nfive\n");
    place.save(&repo, "Add a");
    place.git(&repo, &["mv", "a.txt", "c.txt"]);
    place.save(&repo, "Rename a to c");
    place.write(&repo, "other.txt", "x\n");
    place.save(&repo, "Add other");

    let (code, said) = json_in(&repo, &["log", "c.txt"]);
    assert_eq!(code, 0, "{said}");
    let commits = said["commits"].as_array().unwrap();
    assert_eq!(commits.iter().map(|commit| commit["subject"].as_str().unwrap()).collect::<Vec<_>>(), ["Rename a to c", "Add a"]);
    assert_eq!(commits.iter().map(|commit| commit["path"].as_str().unwrap()).collect::<Vec<_>>(), ["c.txt", "a.txt"], "the name the file had in each");
    assert_eq!(commits[0]["author"], "Test Person");
    let (code, out, _) = git_in(&repo, &["log", "c.txt"]);
    assert_eq!(code, 0);
    assert_eq!(out.lines().count(), 2, "{out}");
    assert!(out.starts_with(&format!("{} Rename a to c (Test Person)\n", &commits[0]["oid"].as_str().unwrap()[..7])), "{out}");

    // As many as were asked for; the log of the branch is as it was, and has no path in it.
    assert_eq!(json_in(&repo, &["log", "-n", "1", "c.txt"]).1["commits"].as_array().unwrap().len(), 1);
    let (_, said) = json_in(&repo, &["log"]);
    assert_eq!(said["commits"].as_array().unwrap().len(), 3);
    assert!(said["commits"][0].get("path").is_none());

    // A path out of the project is refused as a path; more than one file, a number that is none and a flag are a wrong command.
    let (code, said) = json_in(&repo, &["log", "../outside.txt"]);
    assert_eq!((code, said["error"]["kind"].as_str()), (1, Some("bad_path")));
    for words in [&["log", "a.txt", "b.txt"][..], &["log", "-n", "many", "c.txt"], &["log", "--wat", "c.txt"]] {
        let (code, _, err) = git_in(&repo, words);
        assert_eq!(code, 2, "{words:?}: {err}");
    }
}
#[test]
fn a_subject_that_holds_the_record_separator_is_the_subject_and_the_commit_after_it_is_still_read() {
    let said = "\x1eaaaa\x1fa\x1fAnn<5\x1fFix\x1ethe parser\x1f\nsrc/b.rs\n\n\x1ebbbb\x1fb\x1fBob<6\x1fPlain\x1f\nsrc/b.rs\n\n";
    let found = history::parse(said, "x");
    assert_eq!((subjects(&found), paths(&found)), (vec!["Fix\u{1e}the parser", "Plain"], vec!["src/b.rs", "src/b.rs"]));
}

#[test]
fn a_commit_with_the_record_separator_in_its_subject_is_listed_with_its_subject_and_the_name_of_the_file() {
    let Some(place) = Place::new("history_record_mark") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    place.save(&repo, "Fix\u{1e}the parser");
    let found = file_log(&repo, "a.txt", 50).unwrap();
    assert_eq!((subjects(&found), paths(&found)), (vec!["Fix\u{1e}the parser"], vec!["a.txt"]));
}
#[test]
fn a_commit_whose_author_has_the_unit_separator_in_the_name_is_listed_with_that_name_its_time_and_its_subject() {
    let Some(place) = Place::new("history_author_mark") else { return };
    let repo = place.repo("p");
    // A name with the mark in it, and one with a time between two marks: what follows the name is not what a stranger's name says.
    let names = ["Ann\u{1f}Lee", "Mo\u{1f}1700000000\u{1f}Kay"];
    for (number, name) in names.iter().enumerate() {
        place.write(&repo, "a.txt", &format!("{number}\n"));
        place.git(&repo, &["add", "-A"]);
        let (who, date) = (format!("{name} <a@example.com>"), format!("@{} +0000", 1_000_000_000 + number));
        place.git(&repo, &["commit", "-q", "--author", &who, "--date", &date, "-m", &format!("Subject {number}")]);
    }
    let found = file_log(&repo, "a.txt", 50).unwrap();
    let got: Vec<(&str, &str, i64)> = found.iter().map(|one| (one.commit.subject.as_str(), one.commit.author.as_str(), one.commit.time)).collect();
    assert_eq!(got, [("Subject 1", names[1], 1_000_000_001), ("Subject 0", names[0], 1_000_000_000)]);
}

#[test]
fn a_name_that_begins_with_a_space_is_the_name_of_the_file_with_its_space() {
    let said = "\x1eaaaa\x1fa\x1fAnn<5\x1fOne\x1f\n lead.txt\n\n\x1ebbbb\x1fb\x1fBob<6\x1fTwo\x1f\n  \n\n";
    assert_eq!(paths(&history::parse(said, "asked.txt")), [" lead.txt", "asked.txt"], "a line of spaces is no name");
}

#[test]
fn a_file_whose_name_begins_with_a_space_is_listed_under_that_name() {
    let Some(place) = Place::new("history_space") else { return };
    let repo = place.repo("p");
    place.write(&repo, " lead.txt", "one\n");
    place.save(&repo, "Add it");
    assert_eq!(paths(&file_log(&repo, " lead.txt", 50).unwrap()), [" lead.txt"]);
}

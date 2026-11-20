//! The listings of `gitops` that only read (`log`, `branches`) take what git said by the two marks that their formats put in it: 0x1f ends a field and 0x1e ends a
//! record. The words of a person (a subject, the name of an author) may hold those very characters, and a commit or a branch whose words do is a commit or a
//! branch like any other: it is listed, with its words whole, and it does not take the one beside it down.

use super::tests::Place;
use super::*;

const MARKS: [char; 2] = ['\u{1f}', '\u{1e}'];

fn subject_with(mark: char) -> String {
    format!("Fix{mark}the{mark}parser")
}

fn name_with(mark: char) -> String {
    format!("Ada{mark}Lovelace")
}

/// What `git log` says of one commit in the format that `log` asks for: the author is followed by a `<` and the time.
fn record(oid: &str, author: &str, time: i64, subject: &str) -> String {
    format!("{oid}\x1f{}\x1f{author}<{time}\x1f{subject}\x1e\n", &oid[..7])
}

#[test]
fn a_subject_or_an_author_with_a_mark_in_it_is_one_commit_of_what_git_said() {
    for mark in MARKS {
        let (first, second) = ("a".repeat(40), "b".repeat(40));
        let said = [record(&first, "Grace", 1_700_000_100, &subject_with(mark)), record(&second, &name_with(mark), 1_700_000_000, "Start")].concat();
        let told: Vec<(String, String, i64, String)> = parse_log(&said).into_iter().map(|commit| (commit.oid, commit.author, commit.time, commit.subject)).collect();
        let expected = vec![
            (first, "Grace".to_string(), 1_700_000_100, subject_with(mark)),
            (second, name_with(mark), 1_700_000_000, "Start".to_string()),
        ];
        assert_eq!(told, expected, "{mark:?}");
    }
}

#[test]
fn a_subject_that_ends_in_a_mark_keeps_it_and_a_log_that_was_cut_ends_on_the_last_whole_commit() {
    let oid = "c".repeat(40);
    for mark in MARKS {
        let subjects: Vec<String> = parse_log(&record(&oid, "Ada", 5, &format!("Ends in {mark}"))).into_iter().map(|commit| commit.subject).collect();
        assert_eq!(subjects, [format!("Ends in {mark}")], "{mark:?}");
    }
    // The text cut where the mark of the last commit was written: what is there is the commit.
    let cut = record(&oid, "Ada", 5, "Last");
    assert_eq!(parse_log(cut.trim_end_matches('\n')).len(), 1, "{cut:?}");
}

#[test]
fn a_subject_with_a_mark_in_it_is_a_branch_of_its_own_in_what_git_said() {
    for mark in MARKS {
        let said = [
            format!("*\x1frefs/heads/main\x1fmain\x1f\x1f\x1faaa1\x1f1700000100\x1f{}\x1e\n", subject_with(mark)),
            "\x20\x1frefs/remotes/origin/x\x1forigin/x\x1f\x1f\x1fbbb2\x1f1700000050\x1fSecond\x1e\n".to_string(),
        ]
        .concat();
        let told: Vec<(String, String)> = parse_branches(&said).into_iter().map(|branch| (branch.name, branch.subject)).collect();
        assert_eq!(told, [("main".to_string(), subject_with(mark)), ("origin/x".to_string(), "Second".to_string())], "{mark:?}");
    }
}

#[test]
fn the_log_and_the_branches_of_a_real_project_list_the_commits_and_the_branches_whose_words_hold_a_mark() {
    let Some(place) = Place::new("framing_real") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "base\n");
    place.save(&repo, "Start");
    for mark in MARKS {
        let name = format!("mark-{:x}", mark as u32);
        place.git(&repo, &["checkout", "-q", "-b", &name]);
        // A commit by an author with the mark in the name, and a commit with the mark in its subject on top of it.
        place.env_is("GIT_AUTHOR_NAME", &name_with(mark));
        place.write(&repo, &format!("{name}-by.txt"), "y\n");
        place.save(&repo, "By the one with the mark");
        place.env_is("GIT_AUTHOR_NAME", "Test Person");
        place.write(&repo, &format!("{name}.txt"), "x\n");
        place.save(&repo, &subject_with(mark));
        place.git(&repo, &["checkout", "-q", "main"]);
    }
    for mark in MARKS {
        let name = format!("mark-{:x}", mark as u32);
        place.git(&repo, &["checkout", "-q", &name]);
        let told: Vec<(String, String)> = log(&repo, 10).unwrap().into_iter().map(|commit| (commit.subject, commit.author)).collect();
        let expected = vec![
            (subject_with(mark), "Test Person".to_string()),
            ("By the one with the mark".to_string(), name_with(mark)),
            ("Start".to_string(), "Test Person".to_string()),
        ];
        assert_eq!(told, expected, "the log of {name}");
    }
    place.git(&repo, &["checkout", "-q", "main"]);
    let all = branches(&repo).unwrap();
    for mark in MARKS {
        let name = format!("mark-{:x}", mark as u32);
        let branch = all.iter().find(|branch| branch.name == name).unwrap_or_else(|| panic!("{name} is a branch of the project: {all:?}"));
        assert_eq!(branch.subject, subject_with(mark), "the words of the tip of {name}");
    }
    assert_eq!(all.len(), 3, "main and the two others: {all:?}");
}

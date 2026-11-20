//! What a turn made in git, read after it (`b2072`, N17, `turn.rs`): the commits that HEAD's log says were made since the commit the turn began at, each with its hash,
//! its subject and what it changed, and what they changed together; nothing for a checkout, a pull, a reset or a turn whose start is not in the log. A throwaway
//! repository, as the tests of `gitops` use; nothing here reaches a network.

use super::tests::Place;
use super::turn::{MOST_MADE, commits_after, made_since, parse_made};

#[test]
fn only_what_the_log_says_was_a_commit_after_the_start_of_the_turn_is_made_by_it() {
    let base = "a".repeat(40);
    let (one, two, pulled) = ("b".repeat(40), "c".repeat(40), "d".repeat(40));
    let log = format!("{two}\x1fcommit: second\n{pulled}\x1fpull: Fast-forward\n{one}\x1fcommit (amend): first\n{base}\x1fcommit: before the turn\n{}\x1fcommit: older\n", "e".repeat(40));
    assert_eq!(commits_after(&log, &base), Some(vec![two.clone(), one.clone()]), "newest first, the pull is no commit, and what stood before the start is not counted");
    assert_eq!(commits_after(&format!("{base}\x1fcommit: now\n"), &base), Some(Vec::new()), "HEAD is where it began: nothing was made");
    assert_eq!(commits_after(&format!("{two}\x1fcommit: second\n"), &base), None, "a log that does not reach the start says nothing of the turn");
    assert_eq!(commits_after("", &base), None);
    let checkout = format!("{two}\x1fcheckout: moving from main to other\n{base}\x1fcommit: first\n");
    assert_eq!(commits_after(&checkout, &base), Some(Vec::new()), "a checkout is no commit");
}

#[test]
fn what_git_said_of_the_commits_is_read_as_their_hash_their_subject_and_the_files_each_changed() {
    let said = "\x1eaaaa\x1faa\x1fsecond: one more\n\n3\t1\tsrc/a.rs\n-\t-\tlogo.png\n\x1ebbbb\x1fbb\x1ffirst\n\n10\t0\tsrc/b.rs\n";
    let made = parse_made(said);
    assert_eq!(made.len(), 2);
    assert_eq!((made[0].oid.as_str(), made[0].short.as_str(), made[0].subject.as_str()), ("aaaa", "aa", "second: one more"));
    assert_eq!((made[0].files, made[0].added, made[0].removed), (2, 3, 1), "a file that is no text is a file, and has no lines");
    assert_eq!((made[1].files, made[1].added, made[1].removed), (1, 10, 0));
    assert_eq!(parse_made(""), Vec::new());
    assert_eq!(parse_made("\x1enothing but a hash\n"), Vec::new(), "a record that has not the three fields is not a commit");
    // A commit that changed no file (an empty one, or a merge) is still a commit.
    assert_eq!(parse_made("\x1ecccc\x1fcc\x1fMerge\n").first().map(|made| made.files), Some(0));
}

#[test]
fn a_commit_whose_subject_holds_the_unit_separator_is_read_whole_with_the_others() {
    let said = "\x1eaaaa\x1faa\x1fFix\x1fthe parser\n\n3\t1\tsrc/a.rs\n\x1ebbbb\x1fbb\x1fPlain\n\n1\t0\tb.rs\n";
    let made = parse_made(said);
    assert_eq!(
        made.iter().map(|commit| (commit.oid.as_str(), commit.subject.as_str(), commit.files)).collect::<Vec<_>>(),
        [("aaaa", "Fix\u{1f}the parser", 1), ("bbbb", "Plain", 1)]
    );
}

#[test]
fn a_turn_whose_only_commit_has_the_unit_separator_in_its_subject_made_that_commit() {
    let Some(place) = Place::new("turn_separator") else { return };
    let repo = place.repo("r");
    place.write(&repo, "a.txt", "one\n");
    let base = place.save(&repo, "Start");
    place.write(&repo, "a.txt", "two\n");
    place.save(&repo, "Fix\u{1f}the parser");
    let turn = made_since(&repo, &base).unwrap().expect("a commit was made");
    assert_eq!(turn.commits.iter().map(|commit| commit.subject.as_str()).collect::<Vec<_>>(), ["Fix\u{1f}the parser"]);
}

#[test]
fn the_commits_of_a_turn_are_listed_with_what_they_changed_and_a_checkout_or_a_reset_says_nothing() {
    let Some(place) = Place::new("turn_made") else { return };
    let repo = place.repo("r");
    place.write(&repo, "a.txt", "one\n");
    place.write(&repo, "b.txt", "other\n");
    let base = place.save(&repo, "Start");

    // Nothing was committed yet.
    assert_eq!(made_since(&repo, &base).unwrap(), None);

    // The turn makes two commits: the second changes a file that the first changed too, so the two together changed two files and not three.
    place.write(&repo, "a.txt", "one\ntwo\nthree\n");
    place.write(&repo, "c.txt", "new\n");
    let first = place.save(&repo, "Add c and grow a");
    place.write(&repo, "a.txt", "one\ntwo\nthree\nfour\n");
    let second = place.save(&repo, "Grow a again");
    let turn = made_since(&repo, &base).unwrap().expect("two commits were made");
    assert_eq!(turn.commits.len(), 2);
    assert_eq!(turn.branch.as_deref(), Some("main"), "the branch HEAD is on when the commits are read");
    assert_eq!((turn.commits[0].oid.as_str(), turn.commits[0].subject.as_str(), turn.commits[0].files, turn.commits[0].added, turn.commits[0].removed), (second.as_str(), "Grow a again", 1, 1, 0));
    assert_eq!((turn.commits[1].oid.as_str(), turn.commits[1].subject.as_str(), turn.commits[1].files, turn.commits[1].added, turn.commits[1].removed), (first.as_str(), "Add c and grow a", 2, 3, 0));
    assert_eq!(turn.commits[0].short, second[..turn.commits[0].short.len()], "the short hash is the first letters of the whole one");
    assert_eq!((turn.files, turn.added, turn.removed, turn.more), (2, 4, 0, 0), "together: two files, four lines in");

    // A turn that began at the newest commit has made nothing, and one that began at a commit that is not in the log is not told.
    assert_eq!(made_since(&repo, &second).unwrap(), None);
    assert_eq!(made_since(&repo, &"f".repeat(40)).unwrap(), None);
    assert_eq!(made_since(&repo, "not a hash; rm -rf").unwrap(), None, "what is no hash is never given to git");

    // A checkout and a reset move HEAD and are no commits: a turn that did nothing else made nothing.
    place.git(&repo, &["checkout", "-q", "-b", "other", &base]);
    assert_eq!(made_since(&repo, &second).unwrap(), None, "a checkout of a branch is no commit");
    place.git(&repo, &["checkout", "-q", "main"]);
    place.git(&repo, &["reset", "-q", "--hard", &first]);
    assert_eq!(made_since(&repo, &second).unwrap(), None, "a reset is no commit");
    place.write(&repo, "d.txt", "again\n");
    let third = place.save(&repo, "After the reset");
    let after = made_since(&repo, &second).unwrap().expect("a commit after the reset");
    assert_eq!(after.commits.len(), 1, "only the commit, not the reset that came before it: {after:?}");
    assert_eq!(after.commits[0].oid, third);
}

#[test]
fn a_turn_that_made_more_commits_than_are_listed_says_how_many_more() {
    let Some(place) = Place::new("turn_many") else { return };
    let repo = place.repo("r");
    place.write(&repo, "a.txt", "0\n");
    let base = place.save(&repo, "Start");
    for step in 1..=MOST_MADE + 3 {
        place.write(&repo, "a.txt", &format!("{step}\n"));
        place.save(&repo, &format!("Step {step}"));
    }
    let turn = made_since(&repo, &base).unwrap().expect("commits were made");
    assert_eq!((turn.commits.len(), turn.more), (MOST_MADE, 3));
    assert_eq!(turn.commits[0].subject, format!("Step {}", MOST_MADE + 3), "the newest is the first");
    assert_eq!(turn.files, 1, "one file changed in all of them");
}
#[test]
fn a_commit_whose_subject_holds_the_record_separator_is_read_whole_with_what_it_changed() {
    let said = "\x1eaaaa\x1faa\x1fFix\x1ethe parser\n\n3\t1\tsrc/a.rs\n\x1ebbbb\x1fbb\x1fPlain\n\n1\t0\tb.rs\n";
    let made = parse_made(said);
    assert_eq!(
        made.iter().map(|commit| (commit.oid.as_str(), commit.subject.as_str(), commit.files)).collect::<Vec<_>>(),
        [("aaaa", "Fix\u{1e}the parser", 1), ("bbbb", "Plain", 1)]
    );
}

#[test]
fn a_turn_whose_only_commit_has_the_record_separator_in_its_subject_made_that_commit_with_its_files() {
    let Some(place) = Place::new("turn_record_mark") else { return };
    let repo = place.repo("r");
    place.write(&repo, "a.txt", "one\n");
    let base = place.save(&repo, "Start");
    place.write(&repo, "a.txt", "two\n");
    place.save(&repo, "Fix\u{1e}the parser");
    let turn = made_since(&repo, &base).unwrap().expect("a commit was made");
    assert_eq!(turn.commits.iter().map(|commit| (commit.subject.as_str(), commit.files)).collect::<Vec<_>>(), [("Fix\u{1e}the parser", 1)]);
}

//! What a person's own git configuration and environment put into what is read through the shared wrapper (`git`): `log.showSignature` makes git print the check of
//! each signature before the words of a commit, `i18n.logOutputEncoding` makes it write them in another encoding than the one that is read, and `GIT_TRACE` puts
//! a line into the error stream of every call, where a call that takes a silent end (`rev-parse --verify --quiet`) by what the stream holds read it as a refusal.

use super::history::signed_tests::sign_the_tip;
use super::tests::Place;
use super::*;

/// Adds to the git config of the person, which is the file that every call of the test reads as its global one.
pub(super) fn person_adds(place: &Place, text: &str) {
    let file = place.dir.join("home/gitconfig");
    let mut config = std::fs::read_to_string(&file).unwrap();
    config.push_str(text);
    std::fs::write(&file, config).unwrap();
}

fn subjects(found: &[Commit]) -> Vec<&str> {
    found.iter().map(|commit| commit.subject.as_str()).collect()
}

#[test]
fn the_check_of_a_signature_that_git_prints_into_the_log_is_no_part_of_the_words_of_the_head_or_of_a_commit_in_the_log() {
    let Some(place) = Place::new("leak_signed") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    place.save(&repo, "One");
    place.write(&repo, "a.txt", "two\n");
    place.save(&repo, "Two");
    let ran = sign_the_tip(&repo);

    // What an amend begins from is the words of the commit and nothing that git printed before them.
    assert_eq!(head_message(&repo).unwrap(), "Two");
    let found = log(&repo, 10).unwrap();
    assert_eq!(subjects(&found), ["Two", "One"], "{found:?}");
    assert!(found.iter().all(|commit| graph::is_oid(&commit.oid)), "a commit is named by its hash and by nothing that git printed before it: {found:?}");
    assert!(!ran.exists(), "git has not been made to run gpg for a log that has no use for what it says");
}

#[test]
fn what_a_person_has_git_write_the_log_in_another_encoding_is_read_in_utf8_for_the_head_and_for_each_commit() {
    let Some(place) = Place::new("leak_encoding") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    place.env_is("GIT_AUTHOR_NAME", "José Núñez");
    place.save(&repo, "Café au lait: crème brûlée");
    // Every one of these letters is a letter of Latin-1: a single byte there, and no whole letter of UTF-8.
    person_adds(&place, "[i18n]\n\tlogOutputEncoding = ISO-8859-1\n");

    assert_eq!(head_message(&repo).unwrap(), "Café au lait: crème brûlée");
    let found = log(&repo, 10).unwrap();
    assert_eq!(subjects(&found), ["Café au lait: crème brûlée"], "{found:?}");
    assert_eq!(found[0].author, "José Núñez", "{found:?}");
}

#[test]
fn the_lines_that_git_trace_writes_do_not_make_the_tags_of_a_project_with_no_commit_a_failure() {
    let Some(place) = Place::new("leak_trace_tags") else { return };
    let repo = place.repo("p");
    // A person who traces git has the lines in the error stream of every call, and a project with no commit yet is a project that has no tags, not one that git refused.
    place.env_is("GIT_TRACE", "1");

    let found = tags::tags(&repo).expect("a project with no commit has no tags");
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn the_lines_that_git_trace_writes_do_not_make_the_first_stash_of_a_project_a_failure() {
    let Some(place) = Place::new("leak_trace_stash") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    place.save(&repo, "One");
    place.write(&repo, "a.txt", "two\n");
    place.env_is("GIT_TRACE", "1");

    // There is no stash yet, which git says by the end of its call (`rev-parse --verify --quiet refs/stash`) and by nothing else.
    let made = stash::save(&repo, Some("words"), true).expect("the changes are put away");
    assert_eq!(made.title(), "words");
    assert_eq!(stash::stashes(&repo).unwrap().len(), 1);
}

#[cfg(feature = "gui")]
#[test]
fn the_lines_that_git_trace_writes_do_not_make_the_revisions_of_a_project_with_no_commit_a_failure() {
    let Some(place) = Place::new("leak_trace_show") else { return };
    let repo = place.repo("p");
    place.env_is("GIT_TRACE", "1");

    let found = show::revisions_of(&repo, "a.txt").expect("a project with no commit has no revision of a file");
    assert!(found.is_empty(), "{found:?}");
    // A name that is no commit is said as that by the revision, and not as a refusal of git.
    let held = show::file_at(&repo, "no-such-branch", "a.txt").expect("a revision that is not there is what the revision holds");
    assert_eq!(held.held, show::Held::NoRevision);
}

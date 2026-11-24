//! Who wrote each line of a file (`blame`): each test runs real git on a throwaway repository that the test makes, with people of its own to commit as. What git says is read
//! by `blame::parse`, whose own tests are written from what porcelain looks like; here the whole way is walked, from a repository to the facts of each line.

use super::tests::Place;
use super::*;

/// Commits as `name`, at `date`, from now on in this test.
fn as_person(place: &Place, name: &str, date: &str) {
    place.env_is("GIT_AUTHOR_NAME", name);
    place.env_is("GIT_AUTHOR_EMAIL", "person@example.invalid");
    place.env_is("GIT_AUTHOR_DATE", date);
}

#[test]
fn each_line_has_who_wrote_it_the_commit_and_what_it_said_and_a_line_not_committed_says_so() {
    let Some(place) = Place::new("blame_lines") else { return };
    let repo = place.repo("p");
    as_person(&place, "Ann Lee", "2024-01-02T10:00:00+0000");
    place.write(&repo, "story.txt", "one\ntwo\nthree\n");
    let first = place.save(&repo, "Start the story");
    as_person(&place, "Bo Chen", "2024-03-04T12:00:00+0000");
    place.write(&repo, "story.txt", "one\nTWO\nthree\n");
    let second = place.save(&repo, "Shout the second line\n\nA body that blame does not tell.");
    // A line that is in the folder and in no commit.
    place.write(&repo, "story.txt", "one\nTWO\nthree\nfour\n");

    let lines = blame_of(&repo, "story.txt").unwrap();
    assert_eq!(lines.iter().map(|line| line.author.as_str()).collect::<Vec<_>>(), ["Ann Lee", "Bo Chen", "Ann Lee", "Not Committed Yet"]);
    assert_eq!((lines[0].oid.as_str(), lines[0].summary.as_str()), (first.as_str(), "Start the story"));
    assert_eq!((lines[1].oid.as_str(), lines[1].summary.as_str()), (second.as_str(), "Shout the second line"), "the subject, and not the body");
    assert_eq!(lines[0].oid, lines[2].oid, "the first and third line are one commit's");
    assert_eq!((lines[0].time, lines[1].time), (1_704_189_600, 1_709_553_600), "the time is the author's, in seconds");
    assert!(lines[3].uncommitted && !lines[0].uncommitted && !lines[1].uncommitted);
    assert_eq!(lines[1].short(), &second[..7]);
}

#[test]
fn a_file_that_is_empty_has_no_lines_and_one_that_git_has_no_history_of_is_said() {
    let Some(place) = Place::new("blame_none") else { return };
    let repo = place.repo("p");
    place.write(&repo, "empty.txt", "");
    place.write(&repo, "x.txt", "x\n");
    place.save(&repo, "Add two");
    assert!(blame_of(&repo, "empty.txt").unwrap().is_empty());

    // A file that was never added is not in what git blames, and a file that is not there is not either: git says so and that is what comes back.
    place.write(&repo, "loose.txt", "never added\n");
    assert!(blame_of(&repo, "loose.txt").is_err());
    assert!(blame_of(&repo, "gone.txt").is_err());
}

#[test]
fn a_path_is_read_as_a_name_and_never_as_a_pattern_a_flag_or_a_way_out_of_the_project() {
    let Some(place) = Place::new("blame_names") else { return };
    let repo = place.repo("p");
    // A name that is a pattern for `x.rs` too: a star where a file can have one in its name, and where it cannot (Windows) a pair of brackets.
    let patterned = if cfg!(windows) { "[x].rs" } else { "*.rs" };
    place.write(&repo, "x.rs", "x\n");
    place.save(&repo, "Add x");
    place.write(&repo, patterned, "star\n");
    place.save(&repo, "Add the file that is called star dot rs");
    // A file that is called like a pattern is that file, and not every file that the pattern takes.
    let lines = blame_of(&repo, patterned).unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].summary, "Add the file that is called star dot rs");
    for path in ["", "-x", "--all", "../outside.txt", "/etc/passwd", "a/../../b"] {
        assert!(matches!(blame_of(&repo, path), Err(Error::BadPath { .. })), "{path:?} is no path of the project");
    }
}

#[test]
fn a_folder_that_is_not_a_repository_is_said() {
    let Some(place) = Place::new("blame_not_a_repo") else { return };
    let plain = place.dir.join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    std::fs::write(plain.join("a.txt"), "a\n").unwrap();
    assert!(blame_of(&plain, "a.txt").is_err());
    assert!(blame_of(&place.dir.join("nowhere"), "a.txt").is_err());
}

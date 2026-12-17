//! `look::read`: what git says of a Worktree, read once, bounded and without writing anything, in throwaway repositories.

use super::look::{Bounds, read};
use super::tests::Place;
use super::*;

fn names(part: &look::Part) -> Vec<String> {
    part.bytes.split(|byte| *byte == 0).filter(|token| !token.is_empty()).map(|token| String::from_utf8_lossy(token).into_owned()).collect()
}

#[test]
fn what_git_says_of_a_worktree_is_read_once_and_nothing_is_written() {
    let Some(place) = Place::new("look_read") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    place.write(&repo, "b.txt", "keep\n");
    let base = place.save(&repo, "Start");
    place.write(&repo, "a.txt", "one\ntwo\n");
    place.write(&repo, "c.txt", "made\n");
    place.git(&repo, &["add", "c.txt"]);
    place.write(&repo, "d.txt", "not known to git\n");
    let index_before = std::fs::read(repo.join(".git/index")).unwrap();

    let looked = read(&repo, &base, Bounds::default()).unwrap();
    assert_eq!(looked.head, base);
    assert!(!looked.ran_out);
    let raw = names(&looked.against);
    assert_eq!(raw.iter().filter(|name| name.ends_with(".txt")).collect::<Vec<_>>(), ["a.txt", "c.txt"]);
    assert_eq!(names(&looked.uncommitted).iter().filter(|name| name.ends_with(".txt")).count(), 2, "what is not committed is read from HEAD");
    assert!(looked.committed.read && looked.committed.bytes.is_empty(), "no commit was made since the Worktree was: that is a list that is read, and empty");
    assert_eq!(names(&looked.fresh), ["d.txt"]);
    let patch = String::from_utf8_lossy(&looked.patch.bytes).into_owned();
    assert!(patch.contains("diff --git a/a.txt b/a.txt") && patch.contains("+two") && !patch.contains("not known to git"), "{patch}");
    assert!(looked.counts.read && !looked.patch.cut);

    assert_eq!(std::fs::read(repo.join(".git/index")).unwrap(), index_before, "the index was not written: a look takes no lock and refreshes nothing");
    assert!(!repo.join(".git/index.lock").exists());
}

#[test]
fn a_look_after_a_commit_reads_what_the_commits_changed_apart_from_what_the_folder_changed() {
    let Some(place) = Place::new("look_commits") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    let base = place.save(&repo, "Start");
    place.write(&repo, "a.txt", "one\ntwo\n");
    let head = place.save(&repo, "Work");
    place.write(&repo, "b.txt", "later\n");
    place.git(&repo, &["add", "b.txt"]);

    let looked = read(&repo, &base, Bounds::default()).unwrap();
    assert_eq!(looked.head, head);
    assert_eq!(names(&looked.committed).iter().filter(|name| name.ends_with(".txt")).collect::<Vec<_>>(), ["a.txt"]);
    assert_eq!(names(&looked.uncommitted).iter().filter(|name| name.ends_with(".txt")).collect::<Vec<_>>(), ["b.txt"]);
    assert_eq!(names(&looked.against).iter().filter(|name| name.ends_with(".txt")).collect::<Vec<_>>(), ["a.txt", "b.txt"]);
}

#[test]
fn a_list_is_kept_to_its_bound_and_cut_after_a_whole_record() {
    let Some(place) = Place::new("look_bounds") else { return };
    let repo = place.repo("p");
    place.write(&repo, "seed.txt", "x\n");
    let base = place.save(&repo, "Start");
    for number in 0..12 {
        place.write(&repo, &format!("file-with-a-long-name-{number:02}.txt"), "new\n");
    }
    place.git(&repo, &["add", "-A"]);

    let tight = Bounds { listed: 150, patch: 200, ..Bounds::default() };
    let looked = read(&repo, &base, tight).unwrap();
    assert!(looked.against.cut && looked.against.bytes.len() <= 150);
    assert_eq!(looked.against.bytes.last(), Some(&0), "a list is cut where a name ends");
    let kept = names(&looked.against);
    assert!(kept.iter().all(|name| name.starts_with(':') || name.starts_with("file-with-a-long-name-")), "no half a name is kept: {kept:?}");
    assert!(looked.patch.cut && looked.patch.bytes.len() <= 200);
    assert_eq!(looked.patch.bytes.last(), Some(&b'\n'), "the patch is cut after a whole line");

    let loose = read(&repo, &base, Bounds::default()).unwrap();
    assert!(!loose.against.cut && !loose.patch.cut);
}

#[test]
fn what_is_not_a_commit_name_is_refused_and_a_commit_that_is_not_there_is_an_error() {
    let Some(place) = Place::new("look_names") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    place.save(&repo, "Start");
    let letters = "g".repeat(40);
    for bad in ["", "main", "--output=x", "-p", "abc", letters.as_str(), "HEAD"] {
        assert!(matches!(read(&repo, bad, Bounds::default()), Err(Error::BadName { .. })), "{bad:?}");
    }
    assert!(!repo.join("x").exists());
    assert!(read(&repo, &"0".repeat(40), Bounds::default()).is_err(), "a commit that is not in the repository says nothing");
    let outside = place.dir.join("nothing-here");
    assert!(read(&outside, &"0".repeat(40), Bounds::default()).is_err());
}

#[test]
fn a_look_that_is_given_no_time_asks_git_nothing() {
    let Some(place) = Place::new("look_time") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    let base = place.save(&repo, "Start");
    let none = Bounds { time: Duration::ZERO, ..Bounds::default() };
    assert!(matches!(read(&repo, &base, none), Err(Error::Timeout { .. })), "no time is a look that says so, not one that waits");
}

#[test]
fn a_look_writes_no_index_where_a_file_has_another_time_and_the_same_content() {
    let Some(place) = Place::new("look_time_only") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    place.write(&repo, "b.txt", "keep\n");
    let base = place.save(&repo, "Start");
    let file = std::fs::OpenOptions::new().write(true).open(repo.join("a.txt")).unwrap();
    file.set_modified(std::time::UNIX_EPOCH + Duration::from_secs(1_000_000_000)).unwrap();
    drop(file);
    let index_before = std::fs::read(repo.join(".git/index")).unwrap();

    let looked = read(&repo, &base, Bounds::default()).unwrap();
    assert!(looked.against.read && looked.patch.read);
    assert_eq!(std::fs::read(repo.join(".git/index")).unwrap(), index_before, "git was not left to mend the time of a file in the index, which writes it");
    assert!(!repo.join(".git/index.lock").exists());
}

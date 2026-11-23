//! What a list that asks `copy_name_in` for each of its rows keeps (`CopyNames`): the copies are read from the disk once and each folder is asked once, the words are the words of
//! `copy_name_in`, and a copy that a Task makes or archives is seen at the next `refresh`, which lets what the list kept go and makes it again.

use super::*;
use std::fs;

/// A folder of this run's own, as the program says a folder (no link in it, no short name).
pub(crate) fn base(name: &str) -> PathBuf {
    let dir = crate::testkit::scratch::fresh(name);
    crate::os_fs::canonical(&dir).unwrap_or(dir)
}

/// A project that git made: a `.git` that has a `HEAD`.
pub(crate) fn a_project(base: &Path) -> PathBuf {
    let app = base.join("app");
    fs::create_dir_all(app.join(".git")).unwrap();
    fs::write(app.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    app
}

/// A copy that a Task made at `copy`, in a folder of its own, as git keeps one: an entry in the `.git/worktrees` of the project that says where the copy is, and a `.git`
/// in the copy that says where the entry is.
pub(crate) fn make_copy(app: &Path, copy: &Path) {
    let entry = app.join(".git/worktrees").join(copy.file_name().unwrap());
    fs::create_dir_all(&entry).unwrap();
    fs::create_dir_all(copy.join("src")).unwrap();
    fs::write(entry.join("HEAD"), "ref: refs/heads/cursio/task\n").unwrap();
    fs::write(entry.join("gitdir"), format!("{}\n", copy.join(".git").display())).unwrap();
    fs::write(copy.join(".git"), format!("gitdir: {}\n", entry.display())).unwrap();
}

/// The copy is archived: git takes away its entry, and the folder goes with it.
pub(crate) fn archive_copy(app: &Path, copy: &Path) {
    fs::remove_dir_all(app.join(".git/worktrees").join(copy.file_name().unwrap())).unwrap();
    fs::remove_dir_all(copy).unwrap();
}

#[test]
fn many_asks_about_few_folders_read_the_disk_for_the_folders_and_not_for_the_asks() {
    let dir = base("copy-names-reads");
    let (app, copy, other) = (a_project(&dir), dir.join("fix-one"), dir.join("elsewhere"));
    make_copy(&app, &copy);
    let folders = [app.clone(), copy.join("src"), other];
    let names = CopyNames::new(&app);

    let before = crate::disk::asks();
    for ix in 0..90 {
        names.name_in(&folders[ix % 3]);
    }
    let first = crate::disk::asks() - before;
    assert!(first <= 1 + folders.len(), "the copies once and one look at each folder at most: 90 asks about 3 folders asked the disk {first} times");

    let before = crate::disk::asks();
    for ix in 0..90 {
        names.name_in(&folders[ix % 3]);
    }
    assert_eq!(crate::disk::asks() - before, 0, "what was asked is kept: asking again asks the disk nothing");

    let before = crate::disk::asks();
    names.refresh();
    names.refresh();
    assert_eq!(crate::disk::asks() - before, 2, "a look at the entries of the copies is one read, for a frame and not for a row");
}

#[test]
fn what_is_kept_says_the_words_of_copy_name_in() {
    let dir = base("copy-names-words");
    let (app, copy, other) = (a_project(&dir), dir.join("fix-one"), dir.join("elsewhere"));
    // A copy that was archived and that git does not keep any more, in the folder where Cursio makes them: said by the name of its folder.
    let gone = dir.join("app-worktrees").join("old-task");
    make_copy(&app, &copy);
    let names = CopyNames::new(&app);
    for folder in [app.clone(), copy.clone(), copy.join("src"), other, gone.clone(), gone.join("src")] {
        assert_eq!(names.name_in(&folder), copy_name_in(&app, &folder), "{}", folder.display());
    }
    assert_eq!(names.name_in(&copy.join("src")).as_deref(), Some("fix-one"), "a folder in a copy that git keeps");
    assert_eq!(names.name_in(&gone.join("src")).as_deref(), Some("old-task"), "a folder in a copy that is gone, by the folder where copies are made");
    assert_eq!(names.name_in(&app), None, "the folder of the project is in no copy");
}

#[test]
fn a_copy_that_is_made_or_archived_is_said_after_the_next_look_at_the_entries() {
    let dir = base("copy-names-seen");
    let (app, copy) = (a_project(&dir), dir.join("fix-one"));
    let folder = copy.join("src");

    let names = CopyNames::new(&app);
    assert_eq!(names.name_in(&folder), None, "no copy yet");
    make_copy(&app, &copy);
    assert_eq!(names.name_in(&folder), None, "what was asked is kept until the entries are looked at");
    names.refresh();
    assert_eq!(names.name_in(&folder).as_deref(), Some("fix-one"), "git keeps an entry that it did not keep: the words are made again");
    assert_eq!(names.name_in(&folder), copy_name_in(&app, &folder));

    archive_copy(&app, &copy);
    names.refresh();
    assert_eq!(names.name_in(&folder), None, "git took the entry away");
    assert_eq!(names.name_in(&folder), copy_name_in(&app, &folder));
}

#[test]
fn a_folder_that_is_no_repository_has_no_entries_to_look_at() {
    let dir = base("copy-names-plain");
    let plain = dir.join("plain");
    fs::create_dir_all(&plain).unwrap();

    let names = CopyNames::new(&plain);
    let before = crate::disk::asks();
    names.refresh();
    assert_eq!(crate::disk::asks() - before, 0, "a folder that is no repository has no copies that could be made: nothing is read");
    assert_eq!(names.name_in(&plain.join("src")), copy_name_in(&plain, &plain.join("src")));
}

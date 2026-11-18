//! How the look of a snapshot at the files (`Looks`) tells a file that is written again with as many bytes and has its write time put back (b2103). The look decides whether the tree that was
//! kept of a folder is the tree to be made again, and git is not asked (`kept_trees`): where the stat of a file has no time that a write moves once the write time is put back (on Windows its
//! `ctime` is the write time, and the one more time it has is the day the file was made), the look was the same, the kept tree was taken, and the write was in no turn: `Undo All` did not put
//! the file back. The change time that NTFS keeps, and a write moves whatever is done to the write time after, is in the look there (`restored_times`).
//!
//! The tests are the same on every system, and red only where nothing of the stat says it: a Mac or a Linux has the `ctime`. They read the look itself, so that they do not depend on how long a
//! machine takes between the store being made and the look (the store's own `config` is a file that is younger than the look for a second or two, and says nothing then).

use super::*;
use crate::testkit::scratch::Scratch;

/// A folder of two files in no repository, with its store in a folder of its own, and everything that the look reads (the two files, the settings of the store) older than it by an hour, so that
/// the look is of a kind that can be told from another: a file written within a tick of the look is one that it says nothing of.
fn aged(name: &str) -> Option<(Scratch, Repo, PathBuf, SystemTime)> {
    crate::disk::git()?;
    let place = Scratch::new(name);
    let base = crate::os_fs::canonical(place.create()).unwrap();
    let dir = base.join("work");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.txt"), "AAAA\n").unwrap();
    std::fs::write(dir.join("b.txt"), "same\n").unwrap();
    // The code gives each git a minute; a machine that looks at every file git reads needs more for the first call, and the tests are about the look.
    let limits = Limits { timeout: Duration::from_secs(600), ..Limits::default() };
    let repo = Repo::open_or_shadow_in(&dir, &base.join("shadows"), &limits).unwrap();
    assert!(repo.shadow, "the folder is in no repository, so that its store is the shadow one");
    let long_ago = SystemTime::now() - Duration::from_secs(3600);
    let settings = [repo.git_dir.join("config"), repo.git_dir.join("info").join("attributes"), repo.git_dir.join("info").join("exclude")];
    for file in [dir.join("a.txt"), dir.join("b.txt")].into_iter().chain(settings).filter(|file| file.is_file()) {
        crate::os_fs::set_modified(&file, long_ago).unwrap();
    }
    Some((place, repo, dir, long_ago))
}

#[test]
fn a_folder_with_a_file_written_again_with_as_many_bytes_and_its_time_put_back_does_not_look_as_it_did() {
    let Some((_place, repo, dir, long_ago)) = aged("looks-same-size") else { return println!("SKIPPED: git is not here") };
    let before = survey(&repo).unwrap().looks;
    assert!(before.is_some(), "the fixture: nothing that the look reads is as young as the look, or it says nothing and no tree is kept");

    // The agent writes the file again with as many bytes and puts its time back, as a tool that keeps the times of what it copies does.
    let changed = dir.join("a.txt");
    std::fs::write(&changed, "BBBB\n").unwrap();
    crate::os_fs::set_modified(&changed, long_ago).unwrap();
    let meta = std::fs::metadata(&changed).unwrap();
    assert_eq!((meta.len(), meta.modified().unwrap()), ("AAAA\n".len() as u64, long_ago), "the fixture: as many bytes, and the time as it was");

    let after = survey(&repo).unwrap().looks;
    assert!(after.is_some(), "the fixture: the files are as old as they were");
    assert_ne!(before, after, "a file that was written is a file that the kept tree was not made of, whatever its size and its write time say");
}

#[test]
fn a_folder_that_was_not_written_looks_as_it_did() {
    let Some((_place, repo, _dir, _long_ago)) = aged("looks-not-written") else { return println!("SKIPPED: git is not here") };
    let (first, second) = (survey(&repo).unwrap().looks, survey(&repo).unwrap().looks);
    assert!(first.is_some(), "the fixture: nothing that the look reads is as young as the look, or it says nothing and no tree is kept");
    assert_eq!(first, second, "a folder that nothing was written in has the tree that was kept of it, and git is not asked to make it again");
}

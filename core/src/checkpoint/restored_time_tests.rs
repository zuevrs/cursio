//! A file that is written again with as many bytes, and has its time put back by hand (b2103). Git tells a file of the working tree from the one its index has by the size and the
//! times that the index kept, and on Windows the one time that is not the file's own write time, the `ctime`, is the time that the file was MADE (git for Windows reads the creation time
//! there), which a write does not move: a file that is written again with as many bytes and has its write time put back (a tool that keeps the times of what it copies, a build that
//! sets a file to the time of its source) is the same file to git, and the warm snapshot, which works on the index of the one before it, kept the old text. The turn did not have the
//! change, and `Undo All` did not put the file back. What Windows does have is the file's change time (NTFS keeps it, and a write moves it whatever is done to the write time
//! after), which is read where there is one (`restored_times`).
//!
//! The test is the same on every system and is red only where the `ctime` of the file system says nothing of a write: on a Mac or a Linux git sees the write by its `ctime`.

use super::*;

/// A folder of two files that is no repository (so that the store is the shadow one, which keeps its own index warm), and goes, with its store, when the test is done.
struct Folder {
    base: PathBuf,
    dir: PathBuf,
}

impl Folder {
    fn new(name: &str) -> Option<Folder> {
        static MADE: AtomicU32 = AtomicU32::new(0);
        if crate::disk::git().is_none() {
            println!("SKIPPED: git is not here");
            return None;
        }
        let base = std::env::temp_dir().join(format!("cursio-restored-time-{name}-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("work")).unwrap();
        let base = crate::os_fs::canonical(&base).unwrap();
        Some(Folder { dir: base.join("work"), base })
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(shadow_git_dir_in(&shadows_dir(), &self.dir));
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

#[test]
fn a_file_written_again_with_as_many_bytes_and_its_time_put_back_by_hand_is_a_change_of_the_turn() {
    let Some(folder) = Folder::new("same-size") else { return };
    let (changed, kept) = (folder.dir.join("a.txt"), folder.dir.join("b.txt"));
    std::fs::write(&changed, "AAAA\n").unwrap();
    std::fs::write(&kept, "same\n").unwrap();
    // A time well before the index that the first snapshot makes: git trusts the size and the times of a file that is older than its index, which is what the second snapshot goes by.
    let long_ago = SystemTime::now() - Duration::from_secs(3600);
    for file in [&changed, &kept] {
        crate::os_fs::set_modified(file, long_ago).unwrap();
    }
    // Git on a Mac or a Linux tells the `ctime` of the index from the file's by the second, so a write in the very second of the one above is the same file to it and the test is a lottery
    // (five runs of six were red on a Mac, alone): the second write waits for a later second, as an agent's does between its two turns.
    let made_in = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs();
    // The code gives each git a minute. A PC that looks at each file that git reads or writes needs more for the first add of a folder, and the test is about what the turn has.
    let limits = Limits { timeout: Duration::from_secs(600), ..Limits::default() };
    let start = on_turn_start_with("s", &folder.dir, &limits).unwrap().unwrap();

    while SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs() == made_in {
        std::thread::sleep(Duration::from_millis(25));
    }
    // The agent writes the file again with as many bytes and puts its time back, as a tool that keeps the times of what it copies does.
    std::fs::write(&changed, "BBBB\n").unwrap();
    crate::os_fs::set_modified(&changed, long_ago).unwrap();
    let (before, after) = (std::fs::metadata(&changed).unwrap(), "AAAA\n".len() as u64);
    assert_eq!((before.len(), before.modified().unwrap()), (after, long_ago), "the fixture: as many bytes, and the time as it was");

    let end = on_turn_end_with("s", &folder.dir, &limits).unwrap().unwrap();
    let changes: Vec<String> =
        turn_diff(&folder.dir, &start.commit, &end.commit).unwrap().iter().map(|change| format!("{} {}", change.kind.letter(), change.path)).collect();
    assert_eq!(changes, ["M a.txt"], "the turn wrote a.txt again and nothing else: from {} to {}", start.commit, end.commit);
}

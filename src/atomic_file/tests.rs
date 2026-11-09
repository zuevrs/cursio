//! `atomic_file`: a file is written whole or not at all, the link at a path is the link that it was, and only `write` waits for the disk.
//! Every file is in a folder of the test's own.

use super::kit::{folder, synced_here};
#[cfg(unix)]
use super::kit::links_stay_links;
use super::*;
#[cfg(unix)]
use crate::os_fs::symlink;

#[cfg(unix)]
fn mode_of(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn a_file_is_made_and_then_replaced_whole_and_nothing_is_left_beside_it() {
    let dir = folder("plain");
    let path = dir.join("state.json");
    write(&path, b"first\n", PRIVATE).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"first\n");
    write_quick(&path, b"second, which is longer\n", PRIVATE).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"second, which is longer\n");
    write(&path, b"third\n", Mode::Usual).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"third\n", "a shorter one leaves nothing of the longer");
    assert_eq!(names_in(&dir), ["state.json"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_link_stays_a_link_to_a_file_that_is_there_to_one_that_is_not_and_to_a_folder() {
    let dir = folder("links");
    let path = dir.join("session-marks.json");
    links_stay_links(&path, b"{}", || {
        let _ = write(&path, b"{\"saved\": true}\n", PRIVATE);
    });
    // The same for the writer that does not wait for the disk.
    let quick = dir.join("quick.json");
    links_stay_links(&quick, b"{}", || {
        let _ = write_quick(&quick, b"{\"saved\": true}\n", Mode::Usual);
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_link_to_a_folder_is_told_as_a_folder_where_a_file_should_be_and_the_folder_is_as_it_was() {
    let dir = folder("folder");
    let inside = dir.join("a-folder");
    std::fs::create_dir_all(&inside).unwrap();
    std::fs::write(inside.join("theirs"), "kept").unwrap();
    let link = dir.join("state.json");
    symlink(&inside, &link).unwrap();
    for error in [write(&link, b"x", PRIVATE).unwrap_err(), write_quick(&link, b"x", PRIVATE).unwrap_err(), write(&inside, b"x", PRIVATE).unwrap_err()] {
        assert_eq!(error.kind(), std::io::ErrorKind::IsADirectory, "{error}");
        assert_eq!(crate::io_words::why(&error), "it is a folder, not a file");
    }
    assert_eq!(names_in(&inside), ["theirs"], "nothing was made in the folder");
    assert_eq!(std::fs::read_to_string(inside.join("theirs")).unwrap(), "kept");
    assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_chain_of_links_and_a_link_by_a_relative_path_are_followed_to_the_file_at_the_end() {
    let dir = folder("chain");
    std::fs::create_dir_all(dir.join("repo")).unwrap();
    std::fs::create_dir_all(dir.join("home")).unwrap();
    let real = dir.join("repo").join("real.json");
    std::fs::write(&real, "old").unwrap();
    // home/state.json -> ../repo/middle (a relative link) -> real.json (a relative link that is beside it).
    symlink("real.json", dir.join("repo").join("middle")).unwrap();
    symlink("../repo/middle", dir.join("home").join("state.json")).unwrap();
    write(&dir.join("home").join("state.json"), b"new", PRIVATE).unwrap();
    assert_eq!(std::fs::read(&real).unwrap(), b"new", "the file at the end of the links has the bytes");
    for (link, to) in [("home/state.json", "../repo/middle"), ("repo/middle", "real.json")] {
        assert_eq!(std::fs::read_link(dir.join(link)).unwrap(), Path::new(to), "{link} is a link still, to where it pointed");
    }
    // The same where the file at the end is not there yet: a chain to nowhere is written at its end.
    std::fs::remove_file(&real).unwrap();
    write_quick(&dir.join("home").join("state.json"), b"again", PRIVATE).unwrap();
    assert_eq!(std::fs::read(&real).unwrap(), b"again");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_ring_of_links_is_an_error_and_neither_a_wait_nor_a_panic() {
    let dir = folder("ring");
    symlink(dir.join("b"), dir.join("a")).unwrap();
    symlink(dir.join("a"), dir.join("b")).unwrap();
    symlink(dir.join("itself"), dir.join("itself")).unwrap();
    for name in ["a", "itself"] {
        let error = write(&dir.join(name), b"x", PRIVATE).unwrap_err();
        assert_eq!(error.raw_os_error(), Some(libc::ELOOP), "{name}: {error}");
        assert_eq!(resolved(&dir.join(name)).unwrap_err().raw_os_error(), Some(libc::ELOOP));
    }
    assert!(std::fs::symlink_metadata(dir.join("a")).unwrap().file_type().is_symlink());
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_path_that_is_not_a_link_stands_for_itself_there_or_not() {
    let dir = folder("itself");
    // A file that is not there is the path as it was given (the system follows the folders of it when the file is made).
    assert_eq!(resolved(&dir.join("not-there")).unwrap(), dir.join("not-there"));
    // One that is there is the path by which the system knows it.
    std::fs::write(dir.join("here"), "x").unwrap();
    assert_eq!(resolved(&dir.join("here")).unwrap(), crate::os_fs::canonical(&dir).unwrap().join("here"));
    // A path under a link to a folder is that folder's.
    symlink(&dir, dir.join("loop-to-the-folder")).unwrap();
    assert_eq!(resolved(&dir.join("loop-to-the-folder").join("here")).unwrap(), crate::os_fs::canonical(&dir).unwrap().join("here"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_folder_that_is_missing_is_made_for_the_person_alone() {
    let dir = folder("folders");
    let path = dir.join("one").join("two").join("file.json");
    write(&path, b"x", PRIVATE).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"x");
    assert_eq!(mode_of(&dir.join("one")), 0o700);
    assert_eq!(mode_of(&dir.join("one").join("two")), 0o700);
    // One that is there is left as it is.
    std::fs::set_permissions(dir.join("one"), Permissions::from_mode(0o755)).unwrap();
    write(&dir.join("one").join("other.json"), b"y", PRIVATE).unwrap();
    assert_eq!(mode_of(&dir.join("one")), 0o755);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn private_is_the_person_alone_from_the_first_byte_and_usual_is_what_a_plain_write_gives() {
    let dir = folder("modes");
    std::fs::write(dir.join("plain"), "x").unwrap();
    write(&dir.join("private"), b"x", PRIVATE).unwrap();
    write(&dir.join("usual"), b"x", Mode::Usual).unwrap();
    write_quick(&dir.join("quick-private"), b"x", PRIVATE).unwrap();
    assert_eq!(mode_of(&dir.join("private")), 0o600);
    assert_eq!(mode_of(&dir.join("quick-private")), 0o600);
    assert_eq!(mode_of(&dir.join("usual")), mode_of(&dir.join("plain")), "the mode that `std::fs::write` gives, whatever the mask is");
    // A file that is replaced does not hand its mode on: the writer says who may read what it writes.
    std::fs::set_permissions(dir.join("private"), Permissions::from_mode(0o644)).unwrap();
    write(&dir.join("private"), b"y", PRIVATE).unwrap();
    assert_eq!(mode_of(&dir.join("private")), 0o600);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn only_write_waits_for_the_disk_and_it_waits_once_for_each_write() {
    let dir = folder("sync");
    let at = synced_here();
    write(&dir.join("a"), b"x", PRIVATE).unwrap();
    assert_eq!(synced_here() - at, 1, "one wait for one write");
    write(&dir.join("a"), b"y", Mode::Usual).unwrap();
    write(&dir.join("b"), b"z", PRIVATE).unwrap();
    assert_eq!(synced_here() - at, 3);
    write_quick(&dir.join("a"), b"quick", PRIVATE).unwrap();
    write_quick(&dir.join("c"), b"quick", Mode::Usual).unwrap();
    assert_eq!(synced_here() - at, 3, "a quick write does not wait");
    // A write that fails before the file is made has not waited either.
    assert!(write(&dir, b"x", PRIVATE).is_err());
    assert_eq!(synced_here() - at, 3);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg_attr(windows, ignore = "a writer is refused with access denied when a reader has the file open, and then the reader of the test waits for ever, so the test never ends")]
#[test]
fn a_reader_never_sees_half_of_a_file_that_two_writers_are_writing() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let dir = folder("whole");
    let path = dir.join("shared.json");
    let (a, b) = (vec![b'a'; 300_000], vec![b'b'; 300_000]);
    write_quick(&path, &a, PRIVATE).unwrap();
    let done = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let writers: Vec<_> = [&a, &b]
            .into_iter()
            .map(|bytes| {
                let path = &path;
                scope.spawn(move || {
                    for _ in 0..60 {
                        write_quick(path, bytes, PRIVATE).expect("a write is not refused because another one is under way");
                    }
                })
            })
            .collect();
        // One read at least, whatever the order that the threads were started in under load: the check is of what a read sees, and a
        // reader that began after the writers ended would have seen nothing and failed the count below for a reason that is not the code's.
        let reader = scope.spawn(|| {
            let mut reads = 0;
            loop {
                let seen = std::fs::read(&path).expect("the file is there all the time");
                assert!(seen == a || seen == b, "half of a file, or an empty one, was seen: {} bytes", seen.len());
                reads += 1;
                if done.load(Ordering::Relaxed) {
                    break reads;
                }
            }
        });
        // The reader is told to stop before a writer's failure is passed on: a failure that leaves the reader reading for ever hangs the run.
        let ended: Vec<_> = writers.into_iter().map(|writer| writer.join()).collect();
        done.store(true, Ordering::Relaxed);
        for writer in ended {
            writer.unwrap();
        }
        assert!(reader.join().unwrap() > 0);
    });
    assert_eq!(names_in(&dir), ["shared.json"], "no temporary file is left by the writers");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Writers that begin on a folder that is not there yet make it at the same moment, and each finds it made: Windows tells the one that is a
/// moment late `access denied` while the other is still making the folder, and a save of a window that lost the race was an error.
#[test]
fn files_that_threads_write_into_one_folder_that_is_not_there_yet_are_each_written_and_none_is_refused() {
    let dir = folder("folder-race");
    for round in 0..40 {
        let inside = dir.join(format!("round-{round}")).join("below").join("again");
        std::thread::scope(|scope| {
            for writer in 0..8 {
                let inside = &inside;
                scope.spawn(move || {
                    write_quick(&inside.join(format!("file-{writer}")), b"whole\n", PRIVATE).expect("a write into a folder that others make at this moment");
                });
            }
        });
        assert_eq!(names_in(&inside).len(), 8, "round {round}: every writer made its file");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

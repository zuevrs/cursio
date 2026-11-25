//! `atomic_file` against what a disk, a folder and a name do to a write: a folder that cannot be written in, a file that is read only or
//! has the immutable flag, a folder where a file is wanted and a file where a folder is, names too long or with a NUL, a parent that goes
//! while the bytes are written, a write that is cut in the middle, a rename that the system refuses, what a crash leaves, and a size limit
//! that cuts a write (a child process, so that the limit is the child's and no other test's). The ask of each: no panic, the old file is
//! whole afterwards (bytes compared), no piece of the write is left, and the error says in words what happened. No root, no real full
//! disk, nothing mounted: the real volume is the `#[ignore]` test at the end, for the Mac mini. Every file is in a folder of the test's own.

use super::kit::{folder, synced_here};
#[cfg(unix)]
use super::kit::{self, RENAME_FAILS};
use super::*;
#[cfg(unix)]
use std::os::unix::ffi::OsStrExt as _;

/// The whole path of the test that runs again in a child process of its own (`kit::run_child`).
#[cfg(unix)]
fn path_of(test: &str) -> String {
    format!("atomic_file::disk_failure_tests::{test}")
}

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[cfg(unix)]
fn mode_of(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn why(error: &Error) -> String {
    crate::io_words::why(error)
}

/// The words of the failure of a write to `path` as a line that holds the path tells it: Windows has no kind of its own for a name of more than 255 letters, and the path says it.
fn why_at(path: &Path, error: &Error) -> String {
    crate::io_words::why_at(path, error)
}

/// Root is stopped by none of the modes below, so a test that needs one to stop a write has nothing to show.
#[cfg(unix)]
fn is_root() -> bool {
    // SAFETY: geteuid takes nothing and cannot fail.
    unsafe { libc::geteuid() == 0 }
}

/// The flags of a file on this Mac (`chflags`): `UF_IMMUTABLE` is what `chflags uchg` sets, and what no write and no rename may pass.
#[cfg(target_os = "macos")]
fn set_flags(path: &Path, flags: u32) -> Result<()> {
    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).unwrap();
    // SAFETY: `path` is a NUL-terminated string that lives for the call; `chflags` only reads it.
    if unsafe { libc::chflags(path.as_ptr(), flags) } == 0 { Ok(()) } else { Err(Error::last_os_error()) }
}

/// A folder of the test's own that is let go of before it is taken away: a folder at 0555 keeps its files from being removed, and a
/// file or a folder with the immutable flag cannot be removed until the flag is lifted. The test says what it did to the folder and
/// this undoes all of it, also when the test fails half way.
struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Place {
        Place(folder(name))
    }
}

impl std::ops::Deref for Place {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        // A Windows has no mode or flag to lift, and its folder is taken away as well (it was left in the temporary folder with a name of 255 letters in it, which Explorer cannot take away).
        #[cfg(unix)]
        let_go(&self.0);
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

mod taken_away_tests;

#[cfg(unix)]
fn let_go(at: &Path) {
    #[cfg(target_os = "macos")]
    let _ = set_flags(at, 0);
    if std::fs::symlink_metadata(at).is_ok_and(|meta| meta.is_dir()) {
        let _ = std::fs::set_permissions(at, Permissions::from_mode(0o755));
        for entry in std::fs::read_dir(at).into_iter().flatten().flatten() {
            let_go(&entry.path());
        }
    }
}

const OLD: &[u8] = b"{\"the\": \"old file, whole\"}\n";

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_written_in_refuses_every_write_and_leaves_the_file_and_the_folder_as_they_were() {
    if is_root() {
        println!("SKIPPED: root is not stopped by a folder at 0555");
        return;
    }
    let dir = Place::new("folder-0555");
    let path = dir.join("state.json");
    std::fs::write(&path, OLD).unwrap();
    std::fs::set_permissions(&*dir, Permissions::from_mode(0o555)).unwrap();
    let before = synced_here();
    let new = dir.join("not-yet.json");
    let copy = dir.join("state.json.cursio-backup");
    let refused = [
        ("write over the file", write(&path, b"new\n", PRIVATE)),
        ("write_quick over the file", write_quick(&path, b"new\n", PRIVATE)),
        ("write of a new file", write(&new, b"new\n", PRIVATE)),
        ("write_quick of a new file", write_quick(&new, b"new\n", Mode::Usual)),
        ("keep_copy", keep_copy(&path, &copy, OLD)),
        ("set_aside, a copy", set_aside(&path, Aside::Copy).map(drop)),
        ("set_aside, a move", set_aside(&path, Aside::Move).map(drop)),
        ("set_aside, copies", set_aside(&path, Aside::Each { copies: 3, bytes: 1 << 20 }).map(drop)),
        ("a log to add to", append_private(&dir.join("log.txt")).map(drop)),
        ("a folder to make under it", private_folder(&dir.join("deeper")).map(drop)),
    ];
    for (how, result) in refused {
        let error = result.expect_err(how);
        assert_eq!(error.kind(), ErrorKind::PermissionDenied, "{how}: {error}");
        assert_eq!(why(&error), "permission was denied", "{how}");
    }
    assert_eq!(std::fs::read(&path).unwrap(), OLD, "the file is whole");
    assert_eq!(names_in(&dir), ["state.json"], "nothing was made in the folder, not a piece of a write either");
    assert_eq!(synced_here() - before, 0, "a write that was refused waited for nothing");
}

#[cfg(unix)]
#[test]
fn a_file_that_is_read_only_in_a_folder_that_can_be_written_in_is_replaced_by_the_rename_and_made_as_the_writer_says() {
    // What `atomic_file` does today, written down because it is a question for the person who owns the product (the report's `For him`):
    // a rename takes the place of a file whatever its own mode, so a file that someone made read only to keep Cursio off it is replaced,
    // and the new one has the mode that the writer asks for. `install::rewrite` refuses a read-only file before it makes anything, and
    // `config::State` hands the old mode on (`write_state_file`); `atomic_file::write` does neither.
    let dir = Place::new("file-0444");
    let path = dir.join("state.json");
    std::fs::write(&path, OLD).unwrap();
    std::fs::set_permissions(&path, Permissions::from_mode(0o444)).unwrap();
    write(&path, b"new\n", PRIVATE).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"new\n");
    assert_eq!(mode_of(&path), 0o600, "the read-only mode is not handed on");
    assert_eq!(names_in(&dir), ["state.json"]);
}

#[cfg(target_os = "macos")]
#[test]
fn a_file_and_a_folder_with_the_immutable_flag_refuse_the_write_in_words_and_are_as_they_were() {
    let dir = Place::new("immutable");
    let path = dir.join("state.json");
    std::fs::write(&path, OLD).unwrap();

    // The file: the piece is made, and the rename over a file that may not be changed is refused; the piece is taken away again.
    set_flags(&path, libc::UF_IMMUTABLE).unwrap();
    for (how, result) in [("write", write(&path, b"new\n", PRIVATE)), ("write_quick", write_quick(&path, b"new\n", PRIVATE))] {
        let error = result.expect_err(how);
        assert_eq!(why(&error), "permission was denied", "{how}: {error}");
    }
    assert_eq!(std::fs::read(&path).unwrap(), OLD, "the file is whole");
    assert_eq!(names_in(&dir), ["state.json"], "the piece of the refused write is taken away");

    // The folder: nothing can be made in it, and so no piece, and no file that is not there yet.
    set_flags(&path, 0).unwrap();
    set_flags(&dir, libc::UF_IMMUTABLE).unwrap();
    for (how, result) in [
        ("write over the file", write(&path, b"new\n", PRIVATE)),
        ("write of a new file", write_quick(&dir.join("not-yet.json"), b"new\n", PRIVATE)),
        ("keep_copy", keep_copy(&path, &dir.join("state.json.cursio-backup"), OLD)),
    ] {
        let error = result.expect_err(how);
        assert_eq!(why(&error), "permission was denied", "{how}: {error}");
    }
    assert_eq!(std::fs::read(&path).unwrap(), OLD);
    assert_eq!(names_in(&dir), ["state.json"]);
}

#[test]
fn a_file_where_a_folder_is_wanted_is_told_as_one_and_nothing_is_made_or_changed() {
    let dir = Place::new("not-a-folder");
    let file = dir.join("afile");
    std::fs::write(&file, b"I am a file, and the person's\n").unwrap();
    // The folder of the new file is a file; and one above it is.
    for (how, path) in [("the file is the folder", file.join("state.json")), ("the file is above the folder", file.join("sub").join("state.json"))] {
        for result in [write(&path, b"x", PRIVATE), write_quick(&path, b"x", PRIVATE)] {
            let error = result.expect_err(how);
            assert_eq!(error.kind(), ErrorKind::NotADirectory, "{how}: {error}");
            assert_eq!(why(&error), "part of the path is not a folder", "{how}");
        }
    }
    assert_eq!(std::fs::read(&file).unwrap(), b"I am a file, and the person's\n");
    assert_eq!(names_in(&dir), ["afile"]);
}

#[cfg(unix)]
#[test]
fn a_folder_that_is_a_link_to_nowhere_is_told_as_not_there_and_nothing_is_made_where_it_points() {
    // The state folder kept as a link into a repository of dotfiles that is not mounted now: the folder is not there, and the
    // words are those of a thing that is not there (`it is there already` is what `mkdir` says of a link, the matter the other way round).
    let dir = Place::new("dangling-folder");
    let gone = dir.join("dotfiles").join("cursio");
    let link = dir.join("state");
    crate::os_fs::symlink(&gone, &link).unwrap();
    for (how, path) in [("a file in the folder", link.join("state.json")), ("a file below it", link.join("a").join("state.json"))] {
        for result in [write(&path, b"x", PRIVATE), write_quick(&path, b"x", PRIVATE)] {
            let error = result.expect_err(how);
            assert_eq!(why(&error), "it is not there", "{how}: {error}");
        }
    }
    assert!(!dir.join("dotfiles").exists(), "no folder was made where the link points");
    assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink(), "the link is a link");
}

#[test]
fn a_name_of_255_bytes_is_written_and_one_of_1024_is_told_in_words_and_nothing_is_made() {
    let dir = Place::new("long-names");
    // A Unix says it in the words of the system, and Windows gives it no kind of its own (error 123), so the path says it.
    let too_long = if cfg!(windows) { "the name is too long" } else { "file name too long" };
    // 255 bytes is what the file system takes for a name; the piece of the write has the name and a little more, and must still fit.
    let longest = dir.join("n".repeat(255));
    write(&longest, b"one\n", PRIVATE).unwrap();
    write_quick(&longest, b"two\n", PRIVATE).unwrap();
    assert_eq!(std::fs::read(&longest).unwrap(), b"two\n");
    assert_eq!(names_in(&dir), ["n".repeat(255)], "no piece is left");
    // A name of 256 and one of 1,024 are no names: told, and nothing is made.
    for length in [256, 1024] {
        let path = dir.join("n".repeat(length));
        for result in [write(&path, b"x", PRIVATE), write_quick(&path, b"x", PRIVATE)] {
            let error = result.expect_err("a name that is too long");
            assert_eq!(why_at(&path, &error), too_long, "{length}: {error}");
        }
    }
    assert_eq!(names_in(&dir), ["n".repeat(255)]);
    // APFS counts letters and ext4 counts bytes, so 255 letters of two bytes each is a name on one and none on the other, and a piece
    // of it (the head of the name, `piece_stem`) fits on both. 300 letters is no name on either: told in the same words.
    let wide = dir.join("é".repeat(255));
    match write(&wide, b"x", PRIVATE) {
        Ok(()) => assert_eq!(std::fs::read(&wide).unwrap(), b"x"),
        Err(error) => assert_eq!(why_at(&wide, &error), too_long),
    }
    let wider = dir.join("é".repeat(300));
    assert_eq!(why_at(&wider, &write(&wider, b"x", PRIVATE).unwrap_err()), too_long);
    assert!(names_in(&dir).iter().all(|name| !name.ends_with(".part")), "no piece is left: {:?}", names_in(&dir));
}

#[cfg(unix)]
#[test]
fn a_name_with_a_nul_byte_is_refused_and_is_neither_a_panic_nor_a_file() {
    let dir = Place::new("nul");
    let bad = dir.join(std::ffi::OsStr::from_bytes(b"a\0b.json"));
    let under = dir.join(std::ffi::OsStr::from_bytes(b"a\0b")).join("state.json");
    for path in [&bad, &under] {
        for result in [write(path, b"x", PRIVATE), write_quick(path, b"x", PRIVATE), keep_copy(path, &dir.join("copy"), b"x")] {
            let error = result.expect_err("a name with a NUL");
            assert_eq!(error.kind(), ErrorKind::InvalidInput, "{error}");
            assert_eq!(why(&error), "file name contained an unexpected NUL byte");
        }
        assert!(set_aside(path, Aside::Copy).is_err());
    }
    assert_eq!(names_in(&dir), Vec::<String>::new(), "nothing was made");
}

#[test]
fn a_parent_folder_that_goes_while_the_bytes_are_written_is_an_error_and_no_piece_or_folder_is_left() {
    let dir = Place::new("parent-gone");
    let path = dir.join("a").join("b").join("state.json");
    write(&path, OLD, PRIVATE).unwrap();
    let gone = dir.join("a");
    let before = synced_here();
    let result = put(&path, PRIVATE, true, |file| {
        std::fs::remove_dir_all(&gone).unwrap();
        file.write_all(b"new\n")
    });
    let error = result.expect_err("the folder of the file went");
    assert_eq!(error.kind(), ErrorKind::NotFound, "{error}");
    assert_eq!(why(&error), "it is not there");
    assert_eq!(names_in(&dir), Vec::<String>::new(), "the folders that went are not made again, and nothing else was");
    // The one that comes next makes them again, for the person alone, as it does for a folder that was never there.
    write(&path, b"again\n", PRIVATE).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"again\n");
    assert_eq!(synced_here() - before, 2, "the cut write waited once, for the bytes it had, and the next one once");
}

#[cfg(unix)]
#[test]
fn a_failure_in_the_middle_of_the_bytes_leaves_the_old_file_whole_takes_the_piece_away_and_is_told_in_words() {
    let dir = Place::new("cut-in-the-middle");
    let path = dir.join("state.json");
    write(&path, OLD, PRIVATE).unwrap();
    for to_disk in [true, false] {
        let before = synced_here();
        let error = put(&path, PRIVATE, to_disk, |file| {
            file.write_all(&[b'n'; 8192])?;
            Err(Error::from_raw_os_error(libc::ENOSPC))
        })
        .expect_err("the disk filled up");
        assert_eq!(error.kind(), ErrorKind::StorageFull, "{error}");
        assert_eq!(why(&error), "the disk is full");
        assert_eq!(std::fs::read(&path).unwrap(), OLD, "the old file is whole (to_disk {to_disk})");
        assert_eq!(names_in(&dir), ["state.json"], "no piece of the write is left (to_disk {to_disk})");
        assert_eq!(synced_here() - before, 0, "a write that failed waited for nothing (to_disk {to_disk})");
    }
    // The next write, with room, takes the place and nothing of the cut ones is in it.
    write(&path, b"room again\n", PRIVATE).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"room again\n");
    assert_eq!(names_in(&dir), ["state.json"]);
}

#[cfg(unix)]
#[test]
fn a_rename_that_the_system_refuses_across_two_volumes_leaves_the_old_file_whole_and_is_told_once_in_words() {
    let dir = Place::new("exdev");
    let path = dir.join("state.json");
    write(&path, OLD, PRIVATE).unwrap();
    for quick in [false, true] {
        RENAME_FAILS.with(|fails| fails.set(Some(libc::EXDEV)));
        let error = if quick { write_quick(&path, b"new\n", PRIVATE) } else { write(&path, b"new\n", PRIVATE) }.expect_err("the rename was refused");
        assert_eq!(error.raw_os_error(), Some(libc::EXDEV), "{error}");
        // The system's own words, as this system words them ("cross-device link" here, "invalid cross-device link" on Linux).
        assert!(why(&error).ends_with("cross-device link"), "{error}");
        assert_eq!(std::fs::read(&path).unwrap(), OLD, "the old file is whole (quick {quick})");
        assert_eq!(names_in(&dir), ["state.json"], "the piece is taken away (quick {quick})");
    }
    // A refusal is once: the next write is not refused.
    write(&path, b"new\n", PRIVATE).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"new\n");
}

#[cfg(unix)]
#[test]
fn a_piece_that_a_crash_left_is_never_the_file_and_never_bigger_than_the_write_and_the_next_start_takes_it_away() {
    if let Some(dir) = kit::child_folder() {
        // The child: a write that ends in the middle as `kill -9` or a power cut ends one, with half of the bytes on the disk.
        let _ = put(&dir.join("state.json"), PRIVATE, true, |file| {
            file.write_all(&[b'n'; 4096])?;
            file.sync_all()?;
            // SAFETY: the process ends here, at once, with no handler and nothing to clean up: that is the crash.
            unsafe { libc::raise(libc::SIGKILL) };
            Ok(())
        });
        return;
    }
    let dir = Place::new("crash-piece");
    let path = dir.join("state.json");
    // Made without the writer: the first write of this process into the folder is the one after the crash.
    std::fs::write(&path, OLD).unwrap();
    let ended = kit::run_child(&path_of("a_piece_that_a_crash_left_is_never_the_file_and_never_bigger_than_the_write_and_the_next_start_takes_it_away"), &dir);
    assert_eq!(ended.signal, Some(libc::SIGKILL), "the child was to be killed: {}{}", ended.stdout, ended.stderr);

    let left = names_in(&dir);
    assert_eq!(left.len(), 2, "the file and one piece: {left:?}");
    let piece = dir.join(left.iter().find(|name| name.as_str() != "state.json").unwrap());
    assert!(is_piece_of(&piece.file_name().unwrap().to_string_lossy(), "state.json"), "{piece:?}");
    // Never the file: whoever reads the path reads the old file, whole. Never bigger than the write that made it.
    assert_eq!(std::fs::read(&path).unwrap(), OLD);
    assert_eq!(std::fs::metadata(&piece).unwrap().len(), 4096);

    // Pieces of processes that run are not a crash's: this one's own (a thread of it is writing), and one of the first process of the
    // machine, which is there and is not this account's.
    let own = dir.join(format!("state.json{}", piece_suffix(std::process::id(), 9_999)));
    let first = dir.join(format!("state.json{}", piece_suffix(1, 1)));
    std::fs::write(&own, b"half").unwrap();
    std::fs::write(&first, b"half").unwrap();
    // And what is not a piece is never touched, whatever the number: these are the names that `is_piece_of` refuses.
    let notes = dir.join("state.json.3999999-7.keep");
    let other_ending = dir.join("state.json.3999999-7.txt");
    std::fs::write(&notes, b"mine").unwrap();
    std::fs::write(&other_ending, b"mine").unwrap();
    // A piece of ANOTHER file's name is that file's to take away, and a name of a person's that has the shape of one (a report with a
    // number and a count in its name, in a folder that is theirs: a hunk that is taken back is written into their project) is theirs.
    let other_piece = dir.join(format!("other.json{}", piece_suffix(3_999_999, 1)));
    let look_alike = dir.join("report.2019-12.part");
    std::fs::write(&other_piece, b"half").unwrap();
    std::fs::write(&look_alike, b"theirs").unwrap();

    // The next start writes the file, and takes away what the crash left of it and only that.
    write(&path, b"new\n", PRIVATE).unwrap();
    assert!(!piece.exists(), "the piece of the crashed write is taken away by the first write of the file");
    for stays in [&own, &first, &notes, &other_ending, &other_piece, &look_alike] {
        assert!(stays.exists(), "{stays:?} is not the piece of a process that is gone, or is not this file's");
    }
    assert_eq!(std::fs::read(&path).unwrap(), b"new\n");
    // The other file's own first write takes its piece away, and still not the person's report.
    write(&dir.join("other.json"), b"other\n", PRIVATE).unwrap();
    assert!(!other_piece.exists(), "each file takes away its own pieces");
    assert!(look_alike.exists(), "a file of the person's is not taken for a piece");
}

#[test]
fn a_quick_write_does_not_hold_the_thread_that_asks_for_it_longer_than_fifty_milliseconds() {
    let dir = Place::new("quick-time");
    let path = dir.join("session-marks.json");
    let bytes = vec![b'q'; 256 * 1024];
    // The best of several: a loaded machine slows one write, and what is asked is what the write itself costs.
    let best = (0..9)
        .map(|_| {
            let started = std::time::Instant::now();
            write_quick(&path, &bytes, PRIVATE).unwrap();
            started.elapsed()
        })
        .min()
        .unwrap();
    assert!(best < std::time::Duration::from_millis(50), "a quick write of 256 KiB took {best:?}");
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
}

#[cfg(unix)]
#[test]
fn the_failures_that_a_disk_gives_a_write_have_plain_words() {
    // `io_words` has words of its own for the first ones (`exact`); for the others the system's words are what a person gets, without
    // the number and the capital, and they are the same on this Mac and on Linux but for the spelling of a few (`disc` for `disk`).
    for (code, words, exact) in [
        (libc::ENOSPC, "the disk is full", true),
        (libc::EROFS, "the disk is read-only", true),
        (libc::EACCES, "permission was denied", true),
        (libc::EPERM, "permission was denied", true),
        (libc::ENOTDIR, "part of the path is not a folder", true),
        (libc::EISDIR, "it is a folder, not a file", true),
        (libc::EDQUOT, "quota exceeded", false),
        (libc::EFBIG, "file too large", false),
        (libc::ENAMETOOLONG, "file name too long", false),
        (libc::EXDEV, "cross-device link", false),
        (libc::EIO, "input/output error", false),
        (libc::EMFILE, "too many open files", false),
    ] {
        let said = why(&Error::from_raw_os_error(code));
        assert!(if exact { said == words } else { said.contains(words) }, "errno {code}: {said}");
        assert!(!said.contains("os error") && !said.ends_with('.') && said.chars().next().is_some_and(char::is_lowercase), "{said}");
    }
}

#[test]
fn a_name_that_is_too_long_for_its_piece_keeps_the_head_of_the_name_at_a_whole_letter_and_is_still_the_pieces_of_that_file() {
    // The piece of a write is the file's name and `.PID-N.part`: for a name of 250 bytes that is past what a disk takes, so the piece
    // carries a head of the name. The cut is at a whole letter (a name cut in a letter is no name for APFS), and `is_piece_of` and the
    // cleaning after a crash (`clean_after_crashes`) know the piece again by the head.
    let long_names = ["n".repeat(255), "n".repeat(250), "é".repeat(120), "日".repeat(84), format!("{}é", "n".repeat(235)), "a-b.".repeat(60)];
    for name in long_names {
        let staging = staging_beside(Path::new("/some/folder").join(&name).as_path());
        let piece = staging.file_name().unwrap().to_str().expect("a name of letters is still letters");
        assert!(piece.len() <= NAME_MAX, "{} bytes for {name:?}", piece.len());
        assert!(is_piece_of(piece, &name), "{piece:?} is not known as the piece of {name:?}");
        assert!(!is_piece_of(piece, "other"), "{piece:?}");
        assert_eq!(staging.parent(), Some(Path::new("/some/folder")));
    }
    // A name that fits is not cut.
    let staging = staging_beside(Path::new("/some/folder/state.json"));
    assert!(staging.file_name().unwrap().to_str().unwrap().starts_with("state.json."), "{staging:?}");
}

// ---- a size limit cuts the write: a child process ---------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn a_size_limit_cuts_a_write_and_leaves_the_old_file_whole_with_no_piece_and_a_small_one_after_it_is_written() {
    if let Some(dir) = kit::child_folder() {
        let path = dir.join("state.json");
        let big_old = vec![b'o'; 40 * 1024];
        // Made before the limit, so that a file bigger than the limit is there to be read and copied.
        write(&path, &big_old, PRIVATE).unwrap();
        let unread = dir.join("unread.json");
        std::fs::write(&unread, vec![b'u'; 40 * 1024]).unwrap();
        kit::limit_files_to(16 * 1024);

        let new = vec![b'n'; 64 * 1024];
        for (how, result) in [("write", write(&path, &new, PRIVATE)), ("write_quick", write_quick(&path, &new, PRIVATE))] {
            let error = result.expect_err(how);
            assert_eq!(error.raw_os_error(), Some(libc::EFBIG), "{how}: {error}");
            assert_eq!(why(&error), "file too large", "{how}");
            assert!(std::fs::read(&path).unwrap() == big_old, "{how}: the old file is whole");
            assert_eq!(names_in(&dir), ["state.json", "unread.json"], "{how}: no piece is left");
        }
        // The copies that a writer keeps before it replaces a file are whole or not made.
        let copy = dir.join("state.json.cursio-backup");
        assert!(keep_copy(&path, &copy, &big_old).is_err());
        assert!(!copy.exists(), "a copy that was cut is not left");
        let kept = set_aside(&unread, Aside::Copy);
        assert!(kept.is_err() && !dir.join("unread.json.bad").exists(), "{kept:?}: a copy that was cut is not left");
        let kept = set_aside(&unread, Aside::Each { copies: 2, bytes: 64 * 1024 });
        assert!(kept.is_err() && !dir.join("unread.json.bad").exists(), "{kept:?}: a piece of a copy that was cut is taken away");
        assert_eq!(names_in(&dir), ["state.json", "unread.json"]);
        // A write that fits is not stopped by the ones that were: the failure is not remembered.
        write(&path, b"small\n", PRIVATE).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"small\n");
        write_quick(&path, b"small again\n", PRIVATE).unwrap();
        assert_eq!(names_in(&dir), ["state.json", "unread.json"]);
        return;
    }
    let dir = Place::new("fsize");
    kit::run_child_to_pass(&path_of("a_size_limit_cuts_a_write_and_leaves_the_old_file_whole_with_no_piece_and_a_small_one_after_it_is_written"), &dir);
}

// ---- a device that refuses every byte (Linux) -------------------------------------------------------------------------

/// `/dev/full` opens for writing and says that the disk is full at the first byte, which is what a log kept as a link to it is to an
/// appender (`append_private`: the typeahead log, the screen log, the browser's and the MCP log): the open works and every line fails,
/// and a caller that drops the failure (all four do) goes on at once. There is no `/dev/full` on macOS, and a size limit does not stop
/// an append there (the check is made at the offset that the descriptor has, which is not the end of the file yet), so on this Mac this
/// is not run: it is for the Linux job. Only the append is tried: a write that replaces a file would put a file in place of the device
/// where the account may do that.
#[cfg(target_os = "linux")]
#[test]
fn a_log_that_is_a_link_to_a_device_that_refuses_every_byte_fails_in_words_and_does_not_block() {
    use std::io::Write as _;
    let dir = Place::new("dev-full");
    let log = dir.join("typeahead.log");
    std::os::unix::fs::symlink("/dev/full", &log).unwrap();
    let started = std::time::Instant::now();
    let mut file = append_private(&log).expect("a link is followed and the device opens");
    let error = writeln!(file, "a line").expect_err("the device is full");
    assert_eq!(why(&error), "the disk is full", "{error}");
    for _ in 0..1_000 {
        assert!(writeln!(file, "again").is_err());
    }
    assert!(started.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(5)), "a thousand refusals took {:?}", started.elapsed());
}

// ---- a real volume: for the Mac mini ----------------------------------------------------------------------------------

/// A disk image of 8 MB that is mounted for the test and let go of when it ends, whatever happens in between.
#[cfg(unix)]
struct Volume {
    image: PathBuf,
    at: PathBuf,
}

#[cfg(unix)]
impl Volume {
    fn attach(image: &Path, name: &str, read_only: bool) -> Volume {
        let mut command = std::process::Command::new("hdiutil");
        command.arg("attach").arg(image).args(["-nobrowse", "-mountpoint"]).arg(format!("/Volumes/{name}"));
        if read_only {
            command.arg("-readonly");
        }
        let done = command.output().expect("hdiutil starts");
        assert!(done.status.success(), "attach: {}", String::from_utf8_lossy(&done.stderr));
        Volume { image: image.to_path_buf(), at: PathBuf::from(format!("/Volumes/{name}")) }
    }
}

#[cfg(unix)]
impl Drop for Volume {
    fn drop(&mut self) {
        let _ = std::process::Command::new("hdiutil").arg("detach").arg(&self.at).arg("-force").output();
        let _ = std::fs::remove_file(&self.image);
    }
}

/// A link of a state folder into another volume, a volume that is full, and one that is read only: the three that no folder of this
/// Mac's own disk can make. NOT RUN WITH THE OTHERS (it mounts disk images, so it is `#[ignore]`d and run by hand, on a Mac mini):
///
/// `cargo test --locked --release --features offscreen atomic_file::disk_failure_tests::a_real_volume -- --ignored --test-threads=1`
///
/// The image is made with `hdiutil create -size 8m -fs APFS` and detached by the guard (`Volume::drop`, with `-force`) when the test ends,
/// also when it fails.
#[cfg(unix)]
#[test]
#[ignore = "mounts a disk image: only on the Mac mini, never on the Mac with the EndpointSecurity panics (see the doc comment)"]
fn a_real_volume_that_is_full_or_read_only_or_the_other_side_of_a_link_leaves_the_old_file_whole() {
    let work = Place::new("real-volume");
    let image = work.join("volume.dmg");
    let made = std::process::Command::new("hdiutil")
        .args(["create", "-size", "8m", "-fs", "APFS", "-volname", "cursio-dfull"])
        .arg(&image)
        .output()
        .expect("hdiutil starts");
    assert!(made.status.success(), "create: {}", String::from_utf8_lossy(&made.stderr));
    let image = work.join("volume.dmg");
    let image = if image.exists() { image } else { work.join("volume.dmg.dmg") };

    // A link of the state folder to a file on the volume: the piece is made beside the file that the link points at, where the rename
    // is of one volume, and the link stays a link.
    let volume = Volume::attach(&image, "cursio-dfull", false);
    let state = work.join("state");
    std::fs::create_dir_all(&state).unwrap();
    let real = volume.at.join("state.json");
    std::fs::write(&real, OLD).unwrap();
    let link = state.join("state.json");
    crate::os_fs::symlink(&real, &link).unwrap();
    write(&link, b"new, over the link\n", PRIVATE).unwrap();
    assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink(), "the link is still a link");
    assert_eq!(std::fs::read(&real).unwrap(), b"new, over the link\n");
    assert_eq!(names_in(&volume.at).iter().filter(|name| name.ends_with(".part")).count(), 0, "no piece is left on the other volume");

    // The volume fills up: a write that needs more than there is fails, in words, and the old file is whole.
    write(&real, OLD, PRIVATE).unwrap();
    let filler = volume.at.join("filler");
    let mut room = 0;
    {
        use std::io::Write as _;
        let mut file = std::fs::File::create(&filler).unwrap();
        let block = vec![0u8; 64 * 1024];
        while file.write_all(&block).is_ok() {
            room += block.len();
            if room > 16 << 20 {
                break;
            }
        }
    }
    let error = write(&link, &vec![b'n'; 1 << 20], PRIVATE).expect_err("the volume is full");
    assert_eq!(why(&error), "the disk is full", "{error}");
    assert_eq!(std::fs::read(&real).unwrap(), OLD, "the old file is whole on a full volume");
    assert_eq!(names_in(&volume.at).iter().filter(|name| name.ends_with(".part")).count(), 0, "no piece is left on a full volume");
    drop(volume);

    // The same volume read only: the writes are refused in words, the file is as it was.
    let volume = Volume::attach(&image, "cursio-dfull", true);
    let real = volume.at.join("state.json");
    let error = write(&real, b"new\n", PRIVATE).expect_err("the volume is read only");
    assert_eq!(why(&error), "the disk is read-only", "{error}");
    assert_eq!(std::fs::read(&real).unwrap(), OLD);
    let error = write_quick(&link, b"new\n", PRIVATE).expect_err("the volume is read only");
    assert_eq!(why(&error), "the disk is read-only", "{error}");
}

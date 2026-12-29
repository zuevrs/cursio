//! `atomic_file` against what only a Windows does to a write: a file that carries the read-only mark (a Unix replaces a file whose mode is
//! 0444, a Windows refuses the rename and says `access denied`, which is also what a program that holds the file says), a file that a
//! program holds, a file that a program has open the way most programs do, the numbers that a Windows gives a full disk (112 and 39), a
//! read-only disk (19), a refusal (5) and a file in use (32 and 33), a path of more than 260 characters, and the piece that a crash
//! leaves. The ask of each is the one of `disk_failure_tests`: no panic, the old file whole afterwards (bytes compared), no piece of the
//! write left, the error in words, and the write that comes next not refused for what the one before it left. A write that is asked on
//! the window's own thread (`write_quick`) is also asked not to keep it waiting. Every file is in a folder of the test's own.

use super::kit::{RENAME_FAILS, folder};
use super::windows_hold_tests::{hold, names_in};
use super::*;
use std::time::{Duration, Instant};

const OLD: &[u8] = b"{\"the\": \"old file, whole\"}\n";

fn why(error: &Error) -> String {
    crate::io_words::why(error)
}

/// The read-only mark of a Windows file, on or off.
fn mark_read_only(path: &Path, on: bool) {
    let mut permissions = std::fs::metadata(path).unwrap().permissions();
    permissions.set_readonly(on);
    std::fs::set_permissions(path, permissions).unwrap();
}

/// What a write that is told to wait for the disk and one that is not make of the same bytes, one after the other.
fn both(path: &Path, bytes: &[u8]) -> [(&'static str, Result<()>); 2] {
    [("write", write(path, bytes, Mode::Usual)), ("write_quick", write_quick(path, bytes, Mode::Usual))]
}

/// The time that a refusal that is made at once may take: short of the second that a write waits for a program that holds the file (a
/// try that is slowed on a machine at work is not the one that is asked: `quickest`).
fn at_once() -> Duration {
    crate::testkit::slack_below(Duration::from_millis(600), Duration::from_secs(1))
}

/// The least time that `each` takes in `times` tries: a loaded machine slows one try, and what is asked is what the call itself costs.
fn quickest(times: usize, mut each: impl FnMut()) -> Duration {
    (0..times)
        .map(|_| {
            let began = Instant::now();
            each();
            began.elapsed()
        })
        .min()
        .unwrap()
}

#[test]
fn a_file_with_the_read_only_mark_is_refused_at_once_by_both_writes_and_is_replaced_when_the_mark_is_taken_off() {
    let dir = folder("win-read-only-mark");
    let path = dir.join("state.json");
    std::fs::write(&path, OLD).unwrap();
    mark_read_only(&path, true);
    // The rename itself, with nothing of the disk's wait in the time: no wait mends the mark, so it is told at once and not after the second
    // that a program that holds the file is given.
    let piece = dir.join("state.json.1-1.part");
    std::fs::write(&piece, b"new\n").unwrap();
    let mut refused = None;
    let least = quickest(5, || refused = crate::os_fs::rename_over(&piece, &path).err());
    assert!(least < at_once(), "the rename waited {least:?} at the least for a mark that nothing mends");
    assert_eq!(why(&refused.expect("a file that is marked read-only is not replaced")), "it is marked read-only");
    std::fs::remove_file(&piece).unwrap();
    // The window's own write (it does not wait for the disk, so its time is what the refusal costs).
    let least = quickest(5, || {
        let _ = write_quick(&path, b"new\n", Mode::Usual);
    });
    assert!(least < at_once(), "the window's thread waited {least:?} at the least for a mark that nothing mends");
    for quick in [false, true] {
        let refused = if quick { write_quick(&path, b"new\n", Mode::Usual) } else { write(&path, b"new\n", Mode::Usual) }.expect_err("a file that is marked read-only is not replaced");
        assert_eq!(refused.kind(), ErrorKind::PermissionDenied, "{refused}");
        assert_eq!(why(&refused), "it is marked read-only", "quick {quick}");
        assert_eq!(std::fs::read(&path).unwrap(), OLD, "the file is as it was (quick {quick})");
        assert_eq!(names_in(&dir), ["state.json"], "no piece of the write is left (quick {quick})");
    }
    // The person takes the mark off, and the same write that was refused goes through: a refusal is not kept.
    mark_read_only(&path, false);
    for (how, done) in both(&path, b"new\n") {
        done.unwrap_or_else(|error| panic!("{how} after the mark was taken off: {error}"));
    }
    assert_eq!(std::fs::read(&path).unwrap(), b"new\n");
    assert_eq!(names_in(&dir), ["state.json"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_quick_write_over_a_file_that_a_program_holds_gives_up_in_a_moment_in_words_and_the_next_one_goes_through() {
    let dir = folder("win-quick-held");
    let path = dir.join("session-marks.json");
    std::fs::write(&path, OLD).unwrap();
    let held = hold(&path);
    // The rename itself, with nothing of the disk's work in the time (a disk that is at work takes half a second to make a file, which no
    // mend of the rename changes): the window's thread is not kept for the second that a write that waits for the disk gives a program.
    let piece = dir.join("session-marks.json.1-1.part");
    std::fs::write(&piece, b"new\n").unwrap();
    let mut refused = None;
    let least = quickest(5, || refused = crate::os_fs::rename_over_quick(&piece, &path).err());
    assert!(least < at_once(), "the window's own thread asked for the rename and waited {least:?} at the least");
    let words = why(refused.as_ref().expect("a file that is held cannot be replaced"));
    assert!(words.contains("another program holds it"), "{words}");
    assert!(!words.contains("a second"), "it did not wait a second, and does not say so: {words}");
    std::fs::remove_file(&piece).unwrap();
    // The write that the window's thread asks for says the same, and leaves nothing of itself beside the file.
    let said = write_quick(&path, b"new\n", Mode::Usual).expect_err("a file that is held cannot be replaced");
    assert!(why(&said).contains("another program holds it"), "{said}");
    assert_eq!(std::fs::read(&path).unwrap(), OLD, "the file is as it was");
    assert_eq!(names_in(&dir), ["session-marks.json"], "no piece of the write is left");
    drop(held);
    write_quick(&path, b"new\n", Mode::Usual).expect("the next write, when the program has let go, goes through");
    assert_eq!(std::fs::read(&path).unwrap(), b"new\n");
    assert_eq!(names_in(&dir), ["session-marks.json"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_a_program_has_open_the_way_most_programs_do_is_replaced_at_once_and_that_program_goes_on_reading_the_old_one() {
    let dir = folder("win-open-reader");
    let path = dir.join("state.json");
    std::fs::write(&path, OLD).unwrap();
    // `File::open` shares reading, writing and deletion, as an editor, a viewer and `type` do: the rename goes through.
    let mut reader = File::open(&path).unwrap();
    for (how, done) in both(&path, b"new\n") {
        done.unwrap_or_else(|error| panic!("{how} over a file that is open for reading: {error}"));
    }
    assert_eq!(std::fs::read(&path).unwrap(), b"new\n");
    let mut seen = Vec::new();
    reader.read_to_end(&mut seen).unwrap();
    assert_eq!(seen, OLD, "the program that had the file open reads the file it opened, whole");
    drop(reader);
    assert_eq!(names_in(&dir), ["state.json"], "no piece of the write is left");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_with_a_lock_on_its_bytes_is_replaced_and_the_one_that_holds_the_lock_keeps_the_old_file() {
    let dir = folder("win-byte-lock");
    let path = dir.join("state.json");
    std::fs::write(&path, OLD).unwrap();
    // The lock of `LockFileEx` over the whole file, which a database or a backup program takes: it stops reads and writes of the bytes, and
    // not the rename that takes the name.
    let locked = OpenOptions::new().read(true).write(true).open(&path).unwrap();
    locked.lock().unwrap();
    for (how, done) in both(&path, b"new\n") {
        done.unwrap_or_else(|error| panic!("{how} over a file with a lock on its bytes: {error}"));
    }
    assert_eq!(std::fs::read(&path).unwrap(), b"new\n");
    drop(locked);
    assert_eq!(names_in(&dir), ["state.json"], "no piece of the write is left");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_copy_of_a_file_that_is_marked_read_only_is_not_marked_and_the_next_copy_replaces_it() {
    let dir = folder("win-copy-of-read-only");
    let file = dir.join("theme.toml");
    let copy = dir.join("theme.toml.old");
    std::fs::write(&file, OLD).unwrap();
    mark_read_only(&file, true);
    keep_copy(&file, &copy, OLD).expect("the copy of a file that is marked read-only is made");
    assert_eq!(std::fs::read(&copy).unwrap(), OLD);
    // The copy is Cursio's own file, to be replaced by the next one: a mark on it would refuse every copy that comes after the first.
    assert!(!std::fs::metadata(&copy).unwrap().permissions().readonly(), "the copy has the person's mark, and no later copy can replace it");
    mark_read_only(&file, false);
    keep_copy(&file, &copy, b"the file, changed\n").expect("the next copy replaces the one that is there");
    assert_eq!(std::fs::read(&copy).unwrap(), b"the file, changed\n");
    assert_eq!(names_in(&dir), ["theme.toml", "theme.toml.old"], "no piece of a copy is left");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_numbers_that_a_windows_gives_a_failing_disk_leave_the_old_file_whole_with_no_piece_and_are_told_in_words() {
    let dir = folder("win-error-numbers");
    let path = dir.join("state.json");
    write(&path, OLD, Mode::Usual).unwrap();
    // `exact` is the words that `io_words` has for the kind; the others are the words of the system's language, with no number in them.
    for (code, words, exact) in [
        (112, "the disk is full", true),
        (39, "the disk is full", true),
        (19, "the disk is read-only", true),
        (5, "permission was denied", true),
        (32, "", false),
        (33, "", false),
        (1224, "", false),
    ] {
        // The bytes fail in the middle (the disk filled up after the first of them), for the write that waits and the one that does not.
        for to_disk in [true, false] {
            let error = put(&path, Mode::Usual, to_disk, |file| {
                file.write_all(&[b'n'; 8192])?;
                Err(Error::from_raw_os_error(code))
            })
            .expect_err("the disk refused the bytes");
            let said = why(&error);
            assert!(if exact { said == words } else { !said.is_empty() && !said.contains("os error") && !said.ends_with('.') }, "error {code}: {said}");
            assert_eq!(std::fs::read(&path).unwrap(), OLD, "the old file is whole (error {code}, to_disk {to_disk})");
            assert_eq!(names_in(&dir), ["state.json"], "no piece of the write is left (error {code}, to_disk {to_disk})");
        }
        // The rename of the last step is refused, for each of the two.
        for quick in [false, true] {
            RENAME_FAILS.with(|fails| fails.set(Some(code)));
            let error = if quick { write_quick(&path, b"new\n", Mode::Usual) } else { write(&path, b"new\n", Mode::Usual) }.expect_err("the rename was refused");
            let said = why(&error);
            assert!(if exact { said == words } else { !said.is_empty() && !said.contains("os error") && !said.ends_with('.') }, "error {code}: {said}");
            assert_eq!(std::fs::read(&path).unwrap(), OLD, "the old file is whole (error {code}, quick {quick})");
            assert_eq!(names_in(&dir), ["state.json"], "the piece is taken away (error {code}, quick {quick})");
        }
    }
    // A refusal is once: the write that comes next, with room and no refusal, takes the place.
    for (how, done) in both(&path, b"room again\n") {
        done.unwrap_or_else(|error| panic!("{how} after the refusals: {error}"));
    }
    assert_eq!(std::fs::read(&path).unwrap(), b"room again\n");
    assert_eq!(names_in(&dir), ["state.json"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_path_of_more_than_two_hundred_and_sixty_characters_is_written_copied_and_kept_aside_as_a_short_one_is() {
    let dir = folder("win-long-path");
    let mut deep = dir.clone();
    for part in 0..12 {
        deep.push(format!("a-folder-with-a-long-name-{part:02}"));
    }
    assert!(deep.as_os_str().len() > 300, "the folder is past the 260 characters of the old limit: {}", deep.as_os_str().len());
    let file = deep.join("state.json");
    // The folders are made by the write (for the person alone) and the file is written in them, twice: the second replaces the first.
    write(&file, OLD, Mode::Usual).expect("a write into a path of more than 260 characters");
    write_quick(&file, b"quick\n", Mode::Usual).expect("a quick write over it");
    assert_eq!(std::fs::read(&file).unwrap(), b"quick\n");
    // The same file by the other spelling of its path (`\\?\C:\...`), which is what `canonicalize` says and what a program that is given a
    // long path says: it is the same file, and not a second one beside it.
    let verbatim = std::fs::canonicalize(&deep).unwrap().join("state.json");
    write(&verbatim, b"verbatim\n", Mode::Usual).expect("a write by the verbatim spelling of the path");
    assert_eq!(std::fs::read(&file).unwrap(), b"verbatim\n", "it is the same file");
    let copy = deep.join("state.json.cursio-backup");
    keep_copy(&file, &copy, b"verbatim\n").expect("a copy beside it");
    assert_eq!(std::fs::read(&copy).unwrap(), b"verbatim\n");
    append_private(&deep.join("log.txt")).expect("a log made in it").write_all(b"one line\n").expect("a line added to it");
    // A file that cannot be read is kept beside itself as it is anywhere (a file that reads is kept the same way, which is the step under test).
    let aside = set_aside(&file, Aside::Copy).expect("a file kept beside itself in a path of more than 260 characters");
    assert_eq!(aside, deep.join("state.json.bad"));
    assert_eq!(std::fs::read(&aside).unwrap(), b"verbatim\n");
    assert_eq!(names_in(&deep), ["log.txt", "state.json", "state.json.bad", "state.json.cursio-backup"], "no piece is left in the folder");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_piece_that_a_crash_left_is_taken_away_by_the_next_write_and_one_of_a_process_that_is_there_is_not() {
    let dir = folder("win-crash-piece");
    let path = dir.join("state.json");
    std::fs::write(&path, OLD).unwrap();
    // A piece with the number of a process that no Windows has now (the numbers of its processes are small multiples of four, and this is not
    // one), this process's own (a thread of it is writing), and the one of the system's own process, which is there and is not this account's.
    let crashed = dir.join(format!("state.json{}", piece_suffix(3_999_999, 7)));
    let own = dir.join(format!("state.json{}", piece_suffix(std::process::id(), 9_999)));
    let system = dir.join(format!("state.json{}", piece_suffix(4, 1)));
    // What is not a piece is never touched: the ending is not one, and a name of the person's has the shape of one.
    let notes = dir.join("state.json.3999999-7.keep");
    let look_alike = dir.join("report.2019-12.part");
    for half in [&crashed, &own, &system, &notes, &look_alike] {
        std::fs::write(half, b"half").unwrap();
    }
    write(&path, b"new\n", Mode::Usual).unwrap();
    assert!(!crashed.exists(), "the piece of the crashed write is taken away by the first write of the file");
    for stays in [&own, &system, &notes, &look_alike] {
        assert!(stays.exists(), "{stays:?} is not the piece of a process that is gone, or is not this file's");
    }
    assert_eq!(std::fs::read(&path).unwrap(), b"new\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_name_that_is_not_unicode_is_written_replaced_and_copied_like_any_other_and_no_piece_is_left() {
    use std::os::windows::ffi::OsStringExt as _;
    let dir = folder("win-lone-surrogate");
    // Half of a surrogate pair in a name: a Windows file system takes it and no `&str` can say it.
    let mut name = std::ffi::OsString::from_wide(&[u16::from(b'a'), 0xD800]);
    name.push(".json");
    let file = dir.join(&name);
    assert!(file.to_str().is_none(), "the name is not Unicode");
    write(&file, OLD, Mode::Usual).expect("a write to a name that is not Unicode");
    write_quick(&file, b"new\n", Mode::Usual).expect("a quick write over it");
    assert_eq!(std::fs::read(&file).unwrap(), b"new\n");
    let mut copy_name = name.clone();
    copy_name.push(".cursio-backup");
    keep_copy(&file, &dir.join(copy_name), b"new\n").expect("a copy beside it");
    let names: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|entry| entry.file_name()).collect();
    assert_eq!(names.len(), 2, "the file and its copy, and no piece of a write: {names:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_path_on_a_drive_that_is_not_there_is_an_error_in_words_and_nothing_is_made() {
    let Some(letter) = ('D'..='Z').rev().find(|letter| !Path::new(&format!("{letter}:\\")).exists()) else {
        println!("SKIPPED: every drive letter from D to Z is in use");
        return;
    };
    let file = PathBuf::from(format!("{letter}:\\cursio-no-such-drive\\state.json"));
    for (how, done) in both(&file, b"x") {
        let said = why(&done.expect_err(how));
        assert!(!said.is_empty() && !said.contains("os error") && !said.ends_with('.'), "{how}: {said}");
    }
    assert!(keep_copy(&file, &file.with_extension("old"), b"x").is_err());
    assert!(!file.exists() && !Path::new(&format!("{letter}:\\")).exists(), "nothing was made on a drive that is not there");
}

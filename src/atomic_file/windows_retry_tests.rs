//! A write on Windows against what a program that holds a file does to it, asked two ways. With the refusals of the system lined up for the rename
//! (`os_fs::rename_refusals`), so that the number of tries, the wait and the error that comes back are known to the try and not to a clock; and with a real
//! program that holds the NEW file for a while, as a virus scanner does with what was just made. Each case asks the same of the write: the old file whole, no piece
//! of the write beside it (or, where a program holds the piece, none once the program lets go), and the refusal in the caller's hands as an error and never as a
//! write that was done. Every file is in a folder of the test's own.

use super::kit::{self, folder};
use super::windows_hold_tests::names_in;
use super::*;
use crate::os_fs::rename_refusals as refusals;
use std::time::{Duration, Instant};

const OLD: &[u8] = b"{\"the\": \"old file, whole\"}\n";
const NEW: &[u8] = b"{\"the\": \"new file, whole\"}\n";

/// The numbers that a Windows gives the rename for a program that holds a file: `access denied` (5, which a second writer that is putting its file over the same
/// one gets as well), in use (32) and locked (33).
const HELD: [i32; 3] = [5, 32, 33];

/// The folder of a test, with the old file in it.
fn with_old_file(name: &str) -> (PathBuf, PathBuf) {
    let dir = folder(name);
    let path = dir.join("state.json");
    std::fs::write(&path, OLD).unwrap();
    (dir, path)
}

/// `NEW` written the way that is asked: waiting for the disk, and for a second at most for a program that holds the file, or on the window's own thread, which waits
/// a few milliseconds.
fn save(path: &Path, quick: bool) -> Result<()> {
    if quick { write_quick(path, NEW, Mode::Usual) } else { write(path, NEW, Mode::Usual) }
}

/// What the old file and its folder are after a write that was refused: the file as it was, and nothing of the write beside it.
fn assert_as_it_was(dir: &Path, path: &Path, what: &str) {
    assert_eq!(std::fs::read(path).unwrap(), OLD, "the old file is whole ({what})");
    assert_eq!(names_in(dir), ["state.json"], "no piece of the write is left ({what})");
}

/// Opens the piece of a write that is going on (the file that the write made for the new bytes, whose name begins with `file`) as a program that looks at what was
/// just made does: reading and writing are shared and taking the file away is not, so that it can be neither renamed nor deleted until the program lets go.
fn hold_piece(dir: &Path, file: &str) -> File {
    kit::hold_a_piece(dir, |name| name.starts_with(file) && name.ends_with(".part"))
}

#[test]
fn a_refusal_that_a_moment_mends_is_tried_again_and_the_file_is_replaced_whole() {
    for code in HELD {
        for quick in [false, true] {
            let (dir, path) = with_old_file(&format!("win-mended-{code}-{quick}"));
            // The window's own thread waits a few milliseconds, so it is given one refusal; the other waits a second, and is given three.
            let given = if quick { 1 } else { 3 };
            let lined = refusals::line_up(&vec![code; given], None);
            save(&path, quick).unwrap_or_else(|error| panic!("code {code}, quick {quick}: a refusal that a moment mends was told to the caller: {error}"));
            assert_eq!(refusals::tries(), given + 1, "code {code}, quick {quick}: each refusal was tried again, and the try after them was the system's");
            drop(lined);
            assert_eq!(std::fs::read(&path).unwrap(), NEW, "code {code}, quick {quick}");
            assert_eq!(names_in(&dir), ["state.json"], "no piece of the write is left (code {code}, quick {quick})");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
    // The three kinds one after the other, as a second writer and then a scanner give them: one wait, and the file is replaced.
    let (dir, path) = with_old_file("win-mended-mixed");
    let lined = refusals::line_up(&[5, 32, 33, 5], None);
    write(&path, NEW, Mode::Usual).expect("refusals of three kinds, one after the other, are each a moment");
    assert_eq!(refusals::tries(), 5);
    drop(lined);
    assert_eq!(std::fs::read(&path).unwrap(), NEW);
    assert_eq!(names_in(&dir), ["state.json"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_refusal_that_does_not_go_away_is_told_when_the_wait_is_over_in_a_bounded_number_of_tries_and_the_old_file_is_whole() {
    for code in [5, 32] {
        for quick in [false, true] {
            let what = format!("code {code}, quick {quick}");
            let (dir, path) = with_old_file(&format!("win-never-mended-{code}-{quick}"));
            let lined = refusals::line_up(&[], Some(code));
            let began = Instant::now();
            let refused = save(&path, quick).expect_err("a file that is held for good is not replaced");
            let waited = began.elapsed();
            let tries = refusals::tries();
            drop(lined);
            // The wait is the one that the kind of write is given (a second, and 30 milliseconds on the window's own thread), and a try is made after a pause at the
            // soonest, so the tries in it cannot be more than a pause fits in it, and one.
            let (wait, pause) = if quick { (Duration::from_millis(30), Duration::from_millis(1)) } else { (Duration::from_secs(1), Duration::from_millis(5)) };
            let most_tries = (wait.as_millis() / pause.as_millis()) as usize + 2;
            assert!(waited >= wait, "{what}: gave up after {waited:?}, before its wait of {wait:?} was over");
            assert!(waited < crate::testkit::slack_for(Duration::from_secs(5)), "{what}: it does not wait for ever: {waited:?}");
            assert!(tries <= most_tries, "{what}: {tries} tries in {waited:?}, and no more than {most_tries} fit in the wait");
            if !quick {
                assert!(tries >= 2, "{what}: it tried again after the first refusal");
            }
            assert_eq!(refused.kind(), Error::from_raw_os_error(code).kind(), "{what}: the kind stays what the system said, for a caller that goes by it");
            assert!(refused.raw_os_error().is_none(), "{what}: the refusal is told in the writer's own words and not in the sentence of the system: {refused}");
            assert_as_it_was(&dir, &path, &what);
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

#[test]
fn a_failure_that_no_wait_mends_is_told_at_once_as_the_system_gave_it_and_the_old_file_is_whole() {
    // The disk is full (112 and 39), the disk is write-protected (19), the folder of the file is gone (3), the name is not allowed (123) or is too long (206).
    for code in [112, 39, 19, 3, 123, 206] {
        for quick in [false, true] {
            let what = format!("code {code}, quick {quick}");
            let (dir, path) = with_old_file(&format!("win-permanent-{code}-{quick}"));
            let lined = refusals::line_up(&[], Some(code));
            let failed = save(&path, quick).expect_err("a write that the system refuses for good is not done");
            assert_eq!(refusals::tries(), 1, "{what}: a failure that no wait mends is not waited for");
            drop(lined);
            assert_eq!(failed.raw_os_error(), Some(code), "{what}: the system's own refusal reaches the caller as it was: {failed}");
            assert_as_it_was(&dir, &path, &what);
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

#[test]
fn a_wait_that_ends_in_another_failure_tells_that_failure_and_does_not_go_on_waiting() {
    let (dir, path) = with_old_file("win-cause-changes");
    // Held, then locked, then access denied, and then the disk is found to be full: the last of them is what no wait mends.
    let lined = refusals::line_up(&[32, 33, 5, 112], None);
    let failed = write(&path, NEW, Mode::Usual).expect_err("the disk is full");
    assert_eq!(refusals::tries(), 4, "each try was asked after its own refusal, and the wait stopped at the one that a wait does not mend");
    drop(lined);
    assert_eq!(failed.raw_os_error(), Some(112), "{failed}");
    assert_as_it_was(&dir, &path, "the disk was full after three refusals that a moment mends");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_write_that_nothing_holds_is_one_try_with_no_wait_for_a_file_that_is_there_and_for_one_that_is_not() {
    for quick in [false, true] {
        let (dir, path) = with_old_file(&format!("win-no-refusal-{quick}"));
        let lined = refusals::line_up(&[], None);
        save(&path, quick).expect("a write that nothing holds");
        assert_eq!(refusals::tries(), 1, "quick {quick}: one try, and no wait");
        drop(lined);
        assert_eq!(std::fs::read(&path).unwrap(), NEW);
        let fresh = dir.join("fresh.json");
        let lined = refusals::line_up(&[], None);
        save(&fresh, quick).expect("a write of a file that is not there yet");
        assert_eq!(refusals::tries(), 1, "quick {quick}: one try for a new file as well");
        drop(lined);
        assert_eq!(std::fs::read(&fresh).unwrap(), NEW);
        assert_eq!(names_in(&dir), ["fresh.json", "state.json"], "no piece of either write is left (quick {quick})");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn every_way_of_writing_gives_the_refusal_to_its_caller_and_none_says_that_it_wrote() {
    let (dir, path) = with_old_file("win-every-way");
    let copy = dir.join("state.json.old");
    std::fs::write(&copy, OLD).unwrap();
    let lined = refusals::line_up(&[], Some(32));
    let ways: [(&str, Result<()>); 5] = [
        ("write", write(&path, NEW, Mode::Usual)),
        ("write_quick", write_quick(&path, NEW, Mode::Usual)),
        ("write_quick_in_parts", write_quick_in_parts(&path, Mode::Usual, |part| part.write_all(NEW))),
        ("keep_copy", keep_copy(&path, &copy, NEW)),
        ("set_aside", set_aside(&path, Aside::Copy).map(drop)),
    ];
    drop(lined);
    for (way, done) in ways {
        assert!(done.is_err(), "{way} said that it wrote while the rename was refused");
    }
    assert_eq!(std::fs::read(&path).unwrap(), OLD);
    assert_eq!(std::fs::read(&copy).unwrap(), OLD, "the copy that was there is the one that is there");
    assert_eq!(names_in(&dir), ["state.json", "state.json.old"], "no piece of any of the writes is left, and no copy of the file that could not be read was made");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_write_that_its_own_fill_calls_off_never_asks_for_the_rename_and_leaves_the_old_file_whole() {
    for to_disk in [false, true] {
        let (dir, path) = with_old_file(&format!("win-called-off-{to_disk}"));
        let lined = refusals::line_up(&[], None);
        let called_off = put(&path, Mode::Usual, to_disk, |file| {
            file.write_all(&NEW[..8])?;
            Err(Error::new(ErrorKind::Interrupted, "the writer called it off"))
        })
        .expect_err("a write that its own fill calls off is not done");
        assert_eq!(refusals::tries(), 0, "to_disk {to_disk}: the file was not asked for, so no hold on it was waited for");
        drop(lined);
        assert_eq!(called_off.kind(), ErrorKind::Interrupted, "to_disk {to_disk}: {called_off}");
        assert_as_it_was(&dir, &path, "the fill called the write off");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn only_a_piece_that_a_program_holds_on_a_disk_of_this_computer_is_kept_to_be_asked_for_again() {
    use held_pieces::worth_keeping;
    let here = Path::new(r"C:\Users\me\state.json.1-0.part");
    // Access denied, in use and locked: a program holds the file, and lets go.
    for code in [5, 32, 33] {
        assert!(worth_keeping(here, &Error::from_raw_os_error(code)), "code {code}");
    }
    // The file or its folder is not there (2, 3), the disk is not ready (21), the network is not (53, 67, 1231), or the disk is full (112): asking again does not mend them.
    for code in [2, 3, 21, 53, 67, 112, 1231] {
        assert!(!worth_keeping(here, &Error::from_raw_os_error(code)), "code {code}");
    }
    // A share or a device answers when the system gives up, which the thread that draws the window must not wait for at its next write.
    for far in [r"\\server\share\state.json.1-0.part", r"\\?\UNC\server\share\state.json.1-0.part", r"\\.\pipe\state"] {
        assert!(!worth_keeping(Path::new(far), &Error::from_raw_os_error(32)), "{far}");
    }
    // A drive in the long spelling is of this computer.
    assert!(worth_keeping(Path::new(r"\\?\C:\Users\me\state.json.1-0.part"), &Error::from_raw_os_error(32)));
}

#[test]
fn a_file_that_a_program_holds_is_not_taken_away_by_one_try_and_is_once_the_program_lets_go() {
    // What `held_pieces` is for: the one try that a write made at its piece when it gave up is refused for as long as the program holds it.
    let dir = folder("win-piece-one-try");
    let piece = dir.join("state.json.1-0.part");
    std::fs::write(&piece, NEW).unwrap();
    let held = hold_piece(&dir, "state.json.");
    let refused = std::fs::remove_file(&piece).expect_err("a file that a program holds was taken away");
    assert!(piece.exists(), "the file is still there after the refusal ({refused})");
    drop(held);
    std::fs::remove_file(&piece).expect("a file that no program holds is taken away");
    assert!(names_in(&dir).is_empty(), "{:?}", names_in(&dir));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_new_file_that_a_program_holds_for_a_moment_is_put_in_place_when_the_program_lets_go() {
    let (dir, path) = with_old_file("win-piece-held-a-moment");
    let hold_for = Duration::from_millis(250);
    let mut letting_go = None;
    let began = Instant::now();
    put(&path, Mode::Usual, true, |file| {
        file.write_all(NEW)?;
        let held = hold_piece(&dir, "state.json.");
        letting_go = Some(std::thread::spawn(move || {
            std::thread::sleep(hold_for);
            drop(held);
        }));
        Ok(())
    })
    .expect("a write waits for a program that is looking at its new file and lets go in a moment");
    let waited = began.elapsed();
    letting_go.expect("the program held the piece").join().unwrap();
    assert!(waited >= hold_for - Duration::from_millis(50), "the piece was held, so the write was not done before the program let go: {waited:?}");
    assert_eq!(std::fs::read(&path).unwrap(), NEW);
    assert_eq!(names_in(&dir), ["state.json"], "no piece of the write is left");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_piece_that_a_program_holds_when_the_write_gives_up_is_taken_away_by_a_later_write_when_the_program_lets_go() {
    let (dir, path) = with_old_file("win-piece-held-for-good");
    let mut held = None;
    // The kind of write that gives up after a few milliseconds, so that the test does not wait a second for it.
    let refused = put(&path, Mode::Usual, false, |file| {
        file.write_all(NEW)?;
        held = Some(hold_piece(&dir, "state.json."));
        Ok(())
    })
    .expect_err("a new file that a program holds cannot be put in place");
    assert!(refused.raw_os_error().is_none(), "the refusal is told in the writer's own words: {refused}");
    assert_eq!(std::fs::read(&path).unwrap(), OLD, "the old file is whole");
    let pieces = || names_in(&dir).into_iter().filter(|name| name.ends_with(".part")).count();
    // A Windows does not take away a file that a program holds, so the write could not: the piece is there for as long as the program has it.
    assert_eq!(pieces(), 1, "the piece is held, so it is still there when the write gives up");
    // A write of another file while the program still has the piece asks for it again, is told no, and goes on: it is not told of the piece.
    let other = dir.join("other.json");
    write(&other, b"{}", Mode::Usual).expect("a write of another file does not hear of a piece that is held");
    assert_eq!(pieces(), 1, "the piece is still held, so it is still there");
    drop(held);
    // The next write of this process, of any file in any folder, asks for it again, and the program has let go.
    let mut later = 0;
    while pieces() > 0 && later < 100 {
        write(&other, b"{}", Mode::Usual).expect("an ordinary write");
        later += 1;
        if pieces() > 0 {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    assert_eq!(pieces(), 0, "the piece of the write that gave up is taken away once the program has let go ({later} writes later)");
    assert_eq!(std::fs::read(&path).unwrap(), OLD, "and the old file is still whole");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn only_a_few_pieces_are_kept_to_be_asked_for_again_whatever_the_number_of_writes_that_gave_up() {
    let dir = folder("win-pieces-bound");
    let mut holds = Vec::new();
    for n in 0..held_pieces::MOST + 3 {
        let file = format!("state-{n}.json");
        let path = dir.join(&file);
        std::fs::write(&path, OLD).unwrap();
        let mut held = None;
        put(&path, Mode::Usual, false, |piece| {
            piece.write_all(NEW)?;
            held = Some(hold_piece(&dir, &format!("{file}.")));
            Ok(())
        })
        .expect_err("a new file that a program holds cannot be put in place");
        holds.extend(held);
        assert!(held_pieces::len() <= held_pieces::MOST, "{} pieces are kept after {} writes that gave up", held_pieces::len(), n + 1);
    }
    assert_eq!(held_pieces::len(), held_pieces::MOST, "the pieces are kept for as long as there is room for them, and no longer");
    drop(holds);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_a_program_appends_to_is_not_replaced_and_what_the_program_wrote_is_not_lost() {
    let (dir, path) = with_old_file("win-held-by-a-log");
    // A log that is kept open for the lines that come: reading and writing are shared, and taking the file away is not.
    let mut log = {
        use std::os::windows::fs::OpenOptionsExt as _;
        OpenOptions::new().append(true).share_mode(1 | 2).open(&path).unwrap()
    };
    for quick in [false, true] {
        let refused = save(&path, quick).expect_err("a file that a program has open for its lines is not replaced");
        assert_eq!(refused.kind(), ErrorKind::PermissionDenied, "quick {quick}: {refused}");
    }
    log.write_all(b"one more line\n").unwrap();
    drop(log);
    assert_eq!(std::fs::read(&path).unwrap(), [OLD, b"one more line\n".as_slice()].concat(), "the old file, and the line that the program wrote after the refusals");
    assert_eq!(names_in(&dir), ["state.json"], "no piece of either write is left");
    let _ = std::fs::remove_dir_all(&dir);
}

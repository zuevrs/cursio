//! A file kept for a message (`keep_file`) on Windows against what a program that holds a file does to it: a viewer that has the picture open, and a virus scanner that looks at the
//! new file before it takes its place. Each case asks the same: the answer says what happened (an error where the file was not kept, and never a path to a file that is not there
//! or is not whole), the file that was at the name is as it was, nothing of the folder's other files is touched, and the part that was made for the bytes is gone as soon as no
//! program holds it. The programs are real handles of the test on real files in folders of its own; a program that lets go after the first try of the rename is the refusal that
//! the rename is lined up with (`rename_refusals`), and the scanner, which is a thread, is asked for again until a busy computer has run it in time.

use super::*;
use crate::atomic_file::{Mode, write};
use crate::testkit::process_counts::counts;
use crate::testkit::scratch::{Scratch, names_in};
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// What the file is made of, and what a write that was cut short left in its place.
const BYTES: &[u8] = b"the bytes of a picture, whole, which a message goes along with";
const CUT_SHORT: &[u8] = b"the bytes of";

/// The folder of a test, with a file kept in it that a write cut short, and the files that are not of this keeping.
struct World {
    /// The folder that holds `dir`, taken away with the test.
    _scratch: Scratch,
    /// Another folder of the test's own, where the writes are made that ask again for a part that could not be taken away.
    noise: Scratch,
    dir: PathBuf,
    /// The name that `BYTES` are kept under.
    kept: PathBuf,
}

impl World {
    /// A folder where `BYTES` were kept once and then cut short, as a write that a crash cut off leaves a file, and a few files beside it that are not this keeping's.
    fn new(name: &str) -> World {
        let (scratch, noise) = (Scratch::new(name), Scratch::new(name));
        let dir = scratch.path().join("pasted");
        noise.create();
        let kept = keep_file(BYTES, "pasted", "png", &dir).expect("the first keeping goes through");
        std::fs::write(&kept, CUT_SHORT).unwrap();
        for (file, held) in World::neighbours() {
            std::fs::write(dir.join(file), held).unwrap();
        }
        World { _scratch: scratch, noise, dir, kept }
    }

    /// The files of the folder that are not this keeping's, with what each holds: a picture of another name, the part of a keeping of another process that is on its way (its
    /// number is another one), and a file of the person's that only begins the way a part does.
    fn neighbours() -> Vec<(String, &'static str)> {
        vec![
            ("pasted-000000000001.png".into(), "another picture"),
            (format!(".pasted-{}-9999.part", std::process::id() + 1), "the part of a keeping of another process"),
            (".pasted-notes".into(), "theirs: it only begins the way a part does"),
        ]
    }

    /// The parts that this process made for the kept files of this folder and that are there.
    fn parts(&self) -> Vec<String> {
        let mine = format!(".pasted-{}-", std::process::id());
        names_in(&self.dir).into_iter().filter(|name| name.starts_with(&mine) && name.ends_with(".part")).collect()
    }

    /// The folder holds the files that are not this keeping's as they were, and the kept file with `at_the_name`, and nothing else.
    fn assert_alone_with(&self, at_the_name: &[u8], what: &str) {
        assert_eq!(std::fs::read(&self.kept).unwrap(), at_the_name, "the file at the name ({what})");
        let mut every: Vec<String> = World::neighbours().into_iter().map(|(file, _)| file).collect();
        every.push(self.kept.file_name().unwrap().to_string_lossy().into_owned());
        every.sort();
        assert_eq!(names_in(&self.dir), every, "what is in the folder ({what})");
        for (file, held) in World::neighbours() {
            assert_eq!(std::fs::read_to_string(self.dir.join(&file)).unwrap(), held, "{file} was not touched ({what})");
        }
    }

    /// Writes files of the process, as the window does all the time, until the parts of this folder are gone or a number of writes (a moment apart) is over: what asks again for a
    /// part that could not be taken away is the next write of the process, of any file. Gives how many writes it took.
    fn write_until_the_parts_are_gone(&self) -> u32 {
        let other = self.noise.path().join("state.json");
        let mut writes = 0;
        for _ in 0..100 * crate::testkit::slack() {
            write(&other, b"{}", Mode::Usual).expect("an ordinary write");
            writes += 1;
            if self.parts().is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        writes
    }
}

/// A program that has the file open as a viewer does, for as long as it likes: reading and writing are shared and taking away is not.
fn hold_the_file(path: &Path) -> File {
    use std::os::windows::fs::OpenOptionsExt as _;
    OpenOptions::new().read(true).share_mode(1 | 2).open(path).expect("the file is opened to be held")
}

/// Whether the file can be opened for reading and writing with nothing else allowed: no handle of any program is open on it.
fn is_held_by_nobody(path: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt as _;
    OpenOptions::new().read(true).write(true).share_mode(0).open(path).is_ok()
}

/// A virus scanner that waits for the part that a keeping makes and opens it as soon as it is there, as one does with what was just made: reading and writing are shared and
/// taking away is not, so the part can be neither renamed nor deleted until the file that this gives back is dropped. It looks in a thread of its own, from before the keeping
/// begins, and gives the file back when it has one: None when the keeping was over (`over` was set) before a part was there to open.
fn scanner_for(dir: &Path, over: std::sync::Arc<std::sync::atomic::AtomicBool>) -> std::thread::JoinHandle<Option<File>> {
    use std::os::windows::fs::OpenOptionsExt as _;
    let dir = dir.to_path_buf();
    let mine = format!(".pasted-{}-", std::process::id());
    std::thread::spawn(move || {
        let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
        while !over.load(std::sync::atomic::Ordering::SeqCst) && std::time::Instant::now() < until {
            let found = std::fs::read_dir(&dir)
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .find(|name| name.starts_with(&mine) && name.ends_with(".part"));
            if let Some(name) = found
                && let Ok(held) = OpenOptions::new().read(true).share_mode(1 | 2).open(dir.join(name))
            {
                return Some(held);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        None
    })
}

#[test]
fn a_file_that_is_kept_leaves_no_part_and_the_same_bytes_again_are_the_same_file() {
    let world = World::new("keep-held-ordinary");
    // The file that was cut short is written again, and nothing of the writing is left beside it.
    let again = keep_file(BYTES, "pasted", "png", &world.dir).expect("a keeping that nothing holds");
    assert_eq!(again, world.kept);
    world.assert_alone_with(BYTES, "the file that was cut short was written again");
    // The same bytes once more are the file that is there, and a keeping that is not needed makes no part at all.
    assert_eq!(keep_file(BYTES, "pasted", "png", &world.dir).unwrap(), world.kept);
    world.assert_alone_with(BYTES, "the same bytes again");
}

#[test]
fn a_file_that_a_program_holds_is_not_replaced_by_a_kept_one_and_no_part_is_left() {
    let world = World::new("keep-held-viewer");
    // A viewer that has the file open and does not let it be replaced.
    let viewer = hold_the_file(&world.kept);
    let began = std::time::Instant::now();
    let refused = keep_file(BYTES, "pasted", "png", &world.dir).expect_err("a file that a program holds cannot be replaced");
    let waited = began.elapsed();
    assert!(refused.to_string().contains("another program holds it"), "told as what it is: {refused}");
    assert!(waited < crate::testkit::slack_for(Duration::from_secs(10)), "it does not wait for ever: {waited:?}");
    drop(viewer);
    world.assert_alone_with(CUT_SHORT, "the viewer held the file at the name");
    // The viewer lets go and the keeping is asked again: the file is whole, and nothing of the first try is beside it.
    keep_file(BYTES, "pasted", "png", &world.dir).expect("a file that no program holds is replaced");
    world.assert_alone_with(BYTES, "the second try went through");
}

#[test]
fn a_file_that_a_program_lets_go_of_in_a_moment_is_replaced_and_the_keeping_goes_through() {
    let world = World::new("keep-held-a-moment");
    // A program that holds the file for the first try of the rename and then lets go: the first try is refused as a Windows refuses one that finds the file in use, and the next one
    // goes to the system. A thread that lets a real handle go after a time would be a race with the wait of the rename. A computer that stood still for a second between the two tries
    // is the one thing that makes the keeping give up here, and it says what a file that stays held says: the keeping is asked again.
    let mut kept = None;
    for _ in 0..5 * crate::testkit::slack() {
        let lined = crate::testkit::os_fs::rename_refusals::line_up(&[32], None);
        match keep_file(BYTES, "pasted", "png", &world.dir) {
            Ok(path) => {
                kept = Some((path, crate::testkit::os_fs::rename_refusals::tries()));
                break;
            }
            Err(error) => assert!(error.to_string().contains("another program holds it"), "told as what it is: {error}"),
        }
        drop(lined);
    }
    let (path, tries) = kept.expect("a program that lets go in a moment is waited for");
    assert_eq!(path, world.kept);
    assert_eq!(tries, 2, "the rename was tried again once, and went through");
    world.assert_alone_with(BYTES, "the program let go in a moment");
}

#[test]
fn a_part_that_a_program_holds_when_the_keeping_gives_up_is_taken_away_once_the_program_lets_go() {
    let world = World::new("keep-held-part");
    // The viewer has the old file, so the rename of the new one waits for a second; the scanner takes the new file in that time, and the keeping gives up with the part held. A scanner
    // that a busy computer did not run in that second misses the part, which is then taken away at once and is no program's to leave: the keeping is asked again, with a part of
    // its own, until a scanner has one.
    let viewer = hold_the_file(&world.kept);
    let mut caught = None;
    for _ in 0..20 * crate::testkit::slack() {
        let over = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let scanner = scanner_for(&world.dir, over.clone());
        let refused = keep_file(BYTES, "pasted", "png", &world.dir).expect_err("a file that a program holds cannot be replaced");
        over.store(true, std::sync::atomic::Ordering::SeqCst);
        assert!(refused.to_string().contains("another program holds it"), "told as what it is: {refused}");
        caught = scanner.join().unwrap();
        if caught.is_some() {
            break;
        }
        assert!(world.parts().is_empty(), "a part that no program held is still there after the keeping gave up: {:?}", world.parts());
    }
    let held = caught.expect("no scanner found the part of a keeping while the rename was waited for");
    // A Windows does not take away a file that a program holds, so the part is there for as long as the scanner has it. The file at the name is as it was.
    let parts = world.parts();
    assert_eq!(parts.len(), 1, "the part is held, so it is still there when the keeping has failed: {parts:?}");
    assert_eq!(std::fs::read(&world.kept).unwrap(), CUT_SHORT, "the file at the name");
    drop(held);
    drop(viewer);
    // The keeping has let go of its own file before it gave up: with the programs gone, nothing has the part open, so it can be opened for nothing else.
    assert!(is_held_by_nobody(&world.dir.join(&parts[0])), "the keeping still has its file open");
    let writes = world.write_until_the_parts_are_gone();
    assert!(world.parts().is_empty(), "the part is still there {writes} writes after the programs let go: {:?}", world.parts());
    world.assert_alone_with(CUT_SHORT, "both programs let go, and nothing was put in place");
}

/// The variable that says that a process of the test below is the one that does the work.
const CHILD: &str = "CURSIO_KEEP_FILE_HELD_CHILD";

/// How many rounds the work makes: a handle left for each of them is more than the few that a process keeps for itself.
const ROUNDS: usize = 40;

/// How many more than before the counts may be once the work is over, which is what the system and the allocator keep for themselves.
const ROOM: usize = 12;

/// The work of the test below, in a process of its own: it says `COUNTS handles before after parts N` for the rounds that it made.
fn the_work() {
    let world = World::new("keep-held-handles");
    // The rename is refused for good with a failure that no wait mends (the disk is full), so each round is a keeping that fails at once, after its part was made and written.
    let round = || {
        let refused = crate::testkit::os_fs::rename_refusals::line_up(&[], Some(112));
        let done = keep_file(BYTES, "pasted", "png", &world.dir);
        drop(refused);
        assert_eq!(done.expect_err("the rename is refused").raw_os_error(), Some(112));
    };
    // One round first, so that what a process keeps for good (the first of everything) is counted before and not after.
    round();
    let (before, _) = counts();
    for _ in 0..ROUNDS {
        round();
    }
    let mut after = counts().0;
    for _ in 0..50 * crate::testkit::slack() {
        if after <= before + ROOM {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
        after = counts().0;
    }
    world.write_until_the_parts_are_gone();
    println!("COUNTS handles {before} {after} parts {}", world.parts().len());
}

#[test]
fn keepings_that_fail_over_and_over_leave_no_handle_and_no_part() {
    if std::env::var_os(CHILD).is_some() {
        return the_work();
    }
    let module = module_path!().split_once("::").map_or(module_path!(), |(_, rest)| rest);
    let program = std::env::current_exe().expect("the test program's own path");
    let output = Command::new(program)
        .env(CHILD, "1")
        .args(["--exact", &format!("{module}::keepings_that_fail_over_and_over_leave_no_handle_and_no_part"), "--nocapture", "--test-threads=1"])
        .output()
        .expect("the test program runs itself");
    let said = String::from_utf8_lossy(&output.stdout).to_string();
    assert!(output.status.success(), "the child failed:\n{said}\n{}", String::from_utf8_lossy(&output.stderr));
    let line = said.lines().find_map(|line| line.find("COUNTS ").map(|at| &line[at..])).unwrap_or_else(|| panic!("no counts in:\n{said}"));
    println!("{line}");
    let numbers: Vec<usize> = line.split_whitespace().filter_map(|word| word.parse().ok()).collect();
    let [before, after, parts] = numbers[..] else { panic!("{line}") };
    assert!(after <= before + ROOM, "{line}: handles were left by {ROUNDS} rounds of keepings that failed");
    assert_eq!(parts, 0, "{line}: parts were left in the folder by {ROUNDS} rounds of keepings that failed");
}

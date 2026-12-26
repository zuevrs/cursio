//! An update that could not be unpacked, and the starts that come after it, on a Windows, in folders of the test's own: the zip of a build is opened by the `tar` of the system, which is started in the folder of the
//! try and is given what it cannot be told as a word (the letters of a path that no ANSI page holds), and what that leaves behind when the path of the install is too long for a program to be started in, when a
//! program holds a file of a try that was killed, and what the starts of the build that came in after it are told when the number of the window that failed was given to another program within the second in which its line was written.
//! The old build, its pointers, the record of starts and the files of the person are what they were after each step that fails; a file that a program holds is never gone round; and the way back and the try again go through.
//! The programs are bytes and the process table is the test's own: only the `tar` of the system is run, on a zip that the test made.

#![cfg(windows)]

use super::*;
use crate::launch_record::{self, Begin, Offer, Record};
use crate::os_process::Pid;
use crate::testkit::scratch::Scratch;
use crate::update_tried;
use crate::testkit::win_install::{begin_restart, check};
use crate::win_install::beside::put_beside;
use crate::win_install::says::Said;
use crate::testkit::release_zip::{release, write_zip};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::os::windows::ffi::OsStrExt as _;
use std::os::windows::fs::OpenOptionsExt as _;
use std::time::{Duration, SystemTime};

// What the take-out of Cursio is shown and does on the computer that this story ends with.
mod removal;

const OLD: &str = "0.1.0-alpha.13";
const NEW: &str = "0.1.0-alpha.14";

/// A name of letters that no ANSI page holds (a picture and three letters of an alphabet that no Windows page has), so that `tar` is given its folder and its zip the way that needs no page.
const ODD: &str = "Cursio \u{1f4c1} \u{10d0}\u{10d1}\u{10d2}";

/// The most letters of the path of a folder that Windows starts a program in (`io_words::MOST_LETTERS_TO_START_IN`).
const MOST_TO_START_IN: usize = 258;

fn letters(path: &Path) -> usize {
    path.as_os_str().encode_wide().count()
}

fn program(version: &str) -> Vec<u8> {
    format!("the program of build {version}").into_bytes()
}

/// What a build says to `--resume-formats`, as a line: the version of its folder (a program that is bytes is never run).
fn ask(program: &Path) -> Result<String, String> {
    let folder = program.parent().and_then(Path::file_name).and_then(std::ffi::OsStr::to_str).unwrap_or_default();
    Ok(format!(r#"{{"format":1,"wire":7,"version":"{folder}","build":"a build of the test","state_version":1}}"#))
}

fn facts_of(version: &str) -> Facts {
    Facts { ours: Formats { version: version.to_string(), wire: 7, layout: Some(1) }, layout: Layout::Version(1), held: Held::Nothing }
}

/// The builds that `current` and `previous` name.
fn both(install: &Install) -> (Option<String>, Option<String>) {
    (install.current(), install.previous())
}

fn named(current: &str, previous: &str) -> (Option<String>, Option<String>) {
    (Some(current.to_string()), Some(previous.to_string()))
}

/// A file that another program has open: it may be read, and not be written, replaced, renamed or taken away. It is let go when this is dropped.
fn held(path: &Path) -> std::fs::File {
    std::fs::OpenOptions::new().read(true).share_mode(1).open(path).unwrap()
}

/// What a person's computer has: the builds in `Programs\Cursio` below a profile whose path is long and whose name has letters that no ANSI page holds, the small program and the pointer beside them, the data folder
/// with the record of starts and the files of the person, and the zip of the next build.
struct World {
    _dir: Scratch,
    base: PathBuf,
    install: Install,
    data: PathBuf,
    zip: PathBuf,
}

impl World {
    fn tried(&self) -> PathBuf {
        self.data.join("update-tried")
    }

    fn launches(&self) -> PathBuf {
        self.data.join("launches")
    }

    /// The files that the person made, which no update, no failure of one and no way back may touch.
    fn person_files(&self) -> Vec<(&'static str, Vec<u8>)> {
        ["state.json", "settings.toml", r"drafts\note.txt"].into_iter().map(|name| (name, std::fs::read(self.data.join(name)).unwrap())).collect()
    }
}

fn world(name: &str) -> World {
    let dir = Scratch::new(name);
    let base = dir.create().to_path_buf();
    let profile = base.join("Users").join(ODD);
    // The way down to the install is made so long that the folder of a try (`STAGE` and the build, in the root) is beyond what a program is started in.
    let root_below = |way: &Path| way.join("AppData").join("Local").join("Programs").join("Cursio");
    let mut way = profile.clone();
    while letters(&root_below(&way).join(format!("{}{NEW}", win_install::STAGE))) <= MOST_TO_START_IN + 12 {
        way.push("a-folder-of-a-long-way-down");
    }
    let root = root_below(&way);
    std::fs::create_dir_all(root.join(OLD)).unwrap();
    std::fs::write(root.join(OLD).join(win_install::EXE), program(OLD)).unwrap();
    std::fs::write(root.join(OLD).join("LICENSE"), b"the licence of the old build").unwrap();
    std::fs::write(root.join(win_install::STUB), b"small program").unwrap();
    std::fs::write(root.join(win_install::CURRENT), win_install::pointer_text(OLD).unwrap()).unwrap();

    let data = profile.join("AppData").join("Roaming").join("Cursio");
    std::fs::create_dir_all(data.join("drafts")).unwrap();
    std::fs::write(data.join("state.json"), br#"{"version":1,"tabs":["one","two"]}"#).unwrap();
    std::fs::write(data.join("settings.toml"), b"theme = \"light\"\n").unwrap();
    std::fs::write(data.join("drafts").join("note.txt"), "a draft that is saved nowhere else \u{1f4c1}").unwrap();
    launch_record::write_at(&data.join("launches"), &Record { healthy: Some(launch_record::token(OLD)), ..Record::default() }).unwrap();

    let updates = profile.join("AppData").join("Local").join("Cursio").join("updates");
    std::fs::create_dir_all(&updates).unwrap();
    let zip = write_zip(&updates, "cursio-0.1.0-alpha.14-windows-x64.zip", &release(NEW, &program(NEW)));
    World { install: Install::at(root), _dir: dir, base, data, zip }
}

/// Every folder and file below `place`, by its name from there, with the bytes of each file: what the disk holds, to be set beside what it held before.
fn snapshot(place: &Path) -> BTreeMap<String, Option<Vec<u8>>> {
    fn walk(place: &Path, dir: &Path, found: &mut BTreeMap<String, Option<Vec<u8>>>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            let name = path.strip_prefix(place).unwrap().to_string_lossy().into_owned();
            if entry.file_type().unwrap().is_dir() {
                found.insert(name, None);
                walk(place, &path, found);
            } else {
                found.insert(name, Some(std::fs::read(&path).unwrap()));
            }
        }
    }
    let mut found = BTreeMap::new();
    walk(place, place, &mut found);
    found
}

/// The programs that run on the computer of the test, by their numbers, and when each of them began: the time since 1970 to the tick that the system keeps.
#[derive(Default)]
struct Programs(RefCell<BTreeMap<Pid, Duration>>);

impl Programs {
    fn begin(&self, pid: Pid, at: Duration) {
        self.0.borrow_mut().insert(pid, at);
    }

    fn end(&self, pid: Pid) {
        self.0.borrow_mut().remove(&pid);
    }

    /// What a start is told of the process that is named in the line that it found: whether it is the window that wrote it (`launch_record::is_the_window`).
    fn is_the_window(&self, pid: Pid, written: Option<Duration>) -> bool {
        launch_record::is_the_window(pid, written, |pid| self.0.borrow().contains_key(&pid), |pid| self.0.borrow().get(&pid).copied())
    }
}

/// A moment of the test, in milliseconds after a whole second of the year 2027.
fn at(millis: u64) -> Duration {
    Duration::from_secs(1_800_000_000) + Duration::from_millis(millis)
}

/// Gives the file the time that the file system would say of it had it been written at `when`.
fn written_at(path: &Path, when: Duration) {
    std::fs::OpenOptions::new().write(true).open(path).unwrap().set_modified(SystemTime::UNIX_EPOCH + when).unwrap();
}

/// The start of a window of `build` by the process `pid`, which began at `when`: the record is asked what it holds, as the start asks it, and a line that the start writes is written a moment after the process began.
fn start(w: &World, programs: &Programs, build: &str, pid: Pid, when: Duration) -> Begin {
    programs.begin(pid, when);
    let before = launch_record::read_at(&w.launches());
    let said = launch_record::begin_since_at(&w.launches(), build, pid, |other, written| programs.is_the_window(other, written));
    if launch_record::read_at(&w.launches()) != before {
        written_at(&w.launches(), when + Duration::from_millis(50));
    }
    said
}

#[test]
fn a_failed_unpack_in_a_long_path_leaves_the_install_as_it_was_and_the_try_again_is_gone_back_from_where_its_starts_fail_with_their_numbers_taken() {
    let w = world("failed-unpack");
    let programs = Programs::default();
    let old_build = snapshot(&w.install.root().join(OLD));
    let person = w.person_files();

    // 1. The folder of the try is longer than a program is started in, and its letters are in no ANSI page, so `tar` has to be started in it. It is not started, and the words say why: the path is too long. Nothing is
    // left of the try, and nothing else was written: the same press is the same refusal.
    let stage = w.install.root().join(format!("{}{NEW}", win_install::STAGE));
    assert!(letters(&stage) > MOST_TO_START_IN, "the folder of the try is longer than a program is started in: {} letters", letters(&stage));
    let everything = snapshot(&w.base);
    let refused = put_beside(&w.install, NEW, &w.zip).expect_err("tar cannot be started in the folder of the try");
    assert!(refused.starts_with("tar did not start") && refused.ends_with("the name is too long"), "{refused}");
    assert_eq!(snapshot(&w.base), everything, "the builds, the pointer, the record of starts, the note of the restart and the files of the person are as they were, and no folder of the try is left");
    assert_eq!(put_beside(&w.install, NEW, &w.zip), Err(refused));
    assert_eq!(snapshot(&w.base), everything);
    assert_eq!(both(&w.install), (Some(OLD.to_string()), None));
    assert_eq!(update_tried::read_at(&w.tried()), None);
    assert_eq!(launch_record::read_at(&w.launches()).healthy.as_deref(), Some(launch_record::token(OLD).as_str()));

    // 2. The install is moved to a folder with a short name, as a person who has read the words does it, and the zip is tried there. An earlier try that was killed left its folder, with a file in it that a program holds
    // (a scan of what was just written): the try stops with the reason that the system gave, the folder is left as it is, and the build is not put beside the others. Once the program lets go, the same press goes through.
    let moved = w.base.join(ODD);
    crate::os_fs::rename_over(w.install.root(), &moved).unwrap();
    let install = Install::at(&moved);
    let stage = moved.join(format!("{}{NEW}", win_install::STAGE));
    std::fs::create_dir_all(stage.join(NEW)).unwrap();
    std::fs::write(stage.join(NEW).join("held.bin"), b"what the try that was killed wrote").unwrap();
    let hold = held(&stage.join(NEW).join("held.bin"));
    let (in_root, in_data) = (snapshot(&moved), snapshot(&w.data));
    let stopped = put_beside(&install, NEW, &w.zip).expect_err("a folder of a try that a program holds stops the try");
    let reasons: Vec<String> = [32, 5].iter().map(|code| crate::io_words::why(&std::io::Error::from_raw_os_error(*code))).collect();
    assert!(reasons.contains(&stopped), "the reason of the system, in the window's words: {stopped} (one of {reasons:?})");
    assert_eq!((snapshot(&moved), snapshot(&w.data)), (in_root, in_data), "what the program holds is left as it is, and nothing else was written");
    drop(hold);
    put_beside(&install, NEW, &w.zip).expect("the same press goes through once the program has let go");
    assert_eq!(std::fs::read(install.exe(NEW).unwrap()).unwrap(), program(NEW));
    assert!(!stage.exists(), "the folder of the try is gone");
    assert_eq!(both(&install), (Some(OLD.to_string()), None), "a build that is beside the others is not current until it is chosen");

    // 3. The build that was unpacked says who it is and is made current: the one that ran is what going back goes to. The window notes the version that it begins.
    check(&install, NEW, 7, |exe| {
        assert_eq!(exe, install.exe(NEW).unwrap());
        Ok(Said { version: NEW.to_string(), wire: 7 })
    })
    .expect("the build answers for itself");
    begin_restart(&install, NEW).unwrap();
    update_tried::mark_at(&w.tried(), NEW);
    assert_eq!(both(&install), named(NEW, OLD));

    // 4. The new build never gets to a window. A second window that is opened while the first one runs is no start, and no way out is offered for it. The first one fails, the second one fails, and the number of the second is
    // taken by another program within the second in which its line was written, and it stays: the third start finds a number that is there and a program that began after the line, which is not the window that wrote it, and
    // it is offered the way out at once. The offer counts no start.
    assert!(matches!(start(&w, &programs, NEW, 201, at(1_000)), Begin::Normal));
    assert!(matches!(start(&w, &programs, NEW, 250, at(1_400)), Begin::Normal));
    programs.end(250);
    let counted = launch_record::read_at(&w.launches());
    assert_eq!((counted.trying.as_deref(), counted.attempts, counted.pid), (Some(launch_record::token(NEW).as_str()), 1, 201), "the second window was no start of the build and was no offer");
    programs.end(201);
    assert!(matches!(start(&w, &programs, NEW, 202, at(6_000)), Begin::Normal));
    programs.end(202);
    programs.begin(202, at(6_900));
    let counted = launch_record::read_at(&w.launches());
    assert_eq!((counted.attempts, counted.pid), (launch_record::FAILED_STARTS, 202));
    assert!(matches!(start(&w, &programs, NEW, 203, at(9_000)), Begin::Offer(Offer { failed: launch_record::FAILED_STARTS })), "a number that a program took within the second of the line hides no failed start");
    assert_eq!(launch_record::read_at(&w.launches()), counted, "the offer counts no start");

    // 5. The way back is taken from the offer: the build before is current and is started with its record of starts as that of a build that was not seen to work, so that its own starts are counted. Nothing in the folders
    // of the builds is touched. The window of the build before works, and the note of the version that was begun stays, so that the build before does not begin the same restart by itself.
    let back = find_folders(&install, &install.exe(NEW).unwrap(), &facts_of(NEW), &ask).expect("a way back to the build before");
    assert_eq!(back.version, OLD);
    let started = Cell::new(0);
    let start_stub = |install: &Install| {
        assert_eq!(install.current().as_deref(), Some(OLD), "the pointer is written before the build is started");
        assert_eq!(launch_record::read_at(&w.launches()).healthy, None, "and the build is not named as one that works until a window of it has");
        started.set(started.get() + 1);
        Ok(())
    };
    go_recorded(&back, &|_: &Path| panic!("a Windows opens no app"), &start_stub, &w.launches()).expect("gone back");
    assert_eq!((started.get(), both(&install)), (1, named(OLD, NEW)));
    assert_eq!(update_tried::read_at(&w.tried()).as_deref(), Some(NEW));
    assert!(matches!(start(&w, &programs, OLD, 301, at(12_000)), Begin::Normal));
    launch_record::healthy_at(&w.launches(), OLD);
    update_tried::reached_at(&w.tried(), OLD);
    assert_eq!(launch_record::read_at(&w.launches()), Record { healthy: Some(launch_record::token(OLD)), ..Record::default() });
    assert_eq!(update_tried::read_at(&w.tried()).as_deref(), Some(NEW), "the note of the other version is not taken out by a window of this one");

    // 6. The person presses the update again. The build is beside the others from the first unpack and is not unpacked again, whatever the zip says now; it is chosen, and a window of it works this time.
    let kept = snapshot(&moved.join(NEW));
    put_beside(&install, NEW, &w.zip).expect("a build that is kept is chosen and not put again");
    assert_eq!(snapshot(&moved.join(NEW)), kept, "the folder of the build is what the first unpack made of it, to the byte");
    check(&install, NEW, 7, |_| Ok(Said { version: NEW.to_string(), wire: 7 })).expect("the build answers for itself");
    begin_restart(&install, NEW).unwrap();
    assert_eq!(both(&install), named(NEW, OLD));
    update_tried::mark_at(&w.tried(), NEW);
    assert!(matches!(start(&w, &programs, NEW, 401, at(20_000)), Begin::Normal));
    launch_record::healthy_at(&w.launches(), NEW);
    update_tried::reached_at(&w.tried(), NEW);
    assert_eq!(update_tried::read_at(&w.tried()), None, "a window of the new build has worked, and the note is out");
    assert_eq!(launch_record::read_at(&w.launches()), Record { healthy: Some(launch_record::token(NEW)), ..Record::default() });

    // Through all of it the folder of the old build and what the person made were never written, and no folder of a try is left beside the builds.
    assert_eq!(snapshot(&moved.join(OLD)), old_build);
    assert_eq!(w.person_files(), person);
    let names: Vec<String> = std::fs::read_dir(&moved).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    assert!(names.iter().all(|name| !name.starts_with(win_install::STAGE)), "{names:?}");
}

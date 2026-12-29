//! The way out of a start that failed, on the layout of a Windows install and with nothing run: one computer of the test's own, and the real pieces of the way out on it, from the line that a start leaves
//! (`launch_record`) to the build that the next start is (`back`, `safe`).
//!
//! The computer is a folder of the test's: the folders of two builds with a stand-in for each program, a stand-in for the small program `cursio-launch.exe` beside them, the two pointers, and a data folder
//! of its own that holds the record of the starts. A stand-in is a text file that no system can run, so that a start by mistake would run nothing, and the code under test is given only ways of starting
//! that WRITE DOWN the command they are given (`Launch`) and start nothing.
//!
//! What this simulated boundary does not show:
//! - A start is a `Command` that is read back: its program, its words, its folder and what was set or taken away in its environment. What `CreateProcess` is asked besides (the flags of `os_exec::quiet`: no
//!   console window and a group of its own; the handles that a child inherits) cannot be read back from a `Command` and is not checked here, nor is whether Windows can run the file at all.
//! - The small program is never started. What it does with `current` is its own planning (`release/windows/cursio_launch.rs`, tested there); here the build that the next start is comes from
//!   `Install::current`, which reads a pointer a little more strictly than the small program does, and the difference is not tested.
//! - The processes of the computer are a table that the test keeps: which numbers are there, and when each began, is what the test says. What the system says of a number is asked only by the one test that
//!   asks it of the test's own process (Windows only).
//! - A program that is asked what it is (`--resume-formats`) answers from a closure of the test: the real question runs the earlier program, and is not made.
//! - The card is a closure that gives the person's choice: what it draws, and how a window of a process of its own ends with a number, are not shown.
//! - The twenty seconds after which a window counts as working are not waited for: the test says that the window worked (`healthy_at`), or that its process ended before.
//! - The locking and replacing of files by a setup or an update, and the claim that a second window waits for (`open_door`), are another part's and are not modelled.

use super::back::{self, Formats, Held, Layout};
use super::choice::{self, Chosen, Facts};
use super::{Then, Ways, offer_with, safe};
use crate::launch_record::{self, Begin, Record};
use crate::os_process::Pid;
use crate::testkit::scratch::Scratch;
use crate::win_install::{self, Install, beside};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

mod story;

/// The build that is current and whose starts fail, and the one before it.
const NEW: &str = "0.1.0-alpha.14";
const OLD: &str = "0.1.0-alpha.13";

/// Folders with spaces, a bracket and letters of other alphabets in their names (u, i, c, o, e with marks, and three letters of Japanese), as a person's own may be.
const UNICODE_FOLDER: &str = "Cursio \u{fc}n\u{ef} \u{e7}\u{f6}d\u{e9} \u{65e5}\u{672c}\u{8a9e} (x86)";

/// The time that a test says it is when it plans a safe start: a second of 2026.
const THEN: u64 = 1_797_552_543;

/// The build that a version is, as the record of starts keeps it.
fn build_of(version: &str) -> String {
    format!("build-{version}")
}

/// What the program of `version` says when it is asked what it is (`--resume-formats`).
fn says(version: &str, wire: u32, layout: Option<u32>) -> String {
    serde_json::json!({ "format": 0, "wire": wire, "state_version": layout, "version": version, "build": build_of(version) }).to_string()
}

/// What this computer says of the build `ours` that runs.
fn our_facts(ours: &str, layout: Layout, held: Held) -> back::Facts {
    back::Facts { ours: Formats { version: ours.to_string(), wire: 7, layout: Some(1) }, layout, held }
}

/// A file where a program would be: text that says what it is and that no system can run, so that a start of it by mistake would run nothing. These tests start no program.
fn stand_in(path: &Path) {
    std::fs::create_dir_all(path.parent().expect("a folder to put it in")).unwrap();
    std::fs::write(path, "a stand-in for a program of a test: it is never run\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        // A Unix asks of a program that it can be run, as the look at the earlier build does (`back::plain_program`).
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

/// A command that was made ready, as it is read back: nothing of it was run.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Launch {
    program: PathBuf,
    args: Vec<OsString>,
    /// The folder that it was asked to start in: none is the folder of the process that starts it.
    cwd: Option<PathBuf>,
    /// What was set (`Some`) or taken away (`None`) in its environment, by name.
    env: Vec<(OsString, Option<OsString>)>,
}

fn launch_of(command: &Command) -> Launch {
    Launch {
        program: PathBuf::from(command.get_program()),
        args: command.get_args().map(OsString::from).collect(),
        cwd: command.get_current_dir().map(Path::to_path_buf),
        env: command.get_envs().map(|(name, value)| (name.to_os_string(), value.map(OsString::from))).collect(),
    }
}

/// The environment of a launch as words, by name.
fn env_of(launch: &Launch) -> BTreeMap<String, Option<String>> {
    launch.env.iter().map(|(name, value)| (name.to_string_lossy().into_owned(), value.as_ref().map(|value| value.to_string_lossy().into_owned()))).collect()
}

/// A computer of the test's own: the folders of the builds, the data folder with the record of the starts, and a temporary folder.
struct Computer {
    dir: Scratch,
    install: Install,
    data: PathBuf,
}

impl Computer {
    /// Both builds kept, each with its program, the small program beside them, `current` naming the new build (the one whose starts fail) and `previous` the earlier one. The folders of the install are
    /// `under` the test's own folder, one inside the other; the data folder and the temporary folder stand beside them, and no start is written down yet.
    fn new(name: &str, under: &[&str]) -> Computer {
        let dir = Scratch::new(name);
        dir.create();
        let root = under.iter().fold(dir.path().to_path_buf(), |path, part| path.join(part));
        let install = Install::at(root);
        for version in [OLD, NEW] {
            stand_in(&install.exe(version).expect("a name for a build's folder"));
        }
        stand_in(&install.stub());
        let data = dir.path().join("data");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::create_dir_all(dir.path().join("temp")).unwrap();
        let computer = Computer { dir, install, data };
        computer.point(win_install::CURRENT, NEW);
        computer.point(win_install::PREVIOUS, OLD);
        computer
    }

    fn point(&self, pointer: &str, version: &str) {
        std::fs::write(self.install.root().join(pointer), win_install::pointer_text(version).expect("a build's name")).unwrap();
    }

    /// The program of the build that fails: what runs while a start is held back.
    fn running(&self) -> PathBuf {
        self.install.exe(NEW).expect("a build's name")
    }

    /// Where a safe start makes its folder.
    fn temp(&self) -> PathBuf {
        self.dir.path().join("temp")
    }

    fn record_file(&self) -> PathBuf {
        self.data.join("launches")
    }

    fn record(&self) -> Record {
        launch_record::read_at(&self.record_file())
    }

    /// The start of `version` by the process `pid`, as a window begins one before it loads anything: the record is asked, and written where the start is counted.
    fn begin(&self, version: &str, pid: Pid, runs: impl Fn(Pid) -> bool) -> Begin {
        crate::testkit::launch_record::begin_at(&self.record_file(), &build_of(version), pid, runs)
    }

    /// The window of `pid` has stood for the time and its program still turns: the build is written down as working, if this very process wrote its start (a start that was not counted is not told).
    fn works(&self, version: &str, pid: Pid) {
        if self.record().pid == pid {
            launch_record::healthy_at(&self.record_file(), &build_of(version));
        }
    }
}

/// What the small program is told to do, as the way back starts it: run from its own folder, with no word and nothing in its environment changed.
fn stub_launch(c: &Computer) -> Launch {
    Launch { program: c.install.stub(), args: Vec::new(), cwd: Some(c.install.root().to_path_buf()), env: Vec::new() }
}

/// The processes of a computer of the test's own: the numbers that are there, and when each began (the time since 1970, to the tick). What the system answers of a number is what this says.
#[derive(Default)]
struct Table {
    there: RefCell<BTreeSet<Pid>>,
    began: RefCell<BTreeMap<Pid, Duration>>,
}

impl Table {
    fn begin(&self, pid: Pid) {
        self.there.borrow_mut().insert(pid);
    }

    fn end(&self, pid: Pid) {
        self.there.borrow_mut().remove(&pid);
    }

    fn runs(&self, pid: Pid) -> bool {
        self.there.borrow().contains(&pid)
    }
}

/// What the offer asks of the world outside it, answered by the test: the choices of the person (one for each card), the earlier build that its program says it is, and what the small program and the safe
/// start do when they are started. Every start is written down and none is made.
struct Offering<'a> {
    c: &'a Computer,
    /// The program of the process that holds its start back, and the version that it says it is.
    running: PathBuf,
    ours: &'static str,
    choices: RefCell<VecDeque<Chosen>>,
    cards: RefCell<Vec<Facts>>,
    launches: RefCell<Vec<Launch>>,
    /// What the earlier build's program answers to `--resume-formats`.
    earlier: Result<String, String>,
    /// What starting the small program comes to: it is, or the words that it fails with.
    stub: Result<(), String>,
    /// What starting the safe window comes to: it is, or the kind of failure that the system gives.
    safe: Result<(), std::io::ErrorKind>,
}

impl<'a> Offering<'a> {
    /// The offer of the process that runs the program of `version`, where the person chooses `choices` one after the other, the earlier build says it is the one that `previous` names, and both starts work.
    fn new(c: &'a Computer, version: &'static str, choices: &[Chosen]) -> Offering<'a> {
        Offering {
            c,
            running: c.install.exe(version).expect("a build's name"),
            ours: version,
            choices: RefCell::new(choices.iter().copied().collect()),
            cards: RefCell::default(),
            launches: RefCell::default(),
            earlier: Ok(says(OLD, 7, Some(1))),
            stub: Ok(()),
            safe: Ok(()),
        }
    }

    /// The offer for a start whose last `failed` starts did not work, to its end.
    fn run(&self, failed: u32) -> Then {
        let show = |facts: &Facts| -> Chosen {
            self.cards.borrow_mut().push(facts.clone());
            self.choices.borrow_mut().pop_front().expect("a card was shown that the person had no choice for")
        };
        let find = || back::find_folders(&self.c.install, &self.running, &our_facts(self.ours, Layout::Version(1), Held::Maybe), &|_: &Path| self.earlier.clone()).ok();
        let start = |install: &Install| -> Result<(), String> {
            self.launches.borrow_mut().push(launch_of(&beside::start_command(install)));
            self.stub.clone()
        };
        let go = |back: &back::Back| back::go_recorded(back, &|_: &Path| panic!("a Windows opens no app"), &start, &self.c.record_file());
        let safe = || {
            let record = |command: &mut Command| -> std::io::Result<()> {
                self.launches.borrow_mut().push(launch_of(command));
                self.safe.map_err(std::io::Error::from)
            };
            safe::start_in(&self.running, &self.c.temp(), 4242, SystemTime::UNIX_EPOCH + Duration::from_secs(THEN), false, &record)
        };
        offer_with(launch_record::Offer { failed }, &Ways { show: &show, find: &find, go: &go, safe: &safe })
    }
}

#[test]
fn the_safe_start_is_this_program_alone_on_a_folder_of_its_own_and_nothing_is_started() {
    let c = Computer::new("start-safe-plan", &["Cursio"]);
    let launched = RefCell::new(Vec::new());
    let record = |command: &mut Command| -> std::io::Result<()> {
        launched.borrow_mut().push(launch_of(command));
        Ok(())
    };
    let exe = c.running();
    safe::start_in(&exe, &c.temp(), 4242, SystemTime::UNIX_EPOCH + Duration::from_secs(THEN), true, &record).expect("the start is planned");
    let launched = launched.into_inner();
    assert_eq!(launched.len(), 1, "one program is to be started");
    let safe_start = &launched[0];
    let scratch = c.temp().join(format!("cursio-safe-4242-{THEN}"));
    assert_eq!(safe_start.program, exe, "the program is the build that runs, by its own file");
    assert_ne!(safe_start.program, c.install.stub(), "and never the small program, which would start whatever `current` names");
    assert!(safe_start.args.is_empty(), "no word is on its line, so that no name of a folder is spliced into one: {:?}", safe_start.args);
    assert_eq!(
        env_of(safe_start),
        BTreeMap::from([
            ("CURSIO_HOME".to_string(), Some(scratch.to_string_lossy().into_owned())),
            ("CURSIO_SAFE".to_string(), Some("1".to_string())),
            ("CURSIO_PERSIST".to_string(), Some("0".to_string())),
            ("CURSIO_RECOVERY".to_string(), Some("safe".to_string())),
            // The offer's own line is for the card and not for the program that comes after it: it is taken away, or the safe window would be a card.
            (choice::VAR.to_string(), None),
        ])
    );
    assert!(scratch.is_dir(), "the folder is made before the program is started");
    assert!(scratch.join("welcomed").is_file(), "a person who was welcomed is told so in it");
    assert_eq!(std::fs::read_dir(&scratch).unwrap().count(), 1, "and nothing else is in it: none of the person's files");
}

#[test]
fn a_safe_start_that_cannot_be_started_leaves_no_folder_and_says_what_went_wrong() {
    let c = Computer::new("start-safe-fails", &["Cursio"]);
    for (kind, words) in [(std::io::ErrorKind::NotFound, "Cursio was not found"), (std::io::ErrorKind::PermissionDenied, "Cursio did not start")] {
        let refused = |_: &mut Command| -> std::io::Result<()> { Err(std::io::Error::from(kind)) };
        let why = safe::start_in(&c.running(), &c.temp(), 4242, SystemTime::UNIX_EPOCH + Duration::from_secs(THEN), false, &refused).expect_err("not started");
        assert!(why.contains(words), "{kind:?}: {why}");
        assert_eq!(std::fs::read_dir(c.temp()).unwrap().count(), 0, "{kind:?}: the folder that was made for the start that did not happen is taken away");
    }
}

#[test]
fn the_small_program_is_started_from_its_folder_with_no_word_and_a_missing_one_is_said_and_starts_nothing() {
    let c = Computer::new("start-stub", &["Cursio"]);
    let command = beside::start_command(&c.install);
    assert_eq!(launch_of(&command), stub_launch(&c));
    assert_eq!(c.install.stub().file_name().and_then(|name| name.to_str()), Some("cursio-launch.exe"));
    // The file is gone: the start looks for it before it starts anything, and says what to do. (It is only called with no stand-in there, so that nothing could be run by it.)
    std::fs::remove_file(c.install.stub()).unwrap();
    let why = beside::start(&c.install).expect_err("no small program, no start");
    assert!(why.contains("cursio-launch.exe") && why.contains("setup"), "{why}");
}

#[test]
fn an_earlier_build_is_known_by_what_its_program_says_and_never_by_the_name_of_its_folder() {
    let c = Computer::new("start-identity", &["Cursio"]);
    let facts = our_facts(NEW, Layout::Version(1), Held::Maybe);
    let find = |answer: Result<String, String>| back::find_folders(&c.install, &c.running(), &facts, &|_: &Path| answer.clone());
    let found = find(Ok(says(OLD, 7, Some(1)))).expect("the folder that `previous` names holds a program that says it is that build");
    assert_eq!(found.version, OLD);
    let layout_not_said = format!(r#"{{"version":"{OLD}","wire":7}}"#);
    for (answer, why) in [
        (Ok(says(NEW, 7, Some(1))), "a folder named for the earlier build whose program says it is this one"),
        (Ok(says("0.1.0-alpha.15", 7, Some(1))), "one whose program says it is a newer one"),
        (Ok(says("0.1.0-alpha.12", 7, Some(1))), "one whose program says it is another earlier one"),
        (Ok(r#"{"wire":7,"state_version":1}"#.to_string()), "a program that says no version at all"),
        (Ok(r#"{"version":"","wire":7,"state_version":1}"#.to_string()), "a program that says an empty one"),
        (Ok(layout_not_said), "a program that says its version and not which layout of the saved tabs it reads"),
        (Ok("hello".to_string()), "words that are no answer"),
        (Ok("[1, 2]".to_string()), "a list, which would be read field by field"),
        (Err("it did not answer".to_string()), "a program that cannot say, as a build from before the question was asked cannot"),
    ] {
        assert!(find(answer).is_err(), "{why} is no way back");
    }
}

#[test]
fn an_earlier_build_whose_program_is_missing_or_whose_pointer_names_no_folder_is_no_way_back_and_nothing_is_asked() {
    let facts = our_facts(NEW, Layout::Version(1), Held::Maybe);
    let asked = Cell::new(0);
    let ask = |_: &Path| -> Result<String, String> {
        asked.set(asked.get() + 1);
        Ok(says(OLD, 7, Some(1)))
    };
    let nothing = |c: &Computer, words: &str| {
        let why = back::find_folders(&c.install, &c.running(), &facts, &ask).err().unwrap_or_else(|| panic!("{words}: a way back was found"));
        assert!(why.contains("no earlier build"), "{words}: {why}");
    };
    let c = Computer::new("start-no-program", &["Cursio"]);
    std::fs::remove_file(c.install.exe(OLD).unwrap()).unwrap();
    nothing(&c, "the earlier build's program is gone and its folder is left");
    let c = Computer::new("start-program-is-folder", &["Cursio"]);
    std::fs::remove_file(c.install.exe(OLD).unwrap()).unwrap();
    std::fs::create_dir(c.install.exe(OLD).unwrap()).unwrap();
    nothing(&c, "what is called the program is a folder");
    let c = Computer::new("start-folder-gone", &["Cursio"]);
    std::fs::remove_dir_all(c.install.root().join(OLD)).unwrap();
    nothing(&c, "the earlier build's whole folder is gone");
    let c = Computer::new("start-no-pointer", &["Cursio"]);
    std::fs::remove_file(c.install.root().join(win_install::PREVIOUS)).unwrap();
    nothing(&c, "no build is kept at all");
    let c = Computer::new("start-pointer-is-this", &["Cursio"]);
    c.point(win_install::PREVIOUS, NEW);
    nothing(&c, "`previous` names the build that runs: going back to it is no way back");
    // Pointers that name a place and not a build's folder, or are not a name at all: none of them leads out of the folders of the builds, and each says "no build".
    let not_a_name: [&[u8]; 12] = [
        b"..\\Cursio\\0.1.0-alpha.13\r\n",
        b"C:\\Windows\\System32\r\n",
        b"\\\\server\\share\\Cursio\r\n",
        b"0.1.0-alpha.13/..\r\n",
        b"0.1.0-alpha.13.\r\n",
        b"NUL\r\n",
        b"con.txt\r\n",
        b"0.1.0-alpha.13 and more words\r\n",
        b"\xFF\xFE0\0.\0\r\0\n\0",
        b"\0",
        b"\r\n",
        b"   \r\n",
    ];
    for bytes in not_a_name {
        let c = Computer::new("start-bad-pointer", &["Cursio"]);
        std::fs::write(c.install.root().join(win_install::PREVIOUS), bytes).unwrap();
        nothing(&c, &format!("a pointer that says {bytes:?}"));
    }
    assert_eq!(asked.get(), 0, "no program is run to find any of this out");
}

#[test]
fn a_path_with_spaces_and_letters_of_other_alphabets_is_kept_as_it_is_all_the_way_through() {
    let c = Computer::new("start-unicode", &[UNICODE_FOLDER, "Programs", "Cursio"]);
    assert!(c.install.root().to_string_lossy().contains("(x86)"));
    assert_eq!(win_install::version_that_runs(c.install.root(), &c.running()).as_deref(), Some(NEW), "the build that runs is known by the folder its program is in");
    let shouted = PathBuf::from(c.install.root().to_string_lossy().to_uppercase());
    assert_eq!(win_install::version_that_runs(&shouted, &c.running()).as_deref(), Some(NEW), "the same folder written in capitals is the same folder, as Windows has it");
    let found = back::find_folders(&c.install, &c.running(), &our_facts(NEW, Layout::Version(1), Held::Maybe), &|_: &Path| Ok(says(OLD, 7, Some(1)))).expect("a way back");
    let launches = RefCell::new(Vec::new());
    let start = |install: &Install| -> Result<(), String> {
        launches.borrow_mut().push(launch_of(&beside::start_command(install)));
        Ok(())
    };
    back::go_with(&found, &|_: &Path| panic!("a Windows opens no app"), &start).expect("gone back");
    assert_eq!(std::fs::read(c.install.root().join(win_install::CURRENT)).unwrap(), format!("{OLD}\r\n").into_bytes(), "the pointer is one line, with the line end that Windows tools write");
    assert_eq!((c.install.current().as_deref(), c.install.previous().as_deref()), (Some(OLD), Some(NEW)));
    assert_eq!(launches.into_inner(), vec![stub_launch(&c)], "the small program is named by its whole path, and started in the folder with that name");
    // A safe start under a temporary folder of the same kind.
    let base = c.dir.path().join(format!("temp {UNICODE_FOLDER}"));
    std::fs::create_dir_all(&base).unwrap();
    let launched = RefCell::new(Vec::new());
    let record = |command: &mut Command| -> std::io::Result<()> {
        launched.borrow_mut().push(launch_of(command));
        Ok(())
    };
    let exe = c.install.exe(OLD).unwrap();
    safe::start_in(&exe, &base, 4242, SystemTime::UNIX_EPOCH + Duration::from_secs(THEN), false, &record).expect("planned");
    let launched = launched.into_inner();
    assert_eq!(launched[0].program, exe);
    let home = base.join(format!("cursio-safe-4242-{THEN}"));
    assert!(home.is_dir());
    assert_eq!(launched[0].env.iter().find(|(name, _)| name == "CURSIO_HOME").and_then(|(_, value)| value.clone()), Some(home.into_os_string()), "the folder is named to the program as it is, not as words");
}

#[test]
fn what_the_way_out_starts_is_named_by_whole_paths_and_asks_nothing_of_the_folder_the_failed_start_ran_in() {
    let c = Computer::new("start-folder", &["Cursio"]);
    let stub = launch_of(&beside::start_command(&c.install));
    assert!(stub.program.is_absolute());
    assert!(stub.cwd.as_deref().is_some_and(Path::is_absolute), "the small program is started in its own folder, wherever the failed start was");
    let launched = RefCell::new(Vec::new());
    let record = |command: &mut Command| -> std::io::Result<()> {
        launched.borrow_mut().push(launch_of(command));
        Ok(())
    };
    safe::start_in(&c.running(), &c.temp(), 4242, SystemTime::UNIX_EPOCH + Duration::from_secs(THEN), false, &record).expect("planned");
    let launched = launched.into_inner();
    assert!(launched[0].program.is_absolute());
    assert_eq!(launched[0].cwd, None, "the safe start asks for no folder: it begins where the failed start was, and no word or variable of it is a short path");
    let env = env_of(&launched[0]);
    assert!(Path::new(env["CURSIO_HOME"].as_deref().expect("a home")).is_absolute());
}

#[test]
fn going_back_where_the_small_program_is_missing_says_so_and_leaves_both_pointers_as_they_were() {
    let c = Computer::new("start-no-stub", &["Cursio"]);
    let found = back::find_folders(&c.install, &c.running(), &our_facts(NEW, Layout::Version(1), Held::Maybe), &|_: &Path| Ok(says(OLD, 7, Some(1)))).expect("a way back");
    std::fs::remove_file(c.install.stub()).unwrap();
    // The real start of the small program: it looks for the file before it starts anything, and none is there, so none is started.
    let why = back::go_with(&found, &|_: &Path| panic!("a Windows opens no app"), &beside::start).expect_err("not started");
    assert!(why.contains("cursio-launch.exe is not beside the builds") && why.contains("earlier version was not started"), "{why}");
    assert_eq!((c.install.current().as_deref(), c.install.previous().as_deref()), (Some(NEW), Some(OLD)), "nothing is left changed behind a card that says it was not done");
}

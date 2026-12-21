//! The window's way back told over the folder that a setup leaves (`setup_model`: a PC in memory, no setup, registry, installation or shell is run), where the setup was cut off after it kept the way back and before it
//! wrote the pointer, so that `previous` names the build that runs and keeps the build before it on its second line, and the way back that the window is offered is the one that the cut recovered. The pointers and
//! the programs of that PC are copied to a real disk, below a folder with the letters of a Cyrillic name in it, and what the window does when it goes back is the real code (`recovery::back`): a start of the earlier
//! build that fails while a program holds a pointer, so that the pointers cannot be put back as they were, and a pointer that a program holds on the press and on the press that comes again. What is asked of each: the build
//! that ran and the earlier one are named by the pointers (a later update removes only what no pointer names), every build is whole and in its place, and the way back is offered again once the program lets go.
//! A pointer that a program holds is a folder at its place with the file beside it, which refuses the write on every system and gives the file back when the program lets go.

use super::setup_model::{Ended, Iss, Machine, Setup, Uninstaller, named_by};
use super::{read, unix};
use crate::recovery::back::{Back, Facts, Formats, Held, Layout, find_folders, go_with};
use crate::testkit::scratch::Scratch;
use crate::win_install::{CURRENT, EXE, Install, PREVIOUS};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};

const SCRIPT: &str = "release/windows/cursio.iss";
const V1: &str = "0.1.0-alpha.1";
const V2: &str = "0.1.0-alpha.2";
const V3: &str = "0.1.0-alpha.3";

/// The account of the PC: a space and the letters of a Cyrillic name in it.
const PROFILE: &str = "C:\\Users\\\u{410}\u{43d}\u{43d}\u{430} \u{41b}\u{438}";

fn iss(version: &str) -> Iss {
    Iss::read(&unix(&read(SCRIPT)), version)
}

/// What a build says to `--resume-formats`, as a line: the version of its folder (a program that is bytes is never run).
fn ask(program: &Path) -> Result<String, String> {
    let folder = program.parent().and_then(Path::file_name).and_then(std::ffi::OsStr::to_str).unwrap_or_default();
    Ok(format!(r#"{{"format":1,"wire":7,"version":"{folder}","build":"a build of the test","state_version":1}}"#))
}

fn facts_of(version: &str) -> Facts {
    Facts { ours: Formats { version: version.to_string(), wire: 7, layout: Some(1) }, layout: Layout::Version(1), held: Held::Nothing }
}

/// A program that can be run, as the disk of a person says of one where a disk has modes: what `find_folders` asks of the program that it offers.
#[cfg(unix)]
fn runnable(program: &Path) {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(program, std::fs::Permissions::from_mode(0o755)).expect("a mode for a program of the copy");
}

#[cfg(not(unix))]
fn runnable(_program: &Path) {}

/// The PC after a setup of each of V1 and V2, and a setup of V3 that was cut off right after it kept the way back and before it wrote the pointer: `current` names V2, `previous` names V2 and keeps V1 on its
/// second line, and the folder of V3 is whole and named by no pointer.
fn cut_pc(when: Uninstaller) -> Machine {
    let mut pc = Machine::person(PROFILE);
    for version in [V1, V2] {
        let iss = iss(version);
        assert_eq!(Setup::new(&iss, &pc).writing_the_uninstaller(when).run(&mut pc, None), Ended::Whole, "{when:?}: {version}");
    }
    let iss = iss(V3);
    let setup = Setup::new(&iss, &pc).writing_the_uninstaller(when).with_the_calls_apart();
    let at = setup.labels().iter().position(|label| label == "call KeepPrevious").expect("a step that keeps the way back") + 1;
    assert_eq!(setup.run(&mut pc, Some(at)), Ended::Killed(at), "{when:?}");
    let app = pc.app();
    assert_eq!(named_by(&pc, &app, CURRENT).as_deref(), Some(V2), "{when:?}");
    assert_eq!(pc.text(&format!(r"{app}\previous")), Some(format!("{V2}\r\n{V1}\r\n")), "{when:?}: the cut kept the build before on the second line");
    pc
}

/// The pointers and the programs of the install of the PC, copied to a folder of a real disk.
struct Disk {
    _scratch: Scratch,
    install: Install,
}

fn disk(pc: &Machine) -> Disk {
    let scratch = Scratch::new("setup-model-back");
    let leaf = PROFILE.rsplit('\\').next().expect("the last part of the profile");
    let root = scratch.create().join(leaf).join("Cursio");
    pc.write_under(&pc.app(), &root, |relative| relative == CURRENT || relative == PREVIOUS || relative.ends_with(r"\cursio.exe"));
    for entry in std::fs::read_dir(&root).expect("the copy of the install").flatten() {
        let program = entry.path().join(EXE);
        if program.is_file() {
            runnable(&program);
        }
    }
    assert!(root.to_string_lossy().contains('\u{410}'), "the install is below a folder with a Cyrillic name: {}", root.display());
    Disk { install: Install::at(root), _scratch: scratch }
}

/// What the window of the build `here` is offered: a way back, or the words of the refusal.
fn look(disk: &Disk, here: &str) -> Result<Back, String> {
    let running = disk.install.exe(here).expect("a build is a name for a folder");
    find_folders(&disk.install, &running, &facts_of(here), &ask)
}

fn pointers(disk: &Disk) -> (Option<String>, Option<String>) {
    (disk.install.current(), disk.install.previous())
}

fn named(current: &str, previous: &str) -> (Option<String>, Option<String>) {
    (Some(current.to_string()), Some(previous.to_string()))
}

fn bytes(disk: &Disk, pointer: &str) -> Option<Vec<u8>> {
    std::fs::read(disk.install.root().join(pointer)).ok()
}

/// Every build is whole and in its place, as the PC has it: nothing was taken away or written over by what was tried.
fn assert_whole(pc: &Machine, disk: &Disk, when: Uninstaller) {
    let app = pc.app();
    assert_eq!(disk.install.versions().len(), 3, "{when:?}: every build has its program");
    for version in [V1, V2, V3] {
        let program = disk.install.exe(version).expect("a build is a name for a folder");
        assert_eq!(std::fs::read(program).ok().as_deref(), pc.bytes(&format!(r"{app}\{version}\cursio.exe")), "{when:?}: {version}");
    }
}

/// A program that holds a pointer: what stands in the file cannot be replaced.
struct Hold {
    pointer: PathBuf,
    kept: PathBuf,
}

fn hold(disk: &Disk, name: &str) -> Hold {
    let (pointer, kept) = (disk.install.root().join(name), disk.install.root().join(format!("{name}.held")));
    std::fs::rename(&pointer, &kept).expect("the file waits beside the folder");
    std::fs::create_dir(&pointer).expect("a folder at the place of the file");
    Hold { pointer, kept }
}

impl Hold {
    /// The program lets go: the file is where it was, as it was.
    fn release(self) {
        std::fs::remove_dir(&self.pointer).expect("the folder goes");
        std::fs::rename(&self.kept, &self.pointer).expect("the file is back");
    }
}

#[test]
fn a_go_back_that_cannot_start_the_earlier_build_and_cannot_put_a_pointer_back_leaves_both_builds_named_after_a_cut_upgrade() {
    for when in [Uninstaller::AfterRegistry, Uninstaller::First] {
        let pc = cut_pc(when);
        let disk = disk(&pc);
        let back = look(&disk, V2).expect("the way back that the cut kept");
        assert_eq!(back.version, V1, "{when:?}");

        // The earlier build is made current and its start fails; while that is tried a program takes hold of `previous`, so that the pointers cannot be put back as they were.
        let held = RefCell::new(None);
        let why = go_with(&back, &|_: &Path| panic!("a Windows opens no app"), &|install: &Install| {
            assert_eq!(install.current().as_deref(), Some(V1), "{when:?}: the pointer is written before the build is started");
            *held.borrow_mut() = Some(hold(&disk, PREVIOUS));
            Err("cursio-launch.exe is not beside the builds".to_string())
        })
        .expect_err("not started");
        assert!(why.contains("earlier version was not started") && why.contains("cursio-launch.exe"), "{when:?}: {why}");
        held.take().expect("a program held the pointer").release();

        // The pointer stands on the earlier build, which is what starts next, and `previous` names the build that ran: neither is forgotten (an update removes only a build that no pointer names), the
        // program of each is whole, and no build was taken away. The window of the earlier build is not offered the later one as a way back (it is not an earlier version).
        assert_eq!(pointers(&disk), named(V1, V2), "{when:?}");
        assert_whole(&pc, &disk, when);
        assert!(look(&disk, V1).err().is_some_and(|why| why.contains("not an earlier version")), "{when:?}");
    }
}

#[test]
fn a_go_back_that_a_held_pointer_refuses_on_the_press_and_on_the_press_that_comes_again_changes_nothing_and_goes_through_once_the_program_lets_go() {
    for when in [Uninstaller::AfterRegistry, Uninstaller::First] {
        let pc = cut_pc(when);
        let disk = disk(&pc);
        let back = look(&disk, V2).expect("the way back that the cut kept");
        let (current, previous) = (bytes(&disk, CURRENT), bytes(&disk, PREVIOUS));

        // The pointer that decides what starts is held: the press is refused and so is the one that comes after it, and the earlier build is not started for either.
        let held = hold(&disk, CURRENT);
        for press in 1..=2 {
            let why = go_with(&back, &|_: &Path| panic!("a Windows opens no app"), &|_: &Install| panic!("a build is not started where its pointer was not written")).expect_err("not made current");
            assert!(why.contains("could not be made current"), "{when:?}, press {press}: {why}");
        }
        held.release();
        assert_eq!((bytes(&disk, CURRENT), bytes(&disk, PREVIOUS)), (current, previous), "{when:?}: a refused press writes nothing, and the way back that the cut kept stands");
        assert_eq!(pointers(&disk), named(V2, V1), "{when:?}: the build that ran is still the one that starts, and the way back is the one that the cut kept");
        assert_whole(&pc, &disk, when);

        // The press that comes after the program has let go is offered the same way back, and goes through.
        let again = look(&disk, V2).expect("offered again");
        assert_eq!(again.version, V1, "{when:?}");
        let started = Cell::new(0);
        go_with(&again, &|_: &Path| panic!("a Windows opens no app"), &|install: &Install| {
            assert_eq!(install.current().as_deref(), Some(V1), "{when:?}: the pointer is written before the build is started");
            started.set(started.get() + 1);
            Ok(())
        })
        .expect("gone back");
        assert_eq!((pointers(&disk), started.get()), (named(V1, V2), 1), "{when:?}");
        assert_whole(&pc, &disk, when);
    }
}

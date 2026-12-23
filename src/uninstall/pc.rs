//! Taking Cursio away from a PC: what the last button of `Remove Cursio` in Settings does once the steps have ended (`settings_ui/leave.rs`). A PC has no app to drag to the Trash, so the
//! button does one of two things, and which is read from how this copy came. A copy that Windows Setup put in `%LOCALAPPDATA%\Programs\Cursio` has the uninstaller that Setup left beside its
//! builds (`unins000.exe`): the button starts it, it asks once more and takes away what Setup put there. A copy that was unpacked from a zip has none: its folder goes to the Recycle Bin once
//! this program has ended. A folder that holds anything but what an install of Cursio holds is never moved (a zip that was unpacked into Downloads is the person's Downloads too): the button shows it.
//!
//! The move is made by a helper, a second run of this program (`cursio uninstall --recycle-after PID FOLDER`), which the window starts before it quits. It waits for the window to have ended and
//! for nothing else, looks at the folder again, moves it through `os_recycle` and says nothing, whatever comes of it: nobody is there to read what it would say, and a folder that could not be
//! moved stays where it was. A try that did not end is followed by another, and the folder is looked at again before that one too (`is_still_alone`). The helper is no script: no file is written for it.

use crate::os_recycle::Refused;
use crate::win_install as install;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The word after `uninstall` that makes this program the helper of the zip's last button: then the number of the program to wait for, and the folder to move.
pub const RECYCLE_AFTER: &str = "--recycle-after";

/// The uninstaller that Windows Setup (Inno Setup) leaves beside the builds: `{app}\unins000.exe`.
const UNINSTALLER: &str = "unins000.exe";

/// The text that the zip of a release holds beside its builds (`release/windows/package.ps1`).
const READ_ME: &str = "Read me first.txt";

/// The folder of the install that `exe` runs from: `<root>\<build>\cursio.exe` is in `<root>`, which holds the folders of the builds (`win_install`). None for a program that is not in
/// one (a build that is run from where it was made).
pub fn install_root(exe: &Path) -> Option<PathBuf> {
    let root = exe.parent()?.parent()?;
    install::version_that_runs(root, exe).map(|_| root.to_path_buf())
}

/// One thing in the folder of an install: its name, and whether it is the folder of a build, which is a folder that holds the program (`win_install::EXE`). A name that a build could have
/// is no proof of one: any plain word, and any file of the person's with no more in its name than a build's has, is spelt as well as a build is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub build: bool,
    pub plain: bool,
}

/// Whether `path` is a link: a symbolic link, or on Windows a junction, which `std` reads as one. The link is not followed, and a place that cannot be looked at is not taken for one.
fn is_a_link(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink())
}

/// The zip helper moves the entire tree. A build may also contain someone's files
/// beside the program or inside remote. Check both levels of release/windows/package.ps1
/// on every look, without following links or treating an incomplete listing as proof.
fn only_build_files(folder: &Path) -> bool {
    let Ok(mut entries) = std::fs::read_dir(folder) else { return false };
    let mut program = false;
    let known = entries.all(|entry| {
        let Ok(entry) = entry else { return false };
        let Ok(kind) = entry.file_type() else { return false };
        let name = entry.file_name();
        let Some(name) = name.to_str() else { return false };
        if kind.is_dir() && name.eq_ignore_ascii_case("remote") {
            let Ok(mut helpers) = std::fs::read_dir(entry.path()) else { return false };
            return helpers.all(|helper| {
                let Ok(helper) = helper else { return false };
                let name = helper.file_name();
                let Some(name) = name.to_str() else { return false };
                helper.file_type().is_ok_and(|kind| kind.is_file())
                    && ["cursio-linux-x86_64", "cursio-linux-aarch64"].iter().any(|known| name.eq_ignore_ascii_case(known))
            });
        }
        if !kind.is_file() {
            return false;
        }
        if name.eq_ignore_ascii_case(install::EXE) {
            program = true;
            return true;
        }
        [install::STAMP, "LICENSE", "NOTICES.md", "THIRD-PARTY-LICENSES.txt"].iter().any(|known| name.eq_ignore_ascii_case(known))
    });
    known && program
}

/// What is in `root`, as the folder shows it: none where it cannot be read. A link in it is no folder of a build, though it leads to a folder that holds a program of a build's name: where it leads is not this
/// folder's own, so the folder that has one is no folder of Cursio's alone (`leaving`).
pub fn entries_in(root: &Path) -> Vec<Entry> {
    read_entries(root).unwrap_or_default()
}

/// A partial listing cannot prove the remaining folder is safe to recycle.
fn read_entries(root: &Path) -> std::io::Result<Vec<Entry>> {
    std::fs::read_dir(root)?
        .map(|entry| {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let kind = entry.file_type()?;
            let lower = name.to_ascii_lowercase();
            let version = lower.strip_prefix(install::STAGE).unwrap_or(&lower);
            let build = kind.is_dir() && install::is_version(version) && only_build_files(&entry.path());
            Ok(Entry { name, build, plain: kind.is_file() })
        })
        .collect()
}

/// Whether `entry` is something that an install of Cursio puts in its folder: the folder of a build, the pointers and the launchers that stand beside the builds (`win_install`), the text of
/// the zip, what Windows Setup keeps (`unins000.exe` and `unins000.dat`, and `unins000.msg` where a setup had a message), and the folder that an update opens a zip in. Names are read as
/// Windows reads them, with no regard to case.
fn is_ours(entry: &Entry) -> bool {
    let name = entry.name.as_str();
    let setup = name
        .to_lowercase()
        .strip_prefix("unins")
        .and_then(|rest| rest.split_once('.'))
        .is_some_and(|(number, kind)| number.len() == 3 && number.bytes().all(|digit| digit.is_ascii_digit()) && matches!(kind, "exe" | "dat" | "msg"));
    let beside_the_builds = [install::CURRENT, install::PREVIOUS, install::LAUNCHER, install::STUB, READ_ME].iter().any(|ours| name.eq_ignore_ascii_case(ours));
    entry.build || (entry.plain && (beside_the_builds || setup))
}

/// What the one button at the foot of the sheet does on a PC.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Leaving {
    /// Windows Setup put this copy here: its uninstaller (the path of the file) is started, asks once more, and takes it away.
    Setup(PathBuf),
    /// This copy was unpacked from a zip into a folder that holds nothing else: the folder goes to the Recycle Bin once the program has ended.
    Folder(PathBuf),
    /// The folder holds more than an install of Cursio holds (or is a whole drive): nothing here moves it, and the button shows it.
    Shared(PathBuf),
    /// This program does not run from an install: a build that runs from where it was made has no pointer and no launcher beside its folder.
    Nothing,
}

/// What is done for the install whose folder is `root` and which holds `entries` (`install_root`, `entries_in`). A folder that is a link is shown and never moved, and an uninstaller that is a link is never started: the
/// names that are read through a link are the names of what it leads to, which is not known to be Cursio's to take away, and a list of names does not say that it was read through one.
pub fn leaving(root: Option<&Path>, entries: &[Entry]) -> Leaving {
    let Some(root) = root else { return Leaving::Nothing };
    let has = |wanted: &str| entries.iter().any(|entry| entry.plain && entry.name.eq_ignore_ascii_case(wanted));
    // The pointer and the launcher are what an install has first, and what a folder of builds that was made by hand does not: an uninstaller beside none of them is another program's.
    if !has(install::CURRENT) && !has(install::LAUNCHER) {
        return Leaving::Nothing;
    }
    if is_a_link(root) {
        return Leaving::Shared(root.to_path_buf());
    }
    if let Some(uninstaller) = entries.iter().find(|entry| entry.name.eq_ignore_ascii_case(UNINSTALLER)) {
        if !uninstaller.plain {
            return Leaving::Shared(root.to_path_buf());
        }
        let uninstaller = root.join(&uninstaller.name);
        if is_a_link(&uninstaller) {
            return Leaving::Shared(root.to_path_buf());
        }
        return Leaving::Setup(uninstaller);
    }
    // The root of a drive is never the folder of a program, and a folder that holds anything else is one that someone else uses too.
    if root.parent().is_none() || !entries.iter().all(is_ours) {
        return Leaving::Shared(root.to_path_buf());
    }
    Leaving::Folder(root.to_path_buf())
}

// ---- starting what takes Cursio away ---------------------------------------------------------------------------------------------------

/// A program that is started on its own and left to run: it has no console window, no group with this one, and no handle of ours; it is started in the folder of the person, so that no program of
/// ours stands in a folder that it takes away.
#[cfg(windows)]
fn started_apart(program: &Path, args: &[std::ffi::OsString]) -> std::io::Result<()> {
    use std::process::Stdio;
    let mut command = crate::os_exec::command(program);
    command.args(args).current_dir(crate::os_paths::home_dir()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    command.spawn().map(drop)
}

/// `started_apart`, with a failure told as the other places that run a program tell it: `cannot run PROGRAM: WHY`.
#[cfg(windows)]
fn run_apart(program: &Path, args: &[std::ffi::OsString]) -> Result<(), String> {
    started_apart(program, args).map_err(|error| tr_f!("cannot run {}: {}", program.display(), crate::io_words::why_not_run(program.display(), &error)))
}

/// Whether the folder `folder` is, as the disk shows it now, one that goes to the Recycle Bin as it stands: what the sheet showed (`leaving`), asked again.
fn is_alone(folder: &Path) -> bool {
    matches!(leaving(Some(folder), &entries_in(folder)), Leaving::Folder(found) if found == folder)
}

/// Whether what stands in `folder` is, as the disk shows it now, still all Cursio's own and no link: the look that is made again before each try of the move after the first. It does not ask for the
/// pointer and the launcher that `is_alone` asks for: the shell goes item by item where it cannot take a folder whole, so a try that was held may have taken them to the bin already, and what is left of an
/// install is still the install's to finish. A folder that cannot be read is not seen, so it is not moved.
fn is_still_alone(folder: &Path) -> bool {
    folder.parent().is_some() && !is_a_link(folder) && read_entries(folder).is_ok_and(|entries| entries.iter().all(is_ours))
}

/// Whether `uninstaller` is, as the disk shows it now, the uninstaller that the sheet showed (`leaving`): the one that Setup left in its folder, and not a link or a name that the folder does not hold.
#[cfg(any(windows, test))]
fn is_setups(uninstaller: &Path) -> bool {
    let root = uninstaller.parent();
    matches!(leaving(root, &root.map(entries_in).unwrap_or_default()), Leaving::Setup(found) if found == uninstaller)
}

/// Starts the uninstaller of Windows Setup, which asks once more before it takes anything away. The window quits as soon as this has returned, so no program of this one is in the folder that
/// the uninstaller takes away when the person says yes. The sheet was read some time ago, so what stands there is asked again first, and what is not the uninstaller that the sheet showed is not started.
#[cfg(windows)]
pub fn start_uninstaller(uninstaller: &Path) -> Result<(), String> {
    if !is_setups(uninstaller) {
        return Err(tr!("the uninstaller is no longer the one that Setup left beside Cursio's builds (the folder changed, or it stands behind a link), so it was not started").to_string());
    }
    run_apart(uninstaller, &[])
}

/// Only a PC has the uninstaller of Windows Setup.
#[cfg(not(windows))]
pub fn start_uninstaller(_uninstaller: &Path) -> Result<(), String> {
    Err(tr!("only a PC has the uninstaller of Windows Setup").to_string())
}

/// The words after the program that the helper is started with.
#[cfg(any(windows, test))]
fn helper_args(pid: u32, folder: &Path) -> Vec<std::ffi::OsString> {
    vec!["uninstall".into(), RECYCLE_AFTER.into(), pid.to_string().into(), folder.as_os_str().to_owned()]
}

/// Starts the helper that moves `folder` to the Recycle Bin once this program has ended, and returns at once. The helper runs from the same program file, which a folder that is moved is no
/// hindrance to: Windows renames a folder that a program runs from, and a test of this file moves one with a program running in it. The sheet was read some time ago, so the folder is asked again first (the helper asks
/// it again before it moves), and no helper is started for what is not an install of Cursio's alone now.
#[cfg(windows)]
pub fn recycle_after_quit(folder: &Path) -> Result<(), String> {
    if !is_alone(folder) {
        return Err(tr!("the folder is no longer just Cursio's own files (it changed, or it is or holds a link that leads elsewhere), so it was left where it is").to_string());
    }
    let exe = std::env::current_exe().map_err(|error| crate::io_words::cannot("find", "cursio", &error))?;
    run_apart(&exe, &helper_args(std::process::id(), folder))
}

/// Only a PC has a Recycle Bin.
#[cfg(not(windows))]
pub fn recycle_after_quit(_folder: &Path) -> Result<(), String> {
    Err(tr!("only a PC has the Recycle Bin that this uses").to_string())
}

// ---- the helper ------------------------------------------------------------------------------------------------------------------------

/// How the helper waits and tries.
#[derive(Clone, Copy)]
struct Pace {
    /// How long it waits for the program that started it to end: a window that has not ended by then is one that went on, and the folder is left.
    most: Duration,
    /// How often it looks.
    step: Duration,
    /// How many times the move is tried once that program has ended (a program that looks at what was in the folder may hold it for a moment).
    tries: u32,
    /// The pause between two tries.
    pause: Duration,
}

const REAL: Pace = Pace { most: Duration::from_secs(90), step: Duration::from_millis(200), tries: 20, pause: Duration::from_millis(500) };

/// What `cursio uninstall --recycle-after PID FOLDER` is: the helper of the last button of the zip's sheet. It waits until the program `PID` has ended, and then moves `FOLDER` to the Recycle
/// Bin, if `FOLDER` is the folder of an install that holds nothing but Cursio's own (`leaving`): what it is asked for is what the sheet said, and no word on a command line may make it move any
/// other folder. It prints nothing. The code that it ends with is for a test to read: 0 moved, 1 not moved, 2 not asked as it is, 3 not a folder of Cursio's alone (one that holds something else, is a link,
/// or has a link in it that stands for a build; it is looked at again before each try after the first, and then what is left of an install that a held try began to move is Cursio's alone as well), 4 the
/// program did not end.
pub fn recycle_after(args: &[String]) -> i32 {
    recycle_with(args, &crate::os_process::exists, &move_to_bin, REAL)
}

fn recycle_with(args: &[String], alive: &dyn Fn(crate::os_process::Pid) -> bool, mover: &dyn Fn(&Path) -> Result<(), Refused>, pace: Pace) -> i32 {
    let [pid, folder] = args else { return 2 };
    let Ok(pid) = pid.parse::<crate::os_process::Pid>() else { return 2 };
    let folder = PathBuf::from(folder);
    let holds_cursio_alone = || is_alone(&folder);
    if !holds_cursio_alone() {
        return 3;
    }
    let began = Instant::now();
    while alive(pid) {
        if began.elapsed() >= pace.most {
            return 4;
        }
        std::thread::sleep(pace.step);
    }
    // What came into the folder while this waited is someone's own: it is looked at again before the move.
    if !holds_cursio_alone() {
        return 3;
    }
    for attempt in 0..pace.tries {
        // A try that did not end is followed by another after a pause, and what came into the folder in that pause is someone's own: it is looked at again before each try after the first.
        if attempt > 0 && !is_still_alone(&folder) {
            return 3;
        }
        match mover(&folder) {
            Ok(()) => return 0,
            // The person answered No to the question that the shell asks: it is not put to them again as often as there are tries.
            #[cfg(any(windows, test))]
            Err(Refused::Declined(_)) => return 1,
            // Another program may hold something of the folder for a moment: it is tried again.
            Err(Refused::Stopped(_)) => {}
        }
        if attempt + 1 < pace.tries {
            std::thread::sleep(pace.pause);
        }
    }
    1
}

/// The move itself. No build of the tests has it (`os_recycle::recycle` is no part of one): no test puts a folder in the real bin of the person who runs it.
#[cfg(all(windows, not(test)))]
fn move_to_bin(folder: &Path) -> Result<(), Refused> {
    crate::os_recycle::recycle_or_decline(folder)
}

#[cfg(not(all(windows, not(test))))]
fn move_to_bin(_folder: &Path) -> Result<(), Refused> {
    Err(Refused::Stopped("there is no Recycle Bin to ask here".to_string()))
}

#[cfg(test)]
#[path = "pc_tests.rs"]
mod tests;

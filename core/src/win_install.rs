//! Where the builds of Cursio are kept on Windows, so that an update never writes over a program that is running (build182 t2).
//!
//! Windows will not let a file be written over or removed while a program runs from it, and Cursio's programs run for long: the standalone server
//! for days, a window for as long as it is open. An update that put the new build on the old name would be refused for as long as any of them
//! lives, or worse, be done half way. So each build is kept in a folder of its own, named by the build,
//! `%LOCALAPPDATA%\Programs\Cursio\<build>\cursio.exe`, and what is run is named by a one-line text file beside the folders: `current`. The
//! build that was current before it is named by `previous`, which is what going back goes to (between its two writes, which a cut can part, it keeps on a second line the build that it named until
//! then: `way_back_text`, `Install::previous`). A new build is put in a new folder (under the
//! name `cursio.exe.part` while it comes), is run there with `--build` to see that it is the one (the script that does it, as
//! `remote_update::switch_script` does on a Unix), and only then is made current, by writing the pointer whole (`atomic_file`): what runs keeps
//! the folder it began in, which nothing writes to, and the next start is the new build. `cursio.cmd`, beside the pointer, is the program that
//! is asked for: it runs what `current` names, so that a Computer's `command` (or a link on the PATH) never has to change.
//!
//! The rules are the ones that `remote_update` has for `~/.cursio/bin` on a Unix: the same planner (`plan_update`, `plan_rollback`), the same
//! `KEPT` newest builds, and the build that is current or was before it never removed. Where a Unix removes a file that runs and keeps its
//! inode, Windows refuses; a build that cannot be removed for that is KEPT, and said so, and goes at the next update. What runs after an update is
//! the build of the folder it began in, which is not the build that `current` names any more: `Install::runs_current` says so by the folder.
//!
//! A build comes in as ONE program file (`Install::stage`) or as the zip of a release (`Install::stage_zip`, build238: the folder `<build>/` of the zip is opened into the
//! folder of the build, by the `tar` of the system, after every name in the zip has been read, `unzip.rs`).
//!
//! This is the logic and its tests. Callers: the window of a build that runs from one of these folders (`beside`, build238: the update from the window puts the new build beside the
//! one that runs, asks it who it is and which language it speaks (`says`), and makes it current when the person says so), and the scripts that put a build on a Windows Computer (t4).
//! The installer of this computer (build183) is not here, and what only it or the scripts use is test-only (`dead_rules` forbids what nothing uses).

use crate::remote_update::{Plan, There, build_of, file_of, is_build, plan_update};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub mod beside;
#[cfg(test)]
mod beside_tests;
pub mod reopen;
#[cfg(test)]
mod reopen_tests;
pub mod says;
#[cfg(test)]
mod says_tests;
mod unzip;
#[cfg(test)]
mod stage_sweep_tests;
#[cfg(test)]
mod update_run_tests;
#[cfg(any(test, test_support))]
pub mod zip_tests;
#[cfg(test)]
mod hostile_cuts_tests;
#[cfg(test)]
mod ansi_tests;
#[cfg(test)]
mod held_stage_tests;
#[cfg(test)]
mod read_only_tests;
#[cfg(test)]
mod stand_in_release_tests;
#[cfg(test)]
mod words_tests;
#[cfg(test)]
mod swap_failure_tests;
#[cfg(test)]
mod rollback_integrity_tests;
#[cfg(test)]
mod synthetic_tree_tests;
#[cfg(test)]
mod way_back_cut_tests;
#[cfg(test)]
mod retry_tests;
#[cfg(test)]
mod restart_tests;

/// Where the folders of the builds are, below `%LOCALAPPDATA%`: the place that Windows names for a program that one person installs.
#[cfg(any(test, test_support))]
pub const UNDER_LOCAL: &str = r"Programs\Cursio";
/// The program in each folder of a build.
pub const EXE: &str = "cursio.exe";
/// The file that names the build to run: one line, the name of a folder beside it.
pub const CURRENT: &str = "current";
/// The file that names the build that was current before: what going back goes to (a second line may keep the build that it named until then: `way_back_text`).
pub const PREVIOUS: &str = "previous";
/// The launcher that runs what `CURRENT` names: it is what a `command` or a link names, and it is the same file for every build.
pub const LAUNCHER: &str = "cursio.cmd";
/// What a double-click starts: a program of the window subsystem (`release/windows/cursio_launch.rs`) beside the launcher, the same file for every build. It
/// starts the program that `CURRENT` names with no console window of its own to be seen, and the launcher starts it when it is given no words.
pub const STUB: &str = "cursio-launch.exe";
/// What says when a build was put there or chosen again, in the folder of the build: the newest build is the one that this was written for last.
/// A file of its own and not the program, which cannot be written to while it runs.
pub const STAMP: &str = ".kept";
/// The name of the program while it comes, before it is the program.
#[cfg(any(test, test_support))]
const PART: &str = "cursio.exe.part";
/// The beginning of the name of the folder that a zip is opened in, beside the folders of the builds, and the build after it: the scripts that put a build on another
/// Windows computer make the same folder (`remote_windows`), and it is no build (`is_version` takes no name that begins with a dot), so nothing lists it or runs from it.
/// The way out of Cursio (`uninstall::pc`) knows it as one of the names that an install holds.
pub const STAGE: &str = ".stage-";

/// How old a folder of a try to open a zip (`STAGE`) must be before another try takes it away: a day. A try that was killed leaves its folder, with the build
/// opened in it as far as it got, and a build that is never tried again leaves it for good, a few tens of MB each (`b1613`). A try that is going is never a day old
/// (a zip opens in seconds), and a younger folder may be the try of a second window that puts another build in its own folder at this moment.
const STAGE_STALE_AFTER: Duration = Duration::from_secs(24 * 60 * 60);

/// Whether the entry `name` of the folder of the builds, which was last changed at `changed`, is the folder of a try that was killed long ago: its name begins with
/// `STAGE` and it is more than a day older than `now`. A time that cannot be read, or that is after `now` (the clock was set back), leaves the folder alone.
fn is_stale_stage(name: &str, changed: Option<SystemTime>, now: SystemTime) -> bool {
    name.starts_with(STAGE) && changed.is_some_and(|at| now.duration_since(at).is_ok_and(|age| age > STAGE_STALE_AFTER))
}

/// Takes away the folders of old tries in `root`, the folder of the builds: the folders whose names begin with `STAGE` and that are stale (`is_stale_stage`), and no other entry,
/// so that a younger try, a build's own folder, a pointer and the launcher are not looked at. A link is not followed. What cannot be removed is let go: the next try looks
/// again. The names that went are what comes back.
fn sweep_old_stages(root: &Path, now: SystemTime) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(root) else { return Vec::new() };
    let mut gone = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        // `DirEntry::metadata` does not follow a link: a link that is named as a stage is no folder here, and is left alone.
        let changed = entry.metadata().ok().filter(|meta| meta.is_dir()).and_then(|meta| meta.modified().ok());
        if is_stale_stage(&name, changed, now) && known_files(&entry.path(), true) && std::fs::remove_dir_all(entry.path()).is_ok() {
            gone.push(name);
        }
    }
    gone
}

/// Whether `name` can be the name of a build's folder: a build as `remote_update` takes it (letters, digits and `. _ + -`, no more than a build is
/// long, no name that is a place or an option), and what a Windows folder is not: a name that ends in a dot (the system drops it, and the
/// folder is another one) or that is the name of a device (`CON`, `NUL`, `COM1`, also with an ending: `NUL.x`).
pub fn is_version(name: &str) -> bool {
    is_build(name) && !name.ends_with('.') && !is_device(name)
}

/// The names that Windows reads as a device wherever they are written, in any case and with any ending.
fn is_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
    let numbered = |word: &str| stem.strip_prefix(word).is_some_and(|number| number.len() == 1 && number.bytes().all(|digit| digit.is_ascii_digit()));
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || numbered("COM") || numbered("LPT")
}

/// The text of the pointer that names `version`: one line, with the line end that Windows tools write and read.
pub fn pointer_text(version: &str) -> Option<String> {
    is_version(version).then(|| format!("{version}\r\n"))
}

/// The build that the text of a pointer names: the first line, past the mark of a text that was saved as UTF-8 with one and the line end of
/// either system and any spaces around it. Nothing for text that names no build: a name that is a path, one that is not for a folder, or bytes that
/// are another encoding (a text saved as UTF-16 has a zero in each other byte, and no name has).
pub fn read_pointer(bytes: &[u8]) -> Option<String> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let text = std::str::from_utf8(bytes).ok().filter(|text| !text.contains('\0'))?;
    let line = text.lines().next()?.trim();
    is_version(line).then(|| line.to_string())
}

/// The text of `previous` when it names `version` and keeps `older`: the build that `previous` named until then, on a second line that every reader of the first one passes over
/// (`read_pointer`, the old builds of Cursio). `Install::previous` reads it only where the first line is the build that is current, which is where a setup or an update that was cut between
/// its two writes (`previous` first, the pointer after it) leaves it, so that the cut takes no way back away. A build that is the same as `version` is no second line.
pub fn way_back_text(version: &str, older: Option<&str>) -> Option<String> {
    let first = pointer_text(version)?;
    Some(match older.filter(|older| *older != version).and_then(pointer_text) {
        Some(second) => format!("{first}{second}"),
        None => first,
    })
}

/// The build that the second line of the text of `previous` names (see `way_back_text`), read as `read_pointer` reads the first.
pub fn read_older(bytes: &[u8]) -> Option<String> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let text = std::str::from_utf8(bytes).ok().filter(|text| !text.contains('\0'))?;
    let line = text.lines().nth(1)?.trim();
    is_version(line).then(|| line.to_string())
}

/// The launcher, as the file `LAUNCHER` is written: it runs the program of the build that `CURRENT` names, beside it. Given words (a verb) it runs
/// the program in place, in the console it was started from, with the words as they were given, and ends with the program's own code. Given none
/// (the window) it starts `STUB`, which stands beside it, with `start`, and ends at once with 0: the stub is a program of the window subsystem, and it
/// starts the program with no console window of its own to be seen, so none stands beside the window for a person to close, which would end the app
/// with no word in its log. (A double-click on this file itself still shows the console that Windows makes for a batch file, there while the launcher
/// runs: the zip and the installer name the stub for a double-click.) It says in words, on the error output, when no build is current, when the one that
/// is has no program, or when the stub is not there (9009 is what the system says of a program that is not there). It reads the name with `set /p`,
/// which takes the first line of a file with no program of any other kind (the pointer is written whole, with no mark, by `Install::apply`), and it
/// uses no block of parentheses, in which a folder with `(x86)` in its path would end the block.
#[cfg(any(test, test_support))]
pub fn launcher_text() -> String {
    [
        "@echo off".to_string(),
        "setlocal".to_string(),
        "set \"ROOT=%~dp0\"".to_string(),
        "set \"VERSION=\"".to_string(),
        format!("if exist \"%ROOT%{CURRENT}\" set /p VERSION=<\"%ROOT%{CURRENT}\""),
        "if not defined VERSION goto none".to_string(),
        format!("if not exist \"%ROOT%%VERSION%\\{EXE}\" goto missing"),
        "if \"%~1\"==\"\" goto window".to_string(),
        format!("\"%ROOT%%VERSION%\\{EXE}\" %*"),
        "exit /b %ERRORLEVEL%".to_string(),
        ":window".to_string(),
        format!("if not exist \"%ROOT%{STUB}\" goto nostub"),
        format!("start \"\" \"%ROOT%{STUB}\""),
        "exit /b 0".to_string(),
        ":none".to_string(),
        "echo cursio: no build is current in \"%ROOT%\" 1>&2".to_string(),
        "exit /b 9009".to_string(),
        ":missing".to_string(),
        "echo cursio: the build \"%VERSION%\" is not in \"%ROOT%\" 1>&2".to_string(),
        "exit /b 9009".to_string(),
        ":nostub".to_string(),
        format!("echo cursio: {STUB} is not in \"%ROOT%\" 1>&2"),
        "exit /b 9009".to_string(),
        String::new(),
    ]
    .join("\r\n")
}

/// The folder of the build that a program runs from: `<root>\<build>\cursio.exe` names the build, anything else (a program that is not in a folder
/// of the install, or is not called `cursio.exe`) names none. The folder names are compared as Windows compares them, with no regard to case.
pub fn version_that_runs(root: &Path, exe: &Path) -> Option<String> {
    let folder = exe.parent()?;
    let version = folder.file_name()?.to_str()?;
    let same = |one: &Path, other: &Path| one.to_string_lossy().to_lowercase() == other.to_string_lossy().to_lowercase();
    (is_version(version) && exe.file_name()?.to_str()?.eq_ignore_ascii_case(EXE) && same(folder.parent()?, root)).then(|| version.to_string())
}

/// Says that a build is put there or chosen now: the time of `STAMP` is the order of the builds, and what is written is that time, so that a file
/// that is written again is changed, whatever a system does with a write of nothing over nothing.
fn keep(folder: &Path) -> io::Result<()> {
    let stamp = folder.join(STAMP);
    match stamp.symlink_metadata() {
        Ok(meta) if meta.is_file() => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Ok(_) => return Err(io::Error::from(io::ErrorKind::InvalidInput)),
        Err(error) => return Err(error),
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_nanos());
    crate::atomic_file::write(&stamp, now.to_string().as_bytes(), crate::atomic_file::Mode::Usual)
}

fn invalid(words: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, words)
}

/// What `Install::apply` did to the builds that the plan said to take away.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Applied {
    pub removed: Vec<String>,
    /// Builds that could not be removed because a program holds a file of their folder (the program that runs from it, or any other file in it): they stay whole, and go at an update after the program has let go.
    pub kept_in_use: Vec<String>,
}

/// The folders of the builds, as they are on this computer's disk (`root` is `%LOCALAPPDATA%\Programs\Cursio`, or a folder of a test's own).
#[derive(Clone, Debug)]
pub struct Install {
    root: PathBuf,
    running: Option<(String, crate::update_check::lineage::Origin)>,
}

fn directory_id(path: &Path) -> io::Result<(u64, u64)> {
    if !path.symlink_metadata()?.is_dir() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    beside::recovery::identity(path)
}

/// Compare the bytes on both sides of a fallible update step. The signed
/// release list remains the authority for the original download.
pub fn update_digest(path: &Path) -> io::Result<[u8; 32]> {
    use sha2::{Digest as _, Sha256};
    use std::io::Read as _;
    if !plain_file(path) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut file = std::fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut block = vec![0u8; 65536];
    loop {
        match file.read(&mut block) {
            Ok(0) => return Ok(hash.finalize().into()),
            Ok(n) => hash.update(&block[..n]),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
}

fn plain_file(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|meta| meta.is_file())
}

/// Leave release trees with extra files or links intact. A cut can
/// leave any subset of the release, either in staging or during removal.
fn release_files_only(folder: &Path) -> bool {
    known_files(folder, false)
}

fn known_files(folder: &Path, stage: bool) -> bool {
    let Ok(meta) = folder.symlink_metadata() else { return false };
    if !meta.is_dir() {
        return false;
    }
    let Ok(mut entries) = std::fs::read_dir(folder) else { return false };
    entries.all(|entry| {
        let Ok(entry) = entry else { return false };
        let Ok(kind) = entry.file_type() else { return false };
        let name = entry.file_name();
        if kind.is_dir() && stage {
            return name.to_str().is_some_and(is_version) && release_files_only(&entry.path());
        }
        if kind.is_dir() && name == "remote" {
            let Ok(mut files) = std::fs::read_dir(entry.path()) else { return false };
            return files.all(|file| {
                let Ok(file) = file else { return false };
                file.file_type().is_ok_and(|kind| kind.is_file())
                    && matches!(file.file_name().to_str(), Some("cursio-linux-x86_64" | "cursio-linux-aarch64"))
            });
        }
        if !kind.is_file() {
            return false;
        }
        match name.to_str() {
            Some(EXE | STAMP | "LICENSE" | "NOTICES.md" | "THIRD-PARTY-LICENSES.txt") => true,
            Some(LAUNCHER | STUB | CURRENT | "Read me first.txt") => stage,
            _ => false,
        }
    })
}

pub struct Writer {
    _handle: std::fs::File,
}

#[cfg(not(windows))]
impl Drop for Writer {
    fn drop(&mut self) {
        // A fork can retain an open directory until exec. Release explicitly.
        let _ = self._handle.unlock();
    }
}

impl Install {
    /// One writer per install, including Setup. A killed writer releases the
    /// handle even when its scratch folder survives. Never truncate a lock file.
    pub fn writer(&self) -> io::Result<Writer> {
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt as _;
            // CREATE_NEW and FILE_FLAG_DELETE_ON_CLOSE, shared with setup_commit.inc.
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .share_mode(0)
                .custom_flags(0x04000000)
                .open(self.root.join(".cursio-install.lock"))
                .map(|file| Writer { _handle: file })
                .map_err(|error| {
                    if error.kind() == io::ErrorKind::AlreadyExists || error.raw_os_error() == Some(32) {
                        io::Error::from(io::ErrorKind::WouldBlock)
                    } else {
                        error
                    }
                })
        }
        #[cfg(not(windows))]
        {
            let directory = std::fs::File::open(&self.root)?;
            directory.try_lock()?;
            Ok(Writer { _handle: directory })
        }
    }

    pub fn at(root: impl Into<PathBuf>) -> Install {
        Install { root: root.into(), running: None }
    }

    /// The place that Windows names for a program that one person installs: `Programs\Cursio` below `local`, which is `%LOCALAPPDATA%`.
    #[cfg(any(test, test_support))]
    pub fn in_local(local: impl AsRef<Path>) -> Install {
        Install::at(local.as_ref().join(UNDER_LOCAL))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The launcher, which is where a `command` or a link points.
    #[cfg(any(test, test_support))]
    pub fn launcher(&self) -> PathBuf {
        self.root.join(LAUNCHER)
    }

    /// The small program that starts the window of the build that `CURRENT` names (`STUB`): the same file for every build, beside the folders, which an update
    /// from a window never writes.
    pub fn stub(&self) -> PathBuf {
        self.root.join(STUB)
    }

    /// Whether a build can be put beside the others: each comes in a folder of its own in the root (`stage_zip` makes the folder of its try there first), so a root that nobody may add to (a folder
    /// under `C:\Program Files` that an administrator made, a share that is read-only) takes none. A window that runs from one is told so before its card offers an update that would be downloaded
    /// whole and then refused. The look makes the folder of a try that no build is named by and takes it away at once; one that a kill leaves is swept as any other try's is.
    pub fn takes_a_build(&self) -> bool {
        let probe = self.root.join(format!("{STAGE}probe-{}", std::process::id()));
        let made = std::fs::create_dir(&probe).is_ok();
        if made {
            let _ = std::fs::remove_dir(&probe);
        }
        made
    }

    /// Reused builds must still be plain children. A link left in place of
    /// either the build folder or its executable is not a downloaded build.
    fn local_program(&self, version: &str) -> Option<PathBuf> {
        let path = self.exe(version)?;
        let folder = path.parent()?.symlink_metadata().ok()?;
        (folder.is_dir() && plain_file(&path)).then_some(path)
    }

    /// The program of a build, when `version` can be a folder's name.
    pub fn exe(&self, version: &str) -> Option<PathBuf> {
        is_version(version).then(|| self.root.join(version).join(EXE))
    }

    /// Every build that has its program, the one that was put there or chosen last first. The order is the time of `STAMP`, or of the program of a
    /// build that has none, and the name of the build for builds of one time.
    pub fn versions(&self) -> Vec<String> {
        let mut found: Vec<(std::time::SystemTime, String)> = Vec::new();
        for entry in std::fs::read_dir(&self.root).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let folder = entry.path();
            if self.local_program(&name).is_none() {
                continue;
            }
            let kept = [folder.join(STAMP), folder.join(EXE)].iter().find_map(|file| std::fs::metadata(file).and_then(|meta| meta.modified()).ok());
            found.push((kept.unwrap_or(std::time::UNIX_EPOCH), name));
        }
        found.sort_by(|(at_one, one), (at_other, other)| at_other.cmp(at_one).then_with(|| other.cmp(one)));
        found.into_iter().map(|(_, name)| name).collect()
    }

    /// The build that a pointer names, when its program is there: a pointer to a build that has gone names none.
    fn named_by(&self, pointer: &str) -> Option<String> {
        let bytes = self.read_record(pointer).ok()??;
        let version = read_pointer(&bytes)?;
        self.local_program(&version).map(|_| version)
    }

    /// The build that is run: what `CURRENT` names, and none when it names none that is there (the launcher does not guess either).
    pub fn current(&self) -> Option<String> {
        self.named_by(CURRENT)
    }

    /// The build that going back goes to: what `previous` names, but where it names the build that is current (a setup or an update that was cut after it wrote `previous` and before it
    /// wrote the pointer), the build that its second line keeps (`way_back_text`), when that build is there. The way back that was kept before the cut is the way back after it, and no
    /// build that no pointer ever named is offered.
    pub fn previous(&self) -> Option<String> {
        let bytes = self.read_record(PREVIOUS).ok()??;
        self.previous_from(&bytes, self.current().as_deref())
    }

    fn previous_from(&self, bytes: &[u8], current: Option<&str>) -> Option<String> {
        let named = read_pointer(bytes)?;
        let is_cut = current.is_some_and(|current| current.eq_ignore_ascii_case(&named));
        if is_cut
            && let Some(older) = read_older(bytes).filter(|older| !older.eq_ignore_ascii_case(&named))
            && self.local_program(&older).is_some()
        {
            return Some(older);
        }
        self.local_program(&named).map(|_| named)
    }

    /// Whether the program at `exe` is the build that is current: the one that is run by what asks for the launcher. None for a program that is no
    /// build of this install. After an update the programs that ran before it say `Some(false)`: they run what they began as, and are not the
    /// build that the next start is.
    #[cfg(any(test, test_support))]
    pub fn runs_current(&self, exe: &Path) -> Option<bool> {
        let version = version_that_runs(&self.root, exe)?;
        Some(self.current().is_some_and(|current| current.eq_ignore_ascii_case(&version)))
    }

    /// What is kept here, as `remote_update` has it of another computer: a build is the file `cursio-<build>` there, which is how its planner
    /// names one, so that the one planner decides for both.
    pub fn there(&self) -> There {
        let file = |version: String| file_of(&version);
        There {
            platform: None,
            current: self.current().and_then(file),
            previous: self.previous().and_then(file),
            versions: self.versions().iter().filter_map(|version| file_of(version)).collect(),
        }
    }

    /// What is to be done to have `build` current here (`plan_update` of what is kept): the planner of a Computer, so that this computer and a
    /// Computer keep the same builds. A build that cannot be a folder's name is not planned.
    pub fn plan(&self, build: &str) -> Result<Plan, String> {
        if !is_version(build) {
            return Err(format!("{build:?} cannot be the name of a build's folder"));
        }
        plan_update(&self.there(), build)
    }

    /// Puts the program at `from` in the folder of `version`, as a new build, under a name of its own while it comes: the program is the file
    /// under its name or it is not there. A build that is there is never written over (it may be running, and Windows would refuse at best): the
    /// one that is wanted again is chosen, not put again.
    #[cfg(any(test, test_support))]
    pub fn stage(&self, version: &str, from: &Path) -> io::Result<PathBuf> {
        let exe = self.exe(version).ok_or_else(|| invalid(format!("{version:?} cannot be the name of a build's folder")))?;
        std::fs::create_dir_all(&self.root)?;
        let _writer = self.writer()?;
        if self.local_program(version).is_some() {
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, format!("build {version} is kept already, and is not written over")));
        }
        let folder = exe.parent().unwrap_or(&self.root);
        std::fs::create_dir_all(folder)?;
        let part = folder.join(PART);
        let done = std::fs::copy(from, &part).and_then(|_| std::fs::rename(&part, &exe)).and_then(|()| keep(folder));
        if done.is_err() {
            let _ = std::fs::remove_file(&part);
        }
        done.map(|()| exe)
    }

    /// Opens the zip of a release at `zip` as the build `version`: its folder `<version>/` becomes `<root>\<version>\`, with the program and the licences in it, and what
    /// else the zip holds at its root (the launcher, the small program, the pointer and the words for the person) is NOT written beside the builds, so no update from a window replaces them.
    /// The zip is read before anything is written: a path in it that leaves its folder or is absolute refuses the whole zip (`unzip::check_names`). It is opened in a folder
    /// of its own beside the builds (`STAGE`), and the folder takes the name of the build only when it is whole, so that a zip that cannot be opened to the end leaves no
    /// folder of a build, and only recognised extraction contents are removed. A build that is there is never written over (it may be running, and Windows would refuse at
    /// best): the one that is wanted again is chosen, not put again.
    pub fn stage_zip(&self, version: &str, zip: &Path) -> io::Result<PathBuf> {
        let exe = self.exe(version).ok_or_else(|| invalid(format!("{version:?} cannot be the name of a build's folder")))?;
        if self.running.is_none() {
            std::fs::create_dir_all(&self.root)?;
        }
        let _writer = self.writer()?;
        self.check_running(version)?;
        if self.local_program(version).is_some() {
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, format!("build {version} is kept already, and is not written over")));
        }
        let folder = exe.parent().unwrap_or(&self.root).to_path_buf();
        let archive = update_digest(zip)?;
        let names = unzip::names_of(zip).map_err(io::Error::other)?;
        unzip::check_names(version, &names).map_err(io::Error::other)?;
        // The folders that killed tries of other builds left a day ago or more go; a younger one may be a second window's try, and stays.
        sweep_old_stages(&self.root, SystemTime::now());
        let stage = self.root.join(format!("{STAGE}{version}"));
        // A killed extraction may share a name with someone's folder.
        // Preserve unrecognised contents outside the automatic sweep.
        if stage.try_exists()? && !known_files(&stage, true) {
            let saved = self.recovery_path(&format!("stage-{version}"))?;
            crate::os_fs::rename_over(&stage, saved)?;
        }
        match std::fs::remove_dir_all(&stage) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        self.unpack(version, &stage, &folder, names, |dir| {
            unzip::extract(zip, dir)?;
            if update_digest(zip).map_err(|error| crate::io_words::why(&error))? != archive {
                return Err(crate::io_words::why(&io::ErrorKind::InvalidData.into()));
            }
            Ok(())
        })?;
        Ok(exe)
    }

    fn unpack(
        &self, version: &str, stage: &Path, folder: &Path, mut names: Vec<String>,
        extract: impl FnOnce(&Path) -> Result<(), String>,
    ) -> io::Result<()> {
        std::fs::create_dir(stage)?;
        let owner = directory_id(stage)?;
        let root = directory_id(&self.root)?;
        let check = |names: &[String]| -> io::Result<()> {
            if directory_id(&self.root)? != root || directory_id(stage)? != owner {
                return Err(io::ErrorKind::InvalidData.into());
            }
            unzip::only_what_was_named(stage, names).map_err(io::Error::other)
        };
        let built = stage.join(version);
        let mut substituted = false;
        let done = (|| {
            extract(stage).map_err(io::Error::other)?;
            check(&names)?;
            let exe = built.join(EXE);
            let origin = crate::update_check::lineage::Origin::read(&built, &exe)
                .filter(|_| exe.metadata().is_ok_and(|meta| meta.len() > 0))
                .ok_or_else(|| io::Error::other(tr_f!("the zip did not open to a {path}", path = format!("{version}/{EXE}"))))?;
            names.push(format!("{version}/{STAMP}"));
            keep(&built)?;
            // Parking a previous folder can wait on an open handle. Verify the
            // executable and stage again before placing the new build.
            self.place(&built, folder, |from, to| {
                check(&names)?;
                if !origin.matches(from, &exe) {
                    substituted = true;
                    return Err(io::ErrorKind::InvalidData.into());
                }
                crate::os_fs::rename_over(from, to)
            })
        })();
        // A stage substituted under the same name can look like a normal
        // partial build on retry. Protect it from both retry and the age sweep.
        if directory_id(&self.root).ok() != Some(root) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if !substituted && check(&names).is_ok() {
            let _ = std::fs::remove_dir_all(stage);
        } else if stage.symlink_metadata().is_ok() {
            let saved = self.recovery_path(&format!("stage-{version}"))?;
            crate::os_fs::rename_over(stage, saved)?;
        }
        done
    }

    /// Repeated cuts may leave more than one unrecognised tree. Even a
    /// dangling link reserves its name. Never replace an earlier recovery.
    fn recovery_path(&self, name: &str) -> io::Result<PathBuf> {
        let base = format!(".recovered-{name}");
        for index in 0..=u32::MAX {
            let path = if index == 0 { self.root.join(&base) } else { self.root.join(format!("{base}.{index}")) };
            match path.symlink_metadata() {
                Ok(_) => continue,
                Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(path),
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::from(io::ErrorKind::AlreadyExists))
    }

    /// Finish all fallible writes before publication. A version-shaped folder
    /// may contain someone's files. Set it aside intact and restore it on failure.
    fn place(&self, built: &Path, folder: &Path, publish: impl FnOnce(&Path, &Path) -> io::Result<()>) -> io::Result<()> {
        if !folder.try_exists()? {
            return publish(built, folder);
        }
        let parked = self.recovery_path(&folder.file_name().unwrap_or_default().to_string_lossy())?;
        if !folder.symlink_metadata()?.is_dir() || folder.join(EXE).try_exists()? {
            return Err(io::Error::from(io::ErrorKind::DirectoryNotEmpty));
        }
        let owner = directory_id(folder)?;
        crate::os_fs::rename_over(folder, &parked)?;
        let original = || directory_id(&parked).ok() == Some(owner);
        if !original() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if let Err(error) = publish(built, folder) {
            // A delayed refusal cannot restore a substituted tree or displace
            // an occupant that took the public name during the attempt.
            if original() && folder.symlink_metadata().is_err_and(|error| error.kind() == io::ErrorKind::NotFound) {
                crate::os_fs::rename_over(&parked, folder)?;
            }
            return Err(error);
        }
        if original() && release_files_only(&parked) {
            let _ = std::fs::remove_dir_all(parked);
        }
        Ok(())
    }

    /// Makes the build of the plan current: the build must be there, `previous` and `current` are written whole (the pointer is the new text or the
    /// old one, never half of either), and the builds that the plan takes away are removed whole, unless they are what a pointer names after all, and
    /// unless a program holds a file of them, which is said and not an error.
    #[cfg(any(test, test_support))]
    pub fn apply(&self, plan: &Plan) -> io::Result<Applied> {
        let writer = self.writer()?;
        self.apply_locked(plan, &writer)
    }

    fn apply_locked(&self, plan: &Plan, _writer: &Writer) -> io::Result<Applied> {
        let version = build_of(&plan.file).filter(|name| is_version(name)).ok_or_else(|| invalid(format!("{:?} is no build's file", plan.file)))?;
        let exe = self.local_program(version).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("build {version} is not kept here")))?;
        let record = self.read_record(CURRENT)?;
        let active = record.as_deref().and_then(read_pointer).filter(|name| self.local_program(name).is_some());
        if active.as_deref().is_some_and(|name| name.eq_ignore_ascii_case(version)) {
            return Ok(Applied::default());
        }
        let previous = plan.previous.as_deref().and_then(build_of);
        if active.as_deref() != previous && record.is_some() {
            return Err(io::Error::from(io::ErrorKind::WouldBlock));
        }
        // Capture both sides before changing the first pointer. A replaced
        // directory or executable is a new installation even at the same path.
        let identify = |path: &Path| crate::update_check::lineage::Origin::read(&self.root, path).ok_or(io::ErrorKind::InvalidData);
        let candidate = identify(&exe)?;
        let source = active.as_deref().map(|name| {
            let path = self.local_program(name).ok_or(io::ErrorKind::NotFound)?;
            identify(&path)
        }).transpose()?;
        if plan.renew {
            keep(exe.parent().unwrap_or(&self.root))?;
        }
        let point = |name: &str, version: &str| -> io::Result<()> {
            let text = pointer_text(version).ok_or_else(|| invalid(format!("{version:?} cannot be the name of a build's folder")))?;
            crate::atomic_file::write(&self.root.join(name), text.as_bytes(), crate::atomic_file::Mode::Usual)
        };
        // `previous` is written first and `current`, which decides the next start, after it: a cut between the two leaves the build that ran current. A `current` that cannot be written (a program
        // holds the file) leaves `previous` as it was as well: a change that did not happen does not take the way back away. A cut takes none away either: the way back that stands (the one that a
        // cut of an earlier try left on the second line included) is kept on the second line of the text that is written (`way_back_text`), and `previous` reads it there until the pointer has moved.
        // A cancelled restart needs both old pointers, including line two
        // after a cut. Read under the same lock as the switch and pruning.
        let (was, earlier) = match previous {
            Some(name) => self.keep_way_back(name)?,
            None => (None, self.previous()),
        };
        let publish = || {
            let text = pointer_text(version).ok_or(io::ErrorKind::InvalidData)?;
            crate::atomic_file::write_checked(&self.root.join(CURRENT), text.as_bytes(), crate::atomic_file::Mode::Usual, |_| {
                if self.read_record(CURRENT)? != record || !candidate.matches(&self.root, &exe)
                    || source.as_ref().is_some_and(|old| !old.matches(&self.root, &old.program_in(&self.root)))
                {
                    return Err(io::ErrorKind::WouldBlock.into());
                }
                Ok(())
            })
        };
        if let Err(error) = publish() {
            if previous.is_some() {
                self.put_back(PREVIOUS, was);
            }
            return Err(error);
        }
        // The pointer has moved, so the second line has done its work: `previous` is the one build again. A write that fails leaves the two lines, and they read the same.
        if let Some(previous) = previous {
            let _ = point(PREVIOUS, previous);
        }
        let mut applied = Applied::default();
        for old in plan.prune.iter().filter_map(|file| build_of(file)).filter(|name| is_version(name)) {
            if [Some(version), earlier.as_deref(), previous].into_iter().flatten().any(|name| name.eq_ignore_ascii_case(old)) {
                continue;
            }
            if self.take_away(old) {
                applied.removed.push(old.to_string());
            } else {
                applied.kept_in_use.push(old.to_string());
            }
        }
        Ok(applied)
    }

    /// The first write of a switch: `previous` names `previous` (what is current now) and keeps on a second line the way back that stands (`way_back_text`), so that a cut before the pointer is written leaves
    /// that way back.
    fn keep_way_back(&self, previous: &str) -> io::Result<(Option<Vec<u8>>, Option<String>)> {
        let was = self.read_record(PREVIOUS)?;
        let older = was.as_deref().and_then(|bytes| self.previous_from(bytes, Some(previous)));
        let text = way_back_text(previous, older.as_deref()).ok_or_else(|| invalid(format!("{previous:?} cannot be the name of a build's folder")))?;
        crate::atomic_file::write(&self.root.join(PREVIOUS), text.as_bytes(), crate::atomic_file::Mode::Usual)?;
        Ok((was, older))
    }

    /// A sharing violation is not an absent pointer. Atomic writes resolve
    /// links, so reject redirected records before writing either one.
    fn read_record(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        let path = self.root.join(name);
        match path.symlink_metadata() {
            Ok(meta) if meta.is_file() => std::fs::read(path).map(Some),
            Ok(_) => Err(io::Error::from(io::ErrorKind::InvalidInput)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Puts the pointer `name` back as it was (`was`: what it said, or that it was not there). What cannot be written back stays as the change that did not go on left it, and the press that comes again
    /// makes it right: the planner takes what is current as the way back.
    fn put_back(&self, name: &str, was: Option<Vec<u8>>) {
        let file = self.root.join(name);
        match was {
            Some(bytes) => {
                let _ = crate::atomic_file::write(&file, &bytes, crate::atomic_file::Mode::Usual);
            }
            None => {
                let _ = std::fs::remove_file(&file);
            }
        }
    }

    /// Takes the folder of a build away whole, or leaves it as it is. It is first moved to a name that is no build's (`STAGE`: nothing lists it or runs from it), which Windows refuses while any program holds
    /// any file in it (the program itself, a licence that a viewer has open, a window that stands in it), and only then removed. Taken away file by file, a folder would be left with the file that is held and
    /// no program: no list of the builds names it any more, so that no update would ever take it away, and the card would still say that it stays until a program has ended. What a cut leaves of a move goes
    /// with the next one, and with `sweep_old_stages`.
    fn take_away(&self, version: &str) -> bool {
        let (folder, moved) = (self.root.join(version), self.root.join(format!("{STAGE}gone-{version}")));
        if !is_version(version) || !release_files_only(&folder) {
            return false;
        }
        if moved.try_exists().unwrap_or(true) && (!release_files_only(&moved) || std::fs::remove_dir_all(&moved).is_err()) {
            return false;
        }
        if crate::os_fs::rename_over(&folder, &moved).is_err() {
            return false;
        }
        std::fs::remove_dir_all(&moved).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;
    use std::time::{Duration, UNIX_EPOCH};

    /// The bytes of a program that says which it is: no system runs them, which is enough for what is only kept and chosen.
    fn program(says: &str) -> Vec<u8> {
        format!("program {says}").into_bytes()
    }

    fn make(root: &Path, version: &str, says: &str) {
        std::fs::create_dir_all(root.join(version)).unwrap();
        std::fs::write(root.join(version).join(EXE), program(says)).unwrap();
    }

    /// An update, in the order that a script does it: what is kept is looked at and planned, the build is put there when the plan says so, and it
    /// is made current.
    fn update(install: &Install, version: &str, from: &Path) -> (Plan, Applied) {
        let plan = install.plan(version).unwrap();
        if plan.send {
            install.stage(version, from).unwrap();
        }
        let applied = install.apply(&plan).unwrap();
        (plan, applied)
    }

    /// Says that a build was put there `seconds` after the others were, which the speed of a disk and the clock of a system would not tell.
    fn aged(root: &Path, version: &str, seconds: u64) {
        let file = std::fs::OpenOptions::new().write(true).open(root.join(version).join(STAMP)).unwrap();
        file.set_modified(UNIX_EPOCH + Duration::from_secs(1_000_000 + seconds)).unwrap();
    }

    #[test]
    fn a_build_is_a_name_that_a_windows_folder_keeps_and_that_a_script_may_say() {
        for good in ["9d8b40f12", "9d8b40f12+0f0f0f0", "0.1.0-alpha.3", "v1_2", "A", "console", "nullable", "com10", "lpt", "COM"] {
            assert!(is_version(good), "{good}");
        }
        for bad in [
            "", ".", "..", "-x", ".hidden", "a b", "a/b", r"a\b", "a:b", "C:x", "x*", "1.2.", "CON", "con", "Nul", "NUL.txt", "aux.x", "PRN", "COM1", "com9.exe", "LPT3", "lpt0",
            &"x".repeat(41), "\u{e9}", "a\u{0}b",
        ] {
            assert!(!is_version(bad), "{bad:?}");
        }
        assert!(is_version(&"x".repeat(40)), "the longest that a build is");
    }

    #[test]
    fn a_pointer_is_one_line_that_names_a_build_and_is_read_past_a_mark_and_line_ends_and_nothing_else_is() {
        let text = pointer_text("9d8b40f12").unwrap();
        assert_eq!(text, "9d8b40f12\r\n");
        assert_eq!(read_pointer(text.as_bytes()), Some("9d8b40f12".to_string()));
        for same in ["9d8b40f12", "9d8b40f12\n", "  9d8b40f12 \r\nsecond line", "\u{feff}9d8b40f12\r\n"] {
            assert_eq!(read_pointer(same.as_bytes()), Some("9d8b40f12".to_string()), "{same:?}");
        }
        for none in ["", "\r\n", r"..\evil", "../evil", r"C:\x\cursio.exe", "a b", "CON", "x\0y"] {
            assert_eq!(read_pointer(none.as_bytes()), None, "{none:?}");
        }
        // A text saved as UTF-16 (what `>` of Windows PowerShell writes) is another encoding, and no name.
        let wide: Vec<u8> = "\u{feff}9d8b40f12\r\n".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(read_pointer(&wide), None);
        assert!(pointer_text("..").is_none() && pointer_text("NUL").is_none());
    }

    #[test]
    fn the_launcher_runs_the_program_that_the_pointer_names_with_the_words_it_was_given() {
        let text = launcher_text();
        assert!(text.is_ascii() && text.contains("\r\n") && !text.replace("\r\n", "").contains('\n'), "every line ends as a batch file's does");
        assert!(text.contains("\"%ROOT%%VERSION%\\cursio.exe\" %*"), "the words are passed on as they came");
        assert!(text.contains("set /p VERSION=<\"%ROOT%current\""), "what current says is what is run");
        assert!(!text.contains('(') && !text.contains(')'), "no block of parentheses: a path with (x86) in it would end it");
        assert_eq!(text.matches("exit /b 9009").count(), 3, "no build current, a build that is not there, and no stub beside the launcher");
        let install = Install::in_local(r"C:\Users\x\AppData\Local");
        assert!(install.root().ends_with(r"Programs\Cursio") && install.launcher() == install.root().join("cursio.cmd"), "{:?}", install.root());
    }

    #[test]
    fn the_launcher_starts_the_stub_for_the_window_so_that_no_console_of_the_program_is_made_and_runs_a_verb_in_place() {
        let text = launcher_text();
        let lines: Vec<&str> = text.split("\r\n").collect();
        let at = |wanted: &str| lines.iter().position(|line| *line == wanted).unwrap_or_else(|| panic!("no line `{wanted}` in the launcher:\n{text}"));
        // No words is the window. The test for it comes after the two that need a program to be there and before the line that runs the program in place.
        let no_words = at("if \"%~1\"==\"\" goto window");
        let in_place = at("\"%ROOT%%VERSION%\\cursio.exe\" %*");
        assert!(at("if not exist \"%ROOT%%VERSION%\\cursio.exe\" goto missing") < no_words && no_words < in_place);
        // A verb ends with the program's own code, and the label of the window follows that line, so that a verb never falls into it.
        assert_eq!(lines[in_place + 1], "exit /b %ERRORLEVEL%");
        assert_eq!(lines[in_place + 2], ":window");
        // The window is the stub, which stands beside the launcher: it is looked for first, and said in words when it is not there. It is started with `start`,
        // the title left empty so that the program is not taken for it, and the launcher ends at once with 0: what `start` leaves in `%ERRORLEVEL%` is what was
        // there before it, not a word of its own, so the code is not read from there. There is no `/min`: the stub makes the program no console window to minimise.
        assert_eq!(lines[in_place + 3], "if not exist \"%ROOT%cursio-launch.exe\" goto nostub");
        assert_eq!(lines[in_place + 4], "start \"\" \"%ROOT%cursio-launch.exe\"");
        assert_eq!(lines[in_place + 5], "exit /b 0");
        assert!(!text.contains("/min"), "nothing is started minimised: the program has no console of its own to keep off the screen");
        assert_eq!(STUB, "cursio-launch.exe");
        // The program is named twice: the test that it is there, and the one run in place. The window's own start names the stub and not the program.
        assert_eq!(lines.iter().filter(|line| line.contains("cursio.exe")).count(), 2);
        assert_eq!(lines.iter().filter(|line| line.contains("cursio-launch.exe")).count(), 3, "the test that it is there, the `start`, and the words when it is not");
    }

    /// What a stand-in for `cursio.exe` is when the next tests run it: this test program, which says where it runs from and ends with the code
    /// that it was asked for, or says that it is ready and waits until its input ends. Run by itself it is asked for nothing and passes.
    #[cfg(windows)]
    const STAND_IN: &str = "win_install::tests::a_stand_in_for_cursio_waits_or_says_where_it_runs_from_as_the_test_that_started_it_asks";

    #[cfg(windows)]
    #[test]
    fn a_stand_in_for_cursio_waits_or_says_where_it_runs_from_as_the_test_that_started_it_asks() {
        use std::io::{Read as _, Write as _};
        let Ok(asked) = std::env::var("CURSIO_TEST_STAND_IN") else { return };
        if asked == "wait" {
            println!("READY");
            std::io::stdout().flush().unwrap();
            let _ = std::io::stdin().read_to_end(&mut Vec::new());
            std::process::exit(0);
        }
        println!("RAN {}", std::env::current_exe().unwrap().display());
        std::process::exit(asked.parse().unwrap());
    }

    /// A program that runs from `exe` for as long as this is held: the stand-in, a copy of this test program that waits until its input ends. It
    /// is held by the system as any program that runs is.
    #[cfg(windows)]
    struct Running {
        child: std::process::Child,
        exe: PathBuf,
    }

    #[cfg(windows)]
    impl Running {
        fn from(exe: &Path) -> Running {
            use std::io::BufRead as _;
            let mut command = std::process::Command::new(exe);
            command.args(["--exact", STAND_IN, "--nocapture", "--test-threads=1"]).env("CURSIO_TEST_STAND_IN", "wait");
            command.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
            let mut child = command.spawn().expect("the stand-in starts");
            let out = child.stdout.take().unwrap();
            let (said, ready) = std::sync::mpsc::channel();
            // The reader goes on to the end of the output, so that the program never meets a pipe that is shut when it ends.
            std::thread::spawn(move || {
                for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
                    if line.contains("READY") {
                        let _ = said.send(());
                    }
                }
            });
            let running = Running { child, exe: exe.to_path_buf() };
            ready.recv_timeout(crate::testkit::slack_for(Duration::from_secs(60))).expect("the stand-in says it is ready");
            running
        }

        fn is_running(&mut self) -> bool {
            self.child.try_wait().unwrap().is_none()
        }

        /// The program ends, as one does when its input ends, and is waited for, and so is the system's hold on its file, which another program
        /// (one that looks at what has just run) may keep for a moment after.
        fn ends(mut self) {
            drop(self.child.stdin.take());
            let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(60));
            while self.is_running() && std::time::Instant::now() < until {
                std::thread::sleep(Duration::from_millis(20));
            }
            assert!(!self.is_running(), "the stand-in ends when its input does");
            while std::fs::OpenOptions::new().write(true).open(&self.exe).is_err() && std::time::Instant::now() < until {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }

    #[cfg(windows)]
    impl Drop for Running {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    /// Windows only: the launcher, as it is written, is run for real. The folder has a space and parentheses in its name, as `Program Files (x86)`
    /// has, which end a block of parentheses and a word that is not quoted.
    #[cfg(windows)]
    #[test]
    fn the_launcher_runs_what_the_pointer_names_ends_with_its_code_and_says_in_words_when_it_cannot() {
        let scratch = Scratch::new("win-install-launcher");
        let install = Install::at(scratch.create().join("Program Files (x86)").join("Cursio"));
        let stand_in = std::env::current_exe().unwrap();
        for version in ["v1", "v2"] {
            let program = install.exe(version).unwrap();
            std::fs::create_dir_all(program.parent().unwrap()).unwrap();
            // A link, not a copy: the program is as big as the tests are. A disk that cannot link is given a copy.
            if std::fs::hard_link(&stand_in, &program).is_err() {
                std::fs::copy(&stand_in, &program).unwrap();
            }
        }
        std::fs::write(install.launcher(), launcher_text()).unwrap();
        let pointer = install.root().join(CURRENT);
        let run = |code: &str| {
            let mut command = std::process::Command::new(install.launcher());
            command.args(["--exact", STAND_IN, "--nocapture", "--test-threads=1"]).env("CURSIO_TEST_STAND_IN", code).stdin(std::process::Stdio::null());
            let done = command.output().unwrap();
            (done.status.code(), String::from_utf8_lossy(&done.stdout).into_owned(), String::from_utf8_lossy(&done.stderr).into_owned())
        };
        let ran = |said: &str, version: &str| {
            let place = said.split_once("RAN ").and_then(|(_, place)| place.lines().next()).unwrap_or_default().trim().to_lowercase();
            place.ends_with(&format!(r"\{version}\cursio.exe"))
        };

        // No pointer: nothing is run, and the words say so and say where.
        let (code, out, err) = run("7");
        assert_eq!(code, Some(9009), "{out}{err}");
        assert!(err.contains("no build is current") && err.contains("Program Files (x86)") && !out.contains("RAN"), "{out}{err}");
        // A pointer to a build that is not there.
        std::fs::write(&pointer, pointer_text("v3").unwrap()).unwrap();
        let (code, out, err) = run("7");
        assert_eq!(code, Some(9009), "{out}{err}");
        assert!(err.contains("the build \"v3\" is not in") && !out.contains("RAN"), "{out}{err}");
        // A pointer to a build that is: its program is run, with the words as they were given, and the launcher ends with its code.
        std::fs::write(&pointer, pointer_text("v1").unwrap()).unwrap();
        let (code, out, err) = run("7");
        assert_eq!(code, Some(7), "{out}{err}");
        assert!(ran(&out, "v1") && !ran(&out, "v2") && out.contains("running 1 test"), "{out}{err}");
        // Made current, another is run: the same launcher, the same words, and a code of another value.
        crate::atomic_file::write(&pointer, pointer_text("v2").unwrap().as_bytes(), crate::atomic_file::Mode::Usual).unwrap();
        let (code, out, err) = run("0");
        assert_eq!(code, Some(0), "{out}{err}");
        assert!(ran(&out, "v2") && !ran(&out, "v1"), "{out}{err}");
        // Given no words (the window) and with no stub beside it, nothing is started, and the words say which file is not there and where.
        let done = std::process::Command::new(install.launcher()).stdin(std::process::Stdio::null()).output().unwrap();
        let (out, err) = (String::from_utf8_lossy(&done.stdout).into_owned(), String::from_utf8_lossy(&done.stderr).into_owned());
        assert_eq!(done.status.code(), Some(9009), "{out}{err}");
        assert!(err.contains("cursio-launch.exe is not in") && err.contains("Program Files (x86)") && !out.contains("RAN"), "{out}{err}");
    }

    #[test]
    fn the_build_that_runs_is_known_by_the_folder_its_program_is_in() {
        let root = Path::new("root").join("Cursio");
        assert_eq!(version_that_runs(&root, &root.join("9d8b40f12").join("cursio.exe")), Some("9d8b40f12".to_string()));
        assert_eq!(version_that_runs(&root, &root.join("9D8B40F12").join("CURSIO.EXE")), Some("9D8B40F12".to_string()), "case is no matter to Windows");
        for elsewhere in [
            root.join("cursio.exe"),
            root.join("9d8b40f12").join("other.exe"),
            root.join("..").join("9d8b40f12").join("cursio.exe"),
            root.join("NUL").join("cursio.exe"),
            root.join("a").join("9d8b40f12").join("cursio.exe"),
        ] {
            assert_eq!(version_that_runs(&root, &elsewhere), None, "{elsewhere:?}");
        }
    }

    #[test]
    fn a_pointer_that_names_a_build_that_is_not_there_names_none_and_a_program_is_current_when_its_folder_is_what_the_pointer_names() {
        let scratch = Scratch::new("win-install-pointer");
        let root = scratch.create().to_path_buf();
        let install = Install::at(&root);
        assert_eq!((install.current(), install.previous(), install.versions()), (None, None, vec![]));
        make(&root, "v1", "one");
        make(&root, "v2", "two");
        std::fs::write(root.join(CURRENT), pointer_text("v9").unwrap()).unwrap();
        assert_eq!(install.current(), None, "v9 is not there");
        std::fs::write(root.join(CURRENT), pointer_text("v1").unwrap()).unwrap();
        assert_eq!(install.current(), Some("v1".to_string()));
        std::fs::write(root.join(CURRENT), b"\xEF\xBB\xBFv1\r\n").unwrap();
        assert_eq!(install.current(), Some("v1".to_string()), "a pointer that an editor saved with a mark");
        std::fs::create_dir_all(root.join("v3")).unwrap();
        assert_eq!(install.versions().len(), 2, "a folder with no program is no build");
        // The program of the build that is current is the current build; the other is a build that is kept, and a stranger is none.
        assert_eq!(install.runs_current(&root.join("v1").join(EXE)), Some(true));
        assert_eq!(install.runs_current(&root.join("V1").join("Cursio.exe")), Some(true), "as Windows names it");
        assert_eq!(install.runs_current(&root.join("v2").join(EXE)), Some(false));
        assert_eq!(install.runs_current(&scratch.path().join("elsewhere").join("v1").join(EXE)), None);
    }

    /// Windows only: an update while the build that is current runs, which is the case the folders are for. The program is a real one, started from
    /// the folder, so that it is the system that holds its file.
    #[cfg(windows)]
    #[test]
    fn an_update_goes_into_a_folder_of_its_own_and_never_over_a_program_that_runs() {
        let scratch = Scratch::new("win-install-running");
        let root = scratch.create().join("Cursio");
        let (new, test_program) = (scratch.path().join("new.exe"), std::env::current_exe().unwrap());
        std::fs::write(&new, program("two")).unwrap();
        let install = Install::at(&root);

        // The first build, which is made to run.
        let (plan, _) = update(&install, "v1", &test_program);
        assert!(plan.send && plan.file == "cursio-v1" && plan.previous.is_none(), "{plan:?}");
        assert_eq!((install.current(), install.previous()), (Some("v1".to_string()), None));
        let (first, size) = (install.exe("v1").unwrap(), std::fs::metadata(&test_program).unwrap().len());
        let mut running = Running::from(&first);

        // The way that does not work, which is what an update was: a new build on the name of the one that runs. The system refuses each.
        let over = scratch.path().join("over.exe");
        std::fs::copy(&new, &over).unwrap();
        assert!(std::fs::copy(&new, &first).is_err(), "written over");
        assert!(std::fs::rename(&over, &first).is_err(), "renamed over");
        assert!(std::fs::remove_file(&first).is_err(), "removed");
        assert_eq!(std::fs::metadata(&first).unwrap().len(), size, "and what runs is as it was");

        // The way that does: the new build in a folder of its own, made current while the old one runs.
        let (plan, applied) = update(&install, "v2", &new);
        assert!(plan.send && plan.previous.as_deref() == Some("cursio-v1") && applied == Applied::default(), "{plan:?} {applied:?}");
        assert_eq!(std::fs::read(install.exe("v2").unwrap()).unwrap(), program("two"));
        assert_eq!((install.current(), install.previous()), (Some("v2".to_string()), Some("v1".to_string())));
        assert!(running.is_running() && std::fs::metadata(&first).unwrap().len() == size, "the program that runs was not touched");
        assert_eq!((install.runs_current(&first), install.runs_current(&install.exe("v2").unwrap())), (Some(false), Some(true)), "it runs a build that is not current now");
        let names: Vec<String> = std::fs::read_dir(&root).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
        assert!(names.iter().all(|name| !name.contains("part") && !name.contains("new")) && std::fs::read_dir(root.join("v2")).unwrap().count() == 2, "nothing half made is left: {names:?}");

        // A build that is there is not put again; one that is wanted again is chosen.
        let again = install.stage("v2", &test_program).unwrap_err();
        assert_eq!(again.kind(), io::ErrorKind::AlreadyExists, "{again}");
        assert_eq!(std::fs::read(install.exe("v2").unwrap()).unwrap(), program("two"));
        let (plan, _) = update(&install, "v1", &test_program);
        assert!(!plan.send && plan.renew, "{plan:?}");
        assert_eq!((install.current(), install.previous()), (Some("v1".to_string()), Some("v2".to_string())), "going back to the one that runs");
        running.ends();
    }

    #[test]
    fn five_updates_leave_three_builds_a_current_one_and_one_to_go_back_to() {
        let scratch = Scratch::new("win-install-five");
        let (root, from) = (scratch.create().join("Cursio"), scratch.path().join("from.exe"));
        std::fs::write(&from, program("x")).unwrap();
        let install = Install::at(&root);
        let mut done = Vec::new();
        for (at, version) in ["v1", "v2", "v3", "v4", "v5"].into_iter().enumerate() {
            let (plan, applied) = update(&install, version, &from);
            assert!(plan.send && !plan.nothing, "{version} is new: {plan:?}");
            aged(&root, version, at as u64);
            done.push(applied);
        }
        assert_eq!(install.versions(), ["v5", "v4", "v3"].map(String::from), "the newest three are kept");
        assert_eq!((install.current(), install.previous()), (Some("v5".to_string()), Some("v4".to_string())));
        assert_eq!((&done[3].removed, &done[4].removed), (&vec!["v1".to_string()], &vec!["v2".to_string()]), "each update took away the oldest");
        assert!(done.iter().all(|applied| applied.kept_in_use.is_empty()));
        assert!(!root.join("v1").exists() && !root.join("v2").exists(), "the folders are gone, not only their programs");

        // Going back is a switch of the same kind: it takes nothing away, and what was current is what going back goes to.
        let back = crate::remote_update::plan_rollback(&install.there()).unwrap();
        install.apply(&back).unwrap();
        assert_eq!((install.current(), install.previous()), (Some("v4".to_string()), Some("v5".to_string())));
        // A build that is kept and is chosen is made the newest, so that it is not the next to go.
        let renew = install.plan("v3").unwrap();
        assert!(!renew.send && renew.renew);
        install.apply(&renew).unwrap();
        assert_eq!((install.current(), install.previous()), (Some("v3".to_string()), Some("v4".to_string())));
        assert_eq!(install.versions()[0], "v3");
        // What is current already is not planned again.
        assert!(install.plan("v3").unwrap().nothing);
        // A build that cannot be a folder's name is neither planned nor put there.
        assert!(install.plan("CON").is_err() && install.plan("1.2.").is_err());
        assert_eq!(install.stage("CON", &from).unwrap_err().kind(), io::ErrorKind::InvalidInput);
    }

    /// Windows only: a build that cannot be removed because a program runs from it is kept, said, and left whole; it goes at the next update
    /// after the program has ended.
    #[cfg(windows)]
    #[test]
    fn a_build_that_a_program_runs_from_is_kept_and_said_and_goes_when_the_program_ends() {
        let scratch = Scratch::new("win-install-kept");
        let (root, test_program) = (scratch.create().join("Cursio"), std::env::current_exe().unwrap());
        let install = Install::at(&root);
        let mut running = None;
        let mut done = Vec::new();
        for (at, version) in ["v1", "v2", "v3", "v4", "v5"].into_iter().enumerate() {
            let (_, applied) = update(&install, version, &test_program);
            aged(&root, version, at as u64);
            if version == "v1" {
                // The server of the first build runs through all of the updates.
                running = Some(Running::from(&install.exe("v1").unwrap()));
            }
            done.push(applied);
        }
        assert_eq!((&done[3].removed, &done[3].kept_in_use), (&vec![], &vec!["v1".to_string()]), "the fourth update would take v1, which runs");
        assert_eq!((&done[4].removed, &done[4].kept_in_use), (&vec!["v2".to_string()], &vec!["v1".to_string()]), "and the fifth takes v2, and v1 stays");
        assert_eq!(install.versions(), ["v5", "v4", "v3", "v1"].map(String::from), "v1 is older than the three newest and stays");
        assert!(install.exe("v1").unwrap().is_file() && root.join("v1").join(STAMP).is_file(), "and its folder is whole");
        running.take().unwrap().ends();

        let (_, sixth) = update(&install, "v6", &test_program);
        assert_eq!((sixth.removed.contains(&"v1".to_string()), sixth.kept_in_use.is_empty()), (true, true), "the program has ended, and the build goes: {sixth:?}");
        assert!(!root.join("v1").exists());
    }
}

//! The first step of an update on a Mac: the dmg that the download kept is opened, the one app in it is copied out into the stage (Cursio's own folder, on the disk of the app that runs), and the image is
//! let go. The image is attached the way `release/install.sh` attaches it (`-nobrowse`, so that no Finder window and no icon show; `-readonly`; `-noverify`, because the download was checked against
//! its sum already; `-noautoopen`), at a folder of its own in `updates/install/` and never in `/Volumes`.
//!
//! The copy is made in a folder that is not its name (`stage/.incoming-N`) and is renamed to its name only when `ditto` has ended well, so that a copy that is there under its name is whole, and a
//! try that was killed leaves only what the next try sweeps away.

use super::{install_dir, stage_dir, staged};
use crate::io_words;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// How long the image may take to open: a disk that is slow, or a system that looks at a new image first, can take a while, and a prompt that nobody can answer would take for ever.
const ATTACH_WITHIN: Duration = Duration::from_secs(120);
/// How long the copy may take: the app is a few hundred megabytes.
pub(super) const COPY_WITHIN: Duration = Duration::from_secs(600);
/// How long one try to let the image go may take.
const DETACH_WITHIN: Duration = Duration::from_secs(30);
/// The most of what a program says on its error output that is read: the last line of it is all that is told.
pub(super) const MOST_SAID: u64 = 8192;
/// The most of that line that is told.
const MOST_WORDS: usize = 160;

/// So that two tries in one process never share a folder.
pub(super) static NEXT: AtomicU64 = AtomicU64::new(0);

/// The programs an update starts, as places. Found as `curl` is, so that a script puts stand-ins first on the PATH (`CURSIO_PATH_ONLY`) and a test names its own.
#[derive(Clone, Debug)]
pub struct Programs {
    pub hdiutil: PathBuf,
    pub ditto: PathBuf,
    /// Opens the new app (`open -n APP`).
    pub open: PathBuf,
    /// Runs the small script that starts the new build once this window has ended.
    pub sh: PathBuf,
    /// How long to wait between two tries to let the image go.
    pub detach_pause: Duration,
}

impl Programs {
    /// The programs of this Mac.
    pub fn system() -> Programs {
        Programs {
            hdiutil: crate::agents::on_path("hdiutil"),
            ditto: crate::agents::on_path("ditto"),
            open: crate::agents::on_path("open"),
            sh: PathBuf::from("/bin/sh"),
            detach_pause: Duration::from_secs(1),
        }
    }
}

/// What a program that was run said, as one line to tell a person: its last non-empty line, cut between whole letters.
pub(super) fn last_line(said: &[u8]) -> String {
    let text = String::from_utf8_lossy(said);
    let line = text.lines().map(str::trim).rev().find(|line| !line.is_empty()).unwrap_or("");
    crate::graphemes::head(line, MOST_WORDS).to_string()
}

/// A sentence with what the program said after it, where it said something.
pub(super) fn with_said(words: &str, said: &str) -> String {
    if said.is_empty() { words.to_string() } else { format!("{words}: {said}") }
}

/// Runs `command` with no input, its output dropped and what it says on its error output kept, and gives how it ended and the last line of that. It is stopped when it has not ended within `within`.
fn run(mut command: Command, within: Duration, name: &str) -> Result<(ExitStatus, String), String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| io_words::not_started(name, &error))?;
    let stderr = child.stderr.take();
    let reader = std::thread::spawn(move || {
        let mut said = Vec::new();
        if let Some(pipe) = stderr {
            let _ = pipe.take(MOST_SAID).read_to_end(&mut said);
        }
        said
    });
    let until = Instant::now() + within;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(20)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                return Err(tr_f!("{program} did not end in {seconds} seconds", program = name, seconds = within.as_secs()));
            }
            Err(error) => return Err(io_words::why(&error)),
        }
    };
    Ok((status, last_line(&reader.join().unwrap_or_default())))
}

/// Opens the image at `dmg` at the folder `mount`.
fn attach(programs: &Programs, mount: &Path, dmg: &Path) -> Result<(), String> {
    let mut command = crate::os_exec::command(&programs.hdiutil);
    command.args(["attach", "-nobrowse", "-readonly", "-noverify", "-noautoopen", "-mountpoint"]).arg(mount).arg(dmg);
    match run(command, ATTACH_WITHIN, "hdiutil")? {
        (status, _) if status.success() => Ok(()),
        (_, said) => Err(with_said(tr!("the download would not open as a disk image"), &said)),
    }
}

/// Lets the image at `mount` go: three tries a little apart (Finder or Spotlight may look at it for a moment), and then once more with `-force`, which is safe for an image that is ours and read-only:
/// nothing is writing to it, and what was copied out of it is whole or is thrown away.
fn detach(programs: &Programs, mount: &Path) {
    let once = |force: bool| {
        let mut command = crate::os_exec::command(&programs.hdiutil);
        command.arg("detach").arg(mount).arg("-quiet");
        if force {
            command.arg("-force");
        }
        matches!(run(command, DETACH_WITHIN, "hdiutil"), Ok((status, _)) if status.success())
    };
    for _ in 0..3 {
        if once(false) {
            return;
        }
        std::thread::sleep(programs.detach_pause);
    }
    once(true);
}

/// The one app at the top of the image at `mount`. A folder that is none, two, or only a link with an app's name is refused in words: an image of anything else than one Cursio is not one to take an app from.
/// A name that begins with a dot is the system's own (a hidden folder of the volume) and is not looked at.
fn the_app_in(mount: &Path) -> Result<PathBuf, String> {
    let entries = std::fs::read_dir(mount).map_err(|error| io_words::why(&error))?;
    let mut apps = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        // `DirEntry::file_type` does not follow a link, so a link that is named like an app is no app.
        if !name.starts_with('.') && name.ends_with(".app") && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            apps.push(entry.path());
        }
    }
    match apps.len() {
        0 => Err(tr!("the disk image has no app in it").to_string()),
        1 => Ok(apps.remove(0)),
        _ => Err(tr!("the disk image has more than one app in it").to_string()),
    }
}

/// Copies the app at `source` to `to`, keeping what an app is made of (`ditto` keeps links, modes and the forks and attributes of files). The words of a full disk are the disk's own.
fn copy_out(programs: &Programs, source: &Path, to: &Path) -> Result<(), String> {
    let mut command = crate::os_exec::command(&programs.ditto);
    command.arg(source).arg(to);
    match run(command, COPY_WITHIN, "ditto")? {
        (status, _) if status.success() => Ok(()),
        (_, said) if said.contains("No space left") => Err(tr!("the disk is full").to_string()),
        (_, said) => Err(with_said(tr!("the new Cursio could not be copied out of the disk image"), &said)),
    }
}

/// How the wait for the stage came out.
enum Turn {
    /// This window may make the copy; the lock is let go when the value is.
    Mine(crate::update_check::download::Lock),
    /// The copy is whole already (another window made it while this one waited).
    Done,
    /// Another window still holds the stage after the whole wait.
    Busy,
    Failed(std::io::Error),
}

/// Takes the lock of the stage, waiting up to `wait` for the window that holds it. A copy that stands whole under its name is the end of the wait whoever holds the lock.
fn its_turn(root: &Path, copy: &Path, wait: Duration) -> Turn {
    let ready = || super::real_folder(&stage_dir(root)) && copy.parent().is_some_and(super::real_folder) && super::real_folder(copy);
    let until = Instant::now() + wait;
    loop {
        match crate::update_check::download::take(&install_dir(root)) {
            Ok(Some(lock)) => return if ready() { Turn::Done } else { Turn::Mine(lock) },
            Ok(None) if ready() => return Turn::Done,
            Ok(None) if Instant::now() >= until => return Turn::Busy,
            Ok(None) => std::thread::sleep(STAGE_LOOK.min(until.saturating_duration_since(Instant::now()).max(Duration::from_millis(1)))),
            Err(error) => return Turn::Failed(error),
        }
    }
}

/// Takes away what an earlier try left that nothing holds: every stage (the folder keeps one copy, and this try is making it), and the folders that were made to attach an image at (an image that is
/// still attached there is let go first, and a folder that is still not empty after that is left).
pub(super) fn sweep(programs: &Programs, root: &Path) -> Result<(), String> {
    super::prepare_sweep(root)?;
    match std::fs::remove_dir_all(stage_dir(root)) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(io_words::why(&error)),
    }
    let Ok(entries) = std::fs::read_dir(install_dir(root)) else { return Ok(()) };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with("mount-") && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            detach(programs, &entry.path());
            let _ = std::fs::remove_dir(entry.path());
        }
    }
    Ok(())
}

/// How long a window waits for another that is putting the new build in the stage before it says so: the stage has one maker at a time, as the download has (`update_check::download`), because the
/// sweep of one window takes away the folders that another is copying into and the image that it has open.
const STAGE_WAIT: Duration = Duration::from_secs(180);

/// How often a window that waits for the stage looks again.
const STAGE_LOOK: Duration = Duration::from_millis(250);

/// Puts the copy of the new build in the stage: the dmg at `dmg` is opened, its one app is copied out, and the image is let go. The copy is where `staged` says (named like `app`, the app that runs), and
/// that path is given. A copy that is there already is the one that an earlier try made whole and is not made again: `check` says whether it is the build that was meant. Where another window is making
/// it, this one waits for that window to end and takes its copy.
pub fn stage(programs: &Programs, root: &Path, app: &Path, version: &str, dmg: &Path) -> Result<PathBuf, String> {
    stage_waiting(programs, root, app, version, dmg, STAGE_WAIT)
}

/// `stage` with how long to wait for another window given.
pub(super) fn stage_waiting(programs: &Programs, root: &Path, app: &Path, version: &str, dmg: &Path, wait: Duration) -> Result<PathBuf, String> {
    if install_dir(root).is_symlink() {
        return Err(io_words::why(&std::io::ErrorKind::InvalidInput.into()));
    }
    let copy = staged(root, app, version).ok_or_else(|| tr!("the version of the new Cursio is not one that can be put in a folder").to_string())?;
    // The same version may still hold the old bundle after an interrupted exchange.
    // Reconcile it before the cache hit so this retry can copy the requested build.
    let made = |error: std::io::Error| io_words::why(&error);
    if super::real_folder(&stage_dir(root)) && copy.parent().is_some_and(super::real_folder) && copy.with_file_name(".exchange").try_exists().map_err(made)? {
        let _turn = super::restart::turn(root)?;
        super::available(root)?;
        super::restore_backup(root, version).map_err(|error| io_words::why(&error))?;
    }
    if super::whole_copy(root, app, version).is_some() {
        return Ok(copy);
    }
    std::fs::create_dir_all(install_dir(root)).map_err(made)?;
    // One window at a time: the lock is let go when this function ends, whatever way it does.
    let _turn = match its_turn(root, &copy, wait) {
        Turn::Mine(lock) => lock,
        Turn::Done => return Ok(copy),
        Turn::Busy => return Err(tr!("another window is putting the new Cursio in its folder, and it has not ended").to_string()),
        Turn::Failed(error) => return Err(made(error)),
    };
    sweep(programs, root)?;
    let unique = format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
    let (mount, incoming) = (install_dir(root).join(format!("mount-{unique}")), stage_dir(root).join(format!(".incoming-{unique}")));
    let inside = incoming.join(copy.file_name().unwrap_or_default());
    std::fs::create_dir_all(&incoming).map_err(made)?;
    if let Err(error) = std::fs::create_dir(&mount) {
        let _ = std::fs::remove_dir_all(&incoming);
        return Err(made(error));
    }
    let copied = match attach(programs, &mount, dmg) {
        Ok(()) => {
            let copied = the_app_in(&mount).and_then(|source| copy_out(programs, &source, &inside));
            detach(programs, &mount);
            copied
        }
        Err(words) => Err(words),
    };
    let _ = std::fs::remove_dir(&mount);
    let whole = copied.and_then(|()| {
        let folder = copy.parent().ok_or_else(|| tr!("the new Cursio has no folder to be put in").to_string())?;
        std::fs::create_dir_all(folder).map_err(made)?;
        super::place::rename_free(&inside, &copy).map_err(made)
    });
    let _ = std::fs::remove_dir_all(&incoming);
    match whole {
        Ok(()) => Ok(copy),
        Err(words) => {
            let _ = std::fs::remove_dir(copy.parent().unwrap_or(&incoming));
            Err(words)
        }
    }
}

//! The move that a person confirmed: this Cursio, which runs from a disk image, is put in Applications. It is the half of `offer` that writes, and it trusts nothing that `offer` read: every fact is read again at the
//! moment it matters, and a fact that changed is a refusal in words, with nothing moved.
//!
//! The order, which is the whole safety of it:
//! 1. A replacement needs its own agreement (`Agreed::Replace`), asked after the person chose to move: a plan that replaces an app and was not agreed to that is refused before anything is read or written.
//! 2. This app and the place are looked at again (`recheck`): this app must still be the same folder with the same identifier and version (the image may have been ejected, or another app put on it); what stands at the
//!    target must be what the plan said (nothing, or the very Cursio that was named: the same folder, identifier and version); the folder must be one this person can write; an app that is replaced must be the person's own
//!    and must not be open.
//! 3. The copy is made in Cursio's own folder (`stage`), where the stage has one maker at a time, with the program `ditto` that keeps links, modes and forks. It can be cancelled at any moment: the copy that was begun is taken
//!    away, and nothing else was touched. It is the same copy, in the same place, that an update makes, so every later step is the one that an update has proved.
//! 4. The copy is checked (`check`): its plist says the identifier and version of this app, and its program, asked, says the same version and its language. A copy that is not is taken away.
//! 5. The place is looked at once more, and only then the copy takes it: a name that is free is taken with `RENAME_EXCL` (it fails where anything has appeared), and an old Cursio is exchanged out (`replace`) and kept for a
//!    way back. Nothing is written into an app that exists, and no setting, project or history of the person is read or written by any of it.

use super::image::{COPY_WITHIN, MOST_SAID, NEXT, Programs, last_line, sweep, with_said};
use super::offer::{Places, Plan};
use super::standing::{self, Occupant};
use super::{IDENTIFIER, discard, install_dir, replace, stage_dir, staged};
use crate::command_link::shown;
use crate::io_words;
use crate::update_check::download;
use crate::win_install::beside::Checked;
use crate::win_install::says::Said;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// How long a move waits for another window that is making a copy in the stage: the person is looking at the card, so it is a few seconds and then it says so.
pub const STAGE_WAIT: Duration = Duration::from_secs(5);
/// How often a move that waits for the stage looks again, and how often a copy looks at the cancel.
const LOOK: Duration = Duration::from_millis(20);

/// What the person agreed to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agreed {
    /// The move was asked for. It is enough where nothing stands at the target.
    Put,
    /// The person was asked, by itself, whether to replace the Cursio that stands at the target, and said yes.
    Replace,
}

/// What a move is given to work with: the programs, Cursio's own folder, the answers about places, and the things that a test puts its own in the place of.
pub struct Outside<'a> {
    pub programs: &'a Programs,
    /// Cursio's own folder (`config::data_dir`).
    pub root: &'a Path,
    pub places: &'a dyn Places,
    /// Whether a program of the app at the path runs now.
    pub in_use: &'a dyn Fn(&Path) -> bool,
    /// The number of the language that this window speaks to its session server.
    pub ours: u32,
    /// Asks the program of the copy who it is (`says::ask`).
    pub ask: &'a dyn Fn(&Path) -> Result<Said, String>,
    /// Set by the person's cancel.
    pub cancel: &'a AtomicBool,
    /// How long to wait for another window that holds the stage (`STAGE_WAIT`).
    pub wait: Duration,
}

/// What a move did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    /// Where this Cursio stands now.
    pub app: PathBuf,
    /// Where the Cursio that it replaced is kept for a way back; none where none was replaced (or where the old one could not be moved there and stays under the name that the exchange left it).
    pub kept: Option<PathBuf>,
    /// What the copy said of itself: the version, and whether the panes that run now can stay when it is started.
    pub checked: Checked,
}

/// Why a move did not happen. In every case the app that runs, the app that stood at the target and the person's own files are as they were; the words say what to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stop {
    /// The person cancelled.
    Cancelled,
    /// The plan replaces an app and the person has not agreed to that.
    NotAgreed,
    /// This Cursio is no longer what was offered: its folder is gone (the image was ejected) or is another app, identifier or version.
    SourceChanged,
    /// What stands at the target is no longer what the person was asked about: it appeared, went away, is another app, another version, another folder.
    TargetChanged(PathBuf),
    /// This person cannot write in the folder.
    ReadOnly(PathBuf),
    /// The app at the target belongs to another account.
    NotYours(PathBuf),
    /// The folder is on another disk than Cursio's own folder.
    OtherDisk(PathBuf),
    /// A program of the app at the target runs: it is not replaced under a window that is open.
    InUse(PathBuf),
    /// Another window is putting a build in Cursio's folder of copies, and has not ended.
    Busy,
    /// A step failed; the words are the system's own, in a sentence.
    Failed(String),
}

impl Stop {
    /// The sentence for the card, with the home folder as `~`.
    pub fn words(&self, home: Option<&Path>) -> String {
        let at = |path: &Path| shown(path, home);
        match self {
            Stop::Cancelled => tr!("Cancelled. Nothing was changed.").to_string(),
            Stop::NotAgreed => tr!("The replacement was not confirmed, so nothing was changed.").to_string(),
            Stop::SourceChanged => tr!("This Cursio is not where it was (the disk image may have been ejected), so nothing was copied.").to_string(),
            Stop::TargetChanged(app) => tr_f!("{app} changed while you were asked, so it was left as it is.", app = at(app)),
            Stop::ReadOnly(folder) => tr_f!("You cannot write in {folder}, so nothing was copied.", folder = at(folder)),
            Stop::NotYours(app) => tr_f!("{app} belongs to another account, so Cursio cannot replace it.", app = at(app)),
            Stop::OtherDisk(folder) => tr_f!("{folder} is on another disk than Cursio's own folder, so nothing was copied.", folder = at(folder)),
            Stop::InUse(app) => tr_f!("{app} is open. Quit it first, then try again.", app = at(app)),
            Stop::Busy => tr!("Another window is putting a Cursio in its folder. Try again in a moment.").to_string(),
            Stop::Failed(reason) => tr_f!("Cursio could not be moved: {why}", why = reason),
        }
    }
}

/// Whether the move was cancelled.
fn cancelled(out: &Outside) -> Result<(), Stop> {
    if out.cancel.load(Ordering::SeqCst) { Err(Stop::Cancelled) } else { Ok(()) }
}

/// Reads every fact of the plan again and refuses where one has changed. Nothing is written.
fn recheck(out: &Outside, plan: &Plan) -> Result<(), Stop> {
    let target = plan.target.clone();
    let folder = target.parent().ok_or_else(|| Stop::Failed(tr!("the place has no folder").to_string()))?;
    if folder.is_dir() {
        if !out.places.writable(folder) {
            return Err(Stop::ReadOnly(folder.to_path_buf()));
        }
    } else if !folder.parent().is_some_and(|above| out.places.writable(above)) {
        return Err(Stop::ReadOnly(folder.to_path_buf()));
    }
    if !out.places.on_own_disk(folder) {
        return Err(Stop::OtherDisk(folder.to_path_buf()));
    }
    if plan.replaces.is_some() {
        if !out.places.is_mine(&target) {
            return Err(Stop::NotYours(target));
        }
        if (out.in_use)(&target) {
            return Err(Stop::InUse(target));
        }
    }
    // Permission and running-app queries can take time. Resolve the names
    // after those calls, including a replacement with the same version.
    let now = standing::read(&plan.source.app);
    if !plan.source.app.is_dir() || now.file != plan.source.file || now.identifier != plan.source.identifier || now.version != plan.source.version {
        return Err(Stop::SourceChanged);
    }
    let own = plan.source.identifier.as_deref().unwrap_or(IDENTIFIER);
    match (&plan.replaces, standing::occupant(&target, own)) {
        (None, None) => {}
        (Some(was), Some(Occupant::Cursio(is))) if is.file == was.file && is.identifier == was.identifier && is.version == was.version => {}
        _ => return Err(Stop::TargetChanged(target)),
    }
    Ok(())
}

/// Copies the app at `source` to `to` with `ditto`, looking at the cancel as often as at the program: a cancel stops the program and takes the half copy away (the caller does, with its folder).
fn copy_app(out: &Outside, source: &Path, to: &Path) -> Result<(), Stop> {
    let failed = |words: String| Stop::Failed(words);
    let mut command = crate::os_exec::command(&out.programs.ditto);
    command.arg(source).arg(to);
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| failed(io_words::not_started("ditto", &error)))?;
    let stderr = child.stderr.take();
    let reader = std::thread::spawn(move || {
        let mut said = Vec::new();
        if let Some(pipe) = stderr {
            let _ = pipe.take(MOST_SAID).read_to_end(&mut said);
        }
        said
    });
    let until = Instant::now() + COPY_WITHIN;
    let status = loop {
        if out.cancel.load(Ordering::SeqCst) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = reader.join();
            return Err(Stop::Cancelled);
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < until => std::thread::sleep(LOOK),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                return Err(failed(tr_f!("{program} did not end in {seconds} seconds", program = "ditto", seconds = COPY_WITHIN.as_secs())));
            }
            Err(error) => return Err(failed(io_words::why(&error))),
        }
    };
    let said = last_line(&reader.join().unwrap_or_default());
    if status.success() {
        Ok(())
    } else if said.contains("No space left") {
        Err(failed(tr!("the disk is full").to_string()))
    } else {
        Err(failed(with_said(tr!("this Cursio could not be copied"), &said)))
    }
}

/// Puts `from` at `to`, a name that is free: it fails with `AlreadyExists` where anything stands there, whatever it is, because the check and the rename are one step of the system. Where the system has no such
/// step it is a look and a rename, which is only ever the answer of a system that is not a Mac.
pub(super) fn rename_free(from: &Path, to: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::ffi::OsStrExt as _;
        let c = |path: &Path| std::ffi::CString::new(path.as_os_str().as_bytes()).map_err(|_| std::io::Error::from(std::io::ErrorKind::InvalidInput));
        let (from, to) = (c(from)?, c(to)?);
        // SAFETY: both are NUL-terminated paths that live for the call, and `renamex_np` only reads them.
        if unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) } == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
    }
    #[cfg(not(target_os = "macos"))]
    {
        if std::fs::symlink_metadata(to).is_ok() {
            return Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists));
        }
        crate::os_fs::rename_over(from, to)
    }
}

/// The sentence of an error of the disk, where the rename crossed two disks the way it is told elsewhere.
fn why(error: &std::io::Error) -> String {
    if error.kind() == std::io::ErrorKind::CrossesDevices { tr!("the new Cursio and the app are on two disks").to_string() } else { io_words::why(error) }
}

/// Makes the copy of this Cursio in the stage, in a folder that is not its name until it is whole, and gives where it stands (`staged`). The stage has one maker at a time (`lock` is held by the caller).
fn make_copy(out: &Outside, plan: &Plan, version: &str) -> Result<PathBuf, Stop> {
    let copy = staged(out.root, &plan.target, version).ok_or_else(|| Stop::Failed(tr!("the version of the new Cursio is not one that can be put in a folder").to_string()))?;
    let unique = format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
    let incoming = stage_dir(out.root).join(format!(".incoming-{unique}"));
    let inside = incoming.join(copy.file_name().unwrap_or_default());
    std::fs::create_dir_all(&incoming).map_err(|error| Stop::Failed(why(&error)))?;
    let whole = copy_app(out, &plan.source.app, &inside).and_then(|()| {
        let folder = copy.parent().ok_or_else(|| Stop::Failed(tr!("the new Cursio has no folder to be put in").to_string()))?;
        std::fs::create_dir_all(folder).map_err(|error| Stop::Failed(why(&error)))?;
        rename_free(&inside, &copy).map_err(|error| Stop::Failed(why(&error)))
    });
    let _ = std::fs::remove_dir_all(&incoming);
    if whole.is_err() {
        let _ = std::fs::remove_dir(stage_dir(out.root).join(version));
    }
    whole.map(|()| copy)
}

/// Takes the lock of the stage, waiting up to `Outside::wait` for the window that holds it and looking at the cancel while it waits.
fn take_stage(out: &Outside) -> Result<download::Lock, Stop> {
    let dir = install_dir(out.root);
    if dir.is_symlink() {
        return Err(Stop::Failed(why(&std::io::ErrorKind::InvalidInput.into())));
    }
    std::fs::create_dir_all(&dir).map_err(|error| Stop::Failed(why(&error)))?;
    let until = Instant::now() + out.wait;
    loop {
        cancelled(out)?;
        match download::take(&dir) {
            Ok(Some(lock)) => return Ok(lock),
            Ok(None) if Instant::now() >= until => return Err(Stop::Busy),
            Ok(None) => std::thread::sleep(LOOK),
            Err(error) => return Err(Stop::Failed(why(&error))),
        }
    }
}

/// Puts this Cursio where the plan says, after the checks above. On `Err` nothing that stood in the target was changed and the copy that was begun is taken away. On `Ok` the folder of the copy is taken away too, unless
/// the old Cursio that the exchange left in it could not be moved to where the way back is kept: that is the way back (`Placed::kept` says where), and the next move or update takes it away.
pub fn carry_out(out: &Outside, plan: &Plan, agreed: Agreed) -> Result<Placed, Stop> {
    if plan.replaces.is_some() && agreed != Agreed::Replace {
        return Err(Stop::NotAgreed);
    }
    cancelled(out)?;
    recheck(out, plan)?;
    let version = plan.source.version.clone().ok_or(Stop::SourceChanged)?;
    let _turn = take_stage(out)?;
    // What an earlier try left that nothing holds is taken away first, as the stage of an update does: the stage keeps one copy, and this is making it.
    super::available(out.root).map_err(Stop::Failed)?;
    sweep(out.programs, out.root).map_err(Stop::Failed)?;
    make_copy(out, plan, &version)?;
    let after = |stop: Stop| {
        discard(out.root, &plan.target, &version);
        stop
    };
    // The stage lock is already held. Bind the answer to the copy on disk
    // through the final permission and running-app checks.
    let (checked, verified) = super::restart::verify_locked(out.root, &plan.source.app, &version, out.ours, out.ask).map_err(Stop::Failed)?;
    let ready = cancelled(out).and_then(|()| recheck(out, plan)).and_then(|()| cancelled(out));
    verified.recheck_copy(out.root).map_err(Stop::Failed)?;
    ready.map_err(after)?;
    let kept = commit(out, plan, &version).map_err(after)?;
    if !kept.as_deref().is_some_and(|kept| kept.starts_with(stage_dir(out.root).join(&version))) {
        discard(out.root, &plan.target, &version);
    }
    Ok(Placed { app: plan.target.clone(), kept, checked })
}

/// The one step that changes the place: a free name is taken, or an old Cursio is exchanged out. Gives where the old one is kept.
fn commit(out: &Outside, plan: &Plan, version: &str) -> Result<Option<PathBuf>, Stop> {
    if plan.replaces.is_some() {
        let replaced = replace(out.root, &plan.target, version).map_err(Stop::Failed)?;
        return Ok(Some(replaced.previous));
    }
    let copy = staged(out.root, &plan.target, version).ok_or_else(|| Stop::Failed(tr!("the version of the new Cursio is not one that can be put in a folder").to_string()))?;
    let folder = plan.target.parent().ok_or_else(|| Stop::Failed(tr!("the place has no folder").to_string()))?;
    // A folder that the first look found missing (`~/Applications`) is made one level deep and no more: its parent is the person's home, which the look found they can write.
    if !folder.exists() {
        std::fs::create_dir(folder).map_err(|error| Stop::Failed(why(&error)))?;
    }
    match rename_free(&copy, &plan.target) {
        Ok(()) => Ok(None),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Err(Stop::TargetChanged(plan.target.clone())),
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => Err(Stop::ReadOnly(folder.to_path_buf())),
        Err(error) => Err(Stop::Failed(why(&error))),
    }
}

/// Whether a program of the app at `app` runs now: any process whose program file is inside it. Only a Mac is asked; every other system says no (there is no such app).
pub fn app_in_use(app: &Path) -> bool {
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::ffi::OsStringExt as _;
        let Ok(app) = crate::os_fs::canonical(app) else { return false };
        for pid in crate::procinfo::all_pids() {
            // What the system's own header calls PROC_PIDPATHINFO_MAXSIZE.
            let mut buffer = vec![0u8; 4096];
            // SAFETY: `buffer` is as long as the length that is said.
            let length = unsafe { libc::proc_pidpath(pid as libc::c_int, buffer.as_mut_ptr().cast(), buffer.len() as u32) };
            if length <= 0 {
                continue;
            }
            buffer.truncate(length as usize);
            if PathBuf::from(std::ffi::OsString::from_vec(buffer)).starts_with(&app) {
                return true;
            }
        }
        false
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        false
    }
}

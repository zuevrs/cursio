//! The room a Task's Worktree takes, and the build output in it that can be cleared (`build99_back_forward_and_worktree_clean`, t6 to t9).
//!
//! A Worktree is made heavy by Cursio itself: a new Task is given `target`, `node_modules`, `.venv` and `.next` of the project by copy-on-write
//! (`COW_CACHES`). The window says how much a Task takes before it is archived, and `Clear build output` takes back what a build makes again.
//!
//! The measuring is bounded and gentle: it stops after `MOST_TIME` or `MOST_ENTRIES` and then says `at least`; it counts a link as the link and
//! never goes into it (a link inside `target` that points at the person's home would otherwise be counted, or cleared); it does not cross onto
//! another disk; and a file with two names is counted once, where the system gives a file a number of its own to tell its names by (a Windows file
//! has none here, and each of its names is counted). It is meant to be run away from the window's thread: `measure` takes as long as it takes up to
//! its bounds, and nothing in the window waits for it.
//!
//! What `clear_build` removes is only what a build makes again: the folders of `BUILD_OUTPUT` at the top of the Worktree (`target`, `.next`), and
//! only one that git ignores and that holds no file git tracks. `node_modules` and `.venv` are NOT in the list: a reinstall costs time and the network.
//! A link is never followed, not even when it is the folder itself, and it refuses before it touches anything while an agent is at work in the Worktree.

use super::*;
use std::collections::HashSet;
use std::fs::Metadata;
use crate::os_fs::MetadataExt;

/// The folders at the top of a Worktree that a build makes again and that may be cleared. Each is one of `COW_CACHES` (what a new Task is given
/// from the project); the two that are left out of it are what a reinstall brings back (`node_modules`, `.venv`).
pub const BUILD_OUTPUT: [&str; 2] = ["target", ".next"];
/// The longest the measuring of one part goes on.
pub const MOST_TIME: Duration = Duration::from_secs(5);
/// The most entries (files, folders and links) it looks at in one part.
pub const MOST_ENTRIES: usize = 50_000;
/// What a refusal begins with, as every other refusal of the command line does (exit 5, `control::EXIT_REFUSED`).
pub const REFUSED: &str = "refused: ";

/// How far the measuring may go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub time: Duration,
    pub entries: usize,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits { time: MOST_TIME, entries: MOST_ENTRIES }
    }
}

/// One measure: the bytes that were found, and whether there may be more (the measuring stopped at a bound, so it is `at least`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Size {
    pub bytes: u64,
    pub at_least: bool,
}

impl Size {
    /// The size as a person says it: `1.2 GB`, `at least 1.2 GB`.
    pub fn said(self) -> String {
        if self.at_least { format!("at least {}", bytes_said(self.bytes)) } else { bytes_said(self.bytes) }
    }
}

/// The two sizes of a Worktree: all of it, and the part of it that `Clear build output` would take away.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Sizes {
    /// Everything in the folder, the build output included.
    pub worktree: Size,
    /// The folders of `BUILD_OUTPUT` that may be cleared.
    pub build: Size,
}

impl Sizes {
    /// The words for the window: `Worktree 1.2 GB, build output 900 MB`; just the first part where there is no build output; none for a folder
    /// that has nothing in it (or is gone).
    pub fn words(&self) -> Option<String> {
        if self.worktree.bytes == 0 && !self.worktree.at_least {
            return None;
        }
        let whole = format!("Worktree {}", self.worktree.said());
        if self.build.bytes == 0 && !self.build.at_least {
            Some(whole)
        } else {
            Some(format!("{whole}, build output {}", self.build.said()))
        }
    }
}

/// A byte count as a person says it, 1,024 to the step as the rest of the window does: `812 B`, `14 KB`, `3.1 MB`, `900 MB`, `1.2 GB` (a tenth
/// only where the number is under ten).
pub fn bytes_said(bytes: u64) -> String {
    const UNITS: [&str; 3] = ["KB", "MB", "GB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    // The unit is the next from 1023.5: a figure that size is said with no decimal and would round up to `1024` of the smaller one.
    while value >= 1023.5 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    let tenths = (value * 10.0).round() as u64;
    if tenths >= 100 { format!("{} {}", value.round() as u64, UNITS[unit]) } else { format!("{}.{} {}", tenths / 10, tenths % 10, UNITS[unit]) }
}

// ---- the bounds ----------------------------------------------------------------------------------------------------

/// What one part of the measuring may still look at.
struct Budget {
    until: Instant,
    left: usize,
    looked: usize,
    out: bool,
}

impl Budget {
    fn new(limits: Limits) -> Budget {
        Budget { until: Instant::now() + limits.time, left: limits.entries, looked: 0, out: false }
    }

    /// Whether one more entry may be looked at; once it says no it says no.
    fn take(&mut self) -> bool {
        if self.out {
            return false;
        }
        // The clock is asked now and then, not for every entry: a read of it costs more than a look at a small file.
        if self.left == 0 || (self.looked.is_multiple_of(64) && Instant::now() >= self.until) {
            self.out = true;
            return false;
        }
        self.left -= 1;
        self.looked += 1;
        true
    }
}

/// What a file or a folder takes on the disk: its blocks, as `du` counts them.
fn used(meta: &Metadata) -> u64 {
    meta.blocks().saturating_mul(512)
}

/// The bytes under `top` (not `top` itself) and the entries that were looked at, with what is in `skip` left out. Links are counted as links and
/// not entered, a folder on another disk (`device`) is not entered, and a file that has another name already counted is not counted again (where the
/// system gives a file a number of its own: a Windows file has none here, so `dev`, `ino` and `nlink` of it say nothing and every name is counted).
fn walk(top: &Path, skip: &[PathBuf], device: u64, budget: &mut Budget, names: &mut HashSet<(u64, u64)>) -> u64 {
    let mut bytes = 0u64;
    let mut folders = vec![top.to_path_buf()];
    while let Some(folder) = folders.pop() {
        // A folder that cannot be read (no right to, or gone since it was listed) is passed over and not an error: this is a measure.
        let Ok(entries) = fs::read_dir(&folder) else { continue };
        for entry in entries {
            let Ok(entry) = entry else { continue };
            if !budget.take() {
                return bytes;
            }
            let path = entry.path();
            if skip.contains(&path) {
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(&path) else { continue };
            if meta.file_type().is_dir() {
                bytes = bytes.saturating_add(used(&meta));
                if meta.dev() == device {
                    folders.push(path);
                }
            } else {
                if meta.nlink() > 1 && !names.insert((meta.dev(), meta.ino())) {
                    continue;
                }
                bytes = bytes.saturating_add(used(&meta));
            }
        }
    }
    bytes
}

// ---- what may be cleared -------------------------------------------------------------------------------------------

/// A folder of build output at the top of a Worktree, and whether it may be cleared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub name: &'static str,
    pub path: PathBuf,
    /// `None` where it may be cleared; else why it is left alone, in lower case and with no full stop.
    pub kept: Option<String>,
}

/// The folders of `BUILD_OUTPUT` that are in `root`, each with the answer of whether it may be cleared. A name that is not there is not listed.
/// Git is asked (is it ignored? does it hold a tracked file?), so this is run away from the window's thread too.
pub fn find_build_output(root: &Path) -> Vec<Found> {
    let mut found = Vec::new();
    for name in BUILD_OUTPUT {
        let path = root.join(name);
        let kept = match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => Some(crate::io_words::why(&error)),
            Ok(meta) if meta.file_type().is_symlink() => Some("it is a link, and a link is never followed".to_string()),
            Ok(meta) if !meta.is_dir() => Some("it is a file and not a folder".to_string()),
            Ok(_) => why_not_cleared(root, name),
        };
        found.push(Found { name, path, kept });
    }
    found
}

/// Why git says that `name` in `root` is not build output to clear: it holds a file that git tracks, or it is not ignored, or git could not say.
/// The tracked files are asked first: `git check-ignore` takes a folder that holds a tracked file for a tracked path and says that it is not ignored,
/// which sends the person to the `.gitignore` when the file that was added by force is what keeps the folder.
fn why_not_cleared(root: &Path, name: &str) -> Option<String> {
    match ask(root, &["ls-files", "--", name]) {
        Ok(tracked) if tracked.is_empty() => {}
        Ok(_) => return Some("git tracks files in it".to_string()),
        Err(error) => return Some(error),
    }
    match run(root, &["check-ignore", "-q", "--", name], GIT_QUICK) {
        Ok(said) if said.ok => None,
        Ok(said) if said.err.trim().is_empty() => Some("git does not ignore it".to_string()),
        Ok(said) => Some(said.complaint()),
        Err(error) => Some(error),
    }
}

// ---- the measuring -------------------------------------------------------------------------------------------------

/// The sizes of the Worktree in `root`: the whole of it, and the build output in it that may be cleared. The two parts of the folder have a
/// bound each (`limits`), so the build output, which is usually the most of it by far, does not use up what the rest is measured with.
pub fn measure(root: &Path, limits: Limits) -> Sizes {
    let Ok(top) = fs::symlink_metadata(root) else { return Sizes::default() };
    if !top.file_type().is_dir() {
        return Sizes::default();
    }
    let device = top.dev();
    let mut names = HashSet::new();
    let clear: Vec<Found> = find_build_output(root).into_iter().filter(|found| found.kept.is_none()).collect();
    let skip: Vec<PathBuf> = clear.iter().map(|found| found.path.clone()).collect();
    let mut build = Budget::new(limits);
    let mut in_build = 0u64;
    for found in &clear {
        let Ok(meta) = fs::symlink_metadata(&found.path) else { continue };
        in_build = in_build.saturating_add(used(&meta)).saturating_add(walk(&found.path, &[], device, &mut build, &mut names));
    }
    let mut rest = Budget::new(limits);
    let outside = walk(root, &skip, device, &mut rest, &mut names);
    Sizes {
        worktree: Size { bytes: outside.saturating_add(in_build), at_least: rest.out || build.out },
        build: Size { bytes: in_build, at_least: build.out },
    }
}

// ---- the clearing --------------------------------------------------------------------------------------------------

/// A folder of build output that was left alone, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Kept {
    pub name: String,
    pub why: String,
    /// The folder is one that may be cleared and the removal failed part way (a person has to look); false where it is left alone by rule.
    pub failed: bool,
}

/// What `clear_build` did.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Cleared {
    /// How much was taken away: `at_least` where a folder was bigger than the measuring goes.
    pub freed: Size,
    /// The folders that were removed.
    pub removed: Vec<String>,
    /// The folders that were there and were left alone, each with its reason.
    pub kept: Vec<Kept>,
}

impl Cleared {
    /// What the window says when it is over: how much was cleared, and what was left and why.
    pub fn words(&self) -> String {
        let mut said = if self.removed.is_empty() {
            "There was no build output to clear.".to_string()
        } else {
            format!("Cleared {} of build output.", self.freed.said())
        };
        for kept in &self.kept {
            said.push_str(&format!(" {} was kept: {}.", kept.name, kept.why));
        }
        said
    }
}

/// Removes the build output of the Worktree at `root` (see the top of this file for what that is). `running` is who is at work in the Worktree, if
/// anyone: the folder is not touched then, and the answer is a refusal (it begins with `REFUSED`). Where the Worktree is not one that Cursio made, or
/// `root` is not the top of it, it is an error. A folder that is gone, or is taken away by someone else while this runs, is no error; one that cannot
/// be taken away entirely is kept (with the reason) and what could be taken is counted.
pub fn clear_build(root: &Path, running: Option<&str>) -> Result<Cleared, String> {
    if let Some(who) = running {
        return Err(format!("{REFUSED}{who} is at work in this Worktree: clear its build output when it is done"));
    }
    let here = made_in(root).ok_or("that folder is not a Worktree that Cursio made")?;
    if whole(&here.root) != whole(root) {
        return Err("that is a folder inside a Worktree, and not the Worktree".to_string());
    }
    let mut cleared = Cleared::default();
    for found in find_build_output(root) {
        if let Some(why) = found.kept {
            cleared.kept.push(Kept { name: found.name.to_string(), why, failed: false });
            continue;
        }
        let before = measure_folder(&found.path);
        match remove_tree(&found.path) {
            Ok(()) => {
                cleared.freed = add(cleared.freed, before);
                cleared.removed.push(found.name.to_string());
            }
            Err(error) => {
                // What was taken before it stopped is counted, and the rest is said to be kept.
                let after = measure_folder(&found.path);
                cleared.freed = add(cleared.freed, Size { bytes: before.bytes.saturating_sub(after.bytes), at_least: before.at_least || after.at_least });
                let why = format!("it could not be taken away entirely: {}", crate::io_words::why(&error));
                cleared.kept.push(Kept { name: found.name.to_string(), why, failed: true });
            }
        }
    }
    Ok(cleared)
}

fn add(a: Size, b: Size) -> Size {
    Size { bytes: a.bytes.saturating_add(b.bytes), at_least: a.at_least || b.at_least }
}

/// What one folder takes, itself and all in it, within the bounds.
fn measure_folder(folder: &Path) -> Size {
    let Ok(meta) = fs::symlink_metadata(folder) else { return Size::default() };
    let mut budget = Budget::new(Limits::default());
    let bytes = used(&meta).saturating_add(walk(folder, &[], meta.dev(), &mut budget, &mut HashSet::new()));
    Size { bytes, at_least: budget.out }
}

/// Takes the folder and all in it away. A link inside is removed as the link and never entered (`fs::remove_dir_all` does not follow one); a folder
/// that is read-only (a build may leave some) is given back its owner's right to be written and the removal is asked again.
fn remove_tree(path: &Path) -> std::io::Result<()> {
    use std::io::ErrorKind::{NotFound, PermissionDenied};
    match fs::remove_dir_all(path) {
        Err(error) if error.kind() == NotFound => Ok(()),
        Err(error) if error.kind() == PermissionDenied => {
            make_writable(path);
            match fs::remove_dir_all(path) {
                Err(again) if again.kind() == NotFound => Ok(()),
                other => other,
            }
        }
        other => other,
    }
}

/// Gives the owner read, write and search on each folder under `root` (and `root`), so that what is in it can be unlinked. Links and files are
/// not touched: a file is unlinked by the right to write the folder it is in, and a link is not followed.
fn make_writable(root: &Path) {
    use crate::os_fs::PermissionsExt;
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let Ok(meta) = fs::symlink_metadata(&folder) else { continue };
        if !meta.file_type().is_dir() {
            continue;
        }
        let mut permissions = meta.permissions();
        permissions.set_mode(permissions.mode() | 0o700);
        let _ = fs::set_permissions(&folder, permissions);
        if let Ok(entries) = fs::read_dir(&folder) {
            folders.extend(entries.flatten().map(|entry| entry.path()));
        }
    }
}

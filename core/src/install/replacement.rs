//! The last steps of a change of a file (`install::rewrite_pausing`): the copy of the file as it is, a last look at it, the step that a caller asks to have made right before the new file takes the file's place
//! (`staged`), the new file in its place, and what is put right when one of them is refused.
//!
//! The copy that `install::rewrite` keeps beside a file (`NAME.cursio-backup`) is made before the new file takes the file's place, so that the file is never changed without one. A copy that an
//! earlier change left there is the last whole copy that the person has of what the file held before that change, and the new copy takes its name. Until the file is replaced that older copy
//! was only in memory: a change that was refused after the copy (a program holds the file on Windows, or the agent saved it in the moment between) put it back, and could not tell that it
//! could not, and a process that was stopped between the copy and the rename put nothing back at all, so a second refusal or a stop took the last whole copy for good. It is now put on the disk
//! under a second name first (`NAME.cursio-backup.previous`), whole, and is taken away when the file is replaced or the older copy is back at its own name. What stays, because it could not be
//! put back or because the process was stopped, stays where a person finds it: the refusal says where, and the next change of the file puts it back when it can (`settle`).
//!
//! Every step asks a `Disk`, so that a test can refuse each of them on files of its own, and nothing here names a place of Cursio's.

use std::io;
use std::path::{Path, PathBuf};

/// How many older copies of one file stay beside it at once. One that is kept is never written over by another, so the names are counted: when all of them are taken the change is refused and
/// the places are told, for copies that nobody has looked at are not to be written over.
pub(super) const MOST: usize = 3;

/// How many times a file that a program holds is asked for again, with `HELD_PAUSE` between the asks: far longer than a virus scanner that is looking at a file that was just made holds it, and
/// short enough for a program that holds it for good to be left while the person still waits.
const HELD_TRIES: usize = 100;
const HELD_PAUSE: std::time::Duration = std::time::Duration::from_millis(5);

/// What the steps ask of the file system. The program's own is `OnDisk` in `install.rs`; a test gives it one that refuses a step.
pub(super) trait Disk {
    /// What is in the file at `path`.
    fn read(&self, path: &Path) -> io::Result<Vec<u8>>;
    /// The text of the file as a person's reader takes it, or none where it cannot be read.
    fn text_of(&self, path: &Path) -> Option<String>;
    /// Whether anything is at `path`: a file, a folder, a link, a link to nowhere.
    fn is_taken(&self, path: &Path) -> bool;
    /// Whether a file is at `path` (a link to one is).
    fn is_a_file(&self, path: &Path) -> bool;
    /// Whether a folder is at `path`.
    fn is_a_folder(&self, path: &Path) -> bool;
    /// The copy at `copy` of `bytes`, with the mode of `like`: whole or not at all, and on the disk when this returns.
    fn keep_copy(&self, like: &Path, copy: &Path, bytes: &[u8]) -> io::Result<()>;
    /// `staging` takes the place of `file`.
    fn replace(&self, staging: &Path, file: &Path) -> io::Result<()>;
    /// Takes the file at `path` away. A file that cannot be taken away (a program holds it) is left, and is not told: what is left is a copy, and a copy is what a person finds.
    fn take_away(&self, path: &Path);
}

/// Where the `n`th (from 1) older copy of the copy at `backup` is kept: `NAME.previous`, `NAME.previous.2`, and on. None of these ends as a piece of a write does (`.part`), so that nothing that
/// sweeps the pieces of a write that did not go through takes one away.
pub(super) fn previous_path(backup: &Path, n: usize) -> PathBuf {
    let mut name = backup.file_name().unwrap_or_default().to_os_string();
    name.push(if n <= 1 { ".previous".to_string() } else { format!(".previous.{n}") });
    backup.with_file_name(name)
}

/// What a change is asked to put in place.
pub(super) struct Replacing<'a> {
    /// The file as the person named it: the words of a refusal name it.
    pub(super) path: &'a Path,
    /// Where the file is (the file that a link points to).
    pub(super) target: &'a Path,
    /// The new file, whole and on the disk beside `target`.
    pub(super) staging: &'a Path,
    /// Where the copy of the file as it was is kept.
    pub(super) backup: &'a Path,
    /// The file as it was read before the change was made: none where it was not there.
    pub(super) before: Option<&'a str>,
    /// Whether the copy that is there is taken the place of at this change; where it is not it stays (the first copy of a file that a window changes at every click).
    pub(super) each: bool,
}

/// A change that was not made: what the refusal says, and what is left beside the file for a person to find.
#[derive(Debug)]
pub(super) struct Failed {
    pub(super) words: String,
    pub(super) left: Option<Left>,
}

/// An older copy of the file that is not at the copy's own name after a change that was not made.
#[derive(Debug)]
pub(super) struct Left {
    /// Where it is.
    pub(super) place: PathBuf,
    /// What refused to put it back; none where nothing did, and it stays because the copy beside the file is another writer's.
    pub(super) why: Option<io::Error>,
}

/// Puts the new file in place of the file with the copy of the file as it is beside it, and says where the copy is (none where the file was not there). Where a step is refused, what it said is
/// `Failed::words`, the file is as it was, and the copy that was beside the file is at its own name again; where that cannot be, `Failed::left` says where it is.
/// `io_at` says a refusal of the disk in the words of the program, and `copied` is what is done once the copy beside the file is made and before the file is looked at for the last time.
/// `staged` is the caller's own step, made when nothing that this knows can refuse the change is left but the replacement itself: after the copy and the last looks, and right before the new file takes the file's place.
/// A step that is refused is a change that is refused (`Failed::words` are its words, and what this did beside the file is put right); one that is made and then followed by a replacement that is refused is for the
/// caller to give back.
pub(super) fn replace<D: Disk>(
    disk: &D,
    job: &Replacing<'_>,
    io_at: &dyn Fn(&Path, io::Error) -> String,
    copied: &mut dyn FnMut(),
    staged: Option<&mut dyn FnMut() -> Result<(), String>>,
) -> Result<Option<PathBuf>, Failed> {
    let mut stage = Stage::default();
    match run(disk, job, io_at, copied, staged, &mut stage) {
        Ok(copy) => {
            if let Some(kept) = stage.kept {
                kept.done(disk);
            }
            Ok(copy)
        }
        Err(words) => Err(Failed { words, left: stage.put_right(disk, job.backup) }),
    }
}

/// What a change has done beside the file so far, which is what is put right if it is not made.
#[derive(Default)]
struct Stage {
    /// Whether this change made the copy beside the file (there was none).
    made_copy: bool,
    /// The older copy that this change put under a second name.
    kept: Option<Kept>,
}

impl Stage {
    /// A copy that this change made is the copy of a change that was not made: nothing is left beside the file. An older copy goes back to its name.
    fn put_right<D: Disk>(self, disk: &D, backup: &Path) -> Option<Left> {
        if self.made_copy {
            disk.take_away(backup);
            return None;
        }
        self.kept?.undo(disk)
    }
}

// A failed text read can also mean another writer just created a binary
// file or a dangling link. Neither is an empty slot for a first install.
fn matches_before<D: Disk>(disk: &D, job: &Replacing<'_>) -> bool {
    match job.before {
        Some(text) => disk.text_of(job.target).as_deref() == Some(text),
        None => !disk.is_taken(job.target),
    }
}

fn changed(path: &Path) -> String {
    format!("{} was changed by something else while Cursio was working on it, so nothing was written; say it again", path.display())
}

fn run<D: Disk>(
    disk: &D,
    job: &Replacing<'_>,
    io_at: &dyn Fn(&Path, io::Error) -> String,
    copied: &mut dyn FnMut(),
    staged: Option<&mut dyn FnMut() -> Result<(), String>>,
    stage: &mut Stage,
) -> Result<Option<PathBuf>, String> {
    // What does not wait for its turn (the agent saving its own settings) may have written the file since it was read here: that is not written over, and the person says it again.
    if !matches_before(disk, job) {
        return Err(changed(job.path));
    }
    // The copy is of the file as it is now, which is as it was read: after the check, so that a file that was not written over has no copy made of it.
    let copy = match job.before {
        Some(text) => {
            // A copy that a crash cut short would be the one that the first copy never makes again (`Disk::keep_copy` makes it whole and on the disk).
            if job.each || !disk.is_a_file(job.backup) {
                copy_the_file(disk, job, text, io_at, copied, stage)?;
            }
            Some(job.backup.to_path_buf())
        }
        None => None,
    };
    if let Some(staged) = staged {
        staged()?;
        // The step puts a file on the disk, and that is a wait in which the agent may save its own settings once more: what it wrote is not written over, and the step is the caller's to give back.
        if !matches_before(disk, job) {
            return Err(changed(job.path));
        }
    }
    disk.replace(job.staging, job.target).map_err(|error| io_at(job.path, error))?;
    Ok(copy)
}

/// The copy beside the file is made of the file as it is, and the file is looked at once more.
fn copy_the_file<D: Disk>(
    disk: &D,
    job: &Replacing<'_>,
    text: &str,
    io_at: &dyn Fn(&Path, io::Error) -> String,
    copied: &mut dyn FnMut(),
    stage: &mut Stage,
) -> Result<(), String> {
    let (target, backup) = (job.target, job.backup);
    // A folder at the name of the copy cannot be written over, and the words that follow are of the copy and not of the settings.
    if disk.is_a_folder(backup) {
        return Err(io_at(backup, io::Error::from(io::ErrorKind::IsADirectory)));
    }
    // `text` has no byte-order mark: a Windows editor's, which the reader takes off, is the person's and stays in the copy.
    let was = disk.read(target).unwrap_or_else(|_| text.as_bytes().to_vec());
    if job.each {
        // What an earlier change that was stopped, or that could not put its older copy back, left beside the file is put right before this one writes over the copy.
        settle(disk, backup, &was);
    }
    let there = disk.is_a_file(backup);
    // What an earlier change left there is the last whole copy that the person has of the file before that change, and the new copy takes its name: it goes on the disk under another
    // before that happens, and a copy that holds what the file holds is nothing that the new one takes away.
    let earlier = if there { disk.read(backup).ok() } else { None };
    if let Some(earlier) = earlier.filter(|earlier| *earlier != was) {
        stage.kept = Some(Kept::set_aside(disk, target, backup, earlier, was.clone()).map_err(|error| io_at(job.path, error))?);
    }
    disk.keep_copy(target, backup, &was).map_err(|error| io_at(job.path, error))?;
    stage.made_copy = !there;
    copied();
    // The check before the copy was made before it, and the copy of a big file takes a while: the agent that saved its file in that time is looked for once more, as the last thing before
    // the rename, so that what it wrote is not written over (the copy that this made goes with the change that was not made).
    if disk.text_of(target).as_deref() != job.before {
        return Err(changed(job.path));
    }
    Ok(())
}

/// The older copy of one change, on the disk under its second name until the change is made or is not.
struct Kept {
    /// Where it is.
    place: PathBuf,
    /// The copy beside the file, which the change makes of the file as it was, over the older copy.
    backup: PathBuf,
    /// What the copy beside the file held before the change.
    older: Vec<u8>,
    /// What the change puts in the copy beside the file: the file as it was.
    wrote: Vec<u8>,
}

impl Kept {
    /// Puts `older` under the first of the second names that nothing is at, whole and on the disk. The change goes on only when this has returned: an older copy that is kept so is one that no
    /// refusal and no stop after it can take. `wrote` is what the change is about to put in the copy beside the file.
    fn set_aside<D: Disk>(disk: &D, file: &Path, backup: &Path, older: Vec<u8>, wrote: Vec<u8>) -> io::Result<Kept> {
        let Some(place) = (1..=MOST).map(|n| previous_path(backup, n)).find(|place| !disk.is_taken(place)) else {
            let taken: Vec<String> = (1..=MOST).map(|n| previous_path(backup, n).display().to_string()).collect();
            return Err(io::Error::other(format!(
                "older copies that were kept before are in the way ({}); take them away or look at them first, then say it again",
                taken.join(", ")
            )));
        };
        disk.keep_copy(file, &place, &older)?;
        Ok(Kept { place, backup: backup.to_path_buf(), older, wrote })
    }

    /// The file was replaced: the older copy is not wanted any more.
    fn done<D: Disk>(self, disk: &D) {
        disk.take_away(&self.place);
    }

    /// The change was not made. The older copy goes back to its own name when the copy beside the file is the one that the change made (or was not written over, or is not there), so that a
    /// change that is refused changes nothing beside the file however many times it is said again. Not over a copy that another writer made since (one that went on with no turn): that is theirs,
    /// and the older copy stays under its second name. Where it cannot go back it stays there as well, and what refused is told.
    fn undo<D: Disk>(self, disk: &D) -> Option<Left> {
        let put_back = match disk.read(&self.backup) {
            // The copy beside the file was not written over (the step was refused): it is the older copy still, and what was set aside is a second one of it.
            Ok(now) if now == self.older => {
                disk.take_away(&self.place);
                return None;
            }
            Ok(now) => now == self.wrote,
            Err(error) => error.kind() == io::ErrorKind::NotFound,
        };
        if !put_back {
            return Some(Left { place: self.place, why: None });
        }
        match disk.keep_copy(&self.place, &self.backup, &self.older) {
            Ok(()) => {
                disk.take_away(&self.place);
                None
            }
            Err(why) => Some(Left { place: self.place, why: Some(why) }),
        }
    }
}

/// What an earlier change that was stopped, or that could not put its older copy back, left beside the file: an older copy under a second name. It goes back to the copy's own name when the
/// copy beside the file is the file as it is (`was`: the stopped change made it before it was stopped) or is not there, so that the next change keeps the copy that stood there before the one
/// that was stopped. A copy beside the file that is neither is another change's own: it is not written over, the older copy stays where it is, and the next change keeps its own older copy under
/// a name that is free.
pub(super) fn settle<D: Disk>(disk: &D, backup: &Path, was: &[u8]) {
    for n in 1..=MOST {
        let place = previous_path(backup, n);
        let Ok(kept) = disk.read(&place) else { continue };
        let now = disk.read(backup);
        // The copy beside the file holds what the older copy does: nothing is to be put back.
        if now.as_ref().is_ok_and(|now| *now == kept) {
            disk.take_away(&place);
            continue;
        }
        let is_the_stopped_changes = match &now {
            Ok(now) => now.as_slice() == was,
            Err(error) => error.kind() == io::ErrorKind::NotFound,
        };
        if is_the_stopped_changes && disk.keep_copy(&place, backup, &kept).is_ok() {
            disk.take_away(&place);
        }
    }
}

/// Takes the file at `path` away, and asks again for a little while where a program holds it (Windows alone: a virus scanner that is looking at a file that was just made does not let it go). The
/// older copy is a file that a later change goes by, which is why it is not left to the list of pieces that a write asks for again at its next write: that list takes away whatever is at the
/// name by then, and the name is one that a later change makes an older copy at.
pub(super) fn remove_waiting(path: &Path) {
    let mut tries = 0;
    take_away_by(&mut || std::fs::remove_file(path), &mut || {
        tries += 1;
        if tries > HELD_TRIES {
            return false;
        }
        std::thread::sleep(HELD_PAUSE);
        true
    });
}

/// `remove` is asked until it is done or is refused for another cause than a program's hold; `wait` is asked after each hold, and says whether to ask again.
pub(super) fn take_away_by(remove: &mut dyn FnMut() -> io::Result<()>, wait: &mut dyn FnMut() -> bool) {
    while let Err(error) = remove() {
        if !is_held(&error) || !wait() {
            return;
        }
    }
}

/// Whether the refusal is the one that a program which holds the file gives: access denied (which is also what a file that is read-only says) or in use (`ERROR_SHARING_VIOLATION`,
/// `ERROR_LOCK_VIOLATION`). A Unix takes away a file that another program has open at once, and has no such refusal.
fn is_held(error: &io::Error) -> bool {
    cfg!(windows) && (error.kind() == io::ErrorKind::PermissionDenied || matches!(error.raw_os_error(), Some(32 | 33)))
}

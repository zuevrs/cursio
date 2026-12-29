//! What a folder that was chosen for a Project is on the disk NOW, set against what was chosen, and the rules of what may be chosen.
//!
//! Nothing is remembered between two looks and nothing is guessed: a folder is judged by where it really lies (every link in its name followed, `os_fs::canonical`) and by what the system calls it
//! (the device and the number on a Unix, the volume and the number on Windows). So:
//!
//! - a folder that was renamed or moved is MISSING at the place that was chosen, and what lies at its new place was never chosen: nothing looks beside it or in the folder above to find it again;
//! - one that was taken away and made again, or whose place a link now leads out of, is CHANGED: it is another folder than the one that was chosen;
//! - one that is found again by another spelling of its name (a link to it, another case on a disk that does not tell cases apart, a drive letter in the other case) is the same folder;
//! - the disk that would not answer within a blink says UNREADABLE and is not taken for missing, nor for there.

use super::{Folder, FolderId, MOST_FOLDERS};
use std::path::{Path, PathBuf};

/// What a chosen folder is on the disk now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    /// It is there and is the folder that was chosen: this is where it lies now, every link followed.
    Here(PathBuf),
    /// It is not there at the place that was chosen: it was moved, renamed or taken away.
    Missing,
    /// What lies at the place is not the folder that was chosen: it was taken away and made again, or a link now leads to another folder.
    Changed,
    /// The disk would not say (the words say why).
    Unreadable(String),
    /// The disk did not answer within a blink (a share that has gone quiet): it is not known to be gone.
    Slow,
}

/// Why a folder cannot be added to a Project. Each says what is the matter, so that a person can mend it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// There is no such folder, or what is there is no folder.
    Missing,
    /// The disk would not say (the words say why).
    Unreadable(String),
    /// The folder is the home folder, holds it, or is the root of a disk: everything that the person has would be in it.
    TooWide,
    /// It is the Project's own folder, which a Thread works in already.
    ProjectItself,
    /// It lies inside the Project's own folder, which a Thread works in already.
    InsideProject,
    /// It holds the Project's own folder: a Thread would be given everything that lies beside the Project as well.
    HoldsProject,
    /// It is a folder that was added already, by another name (the id of the one that was).
    Already(String),
    /// It lies inside a folder that was added already (its place).
    InsideOther(String),
    /// It holds a folder that was added already (its place): the one that is there is taken away first, so that what is given is never more than was chosen.
    HoldsOther(String),
    /// Its name is not text, and the file that keeps the folders is text.
    NotText,
    /// A Project keeps `MOST_FOLDERS` folders besides its own and no more.
    TooMany,
    /// The folder at the place is not the one that was looked at when the person asked to add it.
    Changed,
    /// The Project is on another Computer: its folders are judged there, and nothing here can add one.
    OtherComputer,
    /// The Project's own folder is not there, so no folder is added beside it.
    ProjectMissing,
}

fn read_fault(error: &std::io::Error) -> Refused {
    match error.kind() {
        std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory => Refused::Missing,
        _ => Refused::Unreadable(crate::io_words::why(error)),
    }
}

/// `folder` as the system really has it (every link followed) and what it says of it, for a folder that is there.
pub(super) fn real_folder(folder: &Path) -> Result<(PathBuf, std::fs::Metadata), Refused> {
    let real = crate::os_fs::canonical(folder).map_err(|error| read_fault(&error))?;
    let meta = std::fs::metadata(&real).map_err(|error| read_fault(&error))?;
    if !meta.is_dir() {
        return Err(Refused::Missing);
    }
    // A folder that is there and that the system will not open (its permission was taken away, or a rule of the system keeps programs out of it) is of no use to an agent: it is told so and not given.
    std::fs::read_dir(&real).map_err(|error| read_fault(&error))?;
    Ok((real, meta))
}

/// What the system calls the folder at `real` (`meta` is what it said of it): the device and the number of a Unix, the volume and the number of a Windows. None where the system gives no number
/// (a volume that numbers nothing): the place alone says which folder it is then.
pub(super) fn identity_of(real: &Path, meta: &std::fs::Metadata) -> Option<FolderId> {
    #[cfg(unix)]
    {
        let _ = real;
        crate::os_fs::file_identity(meta).map(|(dev, ino)| FolderId { dev, ino })
    }
    #[cfg(windows)]
    {
        let _ = meta;
        crate::os_query::file_identity(real).map(|(dev, ino)| FolderId { dev, ino })
    }
}

/// Whether `real`, a real place, is the home folder or holds it, or is the root of a disk.
fn too_wide(real: &Path) -> bool {
    real.parent().is_none()
        || crate::procinfo::home().is_some_and(|home| {
            let home = crate::os_fs::canonical(&home).unwrap_or(home);
            crate::os_fs::is_within(&home, real)
        })
}

/// What the folder `folder` is on the disk now, at the place that was chosen. It asks the disk and waits for it: `look_all` is how a window asks.
pub fn look(folder: &Folder) -> Standing {
    judge(Path::new(&folder.path), folder)
}

/// What the folder `folder` is at `place`, a place that something holds for it (the place that an agent was given): the place leads to the folder that was chosen, or it does not (it is gone, or it leads to
/// another folder now). The place is judged by where it really lies and by what the system calls it, so a link that leads to the same folder is the same.
pub fn judge(place: &Path, folder: &Folder) -> Standing {
    let (real, meta) = match real_folder(place) {
        Ok(found) => found,
        Err(Refused::Unreadable(why)) => return Standing::Unreadable(why),
        Err(_) => return Standing::Missing,
    };
    let same = match (folder.folder, identity_of(&real, &meta)) {
        (Some(then), Some(now)) => then == now,
        (None, _) => crate::os_fs::same_place(&real, Path::new(&folder.path)),
        (Some(_), None) => false,
    };
    if same { Standing::Here(real) } else { Standing::Changed }
}

/// `look` for every folder at once, each as a question of its own (`stuck_disk::within`) that is waited for `patience` at the same time as the others: a folder on a share that does not answer is `Slow`
/// and holds up nobody else's, and a folder that was asked before and has not answered yet is turned away at once.
pub fn look_all_within(folders: &[Folder], patience: std::time::Duration) -> Vec<Standing> {
    std::thread::scope(|scope| {
        let asking: Vec<_> = folders
            .iter()
            .map(|folder| {
                let asked = folder.clone();
                scope.spawn(move || {
                    let place = crate::stuck_disk::place_of("project_folder", Path::new(&asked.path));
                    crate::stuck_disk::within(&place, patience, move || look(&asked))
                })
            })
            .collect();
        asking.into_iter().map(|one| one.join().ok().flatten().unwrap_or(Standing::Slow)).collect()
    })
}

/// `look_all_within` as long as the window waits for a folder (`stuck_disk::patience`).
pub fn look_all(folders: &[Folder]) -> Vec<Standing> {
    look_all_within(folders, crate::stuck_disk::patience())
}

/// The folder as it would be added to the Project whose folder is `project` (the place that the Project was found at) beside `listed`, the folders that it has: looked at now, its real place and what
/// the system calls it, and none of the rules broken. `expect` is what the folder was called when the person looked at it, if they did (`Refused::Changed` where it is another folder now), `now` the moment.
/// The id of the new folder is `id`. Nothing is written: `Store::add` does that, under the turn to change the file.
pub fn admit(project: &Path, listed: &[Folder], chosen: &Path, expect: Option<FolderId>, id: String, now: u64) -> Result<Folder, Refused> {
    let (real, meta) = real_folder(chosen)?;
    if too_wide(&real) {
        return Err(Refused::TooWide);
    }
    let identity = identity_of(&real, &meta);
    if let Some(expect) = expect
        && identity != Some(expect)
    {
        return Err(Refused::Changed);
    }
    let text = real.to_str().ok_or(Refused::NotText)?.to_string();
    // The Project's own folder as the system has it now, where it can be asked: the place that was recorded for it otherwise.
    let own = real_folder(project).map_or_else(|_| project.to_path_buf(), |(own, _)| own);
    let own_identity = real_folder(&own).ok().and_then(|(real, meta)| identity_of(&real, &meta));
    if crate::os_fs::same_place(&real, &own) || (identity.is_some() && identity == own_identity) {
        return Err(Refused::ProjectItself);
    }
    if crate::os_fs::is_within(&real, &own) {
        return Err(Refused::InsideProject);
    }
    if crate::os_fs::is_within(&own, &real) {
        return Err(Refused::HoldsProject);
    }
    for one in listed {
        let there = Path::new(&one.path);
        if crate::os_fs::same_place(&real, there) || (identity.is_some() && identity == one.folder) {
            return Err(Refused::Already(one.id.clone()));
        }
        if crate::os_fs::is_within(&real, there) {
            return Err(Refused::InsideOther(one.path.clone()));
        }
        if crate::os_fs::is_within(there, &real) {
            return Err(Refused::HoldsOther(one.path.clone()));
        }
    }
    if listed.len() >= MOST_FOLDERS {
        return Err(Refused::TooMany);
    }
    // What the person chose is kept beside the real place where it is another name for it (a link, a drive letter in the other case), so that the page can say both.
    let spelled = chosen.to_string_lossy();
    let chosen = if spelled == text { String::new() } else { spelled.into_owned() };
    Ok(Folder { id, path: text, chosen, folder: identity, since: now, other: Default::default() })
}

#[cfg(test)]
#[path = "standing_tests.rs"]
mod tests;

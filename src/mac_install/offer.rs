//! What a window whose Cursio runs from a disk image may offer: to open the Cursio that is installed, and to put this one in Applications. It only decides; nothing is written here, and `place` rechecks
//! every part of what it decided at the moment it acts, because the disk may have changed since the person was asked.
//!
//! The rules, in the order the offer reads them:
//! - A Cursio that is installed and is as late as this one or later (under any name, in either folder) is what the person has: nothing is put, and the latest one is offered to be opened.
//! - A Cursio that stands installed under the name of this app is the place to put this one when it is OLDER: it is replaced, only after a confirmation of its own and with the old one kept for a way back
//!   (`swap::replace`); a version that cannot be put in order is not guessed at, and no second copy is made in the other folder.
//! - Where none stands under that name, the first folder (`/Applications`, then `~/Applications`) in which the name is free and that this person can write in is the place. Something else that has
//!   the name (an app of another maker, a link, a plain file) is left alone and the next folder is looked at.
//! - A place on another disk than Cursio's own folder is refused (every step of a move is a rename), and so is a copy that belongs to another account.
//! - Whatever the place, a Cursio that is installed and not older is offered to be opened instead (the latest one, the first of two that are as late).

use super::standing::{Bundle, Occupant, Relation, Standing, relation};
use super::install_dir;
use crate::command_link::shown;
use std::path::{Path, PathBuf};

/// What the disk is asked while an offer is made: three questions about places, as a trait so that a test answers them as it likes.
pub trait Places {
    /// Whether this person can make files in `folder` and take them away again.
    fn writable(&self, folder: &Path) -> bool;
    /// Whether the folder or app at `path` belongs to this person's account.
    fn is_mine(&self, path: &Path) -> bool;
    /// Whether `folder` is on the disk of Cursio's own folder, which a rename cannot leave.
    fn on_own_disk(&self, folder: &Path) -> bool;
}

/// The answers of this computer, for Cursio's own folder `root`.
pub struct System<'a> {
    pub root: &'a Path,
}

impl Places for System<'_> {
    fn writable(&self, folder: &Path) -> bool {
        crate::os_fs::can_write_into(folder, true)
    }

    fn is_mine(&self, path: &Path) -> bool {
        std::fs::symlink_metadata(path).is_ok_and(|meta| crate::os_fs::is_owned_by_me(&meta))
    }

    fn on_own_disk(&self, folder: &Path) -> bool {
        super::running::same_disk(folder, &install_dir(self.root))
    }
}

/// What putting this Cursio in a place would do, as it was looked at. `place::carry_out` reads every fact again before it acts and refuses where one has changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// This Cursio: the app that runs, as it was read.
    pub source: Bundle,
    /// Where it is to stand.
    pub target: PathBuf,
    /// The Cursio that stands at `target` now and that the move replaces; none where nothing does.
    pub replaces: Option<Bundle>,
}

/// Why this Cursio is not offered a place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A Cursio of this version or a later one is installed already, so there is nothing to put.
    NothingToPut,
    /// What stands at the name in this folder is not a Cursio of this person's (an app of another maker, a link, a plain file) and was left alone, and no other folder is free.
    Taken(PathBuf),
    /// This person cannot write in the folder.
    ReadOnly(PathBuf),
    /// The installed app belongs to another account, so this person cannot take it out of its place.
    NotYours(PathBuf),
    /// The folder is on another disk than Cursio's own folder.
    OtherDisk(PathBuf),
    /// The installed app does not say a version that can be put in order with this one's, so it is not told to be older.
    Unclear(PathBuf),
    /// This Cursio cannot be read where it runs (no version, no app): there is nothing to copy.
    NoSource,
}

impl Refusal {
    /// The sentence for the card, with the home folder as `~`.
    pub fn words(&self, home: Option<&Path>) -> String {
        let at = |path: &Path| shown(path, home);
        match self {
            Refusal::NothingToPut => tr!("A Cursio of this version or a later one is installed already.").to_string(),
            Refusal::Taken(app) => tr_f!("{app} is not a Cursio of yours, so it was left alone.", app = at(app)),
            Refusal::ReadOnly(folder) => tr_f!("You cannot write in {folder}.", folder = at(folder)),
            Refusal::NotYours(app) => tr_f!("{app} belongs to another account, so Cursio cannot replace it.", app = at(app)),
            Refusal::OtherDisk(folder) => tr_f!("{folder} is on another disk than Cursio's own folder.", folder = at(folder)),
            Refusal::Unclear(app) => tr_f!("The version of {app} cannot be told, so it was left alone.", app = at(app)),
            Refusal::NoSource => tr!("This Cursio cannot be read where it runs, so it cannot be copied.").to_string(),
        }
    }
}

/// What may be offered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    /// The installed Cursio that is worth opening instead of this one: the latest, if any is installed.
    pub open: Option<Bundle>,
    /// What putting this one in Applications would do, or why it is not offered.
    pub put: Result<Plan, Refusal>,
}

/// Decides the offer for a window that runs from an image: `standing` is what `look` found, `home` the person's home folder, `places` what the disk says of the folders.
pub fn offer(standing: &Standing, home: &Path, places: &dyn Places) -> Offer {
    Offer { open: standing.newest().cloned(), put: put(standing, home, places) }
}

fn put(standing: &Standing, home: &Path, places: &dyn Places) -> Result<Plan, Refusal> {
    let source = &standing.running;
    let name = source.app.file_name().filter(|_| source.version.is_some() && source.app.is_dir()).ok_or(Refusal::NoSource)?;
    // A Cursio that is as late as this one or later is what the person has, whatever its name and its folder: there is nothing to put beside it.
    if standing.copies().any(|installed| matches!(relation(installed, source), Relation::Same | Relation::Newer)) {
        return Err(Refusal::NothingToPut);
    }
    // A Cursio of this person's that stands under this app's name is the place, in whichever folder it is: it is the one to look at, and a refusal about it ends the offer, so that no second copy is
    // made in another folder.
    for folder in &standing.folders {
        if let Some(Occupant::Cursio(installed)) = standing.at(folder).map(|found| &found.occupant) {
            return match relation(installed, source) {
                Relation::Unknown => Err(Refusal::Unclear(installed.app.clone())),
                Relation::Older if !places.writable(folder) => Err(Refusal::ReadOnly(folder.clone())),
                Relation::Older if !places.is_mine(&installed.app) => Err(Refusal::NotYours(installed.app.clone())),
                Relation::Older if !places.on_own_disk(folder) => Err(Refusal::OtherDisk(folder.clone())),
                Relation::Older => Ok(Plan { source: source.clone(), target: folder.join(name), replaces: Some(installed.clone()) }),
                Relation::Same | Relation::Newer => Err(Refusal::NothingToPut),
            };
        }
    }
    // None stands under the name: the first folder in which it is free and that this person can use is the place. What else has the name is left alone and the next folder is looked at.
    let mut blocked: Option<Refusal> = None;
    for folder in &standing.folders {
        let target = folder.join(name);
        match standing.at(folder).map(|found| &found.occupant) {
            Some(Occupant::Link | Occupant::Foreign) => {
                blocked.get_or_insert(Refusal::Taken(target));
            }
            Some(Occupant::Cursio(_)) => {}
            None => {
                // `~/Applications` is made when it is not there and the home folder can hold it; `/Applications` is the system's and is never made.
                let usable = folder.is_dir() || (folder.parent() == Some(home) && !folder.exists() && places.writable(home));
                if !usable {
                    continue;
                }
                let writable = if folder.is_dir() { places.writable(folder) } else { true };
                if !writable {
                    blocked.get_or_insert(Refusal::ReadOnly(folder.clone()));
                } else if !places.on_own_disk(folder) {
                    blocked.get_or_insert(Refusal::OtherDisk(folder.clone()));
                } else {
                    return Ok(Plan { source: source.clone(), target, replaces: None });
                }
            }
        }
    }
    Err(blocked.unwrap_or_else(|| Refusal::ReadOnly(standing.folders.first().cloned().unwrap_or_default())))
}

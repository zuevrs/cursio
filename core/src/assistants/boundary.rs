//! Where an assistant may be used: the Project, the folder and the Computer, looked at when assistants are looked up and again at the moment one is used.
//!
//! Being a person's own assistant is no leave to go into all of their folders. A personal assistant is allowed in the Projects that were named for it and in no other, and a Project's own
//! is allowed in that Project alone. A Project is a folder that the person named. It is found again on the disk by where it lies and by what the system calls it (`FolderId`), so that:
//!
//! - a folder that is gone is denied as missing, and one that was moved is not the Project that was allowed: the new place was never named (`Denied::NotAllowed`),
//! - one that was taken away and made again is another folder, and says so (`Denied::ProjectChanged`),
//! - a link in a Project that leads out of it carries no one out of it: a folder is looked at after every link in it is followed (`os_fs::canonical`), so it is judged where it really lies,
//! - a grant that is taken back is gone at the next use, and nothing is remembered of it, and
//! - the home folder, and what holds it, is never one Project: everything that the person has would be in it (`Denied::TooWide`).
//!
//! Nothing is remembered between two questions: each answer is read from the disk at the moment it is asked, so a `Cleared` is true of that moment and whoever acts on it asks again when they
//! act. Only the folders of this Computer are looked at from here. A folder of another Computer is judged on that Computer and is never taken for allowed on the word of this one
//! (`Denied::Unchecked`). A Project that moves is a new Project here, named by its new place; the ids that stand for Projects (`ProjectId`) are made in one place (`ProjectId::of`).

use super::binding::Ended;
use super::id::{AssistantId, ProjectId};
use super::record::{Allowed, Assistant, FolderId, Scope};
use super::snapshot::Snapshot;
use super::{Fault, MOST_ALLOWED};
use std::path::{Path, PathBuf};

/// Why an assistant may not be used in a folder, or a folder may not be named for it. Each says what is the matter, so that a person can mend it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Denied {
    /// No assistant has this id.
    NoSuchAssistant,
    /// The assistant is archived: it is brought back before it is used.
    Archived,
    /// The assistant belongs to another Computer than the one that was asked about.
    OtherComputer,
    /// The folder is on another Computer, which cannot be looked at from here: it is judged there.
    Unchecked,
    /// The folder is not there, or is no folder.
    FolderMissing,
    /// No Project that the assistant was allowed in holds the folder.
    NotAllowed,
    /// The folder of a Project that the assistant was allowed in is no longer the folder that was allowed (it was taken away and made again, or a link lies in its place): the folder is named again.
    ProjectChanged { root: String },
    /// The folder is the home folder or holds it: it is no Project.
    TooWide,
    /// The disk would not say (the words say why).
    Unreadable(String),
}

impl std::fmt::Display for Denied {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Denied::NoSuchAssistant => out.write_str("there is no such assistant"),
            Denied::Archived => out.write_str("the assistant is archived: bring it back first"),
            Denied::OtherComputer => out.write_str("the assistant belongs to another Computer"),
            Denied::Unchecked => out.write_str("the folder is on another Computer, which cannot be looked at from here"),
            Denied::FolderMissing => out.write_str("the folder is not there"),
            Denied::NotAllowed => out.write_str("the assistant is not allowed in this folder: allow its Project first"),
            Denied::ProjectChanged { root } => write!(out, "the folder {root} is not the one that was allowed (it was taken away and made again): allow it again"),
            Denied::TooWide => out.write_str("that folder holds the home folder, so it cannot be one Project: name a folder inside it"),
            Denied::Unreadable(why) => write!(out, "the folder could not be looked at: {why}"),
        }
    }
}

/// What a use may rely on at the moment that it was cleared: the Project, and the real place of its folder and of the folder that was asked about, each with every link in it followed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cleared {
    pub project: ProjectId,
    pub root: PathBuf,
    pub folder: PathBuf,
}

/// Why an assistant does not answer for a task any more, asked before any folder is looked at: these are the first questions of the one gate that a look at a task goes through
/// (`assistant_find::access`), put in one place so that every other way back to the Thread or the files of a task asks the same of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    /// No assistant has the id of the one that was answerable: it was let go of.
    NoAssistant,
    Archived,
    /// The Project of the task is not one that the assistant is allowed in now.
    Project,
    /// The assistant was allowed in the Project again after the task was made: what an earlier allowance covered is not given back by the next.
    Superseded,
    /// The assistant is on another Computer than the task ran on.
    Computer,
}

impl std::fmt::Display for Held {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let denied = match self {
            Held::NoAssistant => Denied::NoSuchAssistant,
            Held::Archived => Denied::Archived,
            Held::Project => Denied::NotAllowed,
            Held::Computer => Denied::OtherComputer,
            Held::Superseded => return out.write_str("the assistant was allowed in this Project again after the task was made"),
        };
        write!(out, "{denied}")
    }
}

/// What the folder of a Project that an assistant was allowed in is on the disk now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RootState {
    /// It is there and is the folder that was allowed: this is where it lies now, links followed.
    Here(PathBuf),
    /// It is not there: it was moved or taken away.
    Missing,
    /// What lies there is not the folder that was allowed: it was taken away and made again, or the place now leads to another folder.
    Changed,
    /// The disk would not say.
    Unreadable(String),
    /// It is a folder of another Computer: it is looked at there.
    Elsewhere,
}

fn read_fault(error: &std::io::Error) -> Denied {
    match error.kind() {
        std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory => Denied::FolderMissing,
        _ => Denied::Unreadable(crate::io_words::why(error)),
    }
}

/// `folder` as the system really has it (every link followed) and what it says of it, for a folder that is there.
fn real_folder(folder: &Path) -> Result<(PathBuf, std::fs::Metadata), Denied> {
    if !folder.is_absolute() {
        return Err(Denied::NotAllowed);
    }
    let real = crate::os_fs::canonical(folder).map_err(|error| read_fault(&error))?;
    let meta = std::fs::metadata(&real).map_err(|error| read_fault(&error))?;
    if meta.is_dir() { Ok((real, meta)) } else { Err(Denied::FolderMissing) }
}

/// What the system calls the folder at `real` (`meta` is what it said of it): the device and the number of a Unix, the volume and the number of a Windows. None where the system gives no
/// number (a volume of Windows that numbers nothing), and the place alone says which folder it is then.
fn identity_of(real: &Path, meta: &std::fs::Metadata) -> Option<FolderId> {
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
            home.starts_with(real)
        })
}

/// Whether `one` says by its id what its folder is: the Project is the one of this Computer and that folder (`ProjectId::of`), as an allowance that was made by `grant` always is.
pub(super) fn names_its_folder(host: &str, one: &Allowed) -> bool {
    ProjectId::of(host, Path::new(&one.root)) == one.project
}

/// The allowance for the Project at `folder` of the Computer `host`, made from the folder as it is NOW: its real place, what the system calls it and the moment `now`. A folder that is not there, is no folder,
/// is the home folder or holds it, or is on another Computer than this one is refused. The same folder named twice, by whatever way to it, is the same Project.
pub fn grant(host: &str, folder: &Path, now: u64) -> Result<Allowed, Denied> {
    if !host.is_empty() {
        return Err(Denied::Unchecked);
    }
    let (real, meta) = real_folder(folder)?;
    if too_wide(&real) {
        return Err(Denied::TooWide);
    }
    let root = real.to_str().ok_or_else(|| Denied::Unreadable("the folder has a name that is not text".to_string()))?;
    Ok(Allowed { project: ProjectId::of(host, &real), root: root.to_string(), folder: identity_of(&real, &meta), since: now })
}

// A revoke and a new allowance may share one clock tick. Persist the
// revision of withdrawal even while there are no Projects left.
const LAST_WITHDRAWAL: &str = "last_project_withdrawal";

impl Assistant {
    pub fn last_withdrawal(&self) -> Option<u64> {
        self.other.get(LAST_WITHDRAWAL).map(|value| value.as_u64().unwrap_or(u64::MAX))
    }

    fn withdraw(&mut self, project: &ProjectId, now: u64) {
        self.other.insert(LAST_WITHDRAWAL.into(), (self.revision + 1).into());
        self.end_bindings_in(project, Ended::ProjectTakenBack, now);
    }

    /// What the folder of `one`, a Project that this assistant was allowed in, is on the disk now.
    fn look_at(&self, one: &Allowed) -> RootState {
        if !self.host.is_empty() {
            return RootState::Elsewhere;
        }
        let (real, meta) = match real_folder(Path::new(&one.root)) {
            Ok(found) => found,
            Err(Denied::Unreadable(why)) => return RootState::Unreadable(why),
            Err(_) => return RootState::Missing,
        };
        let same_folder = match (one.folder, identity_of(&real, &meta)) {
            (Some(then), Some(now)) => then == now,
            (None, _) => real == Path::new(&one.root),
            (Some(_), None) => false,
        };
        if same_folder && !too_wide(&real) && names_its_folder(&self.host, one) {
            RootState::Here(real)
        } else {
            RootState::Changed
        }
    }

    /// What each Project that this assistant was allowed in is on the disk now: for a person to see, and mend, before a use is refused for it.
    #[cfg(any(test, test_support))]
    pub fn allowed_state(&self) -> Vec<(&Allowed, RootState)> {
        self.allowed.iter().map(|one| (one, self.look_at(one))).collect()
    }

    /// Whether this assistant may be used in `folder` of the Computer `host` (empty for this one), now: it is in use, belongs to that Computer, and the folder is in a Project that it was allowed in
    /// and that is still the folder that was allowed. Never answered from what was found before: the disk is asked each time.
    pub fn check_use(&self, host: &str, folder: &Path) -> Result<Cleared, Denied> {
        if !self.is_active() {
            return Err(Denied::Archived);
        }
        if self.host != host {
            return Err(Denied::OtherComputer);
        }
        if !host.is_empty() {
            return Err(Denied::Unchecked);
        }
        let (real, _) = real_folder(folder)?;
        // A broad Project containing the application's data must not expose
        // another assistant's private working directory, including via a link.
        for ancestor in real.ancestors() {
            if let Some(path) = ancestor.to_str()
                && super::store::is_home(path)
                && (super::store::owner_of_home(path).as_ref() != Some(&self.id)
                    || !self.allowed.iter().any(|place| Path::new(&place.root) == ancestor))
            {
                return Err(Denied::NotAllowed);
            }
        }
        // A nested Project has its own bindings and approvals. A broken or
        // ambiguous selection must not silently fall back to its parent.
        let mut best = None;
        let mut depth = 0;
        for one in &self.allowed {
            let state = self.look_at(one);
            let root = match &state {
                RootState::Here(root) => root.as_path(),
                _ => Path::new(&one.root),
            };
            // A redirected nested root can land back inside a broader
            // grant. Keep the named Project in the selection even when its
            // destination no longer falls under that root.
            let inside = real.starts_with(root);
            if !inside && !folder.starts_with(&one.root) {
                continue;
            }
            let level = root.components().count();
            if level < depth {
                continue;
            }
            best = Some(if level == depth
                || self.bound_folder(&one.project).is_none()
                || self.scope.project().is_some_and(|own| own != &one.project)
            {
                Err(Denied::NotAllowed)
            } else {
                match state {
                    RootState::Here(root) if inside => Ok((one.project.clone(), root)),
                    RootState::Here(_) => Err(Denied::NotAllowed),
                    RootState::Changed => Err(Denied::ProjectChanged { root: one.root.clone() }),
                    RootState::Unreadable(why) => Err(Denied::Unreadable(why)),
                    RootState::Missing => Err(Denied::FolderMissing),
                    RootState::Elsewhere => Err(Denied::Unchecked),
                }
            });
            depth = level;
        }
        let (project, root) = best.ok_or(Denied::NotAllowed)??;
        Ok(Cleared { project, root, folder: real })
    }

    /// Whether this assistant answers now for a task that was made at `made` in the Project `project` on the Computer `host`: it is in use; the Project is one that it is allowed in now, by an allowance
    /// that is not newer than the task (one that was taken back, or replaced because the folder had to be looked at again, is a decision of its own, and a new one does not give back what the old one
    /// covered); a Project's own assistant is that Project's alone; and it is on that Computer. No folder is looked at here (`check_use`).
    pub fn answers_for(&self, project: &ProjectId, host: &str, made: u64) -> Result<(), Held> {
        if !self.is_active() {
            return Err(Held::Archived);
        }
        let allowed = self.bound_folder(project).ok_or(Held::Project)?;
        if made < allowed.since {
            return Err(Held::Superseded);
        }
        if let Scope::Project { project: own } = &self.scope
            && own != project
        {
            return Err(Held::Project);
        }
        if self.host != host {
            return Err(Held::Computer);
        }
        Ok(())
    }
}

impl Snapshot {
    /// Whether the assistant `id` may be used in `folder` of the Computer `host` now (`Assistant::check_use`).
    pub fn clear(&self, id: &AssistantId, host: &str, folder: &Path) -> Result<Cleared, Denied> {
        self.get(id).ok_or(Denied::NoSuchAssistant)?.check_use(host, folder)
    }

    /// Whether the assistant `owner` answers now for a task that was made at `made` in the Project `project` on the Computer `host` (`Assistant::answers_for`).
    pub fn held_for(&self, owner: &AssistantId, project: &ProjectId, host: &str, made: u64) -> Result<(), Held> {
        self.get(owner).ok_or(Held::NoAssistant)?.answers_for(project, host, made)
    }

    /// The assistants in use that may be used in `folder` of the Computer `host` now, in the order they were made, each with what cleared it. The reason that one is left out is `clear`'s.
    #[cfg(any(test, test_support))]
    pub fn usable_in(&self, host: &str, folder: &Path) -> Vec<(&Assistant, Cleared)> {
        self.assistants.iter().filter_map(|one| one.check_use(host, folder).ok().map(|cleared| (one, cleared))).collect()
    }

    /// Allows the assistant `id`, as the caller saw it at revision `seen`, in the Project that `allowed` says (`grant` makes it from a folder). A Project that is allowed again has its folder
    /// looked at again: the allowance is replaced. A Project's own assistant is allowed in that Project alone.
    pub fn grant(&mut self, id: &AssistantId, seen: u64, allowed: Allowed, now: u64) -> Result<(), Fault> {
        let one = self.open_for_change(id, seen)?;
        if !names_its_folder(&one.host, &allowed) {
            return Err(Fault::Scope("the Project is not the one at that folder"));
        }
        if let Scope::Project { project } = &one.scope
            && project != &allowed.project
        {
            return Err(Fault::Scope("a Project's assistant is allowed in that Project and in no other"));
        }
        match one.allowed.iter().position(|have| have.project == allowed.project) {
            Some(at) => {
                if one.allowed[at].folder != allowed.folder {
                    one.withdraw(&allowed.project, now);
                }
                one.allowed[at] = allowed;
            }
            None if one.allowed.len() >= MOST_ALLOWED => return Err(Fault::Full { what: "Projects for one assistant", most: MOST_ALLOWED }),
            None => one.allowed.push(allowed),
        }
        one.revision += 1;
        one.changed = now;
        Ok(())
    }

    /// Takes the Project `project` back from the assistant `id`, as the caller saw it at revision `seen`: it may not be used there from now on. A Project that it was not allowed in changes nothing, and a
    /// Project's own assistant keeps its Project (it is archived, not made to give it up).
    pub fn revoke(&mut self, id: &AssistantId, seen: u64, project: &ProjectId, now: u64) -> Result<(), Fault> {
        let one = self.open_for_change(id, seen)?;
        if one.scope.project() == Some(project) {
            return Err(Fault::Scope("a Project's assistant keeps its Project: archive it instead"));
        }
        let before = one.allowed.len();
        one.allowed.retain(|have| &have.project != project);
        if one.allowed.len() != before {
            one.withdraw(project, now);
            one.revision += 1;
            one.changed = now;
        }
        Ok(())
    }
}

#[cfg(all(any(test, test_support), unix))]
#[test]
fn redirected_nested_project_cannot_inherit_parent_access() {
    use super::fixtures::{empty, personal};
    use std::os::unix::fs::symlink;

    let scratch = crate::testkit::scratch::fresh("redirected-project");
    let parent = crate::os_fs::canonical(&scratch).unwrap().join("workspace");
    let nested = parent.join("module");
    let other = parent.join("archive");
    for root in [&nested, &other] {
        std::fs::create_dir_all(root.join("lib")).unwrap();
    }
    let mut people = empty();
    let owner = people.create(personal("Reviewer"), 1).unwrap();
    let peer = people.create(personal("Planner"), 1).unwrap();
    let broad = grant("", &parent, 2).unwrap();
    let narrow = grant("", &nested, 3).unwrap();
    people.grant(&owner, 1, broad.clone(), 2).unwrap();
    people.grant(&owner, 2, narrow.clone(), 3).unwrap();
    people.grant(&peer, 1, narrow.clone(), 3).unwrap();

    let request = nested.join("lib");
    let portal = nested.join("portal");
    symlink(&other, &portal).unwrap();
    assert_eq!(people.clear(&owner, "", &portal), Err(Denied::NotAllowed));
    let saved = scratch.join("saved");
    for _ in 0..2 {
        assert_eq!(people.clear(&owner, "", &request).unwrap().project, narrow.project);
        std::fs::rename(&nested, &saved).unwrap();
        assert_eq!(people.clear(&owner, "", &request), Err(Denied::FolderMissing));
        symlink(&other, &nested).unwrap();
        for path in [&nested, &request] {
            assert_eq!(people.clear(&owner, "", path), Err(Denied::ProjectChanged { root: narrow.root.clone() }));
        }
        assert_eq!(people.clear(&owner, "", &other).unwrap().project, broad.project);
        assert_eq!(people.clear(&peer, "", &other), Err(Denied::NotAllowed));
        assert_eq!(people.clear(&owner, "elsewhere", &request), Err(Denied::OtherComputer));
        std::fs::remove_file(&nested).unwrap();
        std::fs::rename(&saved, &nested).unwrap();
        assert_eq!(people.clear(&peer, "", &request).unwrap().project, narrow.project);
    }
}

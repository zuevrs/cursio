//! The one place that a handed-over task leaves from: what is started is what was shown, under a yes that is used once.
//!
//! `GuardedStarter` stands in front of the real `Starter`. The tasks ask a yes (`Authority`) before they start; this asks once more at the last step, with what is actually about to be sent, and
//! it does not trust the tasks' own copy of anything:
//!
//! - the yes is the yes of THIS task, is given, is not out of time, and is taken (`Given` to `Starting`) in the same write that checks it, so two starts at one moment cannot both have it;
//! - the preview that was said yes to is whole (`Preview::intact`), is the preview of this very task, and the files it names are the same files now (`Preview::targets_hold`: a path that was
//!   swapped for a link, or a folder moved, is not);
//! - the assistant is what it was when the yes was given and may still be used in this project (`rule::held`);
//! - the agent, model, Computer, account, access, name and folder of the start are the preview's, and a task that changes files starts in the Worktree that was made for it and nowhere else;
//! - the first message is the handoff frame around exactly the brief that was shown: nothing of a Thread's history, of the assistant's memory, of a log or of an account's files rides along;
//! - the agent can be held to what the task was allowed, in the way that the preview said (`Confinement`): no certificate, no start.
//!
//! What a start came to is written under the same yes: the Thread (the yes is spent), nothing for certain (the yes is good for a new try that a person asks for), or not known (nothing more is
//! started under it until a person says what became of it: an uncertain start is never retried by itself).
//!
//! A message to a Thread that exists (`follow_up`) and an answer to its question (`answer`) are new words that nobody was shown, so they are refused here. Stopping is not: it adds nothing, and
//! it must never be held up by a yes that ran out.

use super::book::Finished;
use super::confine::{Confinement, Held};
use super::ledger::Grants;
use super::packet::Preview;
use super::record::Grant;
use super::refusal::Refused;
use super::rule;
use crate::assistant_tasks::ports::{Failed, StartRequest, Started, Starter, StopRequest};
#[cfg(any(test, not(feature = "gui")))]
use crate::assistant_tasks::ports::{AnswerRequest, FollowUpRequest};
use crate::assistant_tasks::record::{Access, Operation, Place};
use crate::assistant_tasks::store::Tasks;
use crate::assistants::snapshot::Snapshot;
use crate::assistants::store::Store as People;
use std::path::{Path, PathBuf};

/// Everything about a yes, a task and the world that has to hold for the task to go, as of now, whether the yes is given yet or not: the same when it is said and when the start is made. What
/// state the yes is in is not looked at here (`Grant::covers` does that). Nothing is changed.
pub fn bound(grant: &Grant, task: &Operation, people: &Snapshot, confinement: &dyn Confinement) -> Result<(), Refused> {
    if grant.operation != task.id {
        return Err(Refused::Changed("the task"));
    }
    let preview = reviewed(grant, task)?;
    rule::held_since(people, &grant.owner, &grant.project, &grant.standing, task.made).map_err(|_| Refused::Standing)?;
    preview.targets_hold().map_err(|(path, why)| Refused::Target { path, why })?;
    match confinement.hold(&preview.executor().agent, preview.access()) {
        Held::Yes { how } if how == preview.held() => Ok(()),
        Held::Yes { .. } => Err(Refused::Changed("how the agent is held")),
        Held::No { why } => Err(Refused::NotHeld(why)),
    }
}

/// Check the retained words as well as their stored digest before allocating a Worktree.
pub(super) fn reviewed<'a>(grant: &'a Grant, task: &Operation) -> Result<&'a Preview, Refused> {
    let Some(preview) = grant.shown.as_ref() else { return Err(Refused::Changed("what you were shown: it is not kept any more")) };
    if !preview.intact() || preview.digest() != grant.preview || preview.brief_digest() != grant.brief {
        return Err(Refused::Changed("what you were shown"));
    }
    preview.is_the_task(task).map_err(Refused::Changed)?;
    if grant.task != task.digest || task.packet.text.as_deref() != Some(preview.brief()) {
        return Err(Refused::Changed("what the task would run as"));
    }
    Ok(preview)
}

/// What the check of where a Thread works asks of the disk, so that a test can give it a disk of its own: where a path really is (every link followed) and whether a folder is there.
pub(super) trait Ground {
    fn real(&self, path: &Path) -> std::io::Result<PathBuf>;
    fn is_folder(&self, path: &Path) -> bool;
}

/// The disk that the program runs on.
struct Disk;

impl Ground for Disk {
    fn real(&self, path: &Path) -> std::io::Result<PathBuf> {
        crate::os_fs::canonical(path)
    }

    fn is_folder(&self, path: &Path) -> bool {
        path.is_dir()
    }
}

/// Whether the places that the words name are where a Windows disk has them. The words of the Worktree, of the folder the work starts in and of the project agree already (`place_ok`), but on a
/// Windows disk a way up (`..`) is read before the disk is asked, a junction, which an account makes with no right of its own, leads out of the folder it stands in, and a drive can be made to stand for
/// another folder (`subst`): the same words can name another place when the Thread is begun than when the Worktree was made. So the places are asked for where they really are, every link followed: the
/// folder the work starts in lies in the Worktree, and the Worktree and the project are apart, neither the other nor inside it. A place that cannot be found is not where it was.
#[cfg(windows)]
fn really_apart(folder: &Path, tree: &Path, project: &Path, ground: &dyn Ground) -> bool {
    let (Ok(folder), Ok(tree), Ok(project)) = (ground.real(folder), ground.real(tree), ground.real(project)) else {
        return false;
    };
    let lies_in = crate::os_fs::is_within;
    lies_in(&folder, &tree) && !lies_in(&tree, &project) && !lies_in(&project, &tree)
}

/// The recorded Unix paths must still name themselves, even if a link now leads to a sibling.
#[cfg(not(windows))]
fn really_apart(folder: &Path, tree: &Path, project: &Path, ground: &dyn Ground) -> bool {
    [project, tree, folder].into_iter().all(|path| ground.real(path).is_ok_and(|real| real == path))
        && !tree.starts_with(project)
        && !project.starts_with(tree)
}

/// Where the Thread works: the project's folder for a task that only reads, and for one that changes files the Worktree that was made for it, which is a folder other than the project's.
fn folder_ok(preview: &Preview, task: &Operation, folder: &Path) -> Result<(), Refused> {
    place_ok(preview.access(), Path::new(preview.folder()), task.place.as_ref(), folder, &Disk)
}

/// `folder_ok` for the facts that it is made of, over the disk that is given.
pub(super) fn place_ok(access: Access, project: &Path, place: Option<&Place>, folder: &Path, ground: &dyn Ground) -> Result<(), Refused> {
    match access {
        Access::Read if place.is_none() && ground.is_folder(folder) && folder == project && ground.real(folder).is_ok_and(|real| real == project) => Ok(()),
        Access::Read => Err(Refused::Changed("the folder")),
        Access::Edit => {
            let Some(place) = place else {
                return Err(Refused::Isolation { words: "no Worktree was made for this task, and work that changes files is never started in the working folder instead".to_string(), read_only: false });
            };
            let tree = Path::new(&place.path);
            let same = |one: &Path, other: &Path| matches!((ground.real(one), ground.real(other)), (Ok(one), Ok(other)) if one == other);
            if folder != Path::new(&place.cwd) || !crate::os_fs::is_within(folder, tree) || !ground.is_folder(tree) || !ground.is_folder(folder) || same(tree, project) || !really_apart(folder, tree, project, ground) {
                return Err(Refused::Isolation { words: "work that changes files starts only in the Worktree that was made for it, and this is not that".to_string(), read_only: false });
            }
            Ok(())
        }
    }
}

/// Whether what is about to be started is what the preview shows.
fn is_what_was_shown(grant: &Grant, task: &Operation, people: &Snapshot, request: &StartRequest<'_>) -> Result<(), Refused> {
    let Some(preview) = grant.shown.as_ref() else { return Err(Refused::Changed("what you were shown: it is not kept any more")) };
    let executor = preview.executor();
    if request.id != &task.id
        || request.host != preview.host()
        || request.account != preview.account()
        || request.agent != executor.agent
        || request.model != executor.model.as_deref()
        || request.access != preview.access()
        || request.name != preview.title()
    {
        return Err(Refused::Changed("what would be started"));
    }
    folder_ok(preview, task, request.folder)?;
    if task.access == Access::Edit {
        let place = task.place.as_ref().ok_or(Refused::Changed("the Worktree"))?;
        let root = Path::new(&place.path);
        // Git may answer for the original checkout even after its path
        // or a subfolder was redirected. Check both sides of the query.
        let check_checkout = || {
            crate::assistant_tasks::checkout::belongs(Path::new(preview.folder()), root, request.folder, &place.branch)
                .ok_or(Refused::Changed("the project or Worktree branch"))
        };
        check_checkout()?;
        let revision = crate::worktree::ask_within(root, &["rev-parse", "--verify", "HEAD"], std::time::Duration::from_secs(3));
        if revision.as_deref().ok() != Some(place.commit.as_str()) {
            return Err(Refused::Changed("the Worktree commit"));
        }
        check_checkout()?;
        preview.targets_hold().map_err(|(path, why)| Refused::Target { path, why })?;
        preview.targets_in(request.folder).map_err(|(path, why)| Refused::Target { path, why })?;
    }
    let from = people.get(&grant.owner).map_or("an assistant", |one| one.name.as_str());
    let expected = crate::handoff::first_prompt(from, &request.folder.to_string_lossy(), crate::handoff::Where::Inline(preview.brief()));
    if request.first_message != expected {
        return Err(Refused::Changed("the first message: it is not the brief that was shown"));
    }
    Ok(())
}

fn claimed_here(task: &Operation, request: &StartRequest<'_>, run: &str, computer: &str) -> bool {
    task.phase == crate::assistant_tasks::phase::Phase::Waiting
        && task.host == computer
        && request.host == computer
        && request.id == &task.id
        && task.start.as_ref().is_some_and(|claim| {
            claim.run == run && claim.attempt == task.attempt && claim.key == task.id.key(task.attempt) && claim.key == request.key
        })
}

pub struct GuardedStarter<'a> {
    /// The door that really begins Threads.
    pub inner: &'a dyn Starter,
    pub tasks: &'a Tasks,
    pub people: &'a People,
    pub grants: &'a Grants,
    pub confinement: &'a dyn Confinement,
    /// What this run of Cursio marks its tries with (`assistant_tasks::id::run_token`).
    pub run: &'a str,
}

impl Starter for GuardedStarter<'_> {
    fn computer(&self) -> &str {
        self.inner.computer()
    }

    fn start(&self, request: &StartRequest<'_>) -> Result<Started, Failed> {
        let Some(task) = self.tasks.read().get(request.id).cloned() else {
            return Err(Failed::Nothing("there is no such task".to_string()));
        };
        if !claimed_here(&task, request, self.run, self.inner.computer()) {
            return Err(Failed::Nothing(Refused::Changed("the start attempt").to_string()));
        }
        let begun = self.grants.change(|book, now| {
            let grant = book.grant_for(&task.id)?.clone();
            grant.covers(&task, now)?;
            let people = self.people.read();
            bound(&grant, &task, &people, self.confinement)?;
            is_what_was_shown(&grant, &task, &people, request)?;
            // Checking Git can take seconds. A restart may have settled this claim
            // or another preview may have replaced the approval in the meantime.
            let latest = self.tasks.read();
            let current = latest.get(&task.id).ok_or(Refused::Changed("the task"))?;
            if current != &task
                || current.grant.as_deref() != Some(grant.id.as_str())
                || self.inner.computer() != current.host
            {
                return Err(Refused::Changed("the start attempt"));
            }
            let now = now.max(self.grants.now());
            grant.covers(current, now)?;
            // A personal grant has no rule to revalidate. Check its owner and
            // project again too, using the same snapshot as the reservation.
            let people = self.people.read();
            rule::held_since(&people, &grant.owner, &grant.project, &grant.standing, current.made).map_err(|_| Refused::Standing)?;
            rule::reserved(book, &people, &grant, now).map_err(Refused::Ended)?;
            book.begin(&task.id, request.key, self.run, now)
        });
        if let Err(refused) = begun {
            self.grants.note_refusal(Some(&task.id), None, &refused);
            return Err(Failed::Nothing(refused.to_string()));
        }
        let end = |how: Finished| {
            // A write that is lost leaves the yes marked as being used, which nothing starts under: a later run settles it from what became of the Thread.
            let _ = self.grants.change(|book, now| {
                book.finish_for(&task.id, request.key, how, now, Some(&task));
                Ok(())
            });
        };
        match self.inner.start(request) {
            Ok(started) => {
                end(Finished::Started { native: started.native.clone() });
                Ok(started)
            }
            Err(Failed::Nothing(why)) => {
                end(Finished::Nothing);
                Err(Failed::Nothing(why))
            }
            Err(Failed::Unknown(why)) => {
                end(Finished::Unknown);
                Err(Failed::Unknown(why))
            }
        }
    }

    #[cfg(any(test, not(feature = "gui")))]
    fn follow_up(&self, _request: &FollowUpRequest<'_>) -> Result<(), Failed> {
        Err(Failed::Nothing("a message to a Thread that was handed work is new material that nobody was shown, so it is not sent from here".to_string()))
    }

    fn stop(&self, request: &StopRequest<'_>) -> Result<(), Failed> {
        self.inner.stop(request)
    }

    #[cfg(any(test, not(feature = "gui")))]
    fn answer(&self, _request: &AnswerRequest<'_>) -> Result<(), Failed> {
        Err(Failed::Nothing("an answer to what a Thread asked is new material that nobody was shown, so it is not sent from here".to_string()))
    }
}

#[cfg(all(test, unix))]
#[test]
fn a_link_cannot_redirect_a_read_or_an_edit_after_approval() {
    use std::fs::{create_dir, remove_dir};
    use std::os::unix::fs::symlink;

    let root = std::env::temp_dir().join(format!("grant-links-{}", std::process::id()));
    create_dir(&root).unwrap();
    let root = root.canonicalize().unwrap();
    let project = root.join("project");
    let tree = root.join("tree");
    let cwd = tree.join("src");
    let other = root.join("other");
    for path in [&project, &tree, &cwd, &other] {
        create_dir(path).unwrap();
    }
    let place = Place {
        path: tree.to_string_lossy().into_owned(),
        cwd: cwd.to_string_lossy().into_owned(),
        name: "task".into(),
        branch: "task".into(),
        from: "main".into(),
        commit: "0123456".into(),
    };
    let read = || place_ok(Access::Read, &project, None, &project, &Disk);
    let edit = || place_ok(Access::Edit, &project, Some(&place), &cwd, &Disk);
    assert!(read().is_ok() && edit().is_ok());
    assert!(place_ok(Access::Read, &project, Some(&place), &project, &Disk).is_err());
    remove_dir(&cwd).unwrap();
    std::fs::write(&cwd, b"file").unwrap();
    assert!(edit().is_err());
    std::fs::remove_file(&cwd).unwrap();
    symlink(&other, &cwd).unwrap();
    assert!(edit().is_err());
    std::fs::remove_file(&cwd).unwrap();
    create_dir(&cwd).unwrap();
    std::fs::rename(&project, root.join("moved")).unwrap();
    symlink(root.join("moved"), &project).unwrap();
    assert!(read().is_err() && edit().is_err());
    std::fs::remove_file(&project).unwrap();
    std::fs::rename(root.join("moved"), &project).unwrap();
    assert!(edit().is_ok());
    remove_dir(&cwd).unwrap();
    remove_dir(&tree).unwrap();
    create_dir(other.join("src")).unwrap();
    symlink(&other, &tree).unwrap();
    assert!(edit().is_err());
    remove_dir(&project).unwrap();
    symlink(&other, &project).unwrap();
    assert!(read().is_err());
    std::fs::remove_dir_all(root).unwrap();
}

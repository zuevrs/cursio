//! Starting a task that was said yes to: the one place that turns a waiting task into a Thread, and the order in which that is done.
//!
//! 1. The task is looked at as it stands and every rule is asked (`gate`): the Computer and the account are the ones that were said yes to, the assistant may still be used for this folder with this
//!    agent, what the task would run as is still what the yes was bound to (`Operation::digest`), a grant covers it and the budget of the folder is not spent. Nothing is changed by this.
//! 2. One try is claimed in the file (`Book::claim`), in the same write that checks the caps. Of two presses at one moment only one gets it; the other is told the task is being started.
//! 3. A task that changes files gets its Worktree (`helper_worktree`), after the claim and before anything is started. No Worktree means no start: never the working folder in its place.
//! 4. The rules are asked once more, right before the start, because making a Worktree takes time.
//! 5. The Thread is started through the `Starter` with the brief as its first message and the key of the try. What came of it is written down: the Thread (`Book::started`), nothing for certain
//!    (`Book::start_refused`: the task waits and a new try is a person's to ask), or not known (`Book::start_unproven`: nothing is sent again until a person says what became of it).
//! 6. The Thread is written in the assistant's own record, which is a link and never a condition: the task's own record is what is trusted.
//!
//! No lock of the file is held while a Worktree is made or a Thread is started: every write is a short turn of its own.

use super::Fault;
use super::id::OperationId;
use super::limits::Limits;
use super::phase::Phase;
use super::ports::{Authority, Failed, Finder, Found, Lookup, NoGrants, NoParent, Parent, Spend, StartRequest, Starter, Unmetered, Verdict};
use super::record::{Access, Basis, Child, Executor, Operation, Place, Start};
use super::refusal::Refused;
use super::store::Tasks;
use crate::assistants::agent::{Facts, Part};
use crate::assistants::binding::Identity;
use crate::assistants::boundary::Cleared;
use crate::assistants::id::{AssistantId, ProjectId};
use crate::assistants::permit::Ask;
use crate::assistants::store::Store as People;
use crate::config::Config;
use crate::helper_worktree::{self, Called, Caller, Repo, Why};
use crate::vendors::power::Level;
use crate::worktree::Project;
use std::path::{Path, PathBuf};

/// What a start is made in: what is in hand about the agent now, the account it is signed in as on this Computer, and the settings.
#[derive(Clone, Copy)]
pub struct Here<'a> {
    pub facts: Facts<'a>,
    pub account: &'a str,
    pub config: &'a Config,
}

/// What a dispatch came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dispatched {
    /// The Thread was started now. `linked` says whether it was written in the assistant's own record too (a look after a restart does it where it was not).
    Started { native: String, linked: bool },
    /// The task was started already (a double press, a duplicate event, or a start that a restart found): the same Thread is answered and nothing is started.
    Already { native: String },
}

/// The doors that a task goes through, and the run that is making the calls.
pub struct Dispatcher<'a> {
    pub tasks: &'a Tasks,
    pub people: &'a People,
    pub authority: &'a dyn Authority,
    pub starter: &'a dyn Starter,
    pub finder: &'a dyn Finder,
    pub spend: &'a dyn Spend,
    /// The way to the conversation that handed a task out, to tell it what became of the task.
    pub parent: &'a dyn Parent,
    pub limits: Limits,
    /// What this run of Cursio marks its tries with (`id::run_token`): a try that another run marked is one that a restart interrupted.
    pub run: &'a str,
    pub(super) wake: Option<Here<'a>>,
}

impl<'a> Dispatcher<'a> {
    /// The doors with nothing granted and no budget looked at: every yes and every start is refused until `granting` puts the owner of the grants in place.
    pub fn new(tasks: &'a Tasks, people: &'a People, starter: &'a dyn Starter, finder: &'a dyn Finder, run: &'a str) -> Dispatcher<'a> {
        Dispatcher { tasks, people, authority: &NoGrants, starter, finder, spend: &Unmetered, parent: &NoParent, limits: Limits::default(), run,
            wake: None,
        }
    }

    /// Background observers have no account or executor facts. Only a
    /// dispatcher with a live session can release a queued instruction.
    pub fn waking(self, here: Here<'a>) -> Self {
        Self { wake: Some(here), ..self }
    }

    /// The same, with this owner of the grants.
    pub fn granting(self, authority: &'a dyn Authority) -> Dispatcher<'a> {
        Dispatcher { authority, ..self }
    }

    /// The same, with this budget looked at.
    pub fn metered(self, spend: &'a dyn Spend) -> Dispatcher<'a> {
        Dispatcher { spend, ..self }
    }

    /// The same, with this way to the conversation that handed each task out.
    pub fn reporting_to(self, parent: &'a dyn Parent) -> Dispatcher<'a> {
        Dispatcher { parent, ..self }
    }

    /// The same, with these caps.
    pub fn limited(self, limits: Limits) -> Dispatcher<'a> {
        Dispatcher { limits, ..self }
    }
}

/// What the rules said yes to.
pub(super) struct Gated {
    pub cleared: Cleared,
    pub grant: String,
}

/// The window can still be waiting for the worker to accept its first
/// message after dispatch recorded its native Thread. A retry or a stop
/// must never inherit the buffered message of an earlier attempt.
pub fn awaiting_prompt(task: &Operation, digest: &str, key: &str, run: &str, native: Option<&str>) -> bool {
    if task.digest != digest || task.basis().digest() != digest || task.attempt == 0
        || task.id.key(task.attempt) != key || task.round != 0 || task.stopping.is_some() || task.stops != 0
    {
        return false;
    }
    // The provider may spend time starting after dispatch checked Git.
    // Recheck the private checkout on the window thread without spawning Git.
    if task.access == Access::Edit {
        let Some(place) = &task.place else { return false };
        if task.tree.is_none() || task.tree != super::evidence::WorktreeId::of_task(task)
            || !verified(place, Path::new(&place.cwd))
            || !super::checkout::before_prompt(Path::new(&task.folder), Path::new(&place.path), Path::new(&place.cwd),
                &place.branch, &place.from, &place.commit)
        {
            return false;
        }
    }
    match task.phase {
        Phase::Waiting => task.has_start_claim() && task.start.as_ref().is_some_and(|mark| mark.run == run),
        Phase::Running => task.start.is_none() && task.outcome.is_none() && task.replaced_by.is_none()
            && task.child.as_ref().is_some_and(|child| !child.native.is_empty() && Some(child.native.as_str()) == native),
        _ => false,
    }
}

/// The assistant that is not there.
fn unknown(id: &AssistantId) -> Refused {
    Refused::Assistant(crate::assistants::permit::Refused::Assistant(crate::assistants::Fault::Unknown(id.clone())))
}

/// Which part of what a yes was bound to is not what it was.
fn what_changed(op: &Operation, now: &Executor, project: &ProjectId, folder: &str) -> &'static str {
    if *now != op.executor {
        "the agent or the model that does the work"
    } else if *project != op.project {
        "the project"
    } else if folder != op.folder {
        "the folder"
    } else {
        "what the task would run as"
    }
}

/// Why a folder cannot be given a Worktree, in words for the one who asked for the task.
fn why_not(why: &Why) -> String {
    match why {
        Why::NoRepository(reason) => super::one_line(reason),
        Why::NoCommit => "no commit is checked out in the folder yet".to_string(),
        Why::OtherComputer => "the folder is on another Computer".to_string(),
        Why::Person | Why::ReadsOnly | Why::Asked => "it would share the working folder".to_string(),
    }
}

impl Dispatcher<'_> {
    /// The task as the file holds it now.
    pub(super) fn task(&self, id: &OperationId) -> Result<Operation, Fault> {
        self.tasks.read().get(id).cloned().ok_or_else(|| Fault::Unknown(id.clone()))
    }

    /// The identity that the assistant's working part is used as for this task: the Computer and account that were said yes to, with the agent that the assistant is set up to work with.
    pub(super) fn identity(&self, op: &Operation) -> Option<Identity> {
        let people = self.people.read();
        let seat = people.get(&op.owner)?.seat_for(Part::Works).agent.clone();
        Some(Identity { host: op.host.clone(), agent: seat, account: op.account.clone() })
    }

    /// Every rule that stands between a task and a start, asked now and changing nothing: the Computer and the account are what was said yes to, the assistant may be used for the folder with this
    /// agent and account (`assistants::permit`), what the task would run as is what the yes was bound to, a grant covers it, and the budget is not spent.
    pub(super) fn gate(&self, op: &Operation, here: &Here<'_>) -> Result<Gated, Refused> {
        if !crate::assistant_availability::current(op.owner.as_str(), op.made) {
            return Err(Refused::NotStarted(tr!("This task is from an earlier active period. Create a new task.").to_string()));
        }
        let computer = self.starter.computer();
        if computer != op.host {
            return Err(Refused::Elsewhere { approved: op.host.clone(), here: computer.to_string() });
        }
        if here.account != op.account {
            return Err(Refused::Account { approved: op.account.clone(), now: here.account.to_string() });
        }
        let people = self.people.read();
        let seat = people.get(&op.owner).ok_or_else(|| unknown(&op.owner))?.seat_for(Part::Works).agent.clone();
        let who = Identity { host: op.host.clone(), agent: seat, account: here.account.to_string() };
        let ask = Ask { assistant: &op.owner, part: Part::Works, folder: Path::new(&op.folder), who: &who, binding: None, facts: &here.facts };
        let permit = people.permit(&ask).map_err(Refused::Assistant)?;
        let now = Executor { agent: permit.ready.key.to_string(), model: permit.ready.model.clone() };
        let folder = permit.cleared.folder.to_string_lossy().into_owned();
        let fresh = Basis {
            owner: &op.owner,
            caller: &op.caller,
            executor: &now,
            host: &op.host,
            account: here.account,
            project: &permit.cleared.project,
            folder: &folder,
            access: op.access,
            title: &op.title,
            packet: &op.packet.digest,
        };
        if fresh.digest() != op.digest {
            return Err(Refused::Changed(what_changed(op, &now, &permit.cleared.project, &folder)));
        }
        let grant = match self.authority.check(op) {
            Verdict::Covered { grant } => grant,
            Verdict::Refused(words) => return Err(Refused::Grant(super::one_line(&words))),
        };
        if let Some(words) = self.spend.over(&permit.cleared.folder) {
            return Err(Refused::Budget(super::one_line(&words)));
        }
        Ok(Gated { cleared: permit.cleared, grant })
    }

    /// Reopening a pending card can reconnect an executor. Check the original
    /// approval and working directory without claiming another start.
    pub fn question_folder(&self, op: &Operation, here: &Here<'_>) -> Result<PathBuf, Refused> {
        let now = self.tasks.now();
        if op.phase != Phase::NeedsAnswer || op.stopping.is_some() || op.child.is_none()
            || !op.asks.iter().any(|ask| ask.state == super::record::AskState::Open
                && ask.until.is_none_or(|until| until > now))
        {
            return Err(Fault::NoQuestion.into());
        }
        // A provider can reuse a conversation after its binding was retired.
        if op.caller.binding.is_some()
            && !self.people.read().sole_holder_of(&op.caller.thread)
                .is_some_and(|(owner, binding)| super::recover::supervised_by(op, &owner.id, binding))
        {
            return Err(Refused::ForeignThread);
        }
        let gated = self.gate(op, here)?;
        let folder = match (&op.place, op.access) {
            (None, Access::Read) => gated.cleared.folder,
            (Some(place), Access::Edit) if in_scope(op, Path::new(&place.cwd), false) => PathBuf::from(&place.cwd),
            _ => return Err(Refused::Isolation(op.folder.clone())),
        };
        if self.task(&op.id)? != *op {
            return Err(Fault::NoQuestion.into());
        }
        Ok(folder)
    }

    /// Says yes to a task that was proposed: the rules are asked, and the grant that covers it is written in the task. Nothing is started. The same yes again changes nothing.
    pub fn approve(&self, id: &OperationId, here: &Here<'_>) -> Result<(), Refused> {
        let op = self.task(id)?;
        if !matches!(op.phase, Phase::Proposed | Phase::Waiting) {
            return Err(Fault::Phase { id: op.id.clone(), phase: op.phase, doing: "said yes to" }.into());
        }
        let gated = self.gate(&op, here)?;
        self.tasks.change(|book, now| book.approve(id, &gated.grant, now))?;
        Ok(())
    }

    /// Takes back a task that was not started: it ends as withdrawn and its brief is let go of. A task that works is not taken back (it is stopped, which leaves what it wrote), and one that
    /// was taken back already stays so.
    pub fn withdraw(&self, id: &OperationId) -> Result<(), Refused> {
        self.tasks.change(|book, now| book.withdraw(id, now))?;
        Ok(())
    }

    /// Starts the task that was said yes to, once. A task that is running already answers with its Thread; a try that is being made answers that it is; one that a restart interrupted is looked
    /// for by its key and found or left for a person to say what became of it (`Book::reconcile`); anything else that is not waiting is refused.
    pub fn dispatch(&self, id: &OperationId, here: &Here<'_>) -> Result<Dispatched, Refused> {
        let book = self.tasks.read();
        if let Some(fault) = book.found().forbids_writing() {
            return Err(fault.into());
        }
        let op = book.get(id).cloned().ok_or_else(|| Fault::Unknown(id.clone()))?;
        match op.phase {
            Phase::Waiting => {}
            Phase::Running | Phase::NeedsAnswer if op.child.is_some() => {
                let native = op.child.as_ref().map(|child| child.native.clone()).unwrap_or_default();
                return Ok(Dispatched::Already { native });
            }
            phase => return Err(Fault::Phase { id: op.id.clone(), phase, doing: "started" }.into()),
        }
        if let Some(start) = &op.start {
            return self.settle_mark(&op, start);
        }
        crate::assistant_availability::check(op.owner.as_str()).map_err(Refused::NotStarted)?;
        let gated = self.gate(&op, here)?;
        let claimed = self.tasks.change(|book, now| {
            book.approve(id, &gated.grant, now)?;
            book.claim(id, self.run, &self.limits, now)
        });
        match claimed {
            Ok(claimed) => self.carry_out(&op, &gated, &claimed.key, here),
            Err(fault @ Fault::Phase { .. }) => self.moved_on(id, fault),
            Err(fault) => Err(fault.into()),
        }
    }

    /// The task changed place between the look and the claim, because another press of the same moment got there first: where that press has made the Thread, it is the answer.
    fn moved_on(&self, id: &OperationId, fault: Fault) -> Result<Dispatched, Refused> {
        match self.task(id) {
            Ok(op) if matches!(op.phase, Phase::Running | Phase::NeedsAnswer) => match &op.child {
                Some(child) => Ok(Dispatched::Already { native: child.native.clone() }),
                None => Err(fault.into()),
            },
            // The other press has marked its try and is making the Thread: a try that is being made answers that it is.
            Ok(op) if op.phase == Phase::Waiting && op.start.as_ref().is_some_and(|start| start.run == self.run) => Err(Fault::Starting { here: true }.into()),
            _ => Err(fault.into()),
        }
    }

    /// A try is marked already. This run's own is being made right now; another run's was cut short by a restart, and what it came to is looked for by its key: a Thread that is found is the
    /// task's, and where nothing can be proven the task is left for a person to settle. Nothing is ever started here.
    fn settle_mark(&self, op: &Operation, start: &Start) -> Result<Dispatched, Refused> {
        if start.run == self.run {
            return Err(Fault::Starting { here: true }.into());
        }
        match self.finder.find(&self.lookup(op, Some(&start.key), None)) {
            Found::Live { native } | Found::Resting { native, .. } => {
                if !self.can_adopt(op) {
                    return Err(Refused::Isolation("the task branch could not be verified".into()));
                }
                self.record(op, &start.key, &native)?;
                Ok(Dispatched::Already { native })
            }
            // Not found, or not asked: nothing can be proven, and the task is left for a person to settle.
            _ => {
                self.tasks.change(|book, now| {
                    book.check_start(&op.id, &start.key)?;
                    book.start_unproven(&op.id, "a restart cut the start short and no Thread of it could be found", now)
                })?;
                Err(Fault::Phase { id: op.id.clone(), phase: Phase::Uncertain, doing: "started" }.into())
            }
        }
    }

    /// What to look a task's Thread up by.
    pub(super) fn lookup<'o>(&self, op: &'o Operation, key: Option<&'o str>, native: Option<&'o str>) -> Lookup<'o> {
        Lookup { id: &op.id, key, native, host: &op.host, agent: &op.executor.agent, account: &op.account }
    }

    /// Writes down that the Thread `native` is the task's and links it. A Thread that cannot be the task's (its parent, or another task's) is not taken: the task is left not sure.
    pub(super) fn record(&self, op: &Operation, key: &str, native: &str) -> Result<bool, Refused> {
        let written = self.tasks.change(|book, now| {
            book.check_start(&op.id, key)?;
            book.started(&op.id, Child { native: native.to_string(), started: now }, now)
        });
        match written {
            Ok(()) => Ok(self.link(op, native)),
            Err(fault @ (Fault::OwnThread | Fault::ChildTaken | Fault::Text(_))) => {
                let _ = self.tasks.change(|book, now| {
                    book.check_start(&op.id, key)?;
                    book.start_unproven(&op.id, &fault.to_string(), now)
                });
                Err(Refused::Unproven(super::one_line(&fault.to_string())))
            }
            Err(fault) => Err(fault.into()),
        }
    }

    /// The Thread goes in the assistant's own record, with the binding that the assistant's working part has for this identity and project. Best effort and said so: what is trusted is the task's
    /// own record, and a link that was not written is tried again at the next restore.
    pub(super) fn link(&self, op: &Operation, native: &str) -> bool {
        let Some(who) = self.identity(op) else { return false };
        if who.agent != op.executor.agent {
            return false;
        }
        let linked = self
            .people
            .bind(&op.owner, Part::Works, &op.project, &who)
            .and_then(|binding| self.people.attach_task(&op.owner, &binding, op.id.as_str(), Some(native)))
            .is_ok();
        linked && self.tasks.change(|book, now| book.linked(&op.id, now)).is_ok()
    }

    /// Everything after the try is claimed. Any refusal here says the try came to nothing, for certain, and the task goes on waiting.
    fn carry_out(&self, op: &Operation, gated: &Gated, key: &str, here: &Here<'_>) -> Result<Dispatched, Refused> {
        let nothing = |refused: Refused| {
            let _ = self.tasks.change(|book, now| {
                book.check_start(&op.id, key)?;
                book.start_refused(&op.id, &refused.to_string(), now)
            });
            refused
        };
        let (folder, place) = self.place(op, gated, here).map_err(nothing)?;
        if let Some(place) = place {
            let identity = super::evidence::WorktreeId::of(Path::new(&place.path))
                .ok_or_else(|| nothing(Refused::Isolation(format!("could not verify Worktree {}", place.name))))?;
            self.tasks.change(|book, now| {
                book.check_start(&op.id, key)?;
                book.placed(&op.id, place, now)?;
                let at = book.slot(&op.id)?;
                book.op_mut(at).tree = Some(identity);
                Ok(())
            }).map_err(|fault| nothing(fault.into()))?;
        }
        let last = self.gate(op, here).map_err(nothing)?;
        crate::assistant_availability::check(op.owner.as_str()).map_err(Refused::NotStarted).map_err(nothing)?;
        let Some(text) = op.packet.text.as_deref() else { return Err(nothing(Refused::NoBrief)) };
        // This is a new assignment. The resume prompt would add an
        // unapproved instruction to inspect files even for a text-only task.
        let request = StartRequest {
            id: &op.id,
            key,
            host: &op.host,
            account: &op.account,
            agent: &op.executor.agent,
            model: op.executor.model.as_deref(),
            folder: &folder,
            access: op.access,
            name: &op.title,
            first_message: text,
        };
        if op.access == Access::Edit {
            let saved = self.task(&op.id).map_err(|fault| nothing(fault.into()))?;
            if !in_scope(&saved, &folder, true) {
                if super::checkout::interrupted(Path::new(&saved.folder)) {
                    return Err(nothing(Refused::Isolation(tr!("finish the pending Git operation in the Project, then retry").to_string())));
                }
                return Err(nothing(Refused::Isolation("could not verify the Worktree or its starting commit".into())));
            }
        }
        let current = self.task(&op.id)?;
        if current.phase != Phase::Waiting || current.start.as_ref().is_none_or(|mark| mark.key != key || mark.run != self.run) {
            return Err(Fault::NotClaimed(op.id.clone()).into());
        }
        use crate::assistant_grants::packet::{Attachment, NO_IMAGES, REATTACH};
        let rejected = |why: &str| nothing(Refused::NotStarted(why.into()));
        let selected = op.image().map_err(rejected)?;
        if current.image().map_err(rejected)? != selected { return Err(rejected(REATTACH)) }
        let started = if let Some(image) = selected {
            if !current.packet_intact() || current.packet != op.packet { return Err(rejected(REATTACH)) }
            if !Attachment::supported(request.host, request.agent) { return Err(rejected(NO_IMAGES)) }
            let bytes = image.verified(Path::new(&op.folder)).map_err(rejected)?;
            self.starter.start_image(&request, super::ports::SelectedImage { attachment: &image, bytes: &bytes })
        } else {
            self.starter.start(&request)
        };
        match started {
            Ok(started) => {
                self.authority.spent(op, &last.grant);
                let linked = self.record(op, key, &started.native)?;
                Ok(Dispatched::Started { native: started.native, linked })
            }
            Err(Failed::Nothing(why)) => Err(nothing(Refused::NotStarted(super::one_line(&why)))),
            Err(Failed::Unknown(why)) => {
                self.authority.spent(op, &last.grant);
                let _ = self.tasks.change(|book, now| {
                    book.check_start(&op.id, key)?;
                    book.start_unproven(&op.id, &why, now)
                });
                Err(Refused::Unproven(super::one_line(&why)))
            }
        }
    }

    /// Where the Thread works: the project's folder for a task that only reads, and for one that changes files a Worktree of its own, made now or by an earlier try of this task. Where none can
    /// be made the task is refused, and never started in the working folder in its place. A Worktree that a task made is never taken away by the task: what is in it may be the only copy of work.
    fn place(&self, op: &Operation, gated: &Gated, here: &Here<'_>) -> Result<(PathBuf, Option<Place>), Refused> {
        if op.access == Access::Read {
            return Ok((gated.cleared.folder.clone(), None));
        }
        if let Some(have) = &op.place {
            let cwd = PathBuf::from(&have.cwd);
            if verified(have, &cwd) && op.tree.is_some() && op.tree == super::evidence::WorktreeId::of_task(op) {
                return Ok((cwd, None));
            }
            if op.tree.is_some() && op.tree == super::evidence::WorktreeId::of_task(op) && super::checkout::interrupted(&cwd) {
                return Err(Refused::Isolation(tr_f!("finish the pending Git operation in Worktree {}, then retry", have.name)));
            }
            return Err(Refused::Isolation(tr_f!("check the folder, branch and index of Worktree {} before retrying", have.name)));
        }
        let looked = helper_worktree::look_repo(&gated.cleared.folder);
        let ask = helper_worktree::Ask { caller: Caller::Manager, power: Level::Edits, same_folder: false, other_computer: !op.host.is_empty() };
        let ready = match helper_worktree::decide(&ask, || looked.repo.clone()) {
            helper_worktree::Verdict::Worktree(ready) => ready,
            helper_worktree::Verdict::Shares(why) => return Err(Refused::Isolation(why_not(&why))),
            helper_worktree::Verdict::Refused(_) => {
                let reason = match &looked.repo {
                    Repo::Unreadable(why) => super::one_line(why),
                    _ => "git could not be asked about the folder".to_string(),
                };
                return Err(Refused::Isolation(reason));
            }
        };
        let Some(project) = looked.project.as_ref() else { return Err(Refused::Isolation("the project could not be looked at".to_string())) };
        // The Worktree is made from the commit alone. What the project keeps out of git for itself (a `.env`, a login for a package registry, caches that were cloned) is not copied into the folder
        // of an agent that is not the person: the brief is the only material that was previewed.
        let bare = Project { carry: Vec::new(), caches: Vec::new(), include_folders: Vec::new(), ..project.clone() };
        let called = Called { name: None, task: Some(&op.title), tab: None, agent: Some(&op.executor.agent) };
        let made = helper_worktree::make(&bare, &ready, &gated.cleared.folder, &called, here.config).map_err(|why| Refused::Isolation(super::one_line(&why)))?;
        let place = Place {
            name: made.name,
            branch: made.branch,
            path: made.path.to_string_lossy().into_owned(),
            cwd: made.cwd.to_string_lossy().into_owned(),
            from: made.from,
            // The whole name, as git gave it: the files of the task are read against it, and a word that only begins one is no name for it.
            commit: made.base,
        };
        if !verified(&place, &made.cwd) {
            return Err(Refused::Isolation(format!("could not verify Worktree {}", place.name)));
        }
        Ok((made.cwd, Some(place)))
    }
}

pub(super) fn verified(place: &Place, cwd: &std::path::Path) -> bool {
    let root = std::path::Path::new(&place.path);
    cwd == Path::new(&place.cwd) && super::checkout::linked(root, cwd, &place.branch).is_some()
        && crate::worktree::made_in(root).is_some_and(|tree| tree.root == root && tree.name == place.name)
}

pub(super) fn in_scope(op: &Operation, cwd: &Path, starting: bool) -> bool {
    let Some(place) = &op.place else { return false };
    let root = Path::new(&place.path);
    op.host.is_empty() && op.tree.is_some() && op.tree == super::evidence::WorktreeId::of_task(op)
        && verified(place, cwd)
        && super::checkout::scoped(Path::new(&op.folder), root, cwd, &place.branch, &place.commit, starting)
        && (!starting || super::checkout::ready_to_start(Path::new(&op.folder), root, &place.from, &place.commit))
        && op.tree == super::evidence::WorktreeId::of_task(op)
}

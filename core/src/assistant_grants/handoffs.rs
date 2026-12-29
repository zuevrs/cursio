//! The narrow door that a Thread and the window use for work that an assistant hands to another agent: what would be handed over, a person's yes or no, taking a yes back, a standing rule, and
//! the start that is made under a yes.
//!
//! Every call asks the world again and keeps nothing: the assistants (`assistants::permit`), the tasks, the files that the preview names, and the yes's and rules in their own file. A call that
//! changes something is one change under the turn of one file (`ledger`), so a duplicate press, a second window and a second thread are made to wait for each other and never both succeed.
//!
//! The order of a handoff is the order of the door:
//!
//! 1. `offer`: the assistant's rules are asked (`permit`), the agent has to be one that can be held to what the task is allowed (`confine`), the folder has to allow the isolation that the task
//!    needs, the preview is made and sealed (`packet`), the task is written down with exactly that brief, and a yes is asked for. A rule that a person made earlier may give the yes there and then,
//!    when the task fits inside it and everything below holds too.
//! 2. `approve`: a person says yes to the preview whose digest they were shown. Everything that the yes is bound to is looked at again first: the task is the task, the preview is whole, the files
//!    it names are the same files, the assistant is what it was, and the agent is held as the preview said. Then the tasks' own yes is made (`Dispatcher::approve`).
//! 3. `start`: the tasks' dispatcher starts the Thread, through the guarded door (`guard`), which takes the yes in the same write that checks it.
//!
//! Nothing here starts anything by itself, answers an agent's question for it, or gives a yes to more than one task.

use super::authority::Covering;
use super::book::{Approved, Bounds, Offering};
use super::confine::{Confinement, Held};
use super::guard::{self, GuardedStarter};
use super::id::{GrantId, RuleId};
use super::ledger::Grants;
use super::packet::{Attachment, Basics, Carried, Content, Preview};
use super::record::{By, State, Why};
use super::record::Rule;
use super::record::Grant;
use super::refusal::Refused;
use super::rule;
use super::scope::Class;
use crate::assistant_tasks::dispatch::{Dispatched, Dispatcher, Here};
use crate::assistant_tasks::id::OperationId;
use crate::assistant_tasks::limits::Limits;
use crate::assistant_tasks::phase::Phase;
use crate::assistant_tasks::ports::{Failed, Finder, SelectedImage, Spend, StartRequest, Started, Starter, StopRequest};
use crate::assistant_tasks::propose::Proposal;
use crate::assistant_tasks::record::{Access, Caller, Executor, Operation, Origin};
use crate::assistant_tasks::steer::{Actor, Stopped};
use crate::assistant_tasks::store::Tasks;
use crate::assistants::agent::Part;
use crate::assistants::binding::Identity;
use crate::assistants::id::{AssistantId, ProjectId};
use crate::assistants::permit::Ask;
use crate::assistants::store::Store as People;
use crate::helper_worktree;
use crate::vendors::power::Level;
use std::path::Path;

/// What an assistant asks to hand over.
#[derive(Clone, Copy, Debug)]
pub struct Handoff<'a> {
    /// The assistant that is answerable for the work.
    pub owner: &'a AssistantId,
    /// The Thread that hands it out and that its result is owed to.
    pub caller: &'a Caller,
    pub origin: &'a Origin,
    /// What one press, or one event, is known by, so that a second one is the same handoff. A scheduled run is known by its Automation and its run, and gives none.
    pub press: Option<&'a str>,
    /// The Computer the work is to run on (empty for this one).
    pub host: &'a str,
    /// The folder of the project that the work is about.
    pub folder: &'a Path,
    pub access: Access,
    /// What the task is: its title, what the assistant says, the passages it picked out, the files to read.
    pub content: Content<'a>,
}

/// What an offer came to.
#[derive(Clone, Debug)]
pub struct Offer {
    pub operation: OperationId,
    pub grant: GrantId,
    /// False where this very handoff was offered already (a duplicate press): the same yes is answered and nothing is added.
    pub fresh: bool,
    /// What a person is shown, and says yes to by its digest. None where the Thread is there already and the preview was let go of.
    pub preview: Option<Preview>,
    /// The rule that gave the yes, where one did. None means that a person is asked.
    pub by_rule: Option<RuleId>,
}

/// What taking a yes back came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Revoked {
    pub operation: OperationId,
    /// Whether the task that was waiting for its start was taken back with it. A task that works already is not: stopping it is another thing.
    pub withdrawn: bool,
}

/// The doors that a handoff goes through.
pub struct Handoffs<'a> {
    pub tasks: &'a Tasks,
    pub people: &'a People,
    pub grants: &'a Grants,
    /// Whoever begins the Threads and so knows whether an agent is held to what a task was allowed (`confine`).
    pub confinement: &'a dyn Confinement,
    /// The door that really begins Threads: it is only ever reached through the guarded one.
    pub starter: &'a dyn Starter,
    pub finder: &'a dyn Finder,
    pub spend: &'a dyn Spend,
    pub limits: Limits,
    /// What this run of Cursio marks its tries with (`assistant_tasks::id::run_token`).
    pub run: &'a str,
}

/// Keep the same grant reservation and rollback for both kinds of start.
/// The snapshot is borrowed for this attempt only, never queued globally.
struct Launch<'a>(GuardedStarter<'a>);

struct WithImage<'a> {
    inner: &'a dyn Starter,
    image: SelectedImage<'a>,
}

impl Starter for WithImage<'_> {
    fn computer(&self) -> &str { self.inner.computer() }

    fn start(&self, request: &StartRequest<'_>) -> Result<Started, Failed> {
        self.inner.start_image(request, self.image)
    }
}

impl Starter for Launch<'_> {
    fn computer(&self) -> &str { self.0.computer() }

    fn start(&self, request: &StartRequest<'_>) -> Result<Started, Failed> {
        self.0.start(request)
    }

    fn start_image(&self, request: &StartRequest<'_>, image: SelectedImage<'_>) -> Result<Started, Failed> {
        let selected = WithImage { inner: self.0.inner, image };
        GuardedStarter { inner: &selected, ..self.0 }.start(request)
    }

    fn stop(&self, request: &StopRequest<'_>) -> Result<(), Failed> {
        self.0.stop(request)
    }
}

/// The words of where the work is done, for the preview.
const READS_IN_PLACE: &str = "it reads the project's files where they are and changes nothing";
const WORKS_IN_WORKTREE: &str = "it changes files in a Worktree of its own that is made when it starts, never in the folder you work in; what it changes is yours to review, and nothing is merged or pushed";

impl Handoffs<'_> {
    /// The tasks' dispatcher with this door's authority and this door's guarded starter in the place of the ones that cover nothing and start through nothing.
    fn with_dispatcher<T>(&self, act: impl FnOnce(&Dispatcher<'_>) -> T) -> T {
        let covering = Covering { grants: self.grants, people: self.people };
        let guarded = Launch(GuardedStarter { inner: self.starter, tasks: self.tasks, people: self.people, grants: self.grants, confinement: self.confinement, run: self.run });
        let dispatcher = Dispatcher::new(self.tasks, self.people, &guarded, self.finder, self.run).granting(&covering).metered(self.spend).limited(self.limits);
        act(&dispatcher)
    }

    fn task(&self, operation: &OperationId) -> Result<Operation, Refused> {
        self.tasks.read().get(operation).cloned().ok_or(Refused::NoGrant)
    }

    /// Writes down what was refused, by its code, and hands the refusal back.
    fn logged<T>(&self, operation: &OperationId, result: Result<T, Refused>) -> Result<T, Refused> {
        if let Err(refused) = &result {
            self.grants.note_refusal(Some(operation), None, refused);
        }
        result
    }

    /// Whether a task that changes files can be given a Worktree in `folder`, by the checks that the tasks' own start makes (`helper_worktree`): where it cannot, the words say why, and that
    /// work that only reads can still be handed over. A task that only reads works in the project's folder and changes nothing.
    pub fn isolation(&self, folder: &Path, access: Access, host: &str) -> Result<&'static str, Refused> {
        if access == Access::Read {
            return Ok(READS_IN_PLACE);
        }
        let looked = helper_worktree::look_repo(folder);
        let ask = helper_worktree::Ask { caller: helper_worktree::Caller::Manager, power: Level::Edits, same_folder: false, other_computer: !host.is_empty() };
        let words = match helper_worktree::decide(&ask, || looked.repo.clone()) {
            helper_worktree::Verdict::Worktree(_) => return Ok(WORKS_IN_WORKTREE),
            helper_worktree::Verdict::Shares(why) => match why {
                helper_worktree::Why::NoRepository(reason) => format!("the folder cannot be given a Worktree of its own ({})", crate::assistant_tasks::one_line(&reason)),
                helper_worktree::Why::NoCommit => "the folder cannot be given a Worktree of its own: no commit is checked out in it yet".to_string(),
                helper_worktree::Why::OtherComputer => "the folder is on another Computer, where no Worktree is made from here".to_string(),
                helper_worktree::Why::Person | helper_worktree::Why::ReadsOnly | helper_worktree::Why::Asked => "the work would share the folder that you work in".to_string(),
            },
            helper_worktree::Verdict::Refused(reason) => format!("a Worktree could not be made ready: {}", crate::assistant_tasks::one_line(&reason)),
        };
        Err(Refused::Isolation { words, read_only: true })
    }

    /// Makes the preview of `ask` and writes the task down with exactly its brief, and asks for a yes. Nothing is started and nobody's yes is assumed: where a rule that a person made covers the
    /// task, the offer says which rule gave it. No decision of the assistant goes along: that is `offer_with`.
    pub fn offer(&self, ask: &Handoff<'_>, here: &Here<'_>) -> Result<Offer, Refused> {
        self.offer_with(ask, here, &|_| Vec::new())
    }

    /// `offer` with the decisions that `decisions` names handed over with the task, which a person chose for this one handoff (`Preview::build_with`). It is asked for them once the Project that the
    /// assistant is cleared in is known, and is given that Project, so that the decisions are those of this assistant in THIS Project and no other place. Such a task is `Material::Decisions`: no rule
    /// covers it, so it is never given a yes but a person's, for these very decisions, and a Keep question is never asked of it. The words are the caller's to have read just now: the door looks at
    /// the assistant, the Project, the Computer, the agent and the folder, and takes the decisions as they are given.
    pub fn offer_with(&self, ask: &Handoff<'_>, here: &Here<'_>, decisions: &dyn Fn(&ProjectId) -> Vec<Carried>) -> Result<Offer, Refused> {
        self.offer_with_image(ask, here, decisions, None)
    }

    pub fn offer_with_image(&self, ask: &Handoff<'_>, here: &Here<'_>, decisions: &dyn Fn(&ProjectId) -> Vec<Carried>,
        image: Option<&Attachment>) -> Result<Offer, Refused> {
        crate::assistant_availability::check(ask.owner.as_str()).map_err(Refused::People)?;
        let people = self.people.read();
        let owner = people.get(ask.owner).ok_or_else(|| Refused::People("there is no such assistant".to_string()))?;
        let who = Identity { host: ask.host.to_string(), agent: owner.seat_for(Part::Works).agent.clone(), account: here.account.to_string() };
        let permit = people
            .permit(&Ask { assistant: ask.owner, part: Part::Works, folder: ask.folder, who: &who, binding: None, facts: &here.facts })
            .map_err(|refused| Refused::People(refused.to_string()))?;
        let executor = Executor { agent: permit.ready.key.to_string(), model: permit.ready.model.clone() };
        let held = match self.confinement.hold(permit.ready.key, ask.access) {
            Held::Yes { how } => how,
            Held::No { why } => return Err(Refused::NotHeld(why)),
        };
        let isolation = self.isolation(&permit.cleared.folder, ask.access, ask.host)?;
        let agent_name = crate::vendors::by_key(permit.ready.key).map_or(permit.ready.key, |card| card.spec().display_name);
        let basics = Basics {
            recipient: ask.owner,
            recipient_name: &permit.assistant.name,
            executor: &executor,
            agent_name,
            host: ask.host,
            account: here.account,
            project: &permit.cleared.project,
            folder: &permit.cleared.folder,
            access: ask.access,
            held: &held,
            isolation,
        };
        let chosen = decisions(&permit.cleared.project);
        let preview = Preview::build_with(&basics, &ask.content, &chosen)?;
        let preview = match image {
            Some(selected) => preview.with_image(selected)?,
            None => preview,
        };
        let standing = rule::standing_of(permit.assistant);
        let proposal = Proposal {
            owner: ask.owner,
            caller: ask.caller,
            origin: ask.origin,
            press: ask.press,
            host: ask.host,
            account: here.account,
            folder: ask.folder,
            access: ask.access,
            title: preview.title(),
            packet: preview.brief(),
        };
        let proposed = self.tasks.propose_with_image(&people, &here.facts, &self.limits, &proposal, preview.image())?;
        let task = self.task(&proposed.id)?;
        if !matches!(task.phase, Phase::Proposed | Phase::Waiting) {
            return Err(Refused::NotWaiting(task.phase.words().to_string()));
        }
        preview.is_the_task(&task).map_err(Refused::Changed)?;
        let settled: Vec<OperationId> = self.tasks.read().all().iter().filter(|one| one.phase == Phase::Ended).map(|one| one.id.clone()).collect();
        let offering = Offering {
            operation: task.id.clone(),
            owner: ask.owner.clone(),
            project: permit.cleared.project.clone(),
            host: ask.host.to_string(),
            account: here.account.to_string(),
            executor,
            access: ask.access,
            class: Class::of(&task.origin),
            task: task.digest.clone(),
            standing,
            preview,
        };
        // A retry can recover a recorded decision, but never answer a
        // pending question, even if a use was returned in another window.
        let offered = self.grants.change(|book, now| {
            let previous = book.of_operation(&task.id);
            match previous.map(|one| &one.state) {
                Some(State::Declined { .. }) => return Err(Refused::Declined),
                Some(State::Revoked { why, .. }) => return Err(Refused::Ended(*why)),
                _ => {}
            }
            let first = previous.is_none();
            let offered = book.offer(offering, &settled, now)?;
            if first && let Some(id) = book.rule_for(&task.id, now) {
                let people = self.people.read();
                let grant = book.grant_for(&task.id)?;
                if book.rule(&id).is_some_and(|one| rule::health(&people, one).is_ok())
                    && guard::bound(grant, &task, &people, self.confinement).is_ok()
                {
                    book.use_rule(&id, &task.id, now)?;
                }
            }
            Ok(offered)
        });
        let offered = self.logged(&task.id, offered)?;
        self.refresh();
        let book = self.grants.read();
        let current = book.grant_for(&task.id)?.clone();
        if current.id != offered.id {
            return Err(Refused::Changed("what you were shown"));
        }
        if matches!(current.by, Some(By::Rule { .. })) {
            rule::reserved(&book, &self.people.read(), &current, self.grants.now()).map_err(Refused::Ended)?;
        }
        let by_rule = match (&current.state, &current.by) {
            (State::Given, Some(By::Rule { rule })) => Some(rule.clone()),
            _ => None,
        };
        if by_rule.is_some() && task.phase == Phase::Proposed {
            // The yes of a rule is carried into the task the way a person's is. It starts nothing: the start is asked for apart.
            self.with_dispatcher(|dispatcher| dispatcher.approve(&task.id, here))?;
        }
        let shown = current.shown;
        Ok(Offer {
            operation: task.id,
            grant: offered.id,
            fresh: offered.fresh,
            preview: shown,
            by_rule,
        })
    }

    /// Says yes, as a person, to the preview whose digest is `seen`, for the task `operation`. Everything that the yes is bound to is looked at again now. The same yes again changes nothing, and a
    /// yes to a preview that is not the one that is offered, or for a task, assistant, agent, file or folder that is not what was shown, is refused.
    pub fn approve(&self, operation: &OperationId, seen: &str, here: &Here<'_>) -> Result<Approved, Refused> {
        let task = self.task(operation)?;
        if !matches!(task.phase, Phase::Proposed | Phase::Waiting) {
            return Err(Refused::NotWaiting(task.phase.words().to_string()));
        }
        if self.starter.computer() != task.host || here.account != task.account {
            return Err(Refused::Changed("the Computer or account"));
        }
        let given = self.grants.change(|book, now| {
            let grant = book.grant_for(operation)?.clone();
            match grant.state {
                State::Starting { .. } | State::Started { .. } => return Err(Refused::Used),
                State::Uncertain { .. } => return Err(Refused::Uncertain),
                _ => {}
            }
            guard::bound(&grant, &task, &self.people.read(), self.confinement)?;
            let people = self.people.read();
            let one = rule::held_since(&people, &grant.owner, &grant.project, &grant.standing, task.made).map_err(|_| Refused::Standing)?;
            book.approve(operation, seen, By::Person, &rule::standing_of(one), now)
        });
        let given = self.logged(operation, given)?;
        self.with_dispatcher(|dispatcher| dispatcher.approve(operation, here))?;
        Ok(given)
    }

    /// Says no to a preview that waits for a yes, and takes back the task that was written for it. Files that the task made are never touched.
    pub fn decline(&self, operation: &OperationId) -> Result<(), Refused> {
        self.grants.change(|book, now| book.decline(operation, now))?;
        let _ = self.with_dispatcher(|dispatcher| dispatcher.withdraw(operation));
        Ok(())
    }

    /// Takes back a task that nothing was started under, as a person asks it by letting go of a request or by making it again with a part left out. A preview that waits for a yes is said no to
    /// (`decline`). Where a standing rule gave the yes already, the yes is taken back through its own record and the use that it took goes back to that rule (`Book::give_back`), so that however often
    /// a request is made again before one handoff, the rule is used once for it; where a person gave the yes it stays as it is. The task is withdrawn in each case. Work that was begun, or may have
    /// been, is left alone and says why.
    pub fn take_back(&self, operation: &OperationId) -> Result<(), Refused> {
        // A start or a replacement must not slip between looking up the
        // decision and recording the person's refusal.
        self.grants.change(|book, now| {
            let grant = book.grant_for(operation)?;
            match (&grant.state, &grant.by) {
                (State::Given, Some(By::Rule { .. })) => book.give_back(operation, now),
                (State::Given, Some(By::Person)) => Ok(()),
                _ => book.decline(operation, now),
            }
        })?;
        self.with_dispatcher(|dispatcher| dispatcher.withdraw(operation))?;
        Ok(())
    }

    /// Takes a yes back: nothing is started under it, and nothing more is handed to its Thread. A task that waits for its start is taken back with it. A Thread that works already is left to
    /// finish or be stopped (`stop`); what it changed is never taken away.
    pub fn revoke(&self, grant: &GrantId) -> Result<Revoked, Refused> {
        let operation = self.grants.read().grant(grant).map(|one| one.operation.clone()).ok_or(Refused::NoGrant)?;
        self.grants.change(|book, now| book.revoke(grant, Why::Person, now))?;
        let withdrawn = self.with_dispatcher(|dispatcher| dispatcher.withdraw(&operation)).is_ok();
        Ok(Revoked { operation, withdrawn })
    }

    /// Starts the task that was said yes to, once, through the guarded door. A start that comes to nothing leaves no task looking ready under a yes that was taken back meanwhile: a Project that a person
    /// took back while the try was being made was not reached by the window's own look (a task that is being tried is left alone), and the task would otherwise wait for a yes that nothing may start under.
    pub fn start(&self, operation: &OperationId, here: &Here<'_>) -> Result<Dispatched, Refused> {
        let started = self.with_dispatcher(|dispatcher| dispatcher.dispatch(operation, here));
        if started.is_err() {
            if self.grants.read().of_operation(operation).is_some_and(|grant| matches!(grant.by, Some(By::Rule { .. }))) {
                self.refresh();
            } else {
                self.withdraw_orphans();
            }
        }
        Ok(started?)
    }

    /// Stops the work of the Thread of one task, and of no other, as `by` asks: a person, or the Thread that handed the task out (a task is not stopped by another Thread). What it wrote and its Worktree
    /// stay as they are.
    pub fn stop_as(&self, operation: &OperationId, by: Actor<'_>) -> Result<Stopped, Refused> {
        Ok(self.with_dispatcher(|dispatcher| dispatcher.stop(operation, by))?)
    }

    /// The same as a person asks it.
    pub fn stop(&self, operation: &OperationId) -> Result<Stopped, Refused> {
        self.stop_as(operation, Actor::Person)
    }

    /// What was marked by a run of Cursio that was cut short is settled from what became of the Threads: where the task has its Thread the start was made, and where it has none it cannot be
    /// told and nothing is started under that yes again. Says how many it settled.
    pub fn restore(&self) -> usize {
        let tasks = self.tasks.read();
        let settled = self.grants.change(|book, now| {
            let cut: Vec<OperationId> = book.grants().iter().filter(|one| matches!(&one.state, State::Starting { run, .. } if run != self.run)).map(|one| one.operation.clone()).collect();
            for operation in &cut {
                let grant = book.grant_for(operation)?;
                let child = tasks.get(operation).and_then(|task| grant.child_of(task).ok());
                book.settle(operation, child, self.run, now);
            }
            Ok(cut.len())
        });
        settled.unwrap_or(0)
    }

    /// Takes back what no longer holds: a yes that nothing was started under and a rule, of an assistant that was changed, a project that was taken away, or a tie that was closed or replaced.
    /// What ran out is let go of in the same write, and the tasks that waited for a yes that has ended go with it. Says how many it took back (not how many ran out).
    pub fn refresh(&self) -> usize {
        let ended = self.grants.change(|book, now| {
            let tasks = self.tasks.read();
            let people = self.people.read();
            let rules: Vec<(RuleId, Why)> = book.rules().iter().filter(|one| one.is_active()).filter_map(|one| rule::health(&people, one).err().map(|why| (one.id.clone(), why))).collect();
            let yeses: Vec<(GrantId, Why)> = book
                .grants()
                .iter()
                .filter(|one| matches!(one.state, State::Offered | State::Given))
                .filter_map(|one| {
                    // The same folder can have been taken back and allowed
                    // again while the window was closed. Dispatch checks
                    // when the task was made, even for an unchanged profile.
                    let held = match tasks.get(&one.operation) {
                        Some(task) => rule::held_since(&people, &one.owner, &one.project, &one.standing, task.made),
                        None => rule::held(&people, &one.owner, &one.project, &one.standing),
                    };
                    held.and_then(|_| rule::reserved(book, &people, one, now)).err().map(|why| (one.id.clone(), why))
                })
                .collect();
            let mut count = rules.len();
            for (id, why) in rules {
                book.invalidate_rule(&id, why, now);
            }
            for (id, why) in yeses {
                if book.grant(&id).is_some_and(|grant| grant.state.is_live()) {
                    book.revoke(&id, why, now)?;
                    count += 1;
                }
            }
            Ok(count)
        });
        self.withdraw_orphans();
        ended.unwrap_or(0)
    }

    /// Takes back what waits for a yes of an assistant that has lost its access since the preview was made: it was put away, or the project that the preview is for was taken back from it. The yes
    /// is taken back and the task that was written for it is withdrawn, so that nothing stands for a handoff that no press may make now, and the assistant's tool reads `withdrawn`. Whatever else
    /// changed about the assistant is left for `approve` to refuse, and a press makes the preview again for a person to look at. A task that works, or that has been tried, is not reached. Says which
    /// tasks it took back.
    pub fn withdraw_lost(&self) -> Vec<OperationId> {
        let lost = {
            let people = self.people.read();
            self.grants.change(|book, now| {
                let lost: Vec<(GrantId, OperationId, Why)> = book
                    .grants()
                    .iter()
                    .filter(|one| matches!(one.state, State::Offered | State::Given))
                    .filter_map(|one| rule::access_lost(&people, &one.owner, &one.project).map(|why| (one.id.clone(), one.operation.clone(), why)))
                    .collect();
                for (id, _, why) in &lost {
                    book.revoke(id, *why, now)?;
                }
                Ok(lost.into_iter().map(|(_, operation, _)| operation).collect::<Vec<_>>())
            })
        };
        let lost = lost.unwrap_or_default();
        for operation in &lost {
            let _ = self.with_dispatcher(|dispatcher| dispatcher.withdraw(operation));
        }
        lost
    }

    /// Takes back the tasks that wait for a yes, or were ready to start under one, when the yes ended since: it was taken back, said no to, or ran out unused. Nothing would start them (`Covering`
    /// refuses), no card is drawn for a yes that has ended and none can be said to it, so they are not left looking ready or asking, holding one of the assistant's places for waiting handoffs, or
    /// holding the place of the run of an Automation that made them. A task that works, or that has been tried, is not reached.
    pub fn withdraw_orphans(&self) {
        let orphans: Vec<OperationId> = {
            let book = self.grants.read();
            let tasks = self.tasks.read();
            tasks
                .all()
                .iter()
                .filter(|task| matches!(task.phase, Phase::Proposed | Phase::Waiting) && task.start.is_none())
                .filter(|task| book.of_operation(&task.id).is_some_and(|grant| !grant.state.is_live()))
                .map(|task| task.id.clone())
                .collect()
        };
        for id in orphans {
            let _ = self.with_dispatcher(|dispatcher| dispatcher.withdraw(&id));
        }
    }

    /// The previews that wait for a person's yes, oldest first.
    pub fn pending(&self) -> Vec<Grant> {
        self.refresh();
        self.grants.read().pending().cloned().collect()
    }

    /// The yes of one task: the live one, else the newest that ended.
    pub fn grant_of(&self, operation: &OperationId) -> Option<Grant> {
        self.grants.read().of_operation(operation).cloned()
    }

    /// A person's opt in to a standing rule, made from a yes that they gave themselves: as narrow as that yes, tied to the assistant's working part for this project, agent and account, and bounded
    /// in uses and time. The same rule again is the one that is there.
    pub fn remember(&self, from: &GrantId, bounds: Bounds) -> Result<RuleId, Refused> {
        // A new binding can close the previous account's tie.
        let people = self.people.read();
        let (grant, existing) = self.grants.change(|book, _| {
            let grant = book.rule_source(from, bounds)?;
            let previous = book.rules().iter().find(|one| &one.from == from);
            if let Some(one) = previous {
                if !one.is_active() || one.uses != bounds.uses || one.until.checked_sub(one.made) != Some(bounds.seconds) {
                    return Err(Refused::Ended(Why::Rule));
                }
                rule::health(&people, one).map_err(Refused::Ended)?;
            }
            Ok((grant.clone(), previous.map(|one| one.id.clone())))
        })?;
        if let Some(id) = existing {
            return Ok(id);
        }
        let owner = rule::held_since(&people, &grant.owner, &grant.project, &grant.standing, grant.made).map_err(Refused::Ended)?;
        let who = Identity { host: grant.host.clone(), agent: owner.seat_for(Part::Works).agent.clone(), account: grant.account.clone() };
        let binding = self.people.bind(&grant.owner, Part::Works, &grant.project, &who).map_err(|fault| Refused::People(fault.to_string()))?;
        self.grants.change(|book, now| {
            if let Some(previous) = book.rules().iter().find(|one| &one.from == from) {
                if !previous.is_active() || previous.binding != binding {
                    return Err(Refused::Ended(Why::Rule));
                }
                return Ok(previous.id.clone());
            }
            book.make_rule(from, bounds, binding, now)
        })
    }

    /// Every rule that was made, the ones in use first, after those that no longer hold were ended.
    pub fn rules(&self) -> Vec<Rule> {
        self.refresh();
        let mut rules = self.grants.read().rules().to_vec();
        rules.sort_by_key(|one| (!one.is_active(), std::cmp::Reverse(one.made)));
        rules
    }

    /// One rule, as it stands now.
    pub fn inspect(&self, rule: &RuleId) -> Option<Rule> {
        self.refresh();
        self.grants.read().rule(rule).cloned()
    }

    /// Takes a rule back. What it gave and that nothing was started under goes with it, and the tasks that waited to start under it are taken back; work that runs is left alone.
    pub fn revoke_rule(&self, rule: &RuleId) -> Result<(), Refused> {
        self.grants.change(|book, now| book.revoke_rule(rule, now))?;
        self.withdraw_orphans();
        Ok(())
    }
}

#[cfg(test)]
mod image_tests {
    use super::*;
    use crate::assistant_grants::rig::{Rig, Wants, commit_repo, say_yes, thread_of, work};
    use std::fs;

    fn select(rig: &Rig, door: &Handoffs<'_>, wants: &Wants, image: &Attachment) -> Offer {
        let ask = Handoff {
            owner: &rig.world.owner, caller: &wants.caller, origin: &wants.origin, press: wants.press.as_deref(),
            host: "", folder: &wants.folder, access: wants.access,
            content: Content { title: &wants.title, statement: &wants.statement, files: &[], passages: &[] },
        };
        let offer = door.offer_with_image(&ask, &rig.here(), &|_| vec![], Some(image)).unwrap();
        assert!(offer.by_rule.is_none());
        assert_eq!(offer.preview.as_ref().unwrap().image(), Some(image));
        assert_eq!(work(rig, &offer.operation).image().unwrap().as_ref(), Some(image));
        say_yes(rig, door, &offer).unwrap();
        offer
    }

    fn png(red: u8) -> Vec<u8> {
        crate::term_images::encode_uncompressed_png(1, 1, 2, &[red, 2, 3]).unwrap()
    }

    struct Pictures<'a>(&'a Rig);

    impl Starter for Pictures<'_> {
        fn computer(&self) -> &str { "" }
        fn start(&self, _: &StartRequest<'_>) -> Result<Started, Failed> { panic!("image dropped") }

        fn start_image(&self, request: &StartRequest<'_>, selected: SelectedImage<'_>) -> Result<Started, Failed> {
            assert_eq!(selected.bytes, png(1));
            assert_eq!(selected.attachment.sha256, crate::sha256::hex(selected.bytes));
            self.0.agents.start(request)
        }
    }

    #[test]
    fn missing_changed_and_resized_images_refuse_before_a_worker_is_started() {
        let rig = Rig::new("image-retry");
        let pictures = Pictures(&rig);
        let door = Handoffs { starter: &pictures, ..rig.door("images") };
        let path = rig.world.root.join("shot.png");
        fs::write(&path, png(1)).unwrap();
        let image = Attachment::select(&rig.world.root, "shot.png").unwrap();
        let offer = select(&rig, &door, &Wants::read(&rig, "with-image"), &image);
        assert_eq!(png(1).len(), png(4).len());
        for replacement in [Some(png(4)), Some(vec![1]), None] {
            match replacement {
                Some(bytes) => fs::write(&path, bytes).unwrap(),
                None => fs::remove_file(&path).unwrap(),
            }
            let error = door.start(&offer.operation, &rig.here()).unwrap_err();
            assert!(error.to_string().contains(super::super::packet::REATTACH));
            assert_eq!(rig.agents.threads(), 0);
            assert!(work(&rig, &offer.operation).delivered_image_digest().is_none());
        }
        fs::write(&path, png(1)).unwrap();
        // A text-only starter must not silently launch an incomplete turn.
        assert!(rig.door("images").start(&offer.operation, &rig.here()).is_err());
        assert_eq!(rig.agents.threads(), 0);
        thread_of(door.start(&offer.operation, &rig.here()));
        let started = work(&rig, &offer.operation);
        assert_eq!(started.delivered_image_digest(), Some(image.sha256.as_str()));
        assert_eq!(started.image().unwrap(), None);
        assert_eq!(rig.agents.threads(), 1);
    }

    #[test]
    fn an_untracked_image_reaches_the_first_turn_in_an_isolated_worktree() {
        let rig = Rig::new("image-worktree");
        if !commit_repo(&rig.world.root) { return }
        let pictures = Pictures(&rig);
        let door = Handoffs { starter: &pictures, ..rig.door("images") };
        fs::write(rig.world.root.join("shot.png"), png(1)).unwrap();
        let image = Attachment::select(&rig.world.root, "shot.png").unwrap();
        let wants = Wants::edit(&rig, "image-edit");
        let offer = select(&rig, &door, &wants, &image);
        thread_of(door.start(&offer.operation, &rig.here()));
        let starts = rig.agents.seen();
        assert_eq!(starts.len(), 1);
        assert_eq!(starts[0].first_message, wants.statement);
        assert_ne!(starts[0].folder, rig.world.root);
        assert!(!starts[0].folder.join("shot.png").exists());
    }
}

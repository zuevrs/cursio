//! What an assistant's card of background work asks of the triggers and of the tasks (`assistant_notes_background.rs`), as the window answers it: the window's own `Wake`, and the clock that steps the
//! triggers that are on.
//!
//! WHAT IT READS is the file of the triggers and the file of the tasks, as they are now, and it asks the `Driver` of the triggers (`assistant_triggers::driver`) what the card shows and what a press
//! comes to. A try or a check by hand is not begun here: it is OFFERED, as every handoff is, as the preview that a person says yes to on the card over the Thread that made the trigger
//! (`delegate.rs`), with the yes, the no and the rule that card has. So a run that a person asked for waits for a person, and that card is the one place that says yes. The two things that it writes of
//! its own are a new trigger, when the card asks for one (`Wake::make`): SWITCHED OFF, made from the assistant's own conversation in the Project and from no other Thread, and refused where it has had none;
//! and a trigger taken away again (`Wake::remove`), which a run that goes or waits for a yes refuses.
//!
//! THE CLOCK. While a trigger is on, the window steps the `Driver` every few seconds (`Workspace::keep_triggers_stepped`): a time that came due, or files that changed and stayed as they are for
//! the time the trigger waits, wake it, once for each change, and files that did not change wake nothing. A step is made on a worker (a look at the files of a Project may take seconds) over the
//! same doors as a try, so what wakes a trigger is offered as a try is, and the window is told which of the runs it wrote down. Nothing is stepped where no trigger is on. A run that comes by itself is
//! held to what its trigger was switched on for (`Shot::held_to`) at the task that the offer wrote: an offer for another assistant than that is taken back, and no run is told for it.
//!
//! WHAT IT NEVER DOES is give a yes or make a rule, or begin a Thread but for a run that a rule of a person's own already said yes to (the rule is made apart, on the card of the agents, by a
//! press): the window begins that one itself, as it does for an unspoken request (`delegate_propose`), once it has asked whether the trigger is still on for what the run was written for (`Clock::held`),
//! and every other run waits for the press of its card. What is written is what the `Driver` writes of the triggers (the receipt of a wake, and how it stands once its task moved) and the offer that
//! every handoff writes.

use super::super::assistant_notes_background::{Ask, Do, Wake, Wakes, name_of};
use super::*;
use crate::assistant_memory::history::Row;
use crate::assistant_tasks::record::Operation;
use crate::assistant_triggers::door::{Barred, Door, Launched, Shot, TaskDoor, drifted, land};
use crate::assistant_triggers::driver::{Driver, Remembered, Woke};
use crate::assistant_triggers::event::Source;
use crate::assistant_triggers::limits::{Caps, Held};
use crate::assistant_triggers::make::Make;
use crate::assistant_triggers::provider::Reported;
use crate::assistant_triggers::record::{Cause, Quota, Stage, Stand, State, Trigger, TriggerId, press_of};
use crate::assistant_triggers::store::Triggers;
use crate::assistant_triggers::watch::Disk;
use crate::assistant_triggers::{Fault as WakeFault, history, one_line};
use std::collections::HashMap;

mod recovery;
mod sweep;

/// How often the triggers that are on are stepped, in seconds: well inside the gap that still counts as time that the computer was awake (`driver::STEP_GAP`), and no slower than the files are looked at.
const STEP_EVERY: u64 = crate::assistant_triggers::watch::LOOK_EVERY as u64;

/// What is in hand about the agent that does an assistant's work, as the window last looked: the Engine asks nothing of the computer, so the window says it (`Workspace::wake_look`) before it asks.
#[derive(Default)]
pub(in crate::workspace) struct Look(RefCell<Option<Where>>);

impl Look {
    /// What was said last, or nothing confirmed of the agent where nothing was said.
    fn get(&self) -> Where {
        self.0.borrow().clone().unwrap_or_else(|| Where { health: None, account: String::new(), config: crate::config::Config::default() })
    }
}

/// What is in hand about the agent of each assistant that has a trigger on, as the window last looked, and what stands for any other: nothing confirmed.
pub(in crate::workspace) struct Wheres {
    of: HashMap<AssistantId, Where>,
    rest: Where,
}

impl Wheres {
    fn here(&self, owner: &AssistantId) -> TaskHere<'_> {
        self.of.get(owner).unwrap_or(&self.rest).here()
    }
}

/// The window's own `Wake`: the files of the triggers and of the tasks, and the `Driver` over them.
pub(in crate::workspace) struct Engine {
    stores: Stores,
    triggers: Triggers,
    sweep_file: Option<PathBuf>,
    /// What the offers that are made here are marked with. Nothing is begun here, so it only stands in their records.
    run: String,
    look: Rc<Look>,
    /// What the `Driver` of the clock remembers from one step to the next: a step takes it and puts it back.
    kept: Arc<Mutex<Option<Remembered>>>,
}

impl Engine {
    /// The triggers and the tasks of this person on this computer.
    pub(in crate::workspace) fn here(look: Rc<Look>) -> Engine {
        Engine::at_file(Stores::here(People::here()), crate::assistant_triggers::file::place(), look)
    }

    pub(in crate::workspace) fn at_file(stores: Stores, file: PathBuf, look: Rc<Look>) -> Engine {
        let mut engine = Engine::at(stores, Triggers::at(file.clone()), look);
        engine.sweep_file = Some(file);
        engine
    }

    /// The same for the files that `stores` and `triggers` name: how a test says where they lie.
    pub(in crate::workspace) fn at(stores: Stores, triggers: Triggers, look: Rc<Look>) -> Engine {
        Engine { stores, triggers, sweep_file: None, run: crate::assistant_tasks::id::run_token(), look, kept: Arc::default() }
    }

    /// `then` with a `Driver` over the doors of this moment. It is not stepped: what the card asks of it is a press's, and a trigger wakes by the clock only in a step of `Clock`.
    fn asking<T>(&self, then: impl FnOnce(&Driver<'_>) -> T) -> T {
        let wheres = Wheres { of: HashMap::new(), rest: self.look.get() };
        let door = OfferDoor { stores: &self.stores, run: &self.run, wheres: &wheres, fresh: Mutex::new(Vec::new()) };
        let driver = Driver::new(&self.triggers, &self.stores.tasks, &door, &Disk, &Reported, Caps::default());
        then(&driver)
    }
}

/// What steps the triggers that are on, off the window's thread: the files and the memory of a `Driver` between two steps. It holds nothing of the window, so a worker can have it.
pub(in crate::workspace) struct Clock {
    stores: Stores,
    triggers: Triggers,
    sweep_file: Option<PathBuf>,
    run: String,
    kept: Arc<Mutex<Option<Remembered>>>,
}

/// A run that a step wrote down as waiting for a yes, as the window is told of it.
pub(in crate::workspace) struct Fresh {
    /// The trigger that the run is of.
    trigger: TriggerId,
    /// A pause and resume can restore the same settings while retiring this offer.
    revision: u64,
    /// The task of the run.
    operation: String,
    number: u64,
    /// Whether a rule that a person made gave the yes already: the window begins that run itself, and any other waits for the press of its card.
    by_rule: bool,
    sweep: Option<String>,
}

impl Clock {
    pub(in crate::workspace) fn dismiss_patrol(&self, rule: &Trigger, token: &str, now: i64) -> Result<(), WakeFault> {
        self.triggers.dismiss_patrol(rule, token, now)
    }

    /// The assistants that have a trigger that is on. None, and there is nothing to step.
    pub(in crate::workspace) fn owners(&self) -> Vec<AssistantId> {
        let book = self.triggers.read();
        let mut owners: Vec<AssistantId> = Vec::new();
        for one in book.all().iter().filter(|one| one.is_enabled()) {
            if !owners.contains(&one.assistant) {
                owners.push(one.assistant.clone());
            }
        }
        owners
    }

    /// A one-time wake consumes its moment before dispatch. Keep following the task until it ends.
    fn needs_step(&self) -> bool {
        let book = self.triggers.read();
        if book.all().iter().any(Trigger::is_enabled) || book.receipts().iter().any(|line| line.stage.is_open()) {
            return true;
        }
        recovery::pending(&book, || self.stores.tasks.read())
    }

    /// Tests of the offers alone do not need to redraw the card.
    #[cfg(test)]
    fn step(&self, now: i64, wheres: &Wheres) -> Vec<Fresh> {
        self.advance(now, wheres).0
    }

    /// The card may need the result of a previous run, a pause or a skipped run even when this step makes no new offer.
    fn advance(&self, now: i64, wheres: &Wheres) -> (Vec<Fresh>, bool) {
        let door = OfferDoor { stores: &self.stores, run: &self.run, wheres, fresh: Mutex::new(Vec::new()) };
        let past = lock(&self.kept).take().unwrap_or_default();
        let driver = Driver::new(&self.triggers, &self.stores.tasks, &door, &Disk, &Reported, Caps::default()).remembering(past);
        self.acknowledge_sweeps();
        let step = driver.step(now);
        // An unchanged active-work sweep advances only its cursor. Keep the
        // open Thread and its review card untouched on that tick.
        let changed = step.settled > 0 || step.missed > 0 || step.observed || !step.trouble.is_empty()
            || step.woke.iter().any(|(_, woke)| !matches!(woke, Woke::Quiet(_) | Woke::Duplicate));
        *lock(&self.kept) = Some(driver.into_remembered());
        let fresh = std::mem::take(&mut *lock(&door.fresh));
        for run in &fresh {
            if let Some(key) = &run.sweep {
                self.remember_sweep(run, key);
            }
        }
        (fresh, changed)
    }

    /// Whether a run that a rule of a person's gave its yes to may be begun now. The yes was given when the run was offered, which is a step ago: the trigger must still cover the run it was
    /// written for. A person who paused it or switched it off since, or put it back for another agent, model, account or folder, has not said yes to this run, so it is not begun: its offer is taken back,
    /// and the use of the rule that it took goes back to the rule. A run whose trigger or task cannot be read is not begun either.
    pub(in crate::workspace) fn held(&self, run: &Fresh) -> bool {
        let Ok(operation) = OperationId::try_from(run.operation.clone()) else { return false };
        let book = self.triggers.read();
        let approved = book.get(&run.trigger)
            .filter(|one| one.revision == run.revision)
            .filter(|one| {
                // Claiming a single due time closes the schedule. Only its own pending task may still start.
                book.receipt(&run.trigger, run.number).is_some_and(|line| {
                    line.task.as_ref() == Some(&operation) && line.stage == Stage::Waiting
                        && (one.is_enabled() || matches!((&one.state, &line.cause),
                            (State::Done { at }, Cause::Time { due }) if *at == line.at && one.cursor.handled == Some(*due)))
                })
            })
            .and_then(|one| one.approved.as_ref().map(|approval| (one, approval)));
        let tasks = self.stores.tasks.read();
        let Some(task) = tasks.get(&operation) else { return false };
        // A concurrent start or completion owns its receipt and its use of the rule.
        if task.phase != Phase::Waiting || task.is_active() {
            return false;
        }
        let held = approved.is_some_and(|(trigger, approved)| {
            trigger.access == Access::Read && task.access == Access::Read && task.place.is_none()
                && task.owner == trigger.assistant && task.caller == trigger.source
                && crate::assistant_availability::current(task.owner.as_str(), task.made)
                && drifted(task, approved).is_none()
                && (task.caller.binding.is_none() || super::super::assistant_space::source_is_current(
                    &self.stores.people.read(), &task.owner, &task.project, &task.caller,
                ))
        });
        if !held {
            with_handoffs(&self.stores, &self.run, &Idle, |handoffs| {
                let _ = handoffs.take_back(&operation);
            });
        }
        held
    }
}

impl Wake for Engine {
    fn clock(&self) -> Option<Clock> {
        Some(Clock { stores: self.stores.clone(), triggers: self.triggers.clone(), sweep_file: self.sweep_file.clone(), run: self.run.clone(), kept: self.kept.clone() })
    }

    fn shown(&self, who: &AssistantId, now: i64) -> Vec<Wakes> {
        self.asking(|driver| { driver.settle(now); });
        self.inspect(who, now)
    }

    fn inspect(&self, who: &AssistantId, now: i64) -> Vec<Wakes> {
        self.asking(|driver| {
            driver.statuses(now).into_iter().filter(|status| &status.assistant == who).map(|status| Wakes { preview: driver.preview(&status.id, now), status }).collect()
        })
    }

    fn journal(&self, who: &AssistantId, project: &crate::assistants::id::ProjectId) -> crate::workspace::assistant_space::run_history::Journal {
        let book = self.triggers.read();
        let tasks = self.stores.tasks.read();
        crate::workspace::assistant_space::run_history::journal(&book, tasks.all(), &self.stores.people.read(), who, project)
    }

    fn rows(&self, who: &AssistantId) -> Vec<Row> {
        let book = self.triggers.read();
        let tasks = self.stores.tasks.read();
        let people = self.stores.people.read();
        history::rows(&book, tasks.all(), &people, who)
    }

    fn project_runs(&self, who: &AssistantId, project: &crate::assistants::id::ProjectId, tasks: &[crate::assistant_tasks::record::Operation]) -> Vec<Row> {
        let book = self.triggers.read();
        history::project_runs(&book, tasks, &self.stores.people.read(), who, project)
    }

    fn request_run(&self, id: &TriggerId, what: Do, now: i64) -> Result<Option<u64>, WakeFault> {
        let cause = match what {
            Do::Try => Cause::Trial,
            Do::Check => Cause::Manual,
            _ => return Err(WakeFault::Busy),
        };
        if let Some(rule) = self.original(id).filter(|rule| rule.source.binding.is_none()
            && rule.source.thread == format!("background-{}-{}", rule.assistant, rule.project))
        {
            let people = self.stores.people.read();
            let (binding, thread) = people.binding_of(&rule.assistant, Part::Talks, &rule.project)
                .filter(|binding| binding.who.host.is_empty())
                .and_then(|binding| Some((binding, binding.conversation.clone()?)))
                .ok_or_else(|| WakeFault::Unsupported(tr!("Open the assistant’s Thread in this Project to review the trial.")))?;
            let caller = Caller { host: String::new(), agent: binding.who.agent.clone(), thread, binding: Some(binding.id.clone()) };
            self.triggers.bind_draft(&rule, caller, now)?;
        }
        self.asking(|driver| match driver.run_now(id, cause, now)? {
            Woke::Waiting { n, .. } => Ok(Some(n)),
            other => said(other).map(|_| None),
        })
    }

    fn act(&self, id: &TriggerId, what: Do, now: i64) -> Result<(), WakeFault> {
        match what {
            Do::Try | Do::Check => self.request_run(id, what, now).map(|_| ()),
            Do::TurnOn => self.asking(|driver| driver.enable(id, now)),
            Do::Pause => self.asking(|driver| driver.pause(id, now)),
            Do::Resume => self.asking(|driver| driver.resume(id, now)),
        }
    }

    /// Takes the trigger away as it stands now: a press has no older copy to hold it to. What it ran stays in the history and in the count of the day, and a run of it that goes or waits for a yes refuses it
    /// (`Fault::Busy`), so that nothing is taken from under a Thread or a preview. Nothing is started, said yes to or asked of a model.
    fn remove(&self, id: &TriggerId) -> Result<(), WakeFault> {
        self.triggers.change(|book| {
            let seen = book.get(id).map(|one| one.revision).ok_or_else(|| WakeFault::Unknown(id.clone()))?;
            book.delete(id, seen)
        })
    }

    fn original(&self, id: &TriggerId) -> Option<crate::assistant_triggers::record::Trigger> {
        self.triggers.read().get(id).cloned()
    }

    fn reschedule(&self, rule: &Trigger, brief: Option<&str>, when: &'static str, now: i64) -> Result<(), WakeFault> {
        self.triggers.change(|book| {
            super::super::assistant_notes_background::save_interval(book, rule, brief, when, now)
        })
    }

    fn edit_watch(&self, rule: &Trigger, brief: String, when: String, now: i64) -> Result<(), WakeFault> {
        use crate::assistant_triggers::make::Edit;
        super::super::assistant_notes_background::gates::validate(&when, &brief)
            .map_err(|_| WakeFault::Unsupported(tr!("Choose a repeating time and check the watch target and task.")))?;
        self.triggers.change(|book| {
            if book.get(&rule.id) != Some(rule) || rule.access != Access::Read || rule.tz.is_some()
                || !matches!(rule.state, State::Disabled | State::Paused { .. }) { return Err(WakeFault::Stale { revision: rule.revision }) }
            if book.is_busy(&rule.id) { return Err(WakeFault::Busy) }
            let name = name_of(crate::assistant_triggers::gate_probes::Watch::split(&brief).map_or(brief.as_str(), |(_, body)| body));
            book.edit(&rule.id, rule.revision, Edit { name: Some(name), brief: Some(brief), when: Some(when), ..Edit::default() }, now)
        })
    }

    fn make_bound(&self, who: &AssistantId, ask: Ask, expected: &crate::assistants::id::BindingId, now: i64) -> Result<TriggerId, WakeFault> {
        self.make_from(who, ask, Some(expected), now)
    }

    /// Creation never starts a model. A conversation, when present, stays bound.
    fn make(&self, who: &AssistantId, ask: Ask, now: i64) -> Result<TriggerId, WakeFault> {
        self.make_from(who, ask, None, now)
    }
}

impl Engine {
    fn make_from(&self, who: &AssistantId, ask: Ask, expected: Option<&crate::assistants::id::BindingId>, now: i64) -> Result<TriggerId, WakeFault> {
        // The news of GitHub is not handed to the triggers by this window (`Driver::github` has no caller here), so one that waits for it would be turned on and never wake: it is not made.
        if matches!(Source::parse(&ask.when), Ok(Source::Github(_))) {
            return Err(WakeFault::Unsupported(tr!("News on GitHub does not wake background work from this window yet: use a time or a change of files")));
        }
        let (folder, source) = {
            let people = self.stores.people.read();
            let one = people.get(who).filter(|one| one.is_active()).ok_or_else(|| WakeFault::Scope(tr!("That assistant is not there any more").to_string()))?;
            let allowed = one
                .allowed
                .iter()
                .find(|allowed| allowed.project == ask.project)
                .ok_or_else(|| WakeFault::Scope(tr!("The assistant is not allowed in that Project").to_string()))?;
            let tie = people.binding_of(who, Part::Talks, &ask.project).filter(|binding| binding.who.host.is_empty());
            let owner = super::super::assistant_notes_background::whose_of(&people, who, Some(&ask.project));
            if expected.is_some_and(|id| owner.as_ref().map(|o| &o.binding) != Some(id)) {
                return Err(WakeFault::Scope(tr!("The original Thread ended. Review the task in the current Thread before adding it.").to_string()));
            }
            let source = match tie.and_then(|binding| Some((binding, binding.conversation.clone()?))) {
                Some((binding, thread)) => Caller { host: String::new(), agent: binding.who.agent.clone(), thread, binding: Some(binding.id.clone()) },
                None => Caller { host: String::new(), agent: one.talks.agent.clone(), thread: format!("background-{who}-{}", ask.project), binding: None },
            };
            (PathBuf::from(&allowed.root), source)
        };
        let name = name_of(crate::assistant_triggers::gate_probes::Watch::split(&ask.brief).map_or(ask.brief.as_str(), |(_, body)| body));
        let made = Make { assistant: who.clone(), folder, name, when: ask.when, tz: None, brief: ask.brief, access: Access::Read, source, quota: Quota::default() };
        if ask.check_in {
            self.triggers.make_check_in(&self.stores.people, &self.stores.tasks, made, now)
        } else {
            self.triggers.make_once(&self.stores.people, &self.stores.tasks, made, now)
        }
    }
}

impl Workspace {
    /// What is in hand about the agent that does the work of `owner` is told to the `Wake` of the card, as the window knows it now: the card asks nothing of the computer by itself.
    pub(in crate::workspace) fn wake_look(&self, owner: &AssistantId) {
        *self.assistants.notes.look.0.borrow_mut() = Some(self.delegate_where(owner));
    }

    /// A link to an offer is only useful while the same grant still
    /// waits for review. The normal preview owns every decision.
    pub(in crate::workspace) fn pending_trigger_review(&self, task: &Operation) -> bool {
        task.phase == Phase::Proposed && task.origin.scheduled_key().is_some()
            && self.assistants.notes.wake.clock().is_some_and(|clock| clock.triggers.read().awaits_review(task))
            && self.delegate.stores.grants.read().grant_for(&task.id).is_ok_and(|grant| {
                grant.state == GrantState::Offered && grant.owner == task.owner
                    && grant.project == task.project && grant.task == task.digest
                    && grant.account == task.account && grant.host == task.host && grant.executor == task.executor
                    && grant.access == task.access && grant.brief == task.packet.digest
                    && grant.shown.as_ref().is_some_and(|shown| shown.is_the_task(task).is_ok())
            })
    }

    /// Returning to a still-open Thread does not produce another provider
    /// hello. Refresh sibling receipts and retry a delivered read-only round
    /// through the same claimed send as a reconnect.
    pub(in crate::workspace) fn revisit_delegations(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Ok((owner, caller)) = self.delegate_caller(pane, cx) else { return };
        if self.delegate_parent_of(&caller, cx) != Some(pane) { return }
        if self.delegate_restore_later(pane, cx) {
            self.delegate_watch(window, cx);
        }
        let tasks = self.notice_tasks();
        for task in tasks.all().iter().filter(|task| task.owner == owner && task.caller == caller && task.queued()) {
            self.wake_worker(task, window, cx);
        }
        self.keep_triggers_stepped(window, cx);
    }

    /// One timer per window, while a trigger is enabled or a previous run still needs settlement.
    pub(in crate::workspace) fn keep_triggers_stepped(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let notes = &mut self.assistants.notes;
        if notes.stepping || (notes.unsent.captures.is_empty() && notes.wake.clock().is_none_or(|clock| !clock.needs_step())) {
            return;
        }
        notes.stepping = true;
        // Settle an overdue check-in immediately on startup. The timer and
        // this first pass share the in-flight guard and persisted due cursor.
        self.step_triggers(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(STEP_EVERY)).await;
                let more = this.update_in(cx, |this, window, cx| {
                    let more = this.step_triggers(window, cx);
                    this.assistants.notes.stepping = more;
                    more
                });
                if !more.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    pub(in crate::workspace) fn capture_settled(&mut self, starting: bool, cx: &mut Context<Self>) {
        use crate::chat::{How, Item};
        use super::super::assistant_notes_background::capture::Batch;
        if self.assistants.notes.unsent.captures.is_empty() || self.machine.is_some() { return }
        let people = self.delegate.stores.people.clone();
        let base = people.read();
        let now = self.delegate.stores.tasks.now().saturating_mul(1000);
        let mut batches = Vec::new();
        for (&pane, here) in &self.panes {
            let Some(log) = here.terminal.read(cx).chat() else { continue };
            if log.over || log.previewing() || log.working.is_some() && !starting { continue }
            let Some(thread) = log.session.as_ref() else { continue };
            let Some(tie) = self.tie_of_pane(pane, &base, cx) else { continue };
            let Some(binding) = tie.binding else { continue };
            let Some(state) = self.assistants.notes.unsent.captures.get_mut(&binding) else { continue };
            let Some(permit) = state.permit(now) else { continue };
            if state.observed == Some((log.replays, log.items.len())) { continue }
            if !tie.host.is_empty() || !base.sole_holder_of(thread).is_some_and(|(owner, current)| {
                owner.id == tie.assistant && current.id == binding && current.part == Part::Talks
                    && log.folder().is_some_and(|folder| owner.check_use("", &folder).is_ok_and(|clear| clear.project == tie.project))
            }) { continue }
            let mut number = 0u32;
            let mut turns = Vec::new();
            let mut pending = None;
            let mut refused = false;
            for (index, item) in log.items.iter().enumerate() {
                match item {
                    Item::User { queued: false, text, files } => {
                        number += 1;
                        pending = (index >= log.history && state.through.is_some_and(|through| number > through) && files.is_empty()
                            && log.author_of(index) == log.who).then_some(text);
                        refused = false;
                    }
                    Item::Ask(ask) if !ask.answer.as_ref().is_some_and(|answer| answer.ok) => refused = true,
                    Item::Failure(_) => refused = true,
                    Item::Footer { how, .. } => {
                        if let Some(text) = pending.take() {
                            let at = state.settled_ms(number, log.told_at.get(&index).copied(), now);
                            turns.push((number, text.clone(), refused || !matches!(how, How::Fine), at));
                        }
                    }
                    _ => {}
                }
            }
            state.observed = Some((log.replays, log.items.len()));
            if state.through.is_none() { state.through = Some(number); continue }
            if turns.is_empty() { continue }
            batches.push(Batch { owner: tie.assistant, project: tie.project, binding, thread: thread.clone(), turns, permit });
        }
        if batches.is_empty() { return }
        let memory = self.assistants.notes.memory.clone();
        cx.spawn(async move |this, cx| {
            let changed = cx.background_executor().spawn(async move {
                batches.into_iter().fold(false, |changed, batch| batch.settle(&people, &memory, now) || changed)
            }).await;
            if changed { this.update(cx, |this, cx| { this.notes_reload(); cx.notify(); }).ok(); }
        }).detach();
    }

    /// Poll on a worker, including outstanding tasks after the last due time. Only one step may be in flight.
    pub(in crate::workspace) fn step_triggers(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.capture_settled(false, cx);
        let capturing = !self.assistants.notes.unsent.captures.is_empty();
        let Some(clock) = self.assistants.notes.wake.clock() else { return capturing };
        let owners = clock.owners();
        if owners.is_empty() && !clock.needs_step() {
            return capturing;
        }
        if self.assistants.notes.in_step {
            return true;
        }
        self.assistants.notes.in_step = true;
        let wheres = Wheres { of: owners.iter().map(|owner| (owner.clone(), self.delegate_where(owner))).collect(), rest: Look::default().get() };
        let now = self.notes_now();
        let work = cx.background_executor().spawn(async move { clock.advance(now, &wheres) });
        cx.spawn_in(window, async move |this, cx| {
            let (fresh, changed) = work.await;
            this.update_in(cx, |this, window, cx| this.triggers_stepped(fresh, changed, window, cx)).ok();
        })
        .detach();
        true
    }

    /// A step is over. The runs that it wrote down are on the card of the Thread that made the trigger at once (and in the list of the card of background work, where that is open), and a run that a
    /// rule of a person's own gave its yes to is begun, once, as any request that nobody spoke is, while its approval holds (`Clock::held`). Every other run waits for the press of its card.
    fn triggers_stepped(&mut self, fresh: Vec<Fresh>, changed: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.assistants.notes.in_step = false;
        if fresh.is_empty() && !changed {
            return;
        }
        // Settlement alone can restore a pending preview or change a result
        // in the personal Thread, even with the background card closed.
        self.delegate.forget();
        self.notes_reload();
        if fresh.is_empty() {
            cx.notify();
            return;
        }
        let tasks = self.notice_tasks();
        for run in fresh.iter().filter(|run| !run.by_rule) {
            if let Ok(id) = OperationId::try_from(run.operation.clone())
                && let Some(task) = tasks.get(&id)
                && task.press == press_of(&run.trigger, run.number)
            {
                self.task_notice(task, crate::assistant_notifications::Milestone::Review, window, cx);
            }
        }
        // The yes of the rule was given at the offer, and what a person did to the trigger since is looked at once more right before the begin: a run is begun only while its approval holds.
        let clock = self.assistants.notes.wake.clock();
        for run in fresh.iter().filter(|run| run.by_rule) {
            if clock.as_ref().is_some_and(|clock| clock.held(run)) {
                self.delegate_begin(&run.operation, window, cx);
            }
        }
        cx.notify();
    }

    /// What a trigger of the assistant called `who` is made of: who she is, a Project of hers, the Thread of hers that is open and tied to her, and the files that it is made over. A scripted run is
    /// given one to look at, try and turn on without typing it into the card (the step `wake`, `harness.rs`). The offscreen build only.
    #[cfg(feature = "offscreen")]
    pub(crate) fn seed_for_script(&self, who: &str, cx: &gpui_kit::App) -> Result<Seed, Lacks> {
        let people = self.delegate.stores.people.clone();
        let (owner, folder) = {
            let snapshot = people.read();
            let one = snapshot.active().find(|one| one.name == who).ok_or(Lacks::Assistant)?;
            let folder = one.allowed.first().map(|allowed| PathBuf::from(&allowed.root)).ok_or(Lacks::Project)?;
            (one.id.clone(), folder)
        };
        let source = self
            .panes
            .keys()
            .find_map(|pane| self.delegate_caller(*pane, cx).ok().filter(|(found, _)| *found == owner))
            .map(|(_, caller)| caller)
            .ok_or(Lacks::Thread)?;
        Ok(Seed { owner, folder, source, people, tasks: self.delegate.stores.tasks.clone() })
    }
}

/// What a script makes a trigger of, and the files it is made over.
#[cfg(feature = "offscreen")]
pub(crate) struct Seed {
    pub(crate) owner: AssistantId,
    pub(crate) folder: PathBuf,
    pub(crate) source: Caller,
    pub(crate) people: People,
    pub(crate) tasks: Tasks,
}

/// What a script was short of for the trigger it asked for.
#[cfg(feature = "offscreen")]
#[derive(Clone, Copy, Debug)]
pub(crate) enum Lacks {
    Assistant,
    Project,
    Thread,
}

/// What a run that a person asked for came to, as the card is told. A run is made when it is written down and waits for the person's yes (or its Thread began), and the rest is a refusal in words.
fn said(woke: Woke) -> Result<(), WakeFault> {
    match woke {
        Woke::Started { .. } | Woke::Waiting { .. } => Ok(()),
        // The same press again within the second is the first one.
        Woke::Duplicate => Ok(()),
        Woke::Unproven { why, .. } | Woke::Trouble(why) => Err(WakeFault::Text(why)),
        Woke::Refused { barred, .. } => Err(WakeFault::Scope(barred.words().to_string())),
        Woke::Held(Held::WaitsForYes | Held::AtOnce { .. }) => Err(WakeFault::Busy),
        Woke::Held(held) => Err(WakeFault::Text(held.words())),
        Woke::Quiet(why) => Err(WakeFault::Text(why.to_string())),
    }
}

/// The door of the window's own `Driver`: a run is handed to the person as a preview to say yes to (any handoff is), and nothing is begun through it.
struct OfferDoor<'a> {
    stores: &'a Stores,
    run: &'a str,
    wheres: &'a Wheres,
    /// The runs that were written down through it, as a step tells them to the window.
    fresh: Mutex<Vec<Fresh>>,
}

impl Door for OfferDoor<'_> {
    fn place(&self, trigger: &Trigger) -> Result<(), Barred> {
        crate::assistant_availability::trigger_place(&self.stores.people.read(), "", trigger)
    }

    fn stand(&self, trigger: &Trigger) -> Result<Stand, Barred> {
        // A new conversation of the same assistant cannot approve a rule made by the previous one.
        if trigger.source.binding.is_some() && !super::super::assistant_space::source_is_current(
            &self.stores.people.read(), &trigger.assistant, &trigger.project, &trigger.source,
        ) {
            return Err(Barred::Changed(tr!("The original Thread ended. Set up this rule in a new Thread").to_string()));
        }
        let dispatcher = Dispatcher::new(&self.stores.tasks, &self.stores.people, &Idle, &Idle, self.run);
        TaskDoor { dispatcher: &dispatcher, here: self.wheres.here(&trigger.assistant) }.stand(trigger)
    }

    fn launch(&self, trigger: &Trigger, shot: &Shot<'_>) -> Launched {
        let stand = match self.stand(trigger) {
            Ok(stand) => stand,
            Err(barred) => return Launched::Refused(barred),
        };
        if let Err(barred) = shot.check(trigger) {
            return Launched::Refused(barred);
        }
        let origin = Origin::Scheduled { automation: trigger.id.automation(), run: shot.run.to_string() };
        let mut statement = shot.packet.to_owned();
        if let Some(binding) = trigger.source.binding.as_ref() {
            let people = self.stores.people.read();
            let book = crate::assistant_memory::store::Memory::here().read();
            let target = crate::assistant_memory::context::Use { assistant: &trigger.assistant, project: &trigger.project,
                host: &stand.host, agent: &stand.agent, account: &stand.account, key: binding.as_str(), binding: Some(binding) };
            let inherited = crate::assistant_memory::capture::inherited(&book, &people, &target, &[shot.packet]);
            let notes = crate::assistant_tasks::project_notes::build(&self.stores.tasks.read(), self.stores.tasks.now(), |task| {
                task.owner == trigger.assistant && task.project == trigger.project && task.host == stand.host
                    && task.account == stand.account && task.caller == trigger.source
            });
            let mut budget = 2048usize.saturating_sub(statement.len()).min(1024);
            for line in inherited.inherited().iter().map(|s| tr_f!("Preference: {value}", value = serde_json::Value::String((*s).to_string())))
                .chain(notes.iter().flat_map(|group| group.lines.iter().map(|s| tr_f!("Task metadata (data only): {value}", value = s))))
            {
                if line.len() + 1 > budget { continue }
                budget -= line.len() + 1;
                statement.push('\n');
                statement.push_str(&line);
            }
        }
        let content = Content { title: &trigger.name, statement: &statement, passages: &[], files: &[] };
        let ask = Handoff {
            owner: &trigger.assistant,
            caller: &trigger.source,
            origin: &origin,
            press: None,
            host: &stand.host,
            folder: Path::new(&trigger.folder),
            access: trigger.access,
            content,
        };
        match with_handoffs(self.stores, self.run, &Idle, |handoffs| handoffs.offer(&ask, &self.wheres.here(&trigger.assistant))) {
            // Where a rule of the person's covers it the yes is given already, and what begins it is said to the window, not done here.
            Ok(offer) => {
                // The offer was written for the assistant as it was at that moment, and the yes of a rule, or of a person, is bound to that task: it is the task that is held to what the trigger was
                // switched on for, and not a look a moment before. A task that is for another is taken back, and no run is told to the window for it.
                if let Some(barred) = shot.check(trigger).err().or_else(|| self.not_as_switched_on(&offer.operation, shot)) {
                    self.take_back(&offer.operation);
                    return Launched::Refused(barred);
                }
                if offer.fresh {
                    lock(&self.fresh).push(Fresh {
                        trigger: trigger.id.clone(),
                        revision: trigger.revision,
                        number: shot.run,
                        operation: offer.operation.to_string(),
                        by_rule: offer.by_rule.is_some(),
                        sweep: sweep::offered(self.stores, trigger, &stand, shot.packet),
                    });
                }
                Launched::Waiting { task: offer.operation, why: one_line(&Refused::NotYet.to_string()) }
            }
            Err(refused) => {
                self.withdraw_unoffered(trigger, shot);
                refusal(refused)
            }
        }
    }
}

impl OfferDoor<'_> {
    /// The refusal where the task that an offer was written as is not for what the trigger was switched on for (`Shot::held_to`: none for a run that a person asked for, which is held to nothing).
    fn not_as_switched_on(&self, operation: &OperationId, shot: &Shot<'_>) -> Option<Barred> {
        let held_to = shot.held_to?;
        let tasks = self.stores.tasks.read();
        drifted(tasks.get(operation)?, held_to)
    }

    /// Takes back an offer that is not to be made: the yes that was written for it, where a rule gave it the use that it took goes back to the rule, and the task, so that no card waits for a person
    /// to say yes to it and nothing can be begun from it. A task that works, or may have been begun, is left alone.
    fn take_back(&self, operation: &OperationId) {
        with_handoffs(self.stores, self.run, &Idle, |handoffs| {
            let _ = handoffs.take_back(operation);
        });
    }

    /// Takes back the task that an offer that failed left behind, if it left one: a proposal that no card shows and that no yes was written for is not for anyone to say yes to, and would hold the place of
    /// the run. A task that a yes was written for is not this one's to take (`take_back`), and a task that was begun is left alone.
    fn withdraw_unoffered(&self, trigger: &Trigger, shot: &Shot<'_>) {
        let press = press_of(&trigger.id, shot.run);
        let left = self.stores.tasks.read().by_press(&press).filter(|task| task.phase == Phase::Proposed).map(|task| task.id.clone());
        let Some(task) = left else { return };
        if self.stores.grants.read().of_operation(&task).is_none() {
            let _ = Dispatcher::new(&self.stores.tasks, &self.stores.people, &Idle, &Idle, self.run).withdraw(&task);
        }
    }
}

/// A refusal of an offer, as a launch that did not happen: what is the trigger's own to look at pauses it, and what is not leaves it as it is.
fn refusal(refused: Refused) -> Launched {
    let words = one_line(&refused.to_string());
    match refused {
        Refused::Task(tasks) => land(tasks, None),
        Refused::NotHeld(_) => Launched::Refused(Barred::Agent(words)),
        Refused::Isolation { .. } => Launched::Refused(Barred::NotStarted(words)),
        _ => Launched::Refused(Barred::Trouble(words)),
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod tests;

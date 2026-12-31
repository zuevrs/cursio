//! The window's side of work that an assistant hands to another agent (`crate::assistant_grants`, `crate::assistant_tasks`): the preview that a person says yes to, the Thread that the work is
//! begun in, and what is told back to the Thread that handed it out.
//!
//! WHAT A PERSON SEES is the card over the field of the assistant's Thread (`chat_ui::delegate`: who does the work, what it may do, each thing that goes along with the way to leave it out) and,
//! once the work is begun, the Thread of the work among the helpers of the assistant's Thread (`chat_family`: its row, its question, its Stop and its Open are the ones every helper has). The
//! result comes back as one row in the assistant's Thread (`Item::Report`), once.
//!
//! WHAT IS KEPT is in the records of the grants and the tasks, never in the window: the window holds only what it needs to draw a card and to make it again after a part was left out (`Extra`), and
//! a Thread that it looks after (`Live`). A card that was open when the window closed is made again from its record.
//!
//! WHO STARTS WHAT. Nothing is started except by a press on a card (or by a rule that a person made, for a request that was not spoken): the press says yes to the digest of the preview that was
//! shown, the start is made through the guarded door of the grants, and the Thread is begun as any Thread is, behind the tab in front, in the mode that holds it to what the card promised. The
//! start waits for the first turn in that conversation; the window never waits on a worker and a worker never touches the window: they talk through `Bridge`.

use super::*;
use crate::assistant_memory::context::topics;
use crate::agents_health::Health;
use crate::catalogue;
use crate::chat;
use crate::assistant_grants::book::Bounds;
use crate::assistant_grants::rule_offer::{Execution, RuleOffer};
use crate::assistant_grants::confine::Cards;
use crate::assistant_grants::handoffs::{Handoff, Handoffs};
use crate::assistant_grants::id::{GrantId, RuleId};
use crate::assistant_grants::ledger::Grants;
use crate::assistant_grants::packet::{Attachment, Carried, Content, NO_IMAGES, Omitted, Passage, Preview};
use crate::assistant_grants::record::{Grant, Rule, State as GrantState};
use crate::assistant_grants::refusal::Refused;
use crate::assistant_tasks::ask::Question;
use crate::assistant_tasks::deliver::Ending;
use crate::assistant_tasks::dispatch::{Dispatched, Dispatcher, Here as TaskHere};
use crate::assistant_tasks::id::OperationId;
use crate::assistant_tasks::limits::Limits;
use crate::assistant_tasks::phase::Phase;
use crate::assistant_tasks::ports::{Failed, Finder, Found, Lookup, Notice, Parent, SelectedImage, Spend, StartRequest, Started, Starter, StopRequest};
#[cfg(test)]
use crate::assistant_tasks::record::AskKind;
use crate::assistant_tasks::record::{Access, Caller, Delivery, Kind as ReportKind, Link, Origin};
use crate::assistant_tasks::report::End;
use crate::assistant_tasks::steer::Actor;
use crate::assistant_tasks::store::Tasks;
use crate::assistants::agent::{Facts, Part};
use crate::assistants::delegation::{Budget, DelegationRecap, Limit, Start, Worker, WorkerHealth, MAX_DEPTH};
use crate::assistant_tasks::record::Operation;
use crate::assistants::id::{AssistantId, ProjectId};
use crate::assistants::store::Store as People;
use crate::chat_ui::{DelegateAct, DelegateKeep, DelegateKind, DelegateNote, DelegateOffer, DelegatePiece, DelegateRule, Delegation};
use crate::handoff::recall::{self, Keeper as _};
use crate::open_door::Said;
use futures::StreamExt;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard};

/// How long a worker waits for the Thread of a start to say its conversation before it says that it cannot tell what became of the start.
const START_WAIT: Duration = Duration::from_secs(120);

/// How long a worker waits for the window to do one thing for it (look, stop or tell).
const WINDOW_WAIT: Duration = Duration::from_secs(10);

/// How often the Threads that were begun are looked at while any is there.
const WATCH_EVERY: Duration = Duration::from_millis(700);

/// How many looks (`WATCH_EVERY` apart) a Thread whose session was told again may go on changing before its results are put back as the Thread stands: a Thread that keeps working does not stand still.
const MOST_SETTLING_LOOKS: u8 = 6;

/// How many results are put back in a Thread whose rows were told again, the newest of the ones that its records say were told in it: a Thread that handed out work over weeks does not get all of it back at once.
const MOST_RESTORED: usize = 12;

/// What a rule that is offered would hold: how many times, and for how many days. It is the person's to take back at any time, and it is never longer than a rule may be.
const KEEP_USES: u32 = 5;
const KEEP_DAYS: u32 = 7;

/// How long what the Thread of a task said last is kept for the row that comes back: a result is the Thread's own words, bounded.
const MOST_WORDS: usize = 4000;

fn lock<T>(held: &Mutex<T>) -> MutexGuard<'_, T> {
    held.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The handles on what is kept of the handoffs: the assistants, their tasks and the yes's. Each holds only a path, so a worker takes a copy.
#[derive(Clone)]
pub(super) struct Stores {
    pub(super) people: People,
    pub(super) tasks: Tasks,
    pub(super) grants: Grants,
}

impl Stores {
    fn here(people: People) -> Stores {
        Stores { people, tasks: Tasks::here(), grants: Grants::here() }
    }
}

/// What one start is told, owned so that it can cross to the window.
struct StartJob {
    id: OperationId,
    key: String,
    agent: String,
    model: Option<String>,
    folder: PathBuf,
    access: Access,
    name: String,
    first_message: String,
    image: Option<delivery::Snapshot>,
}

/// What a stop is told.
#[derive(Clone, PartialEq, Eq)]
struct StopJob {
    id: OperationId,
    /// What this try is known by: the same key again is the same stop.
    key: String,
    host: String,
    account: String,
    agent: String,
    native: String,
}

/// What the Thread that handed a task out is told, owned.
struct TellJob {
    to: Caller,
    task: OperationId,
    title: String,
    /// What the notice is known by: a second one with the same key is the first.
    key: String,
    kind: ReportKind,
    text: String,
    /// Whether there was more of it than the bound let through.
    cut: bool,
    link: Link,
}

/// What a look for a Thread is told, owned.
struct FindJob {
    id: OperationId,
    key: Option<String>,
    native: Option<String>,
    host: String,
    agent: String,
    account: String,
}

/// What a worker asks of the window, with the way back to it.
enum Job {
    Cancel(AssistantId, ProjectId, crate::assistant_tasks::stop_all::PendingWork, SyncSender<bool>),
    Follow(OperationId, String, String, String, SyncSender<Result<Started, Failed>>),
    Start(StartJob, SyncSender<Result<Started, Failed>>),
    Stop(StopJob, SyncSender<Result<(), Failed>>),
    Tell(TellJob, SyncSender<Result<String, Failed>>),
    Find(FindJob, SyncSender<Found>),
}

/// The doors that a worker goes through: the window's (`Bridge`), or, where nothing is to be started, ones that refuse.
pub(super) trait Doors: Starter + Parent + Finder + Spend + std::marker::Send + Sync {}

impl<T: Starter + Parent + Finder + Spend + std::marker::Send + Sync> Doors for T {}

/// The way from a worker to the window: a job is put in a queue that the window serves, and the worker waits for the answer. A window that is gone answers nothing, and what that came to is said as
/// it is: nothing was started, for certain, where it never got the job, and that it cannot be told where it did.
struct Bridge {
    jobs: Mutex<UnboundedSender<Job>>,
}

impl Bridge {
    fn submit(&self, request: &StartRequest<'_>, image: Option<delivery::Snapshot>) -> Result<Started, Failed> {
        let job = StartJob {
            id: request.id.clone(),
            key: request.key.to_string(),
            agent: request.agent.to_string(),
            model: request.model.map(str::to_string),
            folder: request.folder.to_path_buf(),
            access: request.access,
            name: request.name.to_string(),
            image,
            first_message: request.first_message.to_string(),
        };
        match self.ask(START_WAIT + WINDOW_WAIT, |back| Job::Start(job, back)) {
            None => Err(Failed::Nothing(tr!("The window is closed").to_string())),
            Some(Ok(done)) => done,
            Some(Err(())) => Err(Failed::Unknown(tr!("The window did not say that the Thread was there").to_string())),
        }
    }

    fn ask<T>(&self, wait: Duration, make: impl FnOnce(SyncSender<T>) -> Job) -> Option<Result<T, ()>> {
        let (back, answer) = sync_channel(1);
        if lock(&self.jobs).unbounded_send(make(back)).is_err() {
            return None;
        }
        Some(answer.recv_timeout(wait).map_err(|_| ()))
    }
}

impl Starter for Bridge {
    fn computer(&self) -> &str {
        ""
    }

    fn start(&self, request: &StartRequest<'_>) -> Result<Started, Failed> {
        self.submit(request, None)
    }

    fn start_image(&self, request: &StartRequest<'_>, image: SelectedImage<'_>) -> Result<Started, Failed> {
        self.submit(request, Some(delivery::Snapshot::stage(image)?))
    }

    fn follow_up(&self, request: &crate::assistant_tasks::ports::FollowUpRequest<'_>) -> Result<(), Failed> {
        if !request.host.is_empty() || !request.account.is_empty() || request.agent.is_empty() {
            return Err(Failed::Nothing(tr!("This task is unavailable").to_string()));
        }
        match self.ask(START_WAIT + WINDOW_WAIT, |back| Job::Follow(request.id.clone(), request.key.into(),
            request.native.into(), request.message.into(), back)) {
            None => Err(Failed::Nothing(tr!("The window is closed").to_string())),
            Some(Ok(done)) => done.map(|_| ()),
            Some(Err(())) => Err(Failed::Unknown(tr!("The worker did not confirm the brief. Review the task before trying again.").to_string())),
        }
    }

    fn stop(&self, request: &StopRequest<'_>) -> Result<(), Failed> {
        let job = StopJob {
            id: request.id.clone(),
            key: request.key.to_string(),
            host: request.host.to_string(),
            account: request.account.to_string(),
            agent: request.agent.to_string(),
            native: request.native.to_string(),
        };
        match self.ask(WINDOW_WAIT, |back| Job::Stop(job, back)) {
            None => Err(Failed::Nothing(tr!("The window is closed").to_string())),
            Some(Ok(done)) => done,
            Some(Err(())) => Err(Failed::Unknown(tr!("The window did not say that the Thread was stopped").to_string())),
        }
    }
}

impl Parent for Bridge {
    fn tell(&self, notice: &Notice<'_>) -> Result<String, Failed> {
        let job = TellJob {
            to: notice.to.clone(),
            task: notice.task.clone(),
            title: notice.title.to_string(),
            key: notice.key.to_string(),
            kind: notice.kind,
            text: notice.text.to_string(),
            cut: notice.cut,
            link: notice.link.clone(),
        };
        match self.ask(WINDOW_WAIT, |back| Job::Tell(job, back)) {
            None => Err(Failed::Nothing(tr!("The window is closed").to_string())),
            Some(Ok(done)) => done,
            Some(Err(())) => Err(Failed::Unknown(tr!("The window did not say that it showed the result").to_string())),
        }
    }
}

impl Finder for Bridge {
    fn find(&self, lookup: &Lookup<'_>) -> Found {
        let job = FindJob {
            id: lookup.id.clone(),
            key: lookup.key.map(str::to_string),
            native: lookup.native.map(str::to_string),
            host: lookup.host.to_string(),
            agent: lookup.agent.to_string(),
            account: lookup.account.to_string(),
        };
        match self.ask(WINDOW_WAIT, |back| Job::Find(job, back)) {
            Some(Ok(found)) => found,
            _ => Found::Unknown,
        }
    }
}

impl Spend for Bridge {
    /// There is no budget of a folder to look at.
    fn over(&self, _folder: &Path) -> Option<String> {
        None
    }
}

/// The doors for what is done in the window itself (a preview, a yes, a no): nothing is started, found or told through them.
struct Idle;

impl Starter for Idle {
    fn computer(&self) -> &str {
        ""
    }

    fn start(&self, _request: &StartRequest<'_>) -> Result<Started, Failed> {
        Err(Failed::Nothing(tr!("A Thread is not started from here").to_string()))
    }
}

impl Parent for Idle {
    fn tell(&self, _notice: &Notice<'_>) -> Result<String, Failed> {
        Err(Failed::Nothing(tr!("A result is not told from here").to_string()))
    }
}

impl Finder for Idle {
    fn find(&self, _lookup: &Lookup<'_>) -> Found {
        Found::Unknown
    }
}

impl Spend for Idle {
    fn over(&self, _folder: &Path) -> Option<String> {
        None
    }
}

/// What a start is made in, owned: the agent that does the work as it stands now, the account and the settings.
#[derive(Clone)]
struct Where {
    health: Option<(Health, bool)>,
    account: String,
    config: crate::config::Config,
}

impl Where {
    fn here(&self) -> TaskHere<'_> {
        let facts = match &self.health {
            Some((health, off)) => Facts { health: Some(health), switched_off: *off, ..Facts::default() },
            None => Facts::default(),
        };
        TaskHere { facts, account: &self.account, config: &self.config }
    }
}

/// The doors of the grants, made for one call.
fn with_handoffs<T>(stores: &Stores, run: &str, doors: &dyn Doors, act: impl FnOnce(&Handoffs<'_>) -> T) -> T {
    with_starter(stores, run, doors, doors, Budget::default(), act)
}

pub(super) fn rule_door<T>(stores: &Stores, act: impl FnOnce(&Handoffs<'_>) -> T) -> T {
    with_handoffs(stores, "", &Idle, act)
}

fn keep_bounds() -> Bounds {
    Bounds { uses: KEEP_USES, seconds: u64::from(KEEP_DAYS) * 24 * 60 * 60 }
}

fn rule_execution(workspace: &Workspace, door: &Handoffs<'_>, id: &GrantId) -> Execution {
    let grants = door.grants.read();
    let Some(grant) = grants.grant(id) else { return Execution::Unconfined };
    if !grant.host.is_empty() || !grant.account.is_empty() { return Execution::Unconfined }
    let Some(entry) = workspace.assistant_entry(&grant.executor.agent) else { return Execution::Unconfined };
    let Ok(line) = questions::worker_line(&grant.executor.agent, grant.executor.model.as_deref(), grant.access, entry.start_line())
        else { return Execution::Unconfined };
    let Ok((line, _)) = super::assistant_toolbox::worker::prepare(grant.owner.as_str(), line) else { return Execution::Unconfined };
    use crate::vendors::power::{self, Level};
    let Ok(mode) = Cards::mode_for(&grant.executor.agent, grant.access) else { return Execution::Unconfined };
    if power::level_by(&line) == Level::Full { return Execution::SandboxBypassed }
    match power::level_now_by(&line, Some(mode.id)) {
        Level::Safe => Execution::ProjectOnly,
        Level::Edits if grant.access == Access::Edit => Execution::ProjectOnly,
        _ => Execution::Unconfined,
    }
}

/// `with_handoffs`, with `starter` for the door that the work is begun through, where it is not `doors` itself.
fn with_starter<T>(stores: &Stores, run: &str, doors: &dyn Doors, starter: &dyn Starter, budget: Budget, act: impl FnOnce(&Handoffs<'_>) -> T) -> T {
    let confinement = Cards;
    let handoffs = Handoffs {
        tasks: &stores.tasks,
        people: &stores.people,
        grants: &stores.grants,
        confinement: &confinement,
        starter,
        finder: doors,
        spend: doors,
        limits: Limits { depth: MAX_DEPTH, per_thread: budget.parallel(), per_owner: budget.parallel(), ..Limits::default() },
        run,
    };
    act(&handoffs)
}

/// What `keeper` offers `owner` to hand over with a task in `project`, as a hand-off reads it (`recall::pick`: on one line, a secret taken out of its words). They are that assistant's own in that
/// Project and no other's: the keeper is asked for them by name, whoever else the Project has. Why none can be offered is the answer where the keeper cannot be read.
fn offered_by(keeper: &dyn recall::Keeper, owner: &AssistantId, project: &ProjectId) -> Result<topics::Offer, recall::Unread> {
    topics::read(keeper, owner, project, || super::assistant_notes::delegation_topics(owner))
}

/// Whether what the task `id` carries of its assistant's decisions is what `keeper` offers that assistant now, in the Project that the preview was made for: each at the revision and with the words that
/// were shown, and every rule that applies among them (`carry::hold`). A task that carries none, or whose words were let go of when its Thread began, is held to nothing. The answer, where it is not, is
/// the notes that are still as they were. The records are read from the yes that holds the preview, so that it is the same check wherever it is asked.
fn decisions_hold(grants: &Grants, keeper: &dyn recall::Keeper, id: &OperationId, attempt: Option<&str>) -> Result<(), BTreeSet<String>> {
    checked_memory(grants, keeper, id, attempt).map(|_| ())
}

// A worker can take time to become ready. Keep only the decisions in its
// approved preview, because the grant releases those words after startup.
struct PendingMemory {
    owner: AssistantId,
    project: ProjectId,
    carried: Vec<Carried>,
}

fn checked_memory(grants: &Grants, keeper: &dyn recall::Keeper, id: &OperationId, attempt: Option<&str>)
    -> Result<Option<PendingMemory>, BTreeSet<String>>
{
    let (owner, project, carried) = {
        let book = grants.read();
        // Historical tasks may have released the brief. At dispatch only the
        // live grant for this exact start can establish that no notes go along.
        let preview = book.of_operation(id).and_then(|grant| grant.shown.as_ref().map(|preview| (grant, preview)));
        let Some((grant, preview)) = preview else {
            return if attempt.is_some() { Err(BTreeSet::new()) } else { Ok(None) };
        };
        if let Some(expected) = attempt {
            if !matches!(&grant.state, GrantState::Starting { key, .. } if key == expected)
                || preview.digest() != grant.preview || preview.brief_digest() != grant.brief || !preview.intact()
            {
                return Err(BTreeSet::new());
            }
        }
        if preview.decisions().is_empty() {
            return Ok(None);
        }
        (grant.owner.clone(), grant.project.clone(), preview.decisions().to_vec())
    };
    carry::hold(&carried, &offered_by(keeper, &owner, &project).map(|offer| offer.rows))?;
    Ok(Some(PendingMemory { owner, project, carried }))
}

/// The words that a refusal for a decision that is not what was shown comes with.
fn changed_decision() -> Refused {
    Refused::Changed("a decision of the assistant that goes along")
}

/// The door that the work is begun through, with one more look in front of the real one. The guarded start has marked the yes as being used and has checked everything that it holds, and the real door is
/// the next thing that happens: a decision that the keeper changed or took back, or a rule that it added, in the moments since the person's yes and since the window looked is not what was shown, so
/// nothing is sent, for certain, and the yes is left for the next try. That is as late as a start can be looked at, and nothing is sent twice for it.
struct Late<'a> {
    inner: &'a dyn Doors,
    grants: &'a Grants,
    keeper: &'a dyn recall::Keeper,
}

impl Starter for Late<'_> {
    fn computer(&self) -> &str {
        self.inner.computer()
    }

    fn start(&self, request: &StartRequest<'_>) -> Result<Started, Failed> {
        if decisions_hold(self.grants, self.keeper, request.id, Some(request.key)).is_err() {
            return Err(Failed::Nothing(refused_words(&changed_decision())));
        }
        self.inner.start(request)
    }

    fn start_image(&self, request: &StartRequest<'_>, image: SelectedImage<'_>) -> Result<Started, Failed> {
        if decisions_hold(self.grants, self.keeper, request.id, Some(request.key)).is_err() {
            return Err(Failed::Nothing(refused_words(&changed_decision())));
        }
        self.inner.start_image(request, image)
    }

    fn stop(&self, request: &StopRequest<'_>) -> Result<(), Failed> {
        self.inner.stop(request)
    }
}

/// One thing that goes along with a task, as it was asked for: the window keeps all of them, those that were left out too, so that a part can be put back.
#[derive(Clone, Debug)]
struct Piece {
    id: String,
    kind: DelegateKind,
    /// Where a passage is from, or the path of a file.
    label: String,
    /// The text of a passage; empty for a file.
    text: String,
    out: bool,
}

/// What the window knows of an offer that the records do not: which card it is, what was asked for as a whole, and what the person changed on it.
#[derive(Clone, Debug)]
struct Extra {
    /// What the card is known by while the person decides: it holds from one preview to the next one that is made after a part was left out.
    key: String,
    /// What the request is known by (a press, or the id of what the assistant said), and how many times the preview was made again after it.
    base: String,
    version: u32,
    owner: AssistantId,
    caller: Caller,
    folder: PathBuf,
    host: String,
    access: Access,
    title: String,
    statement: String,
    items: Vec<Piece>,
    image: Option<Attachment>,
    /// What a person chose to hand over of the assistant's own decisions with this task: none until they add some on the card, and kept while the card is made again after a part was left out (`carry`).
    choice: carry::Choice,
    /// Said by a person's voice: only a press on the card hands it over.
    spoken: bool,
    notice: Option<String>,
}

/// What an assistant asks to hand over, as the door brings it.
#[derive(Clone, Debug)]
pub(super) struct Proposal {
    pub(super) title: String,
    pub(super) statement: String,
    /// The passages that were picked out: where each is from, and its text.
    pub(super) passages: Vec<(String, String)>,
    /// The paths of the files to read, in the project.
    pub(super) files: Vec<String>,
    pub(super) access: Access,
    /// The folder of the project; the folder of the Thread that asks where none is said.
    pub(super) folder: Option<PathBuf>,
    /// What this very request is known by, so that a second one is the same one.
    pub(super) press: Option<String>,
    pub(super) spoken: bool,
}

/// What an offer made of a request: the task it is, whether a rule that a person made gave the yes, and whether this very request was offered before (then nothing was added).
struct Made {
    operation: String,
    by_rule: bool,
    fresh: bool,
}

/// What a proposal came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Proposed {
    /// The card stands over the field of the assistant's Thread and waits for a person.
    Asked { op: String },
    /// A rule that a person made covers it: it is begun, and the person sees the Thread of the work.
    Begun { op: String },
}

/// Keep the start claim until the local agent engine begins the approved turn.
struct Starting {
    id: OperationId,
    /// What the start was made with: a start again with it is this one.
    key: String,
    agent: String,
    pane: PaneId,
    after: Option<(usize, u32)>,
    brief: delivery::Brief,
    check: Box<dyn Fn(&Workspace, &crate::terminal::Terminal) -> Result<(), String>>,
    back: SyncSender<Result<Started, Failed>>,
    since: Instant,
}

/// A Thread that was begun for a task and is looked after: asked of when it asks, told of when it ends.
#[derive(Clone, Debug)]
struct Live {
    report_key: String,
    op: OperationId,
    pane: PaneId,
    link: Link,
    /// It has been at work: a Thread that is at rest at the start is not yet at its end.
    worked: bool,
    asked: questions::Watch,
    ended: bool,
}

impl Live {
    fn tracks_peer(&self, id: &OperationId, round: u32, link: &Link) -> bool {
        !self.ended && &self.op == id && &self.link == link && self.report_key == id.report_key(round)
    }
}

#[test]
fn a_peer_action_never_moves_to_a_sibling_or_a_later_round() {
    let op = OperationId::fresh(|_| false).unwrap();
    let sibling = OperationId::fresh(|_| false).unwrap();
    let link = Link { host: String::new(), agent: "codex".into(), thread: "worker".into() };
    let mut worker = Live { report_key: op.report_key(1), op: op.clone(), pane: 1, link: link.clone(),
        worked: true, asked: questions::Watch::started(), ended: false };
    assert!(worker.tracks_peer(&op, 1, &link));
    assert!(!worker.tracks_peer(&sibling, 1, &link));
    assert!(!worker.tracks_peer(&op, 2, &link));
    assert!(!worker.tracks_peer(&op, 1, &Link { thread: "other".into(), ..link.clone() }));
    worker.ended = true;
    assert!(!worker.tracks_peer(&op, 1, &link));
}

/// A Thread that was begun in this run, by what the start was made with: a start again with the same key is this Thread, and a look for it by the key finds it.
struct Begun {
    id: OperationId,
    key: String,
    agent: String,
    native: String,
}

/// A look at the records, kept for a second: a draw asks at every frame.
#[derive(Default)]
struct Seen {
    at: Option<Instant>,
    by_pane: HashMap<PaneId, Rc<Delegation>>,
    families: HashMap<PaneId, PaneId>,
}

/// A Thread whose session was told again, waiting for its rows to stand still before the results of its tasks are put back (`Workspace::delegate_settle_results`).
struct Settling {
    pane: PaneId,
    /// How many rows the Thread had at the look before, none before the first.
    rows: Option<usize>,
    looks: u8,
}

/// A finished task can reopen before its parent. Keep its origin even when no work is left to watch.
struct Conversation {
    session: String,
    provider: &'static str,
    child: bool,
}

/// What the window keeps of the handoffs of its assistants.
#[derive(Clone)]
struct RequestGroup {
    turn: String,
    budget: Budget,
    sender: Option<(AssistantId, Caller)>,
    // A brief is only for the current window. Never retain it with receipts.
    scope: String,
}

struct ToolWatch {
    call: String,
    news: u64,
    quiet: Instant,
}

fn health_words(health: &WorkerHealth) -> String {
    match health {
        WorkerHealth::WaitingForYou => tr!("Waiting for your answer").into(),
        WorkerHealth::Disconnected => tr!("Disconnected").into(),
        WorkerHealth::NotStarted => tr!("Not started").into(),
        WorkerHealth::StalledTool { tool_name, elapsed_secs } =>
            tr_f!("No output from {tool} for {time}", tool = tool_name, time = crate::elapsed::span(*elapsed_secs)),
        WorkerHealth::Working => tr!("Working").into(),
        WorkerHealth::Completed => tr!("Done").into(),
        WorkerHealth::Failed => tr!("Failed").into(),
        WorkerHealth::Stopped => tr!("Stopped").into(),
    }
}

fn recap_row(recap: &DelegationRecap) -> (String, String, crate::wire::AgentState) {
    use crate::wire::AgentState;
    let mut lines = vec![tr_f!("{done} done · {failed} failed · {stopped} stopped · {waiting} waiting",
        done = recap.completed, failed = recap.failed, stopped = recap.stopped, waiting = recap.waiting)];
    if let Some(count) = recap.changed_files {
        lines.push(tr_f!("Verified changed files · {count}", count = count));
    }
    for worker in &recap.workers {
        lines.push(format!("{} · {}", health_words(&worker.health), worker.summary));
    }
    let state = if recap.failed > 0 { AgentState::Error } else if recap.waiting + recap.stopped > 0 { AgentState::Waiting }
        else if recap.working > 0 { AgentState::Working } else { AgentState::Done };
    let keys = recap.workers.iter().map(|w| w.key.as_str()).collect::<Vec<_>>().join("/");
    (format!("delegation/{keys}"), lines.join("\n"), state)
}

fn budget_message(limit: Limit) -> String {
    match limit {
        Limit::Depth => tr!("A handoff can go at most three levels deep.").into(),
        Limit::Handoffs => tr!("Four handoffs already requested in this turn.").into(),
        Limit::Parallel => tr!("Wait for a task to finish before starting another.").into(),
    }
}

pub(super) struct Delegate {
    pub(super) open_offer: Option<PathBuf>,
    pub(super) stores: Stores,
    run: String,
    extras: HashMap<String, Extra>,
    opening_peer: bool,
    seen: RefCell<Seen>,
    pub(super) task_revision: std::cell::Cell<u64>,
    /// A yes that was given by a person just now and could become a rule, by the Thread of the assistant.
    keeps: Vec<(PaneId, GrantId, RuleOffer)>,
    recaps: Vec<recap::Pending>,
    tracking: recap::Tracking,
    requests: HashMap<OperationId, RequestGroup>,
    tools: HashMap<String, ToolWatch>,
    /// The tasks that a start is being made for, so that a card that was pressed does not stand again while it is made.
    beginning: Vec<String>,
    starting: Vec<Starting>,
    begun: Vec<Begun>,
    live: Vec<Live>,
    watching: bool,
    /// The results that were shown in a Thread, by the key of the notice and what it was told that it was shown as: a notice that comes again is the same row.
    shown: HashMap<String, String>,
    #[cfg(test)]
    notice_rounds: HashMap<String, Vec<String>>,
    /// The conversation that each Thread was looked at for, for results that it is owed and for children that it handed work to: a look is made when a Thread says its conversation. A Thread that is made
    /// anew for a conversation that was open before (a tab that was closed and is opened again) has its look of its own, for the Thread that held it before is gone and took with it what was tied to it.
    told: HashMap<gpui_kit::EntityId, Conversation>,
    /// What was made of the tasks whose results were told in a Thread: the line under a result (`evidence.rs`).
    evidence: evidence::Looked,
    /// The stops that were made, by the key of each: a stop that comes again is that one, and cancels nothing a second time.
    stopped: HashMap<String, StopJob>,
    /// Whether the tasks were looked at once since this window began, as they are when Cursio starts again.
    restored: bool,
    /// How many times each Thread (by its Terminal) had been told from its beginning when it was last said to be there (`ChatLog::replays`): a higher count now is a replay.
    replayed: HashMap<gpui_kit::EntityId, u32>,
    /// The Threads whose rows were told again and whose results are to be put back once those stand still.
    settling: Vec<Settling>,
    /// What was put back in the Thread of each pane after its session was told again, as the words of the rows, under the count of tellings (`ChatLog::replays`) that had taken them out: a
    /// conversation that was begun after that, and the next telling, do not count them as news (`delegate_put_back`).
    put_back: HashMap<PaneId, (u32, Vec<(String, crate::wire::AgentState, String)>)>,
    bridge: Option<Arc<Bridge>>,
    /// What a test puts in the place of the window's own doors.
    #[cfg(test)]
    pub(super) doors: Option<Arc<dyn Doors>>,
    /// How a test says that the agent that does the work stands (nothing is looked at on the computer).
    #[cfg(test)]
    pub(super) health: Option<Health>,
}

impl Delegate {
    pub(super) fn new(people: People) -> Delegate {
        Delegate {
            open_offer: None,
            stores: Stores::here(people),
            run: crate::assistant_tasks::id::run_token(),
            extras: HashMap::new(),
            opening_peer: false,
            seen: RefCell::default(),
            task_revision: std::cell::Cell::new(0),
            keeps: Vec::new(),
            recaps: Vec::new(),
            tracking: recap::Tracking::default(),
            requests: HashMap::new(),
            tools: HashMap::new(),
            beginning: Vec::new(),
            starting: Vec::new(),
            begun: Vec::new(),
            live: Vec::new(),
            watching: false,
            shown: HashMap::new(),
            #[cfg(test)]
            notice_rounds: HashMap::new(),
            told: HashMap::new(),
            evidence: evidence::Looked::default(),
            stopped: HashMap::new(),
            restored: false,
            replayed: HashMap::new(),
            settling: Vec::new(),
            put_back: HashMap::new(),
            bridge: None,
            #[cfg(test)]
            doors: None,
            #[cfg(test)]
            health: None,
        }
    }

    /// The next look reads the records again: this window changed them.
    pub(super) fn forget(&self) {
        *self.seen.borrow_mut() = Seen::default();
        self.task_revision.set(self.task_revision.get().wrapping_add(1));
    }
}

/// What a question of a task is known by while it waits: the task and the number of the question among its own (`Asked::seq`), so that an agent that uses an id again makes another question.
fn ask_key(task: &str, seq: u32) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (task, seq).hash(&mut hasher);
    hasher.finish()
}

// Reject stale helper links before counting the newest results for replay.
// Check again at the door against the current records, even for cached receipts.
fn stopped_job(task: &crate::assistant_tasks::record::Operation) -> Option<TellJob> {
    if !task.host.is_empty() || !task.account.is_empty() {
        return None;
    }
    let (key, link, text) = if let Some((key, link)) = crate::assistant_tasks::recover::missing_row(task) {
        (key, link, tr!("The Thread ended before it finished a turn").to_string())
    } else {
        let (key, link) = crate::assistant_tasks::report::stopped_row(task)?;
        (key, link, tr!("Stopped").to_string())
    };
    Some(TellJob {
        to: task.caller.clone(),
        task: task.id.clone(),
        title: task.title.clone(),
        key,
        kind: ReportKind::Blocker,
        text,
        cut: false,
        link,
    })
}

pub(super) fn current_report(task: &crate::assistant_tasks::record::Operation, link: &Link) -> bool {
    task.host.is_empty() && task.account.is_empty()
        && crate::assistant_tasks::deliver::worker_report(task).is_some_and(|report| &report.link == link)
}

/// What the row of a result says of itself, as the Thread shows it (`Workspace::delegate_tell_here`): its state, and its words with what must not be shown taken out of them. Words that were cut to a bound
/// before they came here end in the mark that there is more of them in the Thread.
fn row_words(kind: ReportKind, text: &str, cut: bool) -> (crate::wire::AgentState, String) {
    let state = match kind {
        ReportKind::Result => crate::wire::AgentState::Done,
        ReportKind::Blocker => crate::wire::AgentState::Waiting,
    };
    let said = crate::report::redact(text);
    (state, if cut { format!("{said}\u{2026}") } else { said })
}

/// The UI writes the row before the dispatcher commits its acknowledgement.
/// A replay in that interval can restore only a row this window actually showed.
fn has_receipt(delivery: &Delivery, run: &str, shown: &HashMap<String, String>, key: &str) -> bool {
    match delivery {
        Delivery::Delivered { .. } => true,
        Delivery::Sending { run: writer, .. } => writer == run && shown.contains_key(key),
        Delivery::Owed | Delivery::Unproven { .. } | Delivery::Dropped { .. } => false,
    }
}

/// A helper can say the very same words as a task. Only the original delivery key identifies a task's result.
fn standing_reports(log: &chat::ChatLog) -> std::collections::HashSet<String> {
    log.items.iter().filter_map(|item| match item {
        chat::Item::Report { task_key, .. } => task_key.clone(),
        _ => None,
    }).collect()
}

/// The packet already bounds each passage in bytes. A second limit here
/// would let the worker receive words hidden even in the expanded preview.
fn lines_of(text: &str) -> Vec<String> {
    text.split('\n').map(str::to_owned).collect()
}

/// The words that a refusal says, in a sentence of the window.
fn refused_words(refused: &Refused) -> String {
    refused.to_string()
}

impl Workspace {
    /// The doors that a worker goes through to begin a Thread and to tell a result: the window's own, or what a test put in their place.
    fn delegate_doors(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Arc<dyn Doors> {
        #[cfg(test)]
        if let Some(doors) = &self.delegate.doors {
            return doors.clone();
        }
        if self.delegate.bridge.is_none() {
            let (jobs, mut queue) = unbounded::<Job>();
            self.delegate.bridge = Some(Arc::new(Bridge { jobs: Mutex::new(jobs) }));
            cx.spawn_in(window, async move |this, cx| {
                while let Some(job) = queue.next().await {
                    if this.update_in(cx, |this, window, cx| this.delegate_serve(job, window, cx)).is_err() {
                        break;
                    }
                }
            })
            .detach();
        }
        match &self.delegate.bridge {
            Some(bridge) => bridge.clone(),
            None => Arc::new(Idle),
        }
    }

    /// The agent that does the work of the assistant `owner`, as it stands now, with the account and the settings: what a preview and a start are made in.
    fn delegate_where(&self, owner: &AssistantId) -> Where {
        let snapshot = self.delegate.stores.people.read();
        self.executor_place(snapshot.get(owner).map(|one| one.seat_for(Part::Works).agent.as_str()))
    }

    fn executor_place(&self, key: Option<&str>) -> Where {
        #[cfg(test)]
        if let Some(health) = &self.delegate.health {
            return Where { health: Some((health.clone(), false)), account: String::new(), config: self.config.clone() };
        }
        let health = key.and_then(|key| self.assistant_health_of(key));
        Where { health, account: String::new(), config: self.config.clone() }
    }

    pub(crate) fn hand_scope(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<crate::assistant_hand::Scope> {
        if self.is_a_task_thread(pane) { return None }
        let people = self.delegate.stores.people.read();
        let tie = self.tie_of_pane(pane, &people, cx)?;
        if tie.binding.is_some() {
            let (_, caller) = self.delegate_caller(pane, cx).ok()?;
            if self.delegate.stores.tasks.read().child_of_thread(&caller.host, &caller.agent, &caller.thread).is_some() {
                return None;
            }
        }
        let policy = super::assistant_toolbox::access::blocked(tie.assistant.as_str()).ok()?;
        let offered = crate::mcp::assistant::offered_by(|name| {
            let key = format!("{} · {name}", crate::mcp_setup::NAME);
            !super::assistant_toolbox::access::denied(&policy, &key)
        });
        Some(crate::assistant_hand::Scope { assistant: tie.assistant, project: tie.project, binding: tie.binding, offered })
    }

    /// The assistant whose Thread this pane is, and the conversation that results are owed to. None where the pane is none of an assistant's, or its agent has not said its conversation yet.
    fn delegate_caller(&self, pane: PaneId, cx: &gpui_kit::App) -> Result<(AssistantId, Caller), String> {
        let terminal = self.panes.get(&pane).map(|pane| pane.terminal.clone()).ok_or_else(|| tr!("That Thread is not here any more").to_string())?;
        let session = terminal.read(cx).session().map(str::to_string).ok_or_else(|| tr!("This Thread has not begun yet, so nothing can be handed over from it").to_string())?;
        let snapshot = self.delegate.stores.people.read();
        // An agent may repeat another assistant's session before its own tie is made. A session alone is not a caller.
        let tie = self.tie_of_pane(pane, &snapshot, cx).filter(|of| of.binding.is_some());
        let of = tie.ok_or_else(|| tr!("This Thread is not an assistant's, so it hands nothing over").to_string())?;
        Ok((of.assistant, Caller { host: of.host, agent: of.agent, thread: session, binding: of.binding }))
    }

    /// The conversation id belongs to its agent. An agent in another pane may use exactly the same id.
    pub(super) fn delegate_pane_of(&self, thread: &str, agent: &str, cx: &gpui_kit::App) -> Option<PaneId> {
        self.panes.iter().filter_map(|(id, pane)| {
            let terminal = pane.terminal.read(cx);
            if terminal.session() != Some(thread) || self.assistant_waits_for_tie(*id) {
                return None;
            }
            Self::assistant_agent_matches(terminal, agent).then_some(*id)
        }).min()
    }

    /// Only the original binding may receive a task's questions, preview and result. When two assistants claim
    /// the conversation, neither can act for it until the ambiguity is resolved.
    pub(super) fn notice_tasks(&self) -> crate::assistant_tasks::book::Book {
        self.delegate.stores.tasks.read()
    }

    pub(super) fn delegate_parent_of(&self, caller: &Caller, cx: &gpui_kit::App) -> Option<PaneId> {
        self.delegate_parent_from(caller, &self.delegate.stores.people.read(), cx)
    }

    pub(super) fn delegate_follow_here(&self, pane: PaneId, source: &crate::assistant_tasks::follow::FollowSource, cx: &gpui_kit::App) -> bool {
        let people = self.delegate.stores.people.read();
        let Some(tie) = self.tie_of_pane(pane, &people, cx) else { return false };
        if tie.assistant.as_str() != source.owner || !tie.host.is_empty() || !tie.account.is_empty()
            || tie.project.as_str() != source.project || tie.binding.as_ref().map(|one| one.as_str()) != Some(source.binding.as_str())
            || self.delegate_pane_of(&source.thread, &tie.agent, cx) != Some(pane)
        {
            return false;
        }
        let Some(key) = &source.report else {
            // A regular message has no receipt to validate the parent for it.
            let caller = Caller { host: tie.host, agent: tie.agent, thread: source.thread.clone(), binding: tie.binding };
            return self.caller_pane(&people, &tie.assistant, &tie.project, &caller, cx) == Some(pane);
        };
        let book = self.delegate.stores.tasks.read();
        let Some((raw, _)) = key.rsplit_once("-r") else { return false };
        let Some(id) = OperationId::parse(raw) else { return false };
        let Some(task) = book.get(&id) else { return false };
        let Some(report) = task.follow_result(&source.thread, key) else { return false };
        let (_, words) = row_words(report.kind, &report.text, report.cut);
        task.owner == tie.assistant && task.project == tie.project && task.caller.binding == tie.binding
            && self.task_recipient(&people, task, cx) == Some(pane)
            && current_report(task, &report.link)
            && crate::sha256::hex(words.as_bytes()) == source.revision
    }

    fn delegate_parent_from(&self, caller: &Caller, people: &crate::assistants::snapshot::Snapshot, cx: &gpui_kit::App) -> Option<PaneId> {
        if !caller.host.is_empty() || caller.thread.is_empty() {
            return None;
        }
        let pane = self.delegate_pane_of(&caller.thread, &caller.agent, cx)?;
        let tie = self.tie_of_pane(pane, people, cx)?;
        let binding = tie.binding?;
        (tie.host == caller.host && tie.agent == caller.agent && caller.binding.as_ref() == Some(&binding)).then_some(pane)
    }

    /// Whether the pane `pane` holds the Thread of a task that an assistant's Thread handed out, ended or not: work that no person sat down to begin.
    pub(super) fn is_a_task_thread(&self, pane: PaneId) -> bool {
        self.delegate.live.iter().any(|one| one.pane == pane)
            || self.panes.get(&pane).and_then(|here| self.delegate.told.get(&here.terminal.entity_id())).is_some_and(|known| known.child)
    }

    /// What the Thread in `pane` is told of the work that its assistant would hand over, as a copy: made again from the records once a second and at once after a change.
    pub(super) fn delegation_of(&self, pane: PaneId, cx: &gpui_kit::App) -> Rc<Delegation> {
        if self.assistant_waits_for_tie(pane) { return Rc::default() }
        let fresh = {
            let seen = self.delegate.seen.borrow();
            seen.at.is_some_and(|at| at.elapsed() < Duration::from_secs(1))
        };
        if !fresh {
            let look = self.delegate_look(cx);
            *self.delegate.seen.borrow_mut() = look;
        }
        self.delegate.seen.borrow().by_pane.get(&pane).cloned().unwrap_or_default()
    }

    fn worker_health(&self, task: &Operation, pane: Option<PaneId>, cx: &gpui_kit::App) -> WorkerHealth {
        use crate::assistant_tasks::phase::{Reason, Outcome};
        match (task.phase, task.outcome, task.reason) {
            (_, Some(Outcome::Done), _) => return WorkerHealth::Completed,
            (_, Some(Outcome::Stopped | Outcome::Withdrawn | Outcome::Dropped), _) | (_, _, Some(Reason::Stopped)) =>
                return WorkerHealth::Stopped,
            (_, _, Some(Reason::Gone)) => return WorkerHealth::Disconnected,
            (Phase::Ended, _, _) => return WorkerHealth::Failed,
            (Phase::Proposed | Phase::Waiting, _, _) => return WorkerHealth::NotStarted,
            _ => {}
        }
        let log = pane.and_then(|id| self.panes.get(&id)?.terminal.read(cx).chat());
        let waiting = task.phase == Phase::NeedsAnswer || task.asks.iter().any(|ask| ask.is_live())
            || log.is_some_and(|log| log.asked().is_some());
        // A missing view alone is not evidence that the transport failed.
        let connected = !log.is_some_and(|log| log.over || log.asleep || log.agentless);
        let stalled = log.and_then(|log| {
            let watch = self.delegate.tools.get(&task.id.report_key(task.round))?;
            if log.news != watch.news { return None }
            let name = log.items.iter().rev().take_while(|row| !matches!(row, chat::Item::Footer { .. })).find_map(|row| match row {
                chat::Item::Tool(tool) if tool.id == watch.call && tool.state == chat::ToolState::Running => Some(&tool.title),
                _ => None,
            })?;
            let label = crate::report::redact(name);
            let label = crate::graphemes::head(&label, 60).to_owned();
            Some((label, watch.quiet.elapsed().as_secs()))
        });
        WorkerHealth::live(task.child.is_some(), connected, waiting, stalled.as_ref().map(|(name, secs)| (name.as_str(), *secs)))
    }

    fn settle_single_request(&mut self, task: &Operation, window: &mut Window, cx: &mut Context<Self>) {
        // The existing wake still owns single tasks and schedules. A local
        // group already has a receipt and needs no additional agent message.
        if self.delegate.requests.contains_key(&task.id) {
            let people = self.delegate.stores.people.inspect();
            if let Some(parent) = self.task_recipient(&people, task, cx)
                && self.request_recap(task, parent, &self.notice_tasks(), &people, cx).is_some() { return }
        }
        self.settle_recap(task, window, cx);
    }

    fn publish_recap(&self, parent: PaneId, recap: &DelegationRecap, delivering: Option<&str>, cx: &mut Context<Self>) {
        let settled = recap.workers.iter().all(|worker| matches!(worker.health,
            WorkerHealth::Completed | WorkerHealth::Stopped | WorkerHealth::Failed | WorkerHealth::Disconnected)
            && (Some(worker.key.as_str()) == delivering || self.delegate.shown.contains_key(&worker.key)
                || matches!(worker.health, WorkerHealth::Stopped)));
        if !settled { return }
        let Some(terminal) = self.panes.get(&parent).map(|p| p.terminal.clone()) else { return };
        let (key, text, state) = recap_row(recap);
        if terminal.read(cx).chat().is_none_or(|log| standing_reports(log).contains(&key)) { return }
        let target = recap.workers.iter().find_map(|worker| worker.thread).unwrap_or_default();
        terminal.update(cx, |terminal, cx| terminal.chat_put(chat::Item::Report {
            pane: target, name: tr!("Tasks").into(), state, said: text, task_key: Some(key),
        }, cx));
    }

    fn request_recap(&self, task: &Operation, parent: PaneId, tasks: &crate::assistant_tasks::book::Book,
        people: &crate::assistants::snapshot::Snapshot, cx: &gpui_kit::App) -> Option<DelegationRecap>
    {
        use crate::assistant_tasks::evidence::saved::Proof;
        let turn = &self.delegate.requests.get(&task.id)?.turn;
        let siblings = tasks.all().iter().filter(|other| other.replaced_by.is_none() && other.caller == task.caller
            && other.owner == task.owner && other.project == task.project && other.round == 0
            && self.delegate.requests.get(&other.id).is_some_and(|group| &group.turn == turn)).collect::<Vec<_>>();
        if siblings.len() < 2 || task.round != 0 { return None }
        let mut rows = Vec::new();
        for other in siblings {
            if self.task_recipient(people, other, cx) != Some(parent) { return None }
            let thread = self.assistant_task_destination(other, false, cx);
            let health = self.worker_health(other, thread, cx);
            let key = stopped_job(other).map_or_else(|| other.id.report_key(other.round), |notice| notice.key);
            let reported = other.id == task.id || has_receipt(&other.delivery, &self.delegate.run, &self.delegate.shown, &key);
            let proof = reported.then(|| Proof::read(other)).flatten().filter(|proof| !proof.partial
                && proof.has_snapshot() && proof.files == proof.paths.len());
            let diff = thread.filter(|_| proof.as_ref().is_some_and(|p| p.files > 0)).map(|pane| (parent, pane));
            let summary = crate::report::redact(&other.title);
            let mut summary = crate::graphemes::head(&summary, 72).to_owned();
            if reported && let Some(report) = other.report.as_ref().filter(|report| current_report(other, &report.link)) {
                let text = crate::report::redact(&report.text);
                let first = text.lines().find(|line| !line.trim().is_empty()).unwrap_or_default();
                if !first.is_empty() { summary.push_str(" · "); summary.push_str(crate::graphemes::head(first, 96)); }
            }
            rows.push((turn.clone(), Worker { key, health, summary, thread, diff, verified_paths: proof.map(|p| p.paths) }));
        }
        Some(DelegationRecap::gather(turn, rows))
    }

    /// The offers and the yes that may become a rule, for every Thread that has any.
    fn delegate_look(&self, cx: &gpui_kit::App) -> Seen {
        let people = std::cell::LazyCell::new(|| self.delegate.stores.people.read());
        let grants = self.delegate.stores.grants.read();
        let tasks = self.delegate.stores.tasks.read();
        let mut made: HashMap<PaneId, Delegation> = HashMap::new();
        for task in tasks.all().iter().rev().filter(|task| task.replaced_by.is_none()
            && self.delegate.requests.get(&task.id).is_some_and(|group| group.sender.is_some())).take(64)
        {
            let group = &self.delegate.requests[&task.id];
            let Some((source, sender)) = &group.sender else { continue };
            let Some(parent) = self.caller_pane(&people, source, &task.project, sender, cx) else { continue };
            let Some(peer) = people.get(&task.owner).filter(|one| one.is_active()) else { continue };
            if !task.host.is_empty() || !task.account.is_empty()
                || !people.sole_holder_of(&task.caller.thread).is_some_and(|(owner, binding)|
                    crate::assistant_tasks::recover::supervised_by(task, &owner.id, binding)
                    && people.binding_for_use(&owner.id, &binding.id, &binding.who, &task.project).is_ok())
                || !peer.check_use("", std::path::Path::new(&task.folder)).is_ok_and(|at| at.project == task.project) { continue }
            let roster = made.entry(parent).or_default();
            let worker = self.live_peer(&tasks, task, cx);
            let health = self.worker_health(task, worker, cx);
            let state = recap::peer_delivery(task.phase, task.outcome, &task.delivery, &peer.name)
                .unwrap_or_else(|| health_words(&health));
            let shown = if group.scope.is_empty() { state } else { format!("{state} · {}", group.scope) };
            roster.add_peer(task, &peer.name, &shown);
            if health != WorkerHealth::Working {
                roster.set_peer_step(task.id.as_str(), &health_words(&health));
            }
        }
        // A grouped delivery keeps its individually addressable worker rows.
        // Never project a peer's private result into the sender's conversation.
        let mut groups = HashMap::new();
        for (id, group) in &self.delegate.requests {
            if let Some(task) = tasks.get(id).filter(|t| t.replaced_by.is_none() && t.round == 0) {
                groups.entry((&group.turn, &task.owner, &task.project, &task.caller.thread))
                    .or_insert_with(Vec::new).push(task);
            }
        }
        for group in groups.into_values() {
            for task in &group {
                // A single healthy worker already has a row in the family bar.
                if group.len() == 1 && task.phase == Phase::Ended { continue }
                let worker = self.live_peer(&tasks, task, cx);
                let health = self.worker_health(task, worker, cx);
                if group.len() == 1 && matches!(health, WorkerHealth::Working | WorkerHealth::Stopped) { continue }
                let Some(parent) = self.question_parent(task, &people, cx) else { continue };
                let roster = made.entry(parent).or_default();
                if roster.has_peer(task.id.as_str()) { continue }
                let words = health_words(&health);
                roster.add_peer(task, &task.title, &words);
                roster.set_peer_step(task.id.as_str(), &words);
            }
        }
        for grant in grants.grants() {
            if self.delegate.keeps.iter().any(|(_, id, _)| id == &grant.id) { continue }
            if !matches!(grant.state, GrantState::Offered | GrantState::Given) || self.delegate.beginning.contains(&grant.operation.to_string()) {
                continue;
            }
            let Some(task) = tasks.get(&grant.operation) else { continue };
            if !matches!(task.phase, Phase::Proposed | Phase::Waiting) || task.is_active() {
                continue;
            }
            let Some(pane) = self.delegate_parent_from(&task.caller, &people, cx) else { continue };
            let Some(mut offer) = self.delegate_offer_of(grant, task.note.clone()) else { continue };
            if let Some(image) = grant.shown.as_ref().and_then(Preview::image) {
                let piece = carry::image_piece(&offer.op, &image.path, Some(image));
                offer.title = format!("{} · {} · {}", offer.title, tr!("Image"), piece.label);
                offer.pieces.push(piece);
            } else if task.host.is_empty() && task.origin == Origin::OnDemand
                && let Some(log) = self.panes.get(&pane).and_then(|p| p.terminal.read(cx).chat())
            {
                for path in carry::candidates(&log.items) {
                    offer.pieces.push(carry::image_piece(&offer.op, path, None));
                }
            }
            made.entry(pane).or_default().offers.push(offer);
        }
        for (pane, id, _) in &self.delegate.keeps {
            if let Some(grant) = grants.grant(id)
                && let Some(task) = tasks.get(&grant.operation)
                && self.delegate_parent_from(&task.caller, &people, cx) == Some(*pane)
                && let Some(keep) = self.delegate_keep_of(&grants, id)
            {
                made.entry(*pane).or_default().keep = Some(keep);
            }
        }
        // The rules that stand are the assistant's, whichever of its Threads is open.
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs());
        if grants.rules().iter().any(Rule::is_active) {
            for pane in self.panes.keys() {
                let Some(owner) = self.tie_of_pane(*pane, &people, cx).filter(|of| of.binding.is_some()).map(|of| of.assistant) else { continue };
                let mine: Vec<DelegateRule> = grants.rules().iter().filter(|rule| rule.is_active() && rule.owner == owner).filter_map(|rule| self.delegate_rule_of(&grants, rule, now)).collect();
                if !mine.is_empty() {
                    made.entry(*pane).or_default().rules = mine;
                }
            }
        }
        // The question that the Thread of a task waits for a person to answer is news of the Thread that handed the work out, the exact conversation and no other with the same name: a spoken conversation
        // with it says it once (`Workspace::voice_helper_news`). It is said and never answered or allowed by the voice: the answer is given in the Thread of the task.
        for task in tasks.all().iter().filter(|task| task.phase == Phase::NeedsAnswer) {
            let Some(pane) = self.question_parent(task, &people, cx) else { continue };
            for ask in task.asks.iter().filter(|ask| matches!(ask.state, crate::assistant_tasks::record::AskState::Open)) {
                // The words of the question are the Thread's own, and a voice says nothing that a row of the Thread would not show with its secrets taken out (`delegate_tell_here`).
                let said = crate::report::redact(&ask.text);
                let Some(words) = crate::voice::turns::announcement(&task.title, crate::wire::AgentState::Waiting, &said) else { continue };
                made.entry(pane).or_default().asked.push((ask_key(&task.id.to_string(), ask.seq), words));
            }
        }
        let mut families = HashMap::new();
        for task in tasks.all().iter().filter(|task| task.host.is_empty()) {
            let Some(child) = &task.child else { continue };
            if let Some(helper) = self.delegate_pane_of(&child.native, &task.executor.agent, cx)
                && let Some(parent) = self.question_parent(task, &people, cx)
            {
                families.insert(helper, parent);
            }
        }
        Seen { at: Some(Instant::now()), by_pane: made.into_iter().map(|(pane, one)| (pane, Rc::new(one))).collect(), families }
    }

    /// One offer as the Thread draws it, from the yes that waits and what the window knows of it.
    fn delegate_offer_of(&self, grant: &Grant, note: Option<String>) -> Option<DelegateOffer> {
        let preview = grant.shown.as_ref()?;
        let op = grant.operation.to_string();
        let extra = self.delegate.extras.get(&op);
        let pieces = match extra {
            Some(extra) => {
                // What the preview left out is told in the rows of what was not sent, and is no part that goes along; what the person left out stays, as left out.
                let omitted: Vec<&str> = preview.omitted().iter().map(|one| one.what.as_str()).collect();
                let mut asked = 0;
                extra
                    .items
                    .iter()
                    .filter(|item| {
                        if item.out && personality::profile_passage(item) {
                            return false; // Use only the freshly checked suggestion below.
                        }
                        if item.out {
                            return true;
                        }
                        let label = match item.kind {
                            DelegateKind::Passage => {
                                asked += 1;
                                Omitted::passage(asked, &item.label)
                            }
                            DelegateKind::File => Omitted::file(&item.label),
                        };
                        !omitted.contains(&label.as_str())
                    })
                    .map(delegate_piece)
                    .collect()
            }
            None => preview
                .passages()
                .iter()
                .enumerate()
                .map(|(at, one)| DelegatePiece { id: format!("p{at}"), kind: DelegateKind::Passage, label: one.source.clone(), lines: lines_of(&one.text), out: false })
                .chain(preview.files().iter().enumerate().map(|(at, one)| DelegatePiece { id: format!("f{at}"), kind: DelegateKind::File, label: one.path.clone(), lines: Vec::new(), out: false }))
                .collect(),
        };
        let personality = self.personality_piece(grant).as_ref().map(delegate_piece);
        let folder = self.folder_leaf_named(preview.folder()).unwrap_or_else(|| preview.folder().to_string());
        // The adapter picks the name of the edit preset at start. Until then only the rights and the separate Worktree are known.
        let agent = &preview.executor().agent;
        let mode = Cards::mode_for(agent, preview.access()).ok().filter(|mode| {
            preview.access() != Access::Edit || crate::vendors::by_key(agent).is_none_or(|card| card.spec().acp_quirks.task_edit_alias(mode.id).is_none())
        }).map(|mode| mode.name.to_string());
        let notice = extra.and_then(|extra| extra.notice.clone()).or(note.map(|note| tr_f!("The last try came to nothing: {why}", why = note)));
        let (notes, topics, problem) = self.delegate_notes_of(grant, preview);
        let notice = notice.or(problem);
        Some(DelegateOffer {
            key: extra.map_or_else(|| op.clone(), |extra| extra.key.clone()),
            op,
            digest: preview.digest().to_string(),
            title: preview.title().to_string(),
            recipient: preview.recipient_name().to_string(),
            agent: preview.agent_name().to_string(),
            model: preview.executor().model.clone(),
            computer: (!preview.host().is_empty()).then(|| preview.host().to_string()),
            project: folder,
            edits: preview.access() == Access::Edit,
            mode,
            statement: preview.statement().lines().map(str::to_owned).collect(),
            pieces,
            personality,
            notes,
            topics,
            left_out: preview.omitted().iter().map(|one| (one.what.clone(), one.why.words())).collect(),
            notice,
            spoken: extra.is_some_and(|extra| extra.spoken),
        })
    }

    /// The card that asks whether a yes may become a rule.
    fn delegate_keep_of(&self, grants: &crate::assistant_grants::book::Book, id: &GrantId) -> Option<DelegateKeep> {
        let grant = grants.grant(id)?;
        let name = self.delegate.stores.people.read().get(&grant.owner).map(|one| one.name.clone())?;
        let agent = crate::vendors::by_key(&grant.executor.agent).map_or_else(|| grant.executor.agent.clone(), |card| card.spec().display_name.to_string());
        let project = self.delegate_project_name(&grant.owner, &grant.project, grant.shown.as_ref().map(|preview| preview.folder()));
        Some(DelegateKeep { grant: id.to_string(), recipient: name, agent, project, edits: grant.access == Access::Edit, uses: KEEP_USES, days: KEEP_DAYS })
    }

    /// The name of the folder of a Project that the assistant `owner` was allowed in. The preview of a yes is let go of once the Thread is there, so a yes that was given and the rule made of it
    /// are named by the folder that the assistant was allowed in; the folder of a preview that is still held is the second choice.
    fn delegate_project_name(&self, owner: &AssistantId, project: &ProjectId, shown: Option<&str>) -> String {
        let named = |folder: &str| self.folder_leaf_named(folder);
        let people = self.delegate.stores.people.read();
        people
            .get(owner)
            .and_then(|one| one.allowed.iter().find(|allowed| allowed.project == *project))
            .and_then(|allowed| named(&allowed.root))
            .or_else(|| shown.and_then(named))
            .unwrap_or_default()
    }

    /// One standing rule as the card of the agents lists it: who may hand what to whom, and how much of it is left.
    fn delegate_rule_of(&self, grants: &crate::assistant_grants::book::Book, rule: &Rule, now: u64) -> Option<DelegateRule> {
        let name = self.delegate.stores.people.read().get(&rule.owner).map(|one| one.name.clone())?;
        let agent = crate::vendors::by_key(&rule.executor.agent).map_or_else(|| rule.executor.agent.clone(), |card| card.spec().display_name.to_string());
        let from = grants.grant(&rule.from);
        let project = self.delegate_project_name(&rule.owner, &rule.project, from.and_then(|grant| grant.shown.as_ref()).map(|preview| preview.folder()));
        let edits = from.is_some_and(|grant| grant.access == Access::Edit);
        let what = if edits { tr!("May change files in a Worktree of its own") } else { tr!("Reads only") };
        let counts = tr_f!("{left} of {of} left \u{b7} {span}", left = rule.uses.saturating_sub(rule.used), of = rule.uses, span = crate::elapsed::span(rule.until.saturating_sub(now)));
        Some(DelegateRule { id: rule.id.to_string(), name: format!("{name} \u{b7} {agent} \u{b7} {project}"), left: format!("{what} \u{b7} {counts}") })
    }

    /// `Take back` on a rule of the card of the agents: what it gave is taken back, and work that runs is left alone.
    fn delegate_revoke(&mut self, rule: &str, cx: &mut Context<Self>) {
        let Some(id) = RuleId::parse(rule) else { return };
        let said = with_handoffs(&self.delegate.stores, &self.delegate.run, &Idle, |handoffs| handoffs.revoke_rule(&id));
        self.delegate.forget();
        match said {
            Ok(()) => self.say_plain_here(tr!("Taken back: nothing is handed over without asking now").to_string(), cx),
            Err(refused) => self.say_here(refused_words(&refused), true, cx),
        }
        cx.notify();
    }

    /// An assistant was put away, or a Project was taken back from it: what waited for its yes is withdrawn there and then, so that no card stands for a handoff that no press may make now and the
    /// tool that asked reads `withdrawn`. Nothing is started, and work that runs is left alone. The lines that stand under results of tasks that were done are held to the allowances as they say it now
    /// as well, whether or not a card was withdrawn: what was drawn of a folder that the assistant may not be used in any more is taken back there and then.
    pub(super) fn delegate_withdraw_lost(&mut self, cx: &mut Context<Self>) {
        self.delegate_hold_lines(cx);
        let taken = with_handoffs(&self.delegate.stores, &self.delegate.run, &Idle, |handoffs| handoffs.withdraw_lost());
        if taken.is_empty() {
            return;
        }
        for operation in &taken {
            self.delegate.extras.remove(&operation.to_string());
        }
        self.delegate.forget();
        cx.notify();
    }

    /// What an assistant's tool asked over the door (`cursio assistant hand`): the request is read from its file, once, and made a proposal. The answer is the task that the card stands for.
    pub(crate) fn hand_asked(&mut self, pane: PaneId, key: &str, spoken: bool, window: &mut Window, cx: &mut Context<Self>) -> Said {
        let (owner, caller) = match self.delegate_caller(pane, cx) {
            Ok(caller) => caller,
            Err(why) => return Said::Refused(why),
        };
        let request = match crate::assistant_hand::take_for(key, owner.as_str(), pane, &caller) {
            Ok(request) => request,
            Err(why) => return Said::Refused(why),
        };
        let access = match request.access.as_str() {
            "read" => Access::Read,
            "edit" => Access::Edit,
            _ => return Said::Refused(tr!("A task may read or edit, and nothing else").to_string()),
        };
        let proposal = Proposal {
            title: request.title,
            statement: request.statement,
            passages: request.passages.into_iter().map(|one| (one.source, one.text)).collect(),
            files: request.files,
            access,
            folder: request.folder.map(PathBuf::from),
            press: request.press,
            // A call that is on says it is spoken; one that ended before this tool came leaves the turn that was asked for in speech as it was, and the Thread says so.
            spoken: spoken || self.asked_by_voice(pane, cx),
        };
        let answer = match self.delegate_propose(pane, proposal, window, cx) {
            Ok(Proposed::Asked { op }) => Said::Offered(op),
            Ok(Proposed::Begun { op }) => Said::Begun(op),
            Err(why) => Said::Refused(why),
        };
        if let Said::Offered(id) | Said::Begun(id) = &answer {
            crate::assistant_hand::acknowledge(key, id);
        }
        answer
    }

    /// An assistant asks to hand work over: the preview is made, the task is written down with exactly what the preview says, and the card stands over the field of the assistant's Thread. Nothing is
    /// started. Where a rule that a person made covers a request that was not spoken, the work begins and the person sees its Thread.
    pub(super) fn delegate_propose(&mut self, pane: PaneId, proposal: Proposal, window: &mut Window, cx: &mut Context<Self>) -> Result<Proposed, String> {
        self.propose_for_turn(pane, pane, proposal, window, cx)
    }

    fn propose_for_turn(&mut self, source: PaneId, pane: PaneId, proposal: Proposal, window: &mut Window, cx: &mut Context<Self>) -> Result<Proposed, String> {
        let (owner, caller) = self.delegate_caller(pane, cx)?;
        crate::assistant_availability::check(owner.as_str())?;
        let folder = match proposal.folder.clone() {
            Some(folder) => folder,
            None => self.panes.get(&pane).and_then(|pane| pane.terminal.read(cx).cwd.clone()).ok_or_else(|| tr!("This Thread has no folder, so there is no Project to hand work over in").to_string())?,
        };
        let base = proposal.press.clone().unwrap_or_else(|| format!("hand-{}", crate::assistant_tasks::id::run_token()));
        let (base, review) = match self.reissue_review(pane, &owner, &caller, &base, cx) {
            Ok(review) => (base, review),
            Err(why) => {
                let book = self.delegate.stores.tasks.read();
                let Some(old) = book.by_press(&base).filter(|old| old.owner == owner && old.caller == caller) else { return Err(why) };
                let Some((gate, next)) = retry_press(&old.id, old.phase, old.outcome, &base) else { return Err(why) };
                // The recovery gate verifies the missing worker, delivery, original binding and access.
                // A repeated request can only reopen its own replacement preview.
                if !matches!(self.reissue_review(pane, &owner, &caller, &gate, cx), Ok(true)) { return Err(why) }
                (next, true)
            }
        };
        // Peers consume the sender's turn even when approval belongs to a
        // different Thread. Replay of a press consumes no additional slot.
        let book = self.delegate.stores.tasks.read();
        let log = self.panes.get(&source).and_then(|held| held.terminal.read(cx).chat());
        let index = log.and_then(|log| log.items.iter().rposition(|row| matches!(row, chat::Item::User { queued: false, .. })));
        let turn = match index {
            Some(at) => format!("{}:{source}:{}:{at}", self.delegate.run, log.map_or(0, |log| log.replays)),
            None => format!("press:{base}"),
        };
        // The fallback press can contain user text. Only keep an opaque turn key.
        let turn = crate::sha256::hex(turn.as_bytes());
        let sender = if source == pane { None } else { Some(self.delegate_caller(source, cx)?) };
        let people = self.delegate.stores.people.inspect();
        let parallel = people.get(&owner).and_then(|one| one.other.get("max_parallel_tasks"))
            .map_or(8, |n| n.as_u64().unwrap_or_default() as usize);
        let budget = Budget::new(parallel).map_err(budget_message)?;
        let depth = book.child_of_thread(&caller.host, &caller.agent, &caller.thread).map_or(1, |op| op.depth.saturating_add(1));
        self.delegate.requests.retain(|id, _| book.get(id).is_some());
        if book.by_press(&base).is_none() {
            let siblings = self.delegate.requests.iter().filter(|(_, group)| group.turn == turn);
            let handed = siblings.clone().count();
            let running = siblings.filter(|(id, _)| book.get(id).is_some_and(Operation::is_active)).count();
            budget.permit(depth, handed, running, true).map_err(budget_message)?;
        }
        let mut items = Vec::new();
        for (at, (source, text)) in proposal.passages.iter().enumerate() {
            items.push(Piece { id: format!("p{at}"), kind: DelegateKind::Passage, label: source.clone(), text: text.clone(), out: false });
        }
        for (at, path) in proposal.files.iter().enumerate() {
            items.push(Piece { id: format!("f{at}"), kind: DelegateKind::File, label: path.clone(), text: String::new(), out: false });
        }
        let extra = Extra {
            key: base.clone(),
            base,
            version: 0,
            owner,
            caller,
            folder,
            host: String::new(),
            access: proposal.access,
            title: proposal.title,
            statement: proposal.statement,
            items,
            image: None,
            choice: carry::Choice::default(),
            spoken: proposal.spoken,
            notice: None,
        };
        let made = self.delegate_offer(&extra).map_err(|refused| refused_words(&refused))?;
        let op = made.operation.clone();
        // An offer can arrive through the CLI between frames, with no change to
        // the transcript. Invalidate the receiving view as well as the window.
        self.delegate.forget();
        if let Some(chat) = self.panes.get(&pane).and_then(|held| held.chat.as_ref()) {
            chat.update(cx, |_, cx| cx.notify());
        }
        if !made.fresh {
            // The same request again (a repeated press or event): the card that stands is its card, with what the person left out of it, and nothing is begun twice.
            cx.notify();
            let waiting = OperationId::try_from(op.clone()).ok().and_then(|id| self.delegate.stores.tasks.read().get(&id).map(|task| matches!(task.phase, Phase::Proposed | Phase::Waiting))).unwrap_or(true);
            return Ok(if waiting { Proposed::Asked { op } } else { Proposed::Begun { op } });
        }
        if let Some(id) = OperationId::parse(&op) {
            let scope = if sender.is_some() {
                crate::graphemes::head(&crate::report::redact(&extra.statement), 240).to_owned()
            } else { String::new() };
            self.remember_request(id, RequestGroup { turn, budget, sender, scope }, cx);
        }
        self.delegate_watch(window, cx);
        self.delegate.extras.insert(op.clone(), extra);
        cx.notify();
        let start = Start::for_permission(!made.by_rule || proposal.spoken || review);
        if start == Start::Ready {
            self.delegate_begin(&op, window, cx);
            return Ok(Proposed::Begun { op });
        }
        Ok(Proposed::Asked { op })
    }

    /// Makes the preview of `extra` as it stands (the parts that are not left out) and writes the task down. Says the task and whether a rule gave the yes.
    fn delegate_offer(&self, extra: &Extra) -> Result<Made, Refused> {
        let passages: Vec<Passage<'_>> = extra.items.iter().filter(|one| !one.out && one.kind == DelegateKind::Passage).map(|one| Passage { source: &one.label, text: &one.text }).collect();
        let files: Vec<&str> = extra.items.iter().filter(|one| !one.out && one.kind == DelegateKind::File).map(|one| one.label.as_str()).collect();
        let content = Content { title: &extra.title, statement: &extra.statement, passages: &passages, files: &files };
        let press = if extra.version == 0 { extra.base.clone() } else { format!("{}~{}", extra.base, extra.version) };
        let origin = Origin::OnDemand;
        let ask = Handoff { owner: &extra.owner, caller: &extra.caller, origin: &origin, press: Some(&press), host: &extra.host, folder: &extra.folder, access: extra.access, content };
        let place = self.delegate_where(&extra.owner);
        // The decisions that go along are asked for once the Project that the assistant is cleared in is known, from what the keeper offers NOW; where none was chosen the keeper is not asked at all.
        let decisions = |project: &ProjectId| self.delegate_carried(&extra.owner, project, &extra.choice);
        let offered = with_handoffs(&self.delegate.stores, &self.delegate.run, &Idle, |handoffs| handoffs.offer_with_image(&ask, &place.here(), &decisions, extra.image.as_ref()))?;
        Ok(Made { operation: offered.operation.to_string(), by_rule: offered.by_rule.is_some(), fresh: offered.fresh })
    }

    /// The decisions that `owner` may offer to hand over with a task in `project`, as the keeper says now (`offered_by`).
    fn delegate_offered(&self, owner: &AssistantId, project: &ProjectId) -> Result<topics::Offer, recall::Unread> {
        offered_by(&*self.assistants.keeper, owner, project)
    }

    /// What goes along with a task of `owner` in `project` as `choice` says, from what the keeper offers now. None where nothing was chosen, without asking the keeper, none where the choice was made in
    /// another Project, and none where the keeper cannot be read: nothing can be said to be the assistant's then, and the card lists what is carried, which is what is sent.
    fn delegate_carried(&self, owner: &AssistantId, project: &ProjectId, choice: &carry::Choice) -> Vec<Carried> {
        if choice.is_none() {
            return Vec::new();
        }
        self.delegate_offered(owner, project).map(|offered| carry::carried(&offered.rows, project, choice)).unwrap_or_default()
    }

    /// The decisions as the card lists them: what the preview carries, which is what would be sent, and what could go along and does not, as the keeper offers it now.
    fn delegate_notes_of(&self, grant: &Grant, preview: &Preview) -> (Vec<DelegateNote>, Vec<topics::Topic>, Option<String>) {
        match self.delegate_offered(&grant.owner, &grant.project) {
            Ok(offer) => (carry::notes_of(preview.decisions(), &offer.rows), offer.topics, None),
            Err(unread) => (carry::notes_of(preview.decisions(), &[]), Vec::new(), Some(unread.why)),
        }
    }

    /// A press on the card of the Thread in `pane`.
    pub(super) fn delegate_event(&mut self, pane: PaneId, act: DelegateAct, window: &mut Window, cx: &mut Context<Self>) {
        // A press can arrive after the conversation or its owner changed in another window.
        let Some(here) = self.delegate_look(cx).by_pane.remove(&pane) else { return };
        let current = match &act {
            DelegateAct::Approve { op, .. } | DelegateAct::Decline { op, .. } => here.offers.iter().any(|offer| &offer.op == op),
            DelegateAct::Topic { op, .. } => here.offers.iter().any(|offer| &offer.op == op),
            DelegateAct::Choose { key, .. } | DelegateAct::Note { key, .. } => here.offers.iter().any(|offer| &offer.key == key),
            DelegateAct::Keep { grant } | DelegateAct::SkipKeep { grant } => here.keep.as_ref().is_some_and(|keep| &keep.grant == grant),
            DelegateAct::OpenPeer { op } => here.has_peer(op),
            DelegateAct::Revoke { rule } => here.rules.iter().any(|one| &one.id == rule),
        };
        if !current {
            return;
        }
        match act {
            DelegateAct::OpenPeer { op } => {
                let book = self.delegate.stores.tasks.read();
                if let Some(task) = OperationId::parse(&op).and_then(|id| book.get(&id))
                    && let Some(binding) = &task.caller.binding
                {
                    if self.assistant_task_destination(task, true, cx) == Some(pane) {
                        if task.phase == Phase::Ended && crate::assistant_tasks::evidence::saved::Proof::read(task).is_some_and(|p| p.files > 0) {
                            self.delegate_saved_result(pane, task.clone(), cx);
                        } else if let Some(child) = self.assistant_task_destination(task, false, cx) {
                            self.task_jump(child, window, cx);
                        }
                    } else if let Some(to) = self.delegate_parent_of(&task.caller, cx) {
                        self.task_jump(to, window, cx);
                    } else {
                        self.open_bound_thread(&task.owner, &task.project, binding.as_str(), window, cx);
                    }
                }
            }
            DelegateAct::Approve { op, digest, .. } => self.delegate_approve(pane, &op, &digest, window, cx),
            DelegateAct::Decline { op, .. } => self.delegate_decline(&op, cx),
            DelegateAct::Choose { key, piece, out } => self.delegate_choose(&key, &piece, out, cx),
            DelegateAct::Keep { grant } => self.delegate_keep(pane, &grant, true, window, cx),
            DelegateAct::SkipKeep { grant } => self.delegate_keep(pane, &grant, false, window, cx),
            DelegateAct::Revoke { rule } => self.delegate_revoke(&rule, cx),
            DelegateAct::Topic { op, snapshot, add } => self.delegate_topic(&op, &snapshot, add, cx),
            DelegateAct::Note { key, id, revision, add } => self.delegate_note(&key, &id, revision, add, cx),
        }
    }

    fn delegate_approve(&mut self, pane: PaneId, op: &str, digest: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(id) = OperationId::try_from(op.to_string()) else { return };
        let Some(owner) = self.delegate.stores.tasks.read().get(&id).map(|task| task.owner.clone()) else { return };
        // What goes along from the assistant's decisions is what the person was shown: where one was changed, taken back or made a rule since, no yes is taken and the card is made again.
        if let Err(kept) = self.delegate_decisions_hold(&id) {
            self.delegate_decisions_changed(&id, kept, cx);
            return;
        }
        let Some(place) = self.ready_for_work(&owner, cx) else { return };
        let said = with_handoffs(&self.delegate.stores, &self.delegate.run, &Idle, |handoffs| handoffs.approve(&id, digest, &place.here()));
        match said {
            Ok(approved) => {
                // The person's own yes may become a rule, asked of apart and never together with the yes. A task that took the assistant's decisions along is asked for each time, so it is not asked of.
                let by_person = self.delegate.stores.grants.read().grant(&approved.id).is_some_and(|grant| grant.by == Some(crate::assistant_grants::record::By::Person) && grant.material <= crate::assistant_grants::scope::Material::Files);
                if by_person && approved.fresh
                    && let Ok(offer) = rule_door(&self.delegate.stores, |door| {
                        super::assistant_rules::prepare(door, &approved.id, keep_bounds(), rule_execution(self, door, &approved.id))
                    })
                {
                    self.delegate.keeps.push((pane, approved.id, offer));
                    self.delegate.forget();
                    cx.notify();
                    return;
                }
                self.delegate_begin(op, window, cx);
            }
            // A press again on work that was begun, is being begun, or may have been: it is the same start, and nothing is made of it.
            Err(Refused::NotWaiting(_) | Refused::Used | Refused::Starting | Refused::Uncertain) => {}
            Err(refused) => self.delegate_stale(&id, &refused, cx),
        }
    }

    /// Whether what a task still waiting for its start carries of the assistant's decisions is what the keeper says now: each at the revision and with the words that were shown, and every rule that
    /// applies among them. Nothing is asked of a task that carries none, or that was begun (what was told to a Thread cannot be taken back, and no check says it can). The answer, where it is not, is the notes
    /// that are still as they were.
    fn delegate_decisions_hold(&self, id: &OperationId) -> Result<(), BTreeSet<String>> {
        decisions_hold(&self.delegate.stores.grants, &*self.assistants.keeper, id, None)
    }

    /// What was carried is not what the keeper says now: nothing is handed over, and the card is made again with what is true now. The notes that changed or were taken back are not chosen any more, so
    /// that a person adds them again having seen their words; a rule that came since is among what goes along this time, since a rule that applies is never left out.
    fn delegate_decisions_changed(&mut self, id: &OperationId, kept: BTreeSet<String>, cx: &mut Context<Self>) {
        let key = id.to_string();
        if let Some(mut extra) = self.delegate.extras.get(&key).cloned().or_else(|| self.delegate_extra_from_records(&key)) {
            extra.choice.notes.retain(|note, _| kept.contains(note));
            self.delegate.extras.insert(key, extra);
        }
        self.delegate_stale(id, &changed_decision(), cx);
    }

    /// The yes was refused: what the person said yes to is not what stands now. Nothing is started; the preview is made again from what is true now, with the reason said on it, and a person looks again.
    fn delegate_stale(&mut self, id: &OperationId, refused: &Refused, cx: &mut Context<Self>) {
        let notice = tr_f!("It changed since you looked, so nothing was handed over: {why}", why = refused_words(refused));
        let key = id.to_string();
        match self.delegate.extras.get(&key).cloned().or_else(|| self.delegate_extra_from_records(&key)) {
            Some(extra) => self.delegate_again(&key, extra, Some(notice), cx),
            None => {
                self.delegate.forget();
                self.say_here(notice, true, cx);
            }
        }
        cx.notify();
    }

    /// The card of a request that was asked before this window began, made again from what the records hold of it, so that what a person leaves out of it is made again from there too.
    fn delegate_extra_from_records(&self, op: &str) -> Option<Extra> {
        let id = OperationId::try_from(op.to_string()).ok()?;
        let task = self.delegate.stores.tasks.read().get(&id).cloned()?;
        let grants = self.delegate.stores.grants.read();
        let grant = grants.grants().iter().find(|grant| grant.operation == id)?;
        let preview = grant.shown.as_ref()?;
        let mut items = Vec::new();
        for (at, one) in preview.passages().iter().enumerate() {
            items.push(Piece { id: format!("p{at}"), kind: DelegateKind::Passage, label: one.source.clone(), text: one.text.clone(), out: false });
        }
        for (at, one) in preview.files().iter().enumerate() {
            items.push(Piece { id: format!("f{at}"), kind: DelegateKind::File, label: one.path.clone(), text: String::new(), out: false });
        }
        Some(Extra {
            key: op.to_string(),
            base: op.to_string(),
            version: 0,
            owner: task.owner.clone(),
            caller: task.caller.clone(),
            folder: PathBuf::from(preview.folder()),
            host: task.host.clone(),
            access: preview.access(),
            title: preview.title().to_string(),
            statement: preview.statement().to_string(),
            items,
            image: preview.image().cloned(),
            choice: carry::choice_of(&grant.project, preview.decisions()),
            spoken: false,
            notice: None,
        })
    }

    /// The task `old` is taken back and made again from `extra`, with the notice on it where there is one.
    fn delegate_again(&mut self, old: &str, mut extra: Extra, notice: Option<String>, cx: &mut Context<Self>) {
        if self.ready_for_work(&extra.owner, cx).is_none() {
            return;
        }
        // A stale re-preview must drop the old profile even when the offer
        // was restored from durable passages with positional row ids.
        if extra.items.iter().any(|item| !item.out && personality::profile_passage(item)) {
            let people = self.delegate.stores.people.read();
            let current = people.get(&extra.owner).filter(|one| one.is_active());
            extra.items.retain(|item| {
                !personality::profile_passage(item)
                    || current.is_some_and(|one| personality::matches_profile(one, item))
            });
        }
        extra.version += 1;
        extra.notice = notice;
        if let Ok(id) = OperationId::try_from(old.to_string()) {
            // What was begun, or is being begun, is no card to make again: it has gone to its agent, and a second preview of it would hand it over twice.
            if matches!(self.delegate_take_back(&id), Err(Refused::Used | Refused::Uncertain | Refused::Changed(_))) {
                self.delegate.forget();
                return;
            }
        }
        match self.delegate_offer(&extra) {
            Ok(made) => {
                // Both offers are already durable. A failure to annotate the old one must never start
                // another offer or prevent the person from seeing the one that now waits.
                if made.fresh && let (Some(prior), Some(next)) = (OperationId::parse(old), OperationId::parse(&made.operation)) {
                    if self.delegate.stores.tasks.change(|book, _| book.link_preview(&prior, &next)).is_ok()
                        && let Some(group) = self.delegate.requests.remove(&prior)
                    { self.remember_request(next, group, cx); }
                }
                self.delegate_settle(&mut extra, &made.operation);
                self.delegate.extras.remove(old);
                self.delegate.extras.insert(made.operation, extra);
            }
            Err(refused) => {
                self.delegate.extras.remove(old);
                self.say_here(tr_f!("Nothing is handed over: {why}", why = refused_words(&refused)), true, cx);
            }
        }
        self.delegate.forget();
    }

    /// What a person chose is held to the preview that was made from it. A choice that was made for another Project (the assistant's Projects were changed while the card stood), a note that is another
    /// revision by now or that the keeper does not offer any more, and rules that were chosen alone and are none now, are not carried: the choice is let go of down to what the preview carries, and the
    /// card says that it changed, so that a person looks at what is offered now and adds it again. Nothing is chosen for them and no yes of theirs is used.
    fn delegate_settle(&self, extra: &mut Extra, operation: &str) {
        if extra.choice.is_none() {
            return;
        }
        let Ok(id) = OperationId::try_from(operation.to_string()) else { return };
        let grants = self.delegate.stores.grants.read();
        let Some(grant) = grants.of_operation(&id) else { return };
        let Some(preview) = grant.shown.as_ref() else { return };
        if carry::kept_whole(&extra.choice, preview.decisions()) {
            return;
        }
        extra.choice = carry::choice_of(&grant.project, preview.decisions());
        if extra.notice.is_none() {
            extra.notice = Some(tr_f!("It changed since you looked, so nothing was handed over: {why}", why = refused_words(&changed_decision())));
        }
    }

    /// The preview of the task `id` is said no to, and the task is taken back. Where a standing rule gave its yes to the task already (a request that was asked for in speech is previewed and waits for a
    /// press all the same, and the rule's yes covers it), that yes is not declined: it was given. The task is taken back through its own record then, so that no card stands for it, a press on a card that
    /// was drawn before cannot begin it, and what a part that was left out kept from the work is not handed over under it. The use that the rule's yes took goes back to the rule with it, so that a request
    /// that is made again many times before one handoff costs the rule one use. Work that was begun, or may have been, is left as it is, and says why.
    fn delegate_take_back(&self, id: &OperationId) -> Result<(), Refused> {
        with_handoffs(&self.delegate.stores, &self.delegate.run, &Idle, |handoffs| handoffs.take_back(id))
    }

    pub(super) fn delegate_decline(&mut self, op: &str, cx: &mut Context<Self>) {
        let Ok(id) = OperationId::try_from(op.to_string()) else { return };
        let said = self.delegate_take_back(&id);
        self.delegate.extras.remove(op);
        self.delegate.forget();
        if let Err(refused) = said {
            self.say_here(refused_words(&refused), true, cx);
        } else if self.delegate.requests.contains_key(&id) {
            // Declining the last outstanding offer produces no worker notice.
            let tasks = self.notice_tasks();
            let people = self.delegate.stores.people.inspect();
            if let Some(task) = tasks.get(&id)
                && let Some(parent) = self.task_recipient(&people, task, cx)
                && let Some(recap) = self.request_recap(task, parent, &tasks, &people, cx)
            { self.publish_recap(parent, &recap, None, cx); }
        }
        cx.notify();
    }

    fn delegate_image(&mut self, op: String, mut extra: Extra, piece: &str, cx: &mut Context<Self>) {
        let Some(id) = OperationId::parse(&op) else { return };
        let Some(pane) = self.delegate_parent_of(&extra.caller, cx) else { return };
        let Some(log) = self.panes.get(&pane).and_then(|pane| pane.terminal.read(cx).chat()) else { return };
        let Some(path) = carry::candidates(&log.items).find(|path| carry::image_id(&op, path) == piece).cloned() else { return };
        let grants = self.delegate.stores.grants.read();
        let Some(grant) = grants.live_of(&id) else { return };
        let Some(shown) = grant.shown.as_ref() else { return };
        if !Attachment::supported(shown.host(), &shown.executor().agent) {
            self.say_here(NO_IMAGES.into(), true, cx);
            return;
        }
        let folder = PathBuf::from(shown.folder());
        let digest = shown.digest().to_owned();
        // Block a quick approval of the old text-only offer during selection.
        self.delegate.beginning.push(op.clone());
        self.delegate.forget();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let selected = cx.background_executor().spawn(async move { Attachment::select(&folder, &path) }).await;
            let _ = this.update(cx, |this, cx| {
                this.delegate.beginning.retain(|pending| pending != &op);
                this.delegate.forget();
                cx.notify();
                // Another window could have sent or replaced the preview while the disk was busy.
                if !this.delegate_look(cx).by_pane.get(&pane).is_some_and(|here| here.offers.iter().any(|offer|
                    offer.op == op && offer.digest == digest)) { return }
                match selected {
                    Ok(image) => {
                        extra.image = Some(image);
                        this.delegate_again(&op, extra, None, cx);
                    }
                    Err(why) => this.say_here(why.into(), true, cx),
                }
                cx.notify();
            });
        }).detach();
    }

    /// A part was left out, or put back: the task is made again without it (and with it), and the card stands as it did, with the other card of the same key in its place.
    fn delegate_choose(&mut self, key: &str, piece: &str, out: bool, cx: &mut Context<Self>) {
        let held = self.delegate.extras.iter().find(|(_, extra)| extra.key == key).map(|(op, extra)| (op.clone(), extra.clone()));
        let Some((op, mut extra)) = held.or_else(|| self.delegate_extra_from_records(key).map(|extra| (key.to_string(), extra))) else { return };
        if piece.starts_with("image-") {
            if out {
                if !extra.image.as_ref().is_some_and(|image| carry::image_id(&op, &image.path) == piece) { return }
                extra.image = None;
                self.delegate_again(&op, extra, None, cx);
                cx.notify();
            } else if extra.image.is_none() {
                self.delegate_image(op, extra, piece, cx);
            }
            return;
        }
        if piece.starts_with("persona-") && !out {
            let Ok(id) = OperationId::try_from(op.clone()) else { return };
            let grants = self.delegate.stores.grants.read();
            let Some(grant) = grants.live_of(&id).filter(|grant| grant.state == GrantState::Offered && grant.owner == extra.owner) else { return };
            let Some(current) = self.personality_piece(grant).filter(|item| item.id == piece) else { return };
            extra.items.retain(|item| !item.id.starts_with("persona-"));
            extra.items.push(current);
        }
        let Some(item) = extra.items.iter_mut().find(|item| item.id == piece) else { return };
        // An excluded positional row cannot bypass the current offer and digest check.
        if !out && item.out && personality::profile_passage(item) && !piece.starts_with("persona-") {
            return;
        }
        item.out = out;
        self.delegate_again(&op, extra, None, cx);
        cx.notify();
    }

    /// A decision of the assistant was added to what goes along with this task, or taken back from it: the task is made again with it (or without), and the card stands as it did, with the new preview in
    /// the place of the old one. Only a decision that the keeper offers for this assistant in this Project can be added (a name that is not among them is ignored), none goes along unless one was added,
    /// and the rules that apply come with any that is. A choice that would make the brief too long is not made, and says so. A choice is of one Project and of the revisions that were shown (`carry::Choice`).
    fn delegate_note(&mut self, key: &str, id: &str, revision: u64, add: bool, cx: &mut Context<Self>) {
        let held = self.delegate.extras.iter().find(|(_, extra)| extra.key == key).map(|(op, extra)| (op.clone(), extra.clone()));
        let Some((op, mut extra)) = held.or_else(|| self.delegate_extra_from_records(key).map(|extra| (key.to_string(), extra))) else { return };
        let Ok(operation) = OperationId::try_from(op.clone()) else { return };
        let (owner, project) = {
            let grants = self.delegate.stores.grants.read();
            let Some(grant) = grants.live_of(&operation).filter(|grant| matches!(grant.state, GrantState::Offered | GrantState::Given)) else { return };
            if !add {
                let Some(preview) = grant.shown.as_ref() else { return };
                if !extra.choice.leave_out(&grant.project, preview.decisions(), id, revision) {
                    return;
                }
            }
            (grant.owner.clone(), grant.project.clone())
        };
        let offered = match self.delegate_offered(&owner, &project) {
            Ok(offered) => offered,
            Err(unread) => {
                self.say_here(tr_f!("Nothing is handed over: {why}", why = unread.why), true, cx);
                return;
            }
        };
        let offered = offered.rows;
        let Some(record) = offered.iter().find(|record| record.id == id) else {
            // A vanished offer cannot authorize a change to the selected set.
            // A removed row was verified against this operation's preview above.
            if add {
                self.delegate.forget();
                cx.notify();
            } else {
                self.delegate_stale(&operation, &changed_decision(), cx);
            }
            return;
        };
        // A decision may have changed between a note and a rule since the press was drawn.
        if record.revision != revision {
            self.delegate_stale(&operation, &changed_decision(), cx);
            return;
        }
        if add {
            extra.choice.apply(&project, record.kind == recall::Kind::Constraint, &record.id, record.revision, true);
        }
        self.delegate_memory_preview(&op, extra, &project, &offered, add, cx);
    }

    fn delegate_topic(&mut self, op: &str, snapshot: &str, add: bool, cx: &mut Context<Self>) {
        let Ok(operation) = OperationId::try_from(op.to_string()) else { return };
        let Some(mut extra) = self.delegate.extras.get(op).cloned().or_else(|| self.delegate_extra_from_records(op)) else { return };
        let (owner, project, shown) = {
            let grants = self.delegate.stores.grants.read();
            let Some(grant) = grants.live_of(&operation).filter(|grant| matches!(grant.state, GrantState::Offered | GrantState::Given)) else { return };
            let Some(preview) = grant.shown.as_ref().filter(|preview| preview.intact()) else { return };
            (grant.owner.clone(), grant.project.clone(), preview.decisions().to_vec())
        };
        if extra.owner != owner {
            return;
        }
        let offered = match self.delegate_offered(&owner, &project) {
            Ok(offer) => offer,
            Err(unread) => {
                self.say_here(tr_f!("Nothing is handed over: {why}", why = unread.why), true, cx);
                return;
            }
        };
        let Some(topic) = offered.topics.iter().find(|topic| topic.key == snapshot) else {
            self.say_here(tr!("The topic changed. Review its decisions and try again.").to_string(), true, cx);
            self.delegate.forget();
            cx.notify();
            return;
        };
        // Reconstruct from the actual preview, even across a window restart.
        extra.choice = carry::choice_of(&project, &shown);
        for (id, revision) in &topic.members {
            if add {
                extra.choice.apply(&project, false, id, *revision, true);
            } else if !extra.choice.leave_out(&project, &shown, id, *revision) {
                return;
            }
        }
        self.delegate_memory_preview(op, extra, &project, &offered.rows, add, cx);
    }

    fn delegate_memory_preview(&mut self, op: &str, extra: Extra, project: &ProjectId, offered: &[recall::Record], add: bool, cx: &mut Context<Self>) {
        let goes = carry::carried(offered, project, &extra.choice);
        let used = extra.statement.len() + extra.items.iter().filter(|item| !item.out).map(|item| item.text.len() + item.label.len() + 64).sum::<usize>();
        if add && !carry::fits(used, &goes) {
            self.say_here(tr!("That does not fit in the brief with the rest of the task: leave something out first").to_string(), true, cx);
            return;
        }
        self.delegate_again(op, extra, None, cx);
        cx.notify();
    }

    fn delegate_keep(&mut self, pane: PaneId, grant: &str, keep: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = GrantId::parse(grant) else { return };
        let Some(index) = self.delegate.keeps.iter().position(|(at, kept, _)| *at == pane && *kept == id) else { return };
        let (_, _, offer) = self.delegate.keeps.remove(index);
        self.delegate.forget();
        let grants = self.delegate.stores.grants.read();
        let Some(source) = grants.grant(&id) else { return };
        let Some(tie) = self.tie_of_pane(pane, &self.delegate.stores.people.read(), cx) else { return };
        if source.owner != tie.assistant || source.project != tie.project || source.state != GrantState::Given { return }
        if keep {
            let said = rule_door(&self.delegate.stores, |door| {
                super::assistant_rules::press(door, offer, &id, &tie.assistant, &tie.project, keep_bounds(), rule_execution(self, door, &id))
            });
            match said {
                Ok(_) => self.say_plain_here(tr!("Kept as a rule: you can take it back in the list of agents").to_string(), cx),
                Err(_) => self.say_here(tr!("The rule could not be saved").to_string(), true, cx),
            }
        }
        self.delegate_begin(source.operation.as_str(), window, cx);
        cx.notify();
    }

    /// The task has its yes: it is begun by a worker, through the guarded door, and the window hears what came of it. A press again while it is begun is the same start.
    pub(super) fn delegate_begin(&mut self, op: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(id) = OperationId::try_from(op.to_string()) else { return };
        if self.delegate.beginning.iter().any(|one| one == op) {
            return;
        }
        // What the assistant's decisions put in the brief is looked at once more just before the work is begun: a yes that was given to words that are not what the keeper says now begins nothing.
        if let Err(kept) = self.delegate_decisions_hold(&id) {
            self.delegate_decisions_changed(&id, kept, cx);
            return;
        }
        let Some((owner, recovering)) = self.delegate.stores.tasks.read().get(&id).map(|task| (task.owner.clone(), task.start.is_some() || task.child.is_some())) else { return };
        let budget = self.delegate.requests.get(&id).map(|group| group.budget).unwrap_or_default();
        if !recovering && let Some(group) = self.delegate.requests.get(&id) {
            let tasks = self.delegate.stores.tasks.read();
            let active = self.delegate.requests.iter().filter(|(other, g)| **other != id && g.turn == group.turn
                && (self.delegate.beginning.iter().any(|key| key == other.as_str()) || tasks.get(other).is_some_and(Operation::is_active))).count();
            let Some(task) = tasks.get(&id) else { return };
            if let Err(limit) = group.budget.permit(task.depth, 0, active, false) {
                return self.say_here(budget_message(limit), true, cx);
            }
        }
        // A previous claim requires reconciliation even if the agent is unavailable now.
        let place = if recovering {
            self.delegate_where(&owner)
        } else {
            let Some(place) = self.ready_for_work(&owner, cx) else { return };
            place
        };
        self.delegate.beginning.push(op.to_string());
        self.delegate.forget();
        let doors = self.delegate_doors(window, cx);
        let (stores, run) = (self.delegate.stores.clone(), self.delegate.run.clone());
        let keeper = self.assistants.keeper.clone();
        // The decisions that the task carries are looked at once more by the door that the work is begun through (`Late`), after the guarded start has marked the yes as used and before anything is sent.
        let work = cx.background_executor().spawn(async move {
            let late = Late { inner: &*doors, grants: &stores.grants, keeper: &*keeper };
            with_starter(&stores, &run, &*doors, &late, budget, |handoffs| handoffs.start(&id, &place.here())).map(|done| (id, done))
        });
        let op = op.to_string();
        cx.spawn_in(window, async move |this, cx| {
            let done = work.await;
            this.update_in(cx, |this, window, cx| this.delegate_begun(&op, done, window, cx)).ok();
        })
        .detach();
    }

    /// What a start came to.
    fn delegate_begun(&mut self, op: &str, done: Result<(OperationId, Dispatched), Refused>, window: &mut Window, cx: &mut Context<Self>) {
        self.delegate.beginning.retain(|one| one != op);
        self.delegate.forget();
        match done {
            Ok((id, dispatched)) => {
                let fresh = matches!(&dispatched, Dispatched::Started { .. });
                let native = match dispatched {
                    Dispatched::Started { native, .. } | Dispatched::Already { native } => native,
                };
                self.delegate_note_started(&id, &native, window, cx);
                if fresh && let Some(task) = self.notice_tasks().get(&id).filter(|task| task.round == 0) {
                    self.task_notice(task, crate::assistant_notifications::Milestone::Assigned, window, cx);
                }
            }
            Err(refused) => {
                self.say_here(tr_f!("The work was not begun: {why}", why = refused_words(&refused)), true, cx);
                // A start that was refused because a decision that goes along is not what was shown leaves a card that still shows it: it is made again with what is true now, to be looked at.
                if let Ok(id) = OperationId::try_from(op.to_string())
                    && let Err(kept) = self.delegate_decisions_hold(&id)
                {
                    self.delegate_decisions_changed(&id, kept, cx);
                }
            }
        }
        cx.notify();
    }

    /// The Thread of a task is there: it is looked after from now on, among the helpers of the assistant's Thread.
    fn delegate_note_started(&mut self, id: &OperationId, native: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(task) = self.delegate.stores.tasks.read().get(id).cloned() else { return };
        let link = Link { host: task.host.clone(), agent: task.executor.agent.clone(), thread: native.to_string() };
        if self.delegate.live.iter().any(|one| one.op == *id && !one.ended && one.report_key == id.report_key(task.round)) {
            return;
        }
        let Some(pane) = self.delegate_pane_of(native, &link.agent, cx) else { return };
        if let Some(parent) = self.question_parent(&task, &self.delegate.stores.people.read(), cx) {
            self.session.note_parent_pane(pane, parent);
        }
        self.delegate.live.retain(|one| one.op != *id);
        self.delegate.forget();
        self.delegate.live.push(Live { report_key: id.report_key(task.round), op: id.clone(), pane, link, worked: false, asked: questions::Watch::started(), ended: false });
        // The look that waited for the Thread to say its name may have ended with that: the Thread is looked after from here on.
        self.delegate_watch(window, cx);
    }

    fn live_peer(&self, tasks: &crate::assistant_tasks::book::Book, task: &crate::assistant_tasks::record::Operation,
        cx: &gpui_kit::App) -> Option<PaneId>
    {
        if !matches!(task.phase, Phase::Running | Phase::NeedsAnswer) || task.replaced_by.is_some() { return None; }
        let link = tasks.checked_worker(task).ok()?;
        let worker = self.delegate.live.iter().find(|one| one.tracks_peer(&task.id, task.round, &link))?;
        self.assistant_task_destination(task, false, cx).filter(|pane| *pane == worker.pane)
    }

    /// The sender sees the roster, but the receiving assistant owns the worker.
    /// Check both ends again before using that assistant's single-task stop.
    pub(super) fn stop_peer(&mut self, sender: PaneId, op: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = OperationId::parse(op) else { return };
        if !self.delegate_look(cx).by_pane.get(&sender).is_some_and(|view| view.has_peer(op)) { return; }
        let tasks = self.delegate.stores.tasks.read();
        let Some(task) = tasks.get(&id) else { return };
        let Some(pane) = self.live_peer(&tasks, task, cx) else { return };
        let Some(parent) = self.question_parent(task, &self.delegate.stores.people.read(), cx) else { return };
        self.stop_worker(parent, pane, Some(&id), window, cx);
    }

    /// `Stop` on the row of a Thread that was begun for a task, pressed in the bar over the field of `parent`: the task is stopped through the records, which cancel the work of that Thread and no other,
    /// and what it wrote stays where it is. Where the bar is the one of the Thread that handed the task out the stop is that Thread's, and else it is the person's. False where the pane is no task's,
    /// so that its Stop is the one that every helper has.
    pub(super) fn delegate_stop(&mut self, parent: PaneId, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.stop_worker(parent, pane, None, window, cx)
    }

    fn stop_worker(&mut self, parent: PaneId, pane: PaneId, expected: Option<&OperationId>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.is_a_task_thread(pane) && !self.family_target(parent, pane, false, cx) { return true }
        let by = self.delegate_caller(parent, cx).ok().map(|(_, caller)| caller);
        let Some(one) = self.delegate.live.iter_mut().find(|one| one.pane == pane && !one.ended
            && expected.is_none_or(|id| &one.op == id)) else { return false };
        // What the Thread says of itself from here on is not the end of the task: a person ended it.
        one.ended = true;
        let id = one.op.clone();
        let doors = self.delegate_doors(window, cx);
        let (stores, run) = (self.delegate.stores.clone(), self.delegate.run.clone());
        let target = id.clone();
        let work = cx.background_executor().spawn(async move {
            with_handoffs(&stores, &run, &*doors, |handoffs| match &by {
                Some(caller) => handoffs.stop_as(&id, Actor::Parent(caller)),
                None => handoffs.stop_as(&id, Actor::Person),
            })
        });
        cx.spawn_in(window, async move |this, cx| {
            let done = work.await;
            this.update_in(cx, |this, window, cx| {
                this.delegate.forget();
                if let Err(refused) = done {
                    // A late refusal cannot authorize a second cancel against a newer turn.
                    if let Some(one) = this.delegate.live.iter_mut().find(|one| one.op == target && one.pane == pane) {
                        one.ended = false;
                    }
                    this.delegate_watch(window, cx);
                    this.say_here(refused_words(&refused), true, cx);
                } else if let Some(job) = this.delegate.stores.tasks.read().get(&target).and_then(stopped_job) {
                    let _ = this.delegate_tell_here(&job, cx);
                    if let Some(task) = this.notice_tasks().get(&target) { this.settle_recap(task, window, cx); }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        true
    }

    /// What a worker asked of the window.
    fn delegate_serve(&mut self, job: Job, window: &mut Window, cx: &mut Context<Self>) {
        match job {
            Job::Cancel(owner, project, pending, back) => {
                let _ = back.send(self.cancel_pending(&owner, &project, pending, cx));
            }
            Job::Follow(id, key, native, message, back) => {
                let Some(start) = self.queued_turn(id, key, native, message, back.clone(), cx) else {
                    let _ = back.send(Err(Failed::Nothing(tr!("This task is unavailable").to_string())));
                    return;
                };
                self.delegate.starting.push(start);
                self.delegate_watch(window, cx);
            }
            Job::Start(job, back) => self.delegate_start_here(job, back, window, cx),
            Job::Stop(job, back) => {
                let done = self.delegate_stop_here(&job, cx);
                let _ = back.send(done);
            }
            Job::Tell(job, back) => {
                let done = self.delegate_tell_here(&job, cx);
                let _ = back.send(done);
            }
            Job::Find(job, back) => {
                let _ = back.send(self.delegate_find_here(&job, cx));
            }
        }
    }


    pub(super) fn delegate_knows_start(&self, id: &OperationId, key: &str) -> bool {
        self.delegate.starting.iter().any(|one| &one.id == id && one.key == key)
            || self.delegate.begun.iter().any(|one| &one.id == id && one.key == key)
    }

    /// Begins the Thread of a task behind the tab in front, in the mode that holds it to what the card promised, and waits for it to say its conversation (`delegate_look_after`).
    fn delegate_start_here(&mut self, job: StartJob, back: SyncSender<Result<Started, Failed>>, window: &mut Window, cx: &mut Context<Self>) {
        self.delegate_start_checked(job, back, None, window, cx);
    }

    fn delegate_start_checked(&mut self, job: StartJob, back: SyncSender<Result<Started, Failed>>,
        prepared: Option<(AssistantId, ProjectId, String)>, window: &mut Window, cx: &mut Context<Self>)
    {
        let nothing = |words: String| Failed::Nothing(words);
        // A start with the key of one that was made is that one: nothing is opened a second time.
        if let Some(have) = self.delegate.begun.iter().find(|one| one.key == job.key) {
            let _ = back.send(Ok(Started { native: have.native.clone() }));
            return;
        }
        if self.delegate.starting.iter().any(|one| one.key == job.key) {
            let _ = back.send(Err(Failed::Unknown(tr!("This start is being made already").to_string())));
            return;
        }
        let Some((owner, project, approved, digest)) = self.delegate.stores.tasks.read().get(&job.id).filter(|task| {
            task.phase == Phase::Waiting && task.has_start_claim() && task.child.is_none()
                && crate::assistant_availability::current(task.owner.as_str(), task.made)
                && task.image().is_ok_and(|image| image.as_ref() == job.image.as_ref().map(|one| &one.original))
                && task.access == job.access && super::assistant_toolbox::worker::location(task, &job.folder)
                && super::assistant_toolbox::worker::current(task, &self.delegate.stores.people.read())
                && executor::matches(&task.executor, &job.agent, job.model.as_deref())
                && task.start.as_ref().is_some_and(|mark| mark.key == job.key && mark.run == self.delegate.run)
                && crate::assistant_tasks::dispatch::awaiting_prompt(task, &task.digest, &job.key, &self.delegate.run, None)
                && super::assistant_toolbox::worker::authorized(task, &self.delegate.stores.people.read(),
                    &self.delegate.stores.grants, Some((&job.key, &self.delegate.run)))
        }).map(|task| (task.owner.clone(), task.project.clone(), task.executor.clone(), task.digest.clone())) else {
            let _ = back.send(Err(nothing(tr!("This task is unavailable").to_string())));
            return;
        };
        if let Err(why) = self.recheck_executor(&owner, &approved) {
            let _ = back.send(Err(nothing(why)));
            return;
        }
        // A queued job may outlive its grant or change Worktrees while files
        // are copied. Repeat the checks above before opening the worker pane.
        let Some(prepared) = prepared else {
            let stores = self.delegate.stores.clone();
            let run = self.delegate.run.clone();
            let since = Instant::now();
            let work = cx.background_executor().spawn(async move {
                let ready = executor::prepare_skills(&stores, &run, &job);
                (job, ready)
            });
            cx.spawn_in(window, async move |this, cx| {
                let (job, result) = work.await;
                let _ = this.update_in(cx, |this, window, cx| {
                    if let Err(why) = result {
                        let _ = back.send(Err(Failed::Nothing(why)));
                    } else if since.elapsed() >= START_WAIT {
                        let _ = back.send(Err(Failed::Nothing(tr!("This task is unavailable").to_string())));
                    } else {
                        this.delegate_start_checked(job, back, Some((owner, project, digest)), window, cx);
                    }
                });
            }).detach();
            return;
        };
        if prepared.0 != owner || prepared.1 != project || prepared.2 != digest {
            let _ = back.send(Err(nothing(tr!("This task is unavailable").to_string())));
            return;
        }
        let Some(entry) = self.assistant_entry(&job.agent) else {
            let _ = back.send(Err(nothing(tr_f!("{agent} cannot be started as a Thread here", agent = job.agent))));
            return;
        };
        let line = match questions::worker_line(&job.agent, job.model.as_deref(), job.access, entry.start_line()) {
            Ok(line) => line,
            Err(why) => {
                let _ = back.send(Err(nothing(why)));
                return;
            }
        };
        let Ok((line, policy)) = super::assistant_toolbox::worker::prepare(owner.as_str(), line) else {
            let _ = back.send(Err(nothing(tr!("The assistant tool restrictions did not take effect").to_string())));
            return;
        };
        let Ok(memory) = checked_memory(&self.delegate.stores.grants, &*self.assistants.keeper, &job.id, Some(&job.key)) else {
            let _ = back.send(Err(nothing(refused_words(&changed_decision()))));
            return;
        };
        let Some(pane) = self.cold_bot_pane(|this| this.start_thread_behind(Some(job.folder.clone()), &job.name, &entry, line, window, cx)) else {
            let _ = back.send(Err(nothing(tr!("The Thread could not be opened").to_string())));
            return;
        };
        let (id, key) = (job.id.clone(), job.key.clone());
        self.panes[&pane].terminal.update(cx, |terminal, _| terminal.assistant_worker = Some(id.clone()));
        // A task without carried notes has the same authority checks as a task with notes.
        let check = move |this: &Self, terminal: &crate::terminal::Terminal| -> Result<(), String> {
            let tasks = this.delegate.stores.tasks.read();
            let people = this.delegate.stores.people.read();
            let unavailable = || tr!("This task is unavailable").to_string();
            let task = tasks.get(&id).ok_or_else(unavailable)?;
            if !crate::assistant_tasks::dispatch::awaiting_prompt(task, &digest, &key, &this.delegate.run, terminal.session()) {
                return Err(tr!("The task or its Worktree changed before the worker could start").to_string());
            }
            if task.owner != owner || task.executor != approved || terminal.assistant_worker.as_ref() != Some(&id)
                || !super::assistant_toolbox::worker::current(task, &people)
                || super::assistant_toolbox::access::blocked(owner.as_str()).as_ref() != Ok(&policy)
            {
                return Err(unavailable());
            }
            if !terminal.chat().and_then(|log| log.folder()).is_some_and(|cwd| super::assistant_toolbox::worker::location(task, &cwd)) {
                return Err(tr!("The worker opened a different folder").to_string());
            }
            if Self::assistant_provider(terminal) != Some(approved.agent.as_str())
                || !super::assistant_toolbox::worker::model_matches(terminal, approved.model.as_deref())
            {
                return Err(tr!("The worker did not confirm the selected agent and model").to_string());
            }
            if !terminal.session().is_some_and(|session| super::assistant_toolbox::worker::exclusive(task, session, &people, &tasks)) {
                return Err(tr!("This Thread is already in use").to_string());
            }
            this.recheck_executor(&owner, &approved)?;
            if !super::assistant_toolbox::worker::authorized(task, &people, &this.delegate.stores.grants, Some((&key, &this.delegate.run))) {
                return Err(unavailable());
            }
            if let Some(selected) = &memory {
                if task.owner != selected.owner || task.project != selected.project {
                    return Err(unavailable());
                }
                let now = this.delegate_offered(&selected.owner, &selected.project).map(|offer| offer.rows);
                carry::hold(&selected.carried, &now).map_err(|_| refused_words(&changed_decision()))?;
            }
            Ok(())
        };
        self.delegate.starting.push(Starting {
            id: job.id, key: job.key, agent: job.agent, pane, back, since: Instant::now(),
            after: None, brief: delivery::Brief::with_image(job.first_message, job.image), check: Box::new(check),
        });
        self.delegate_watch(window, cx);
        cx.notify();
    }

    /// A Thread in a tab behind the one in front, for work that was handed over: begun as `start_thread_in` begins one, and called by what the work is.
    fn start_thread_behind(&mut self, cwd: Option<PathBuf>, name: &str, entry: &catalogue::Entry, line: String, window: &mut Window, cx: &mut Context<Self>) -> Option<PaneId> {
        let folder = cwd.as_ref().map(|dir| dir.to_string_lossy().into_owned()).unwrap_or_default();
        let pane = self.open_input_tab(cwd, name, format!("{line}\r"), window, cx);
        if let Some(terminal) = self.panes.get(&pane).map(|pane| pane.terminal.clone()) {
            terminal.update(cx, |terminal, cx| terminal.seed_chat_meta(entry.name.clone(), folder, cx));
        }
        self.chat_changed(pane, window, cx);
        self.ask_the_last_level(pane, &entry.name, &line, window, cx);
        Some(pane)
    }

    /// Stops the work of the Thread with this conversation, and no other: what it is doing is cancelled, and the Thread and its folder stay. Only a Thread of this Computer, run as this window's own
    /// account, is stopped from here, and only the one that the task began with the agent that it was begun with; only an identical request can replay the completed stop.
    fn delegate_stop_here(&mut self, job: &StopJob, cx: &mut Context<Self>) -> Result<(), Failed> {
        if !job.host.is_empty() || !job.account.is_empty() {
            return Err(Failed::Nothing(tr!("That Thread is not on this Computer").to_string()));
        }
        let wrong_thread = || Failed::Nothing(tr!("That is not the Thread that the task began").to_string());
        if let Some(done) = self.delegate.stopped.get(&job.key) {
            return (done == job).then_some(()).ok_or_else(wrong_thread);
        }
        let tasks = self.delegate.stores.tasks.read();
        let current = tasks.get(&job.id).is_some_and(|task| {
            task.stopping.as_ref().is_some_and(|claim| claim.key == job.key)
                && task.child.as_ref().is_some_and(|child| child.native == job.native)
                && task.executor.agent == job.agent && task.host == job.host && task.account == job.account
        });
        if !current || self.delegate.live.iter().any(|one| one.op == job.id && (one.link.thread != job.native || one.link.agent != job.agent)) {
            return Err(wrong_thread());
        }
        let Some(pane) = self.delegate_pane_of(&job.native, &job.agent, cx) else {
            return Err(Failed::Nothing(tr!("That Thread is not open here").to_string()));
        };
        let Some(terminal) = self.panes.get(&pane).map(|pane| pane.terminal.clone()) else {
            return Err(Failed::Nothing(tr!("That Thread is not open here").to_string()));
        };
        if !terminal.update(cx, |terminal, _| terminal.send_chat(&chat::Input::Cancel)) {
            return Err(Failed::Nothing(tr!("The Thread could not receive the stop request").to_string()));
        }
        for worker in self.delegate.live.iter_mut().filter(|one| one.op == job.id) { worker.ended = true; }
        self.delegate.stopped.insert(job.key.clone(), job.clone());
        Ok(())
    }

    /// What the Thread that handed a task out is told: one row in it, in the place where the helpers' reports stand. A conversation that is not open here cannot be told, for certain.
    fn delegate_tell_here(&mut self, job: &TellJob, cx: &mut Context<Self>) -> Result<String, Failed> {
        let people = self.delegate.stores.people.read();
        let Some(parent) = self.delegate_parent_from(&job.to, &people, cx) else {
            return Err(Failed::Nothing(tr!("The Thread that handed it over is not open here").to_string()));
        };
        let tasks = self.delegate.stores.tasks.read();
        let matches = tasks.get(&job.task).is_some_and(|task| {
            let result = task.phase == Phase::Ended && task.id.report_key(task.round) == job.key
                && !matches!(task.delivery, Delivery::Dropped { .. }) && current_report(task, &job.link)
                && task.report.as_ref().is_some_and(|report| report.kind == job.kind
                    && report.text == job.text && report.cut == job.cut);
            let stopped = stopped_job(task).is_some_and(|row| row.key == job.key && row.link == job.link
                && row.kind == job.kind && row.text == job.text && !job.cut);
            (result || stopped) && task.caller == job.to && task.title == job.title
                && self.task_recipient(&people, task, cx) == Some(parent)
                && people.sole_holder_of(&job.to.thread).is_some_and(|(owner, binding)| {
                    crate::assistant_tasks::recover::supervised_by(task, &owner.id, binding)
                })
        });
        if !matches {
            return Err(Failed::Nothing(tr!("The Thread that handed it over is not open here").to_string()));
        }
        // A duplicate during replay is already acknowledged. Only restoration
        // may put it back after the transcript settles, without announcing it.
        if self.delegate.settling.iter().any(|one| one.pane == parent) {
            if let Some(receipt) = self.delegate.shown.get(&job.key) {
                return Ok(receipt.clone());
            }
        }
        // A replaced pane still anchors a result about its old Thread. The details check the provider again before reading any calls.
        let child = self.delegate_pane_of(&job.link.thread, &job.link.agent, cx)
            .or_else(|| self.delegate.live.iter().find(|one| one.op == job.task && one.link == job.link).map(|one| one.pane)).unwrap_or_default();
        let Some(terminal) = self.panes.get(&parent).map(|pane| pane.terminal.clone()) else {
            return Err(Failed::Nothing(tr!("The Thread that handed it over is not open here").to_string()));
        };
        // A restored transcript can contain the keyed row before the in-memory
        // receipt cache is rebuilt. A matching title or text is insufficient.
        let standing = terminal.read(cx).chat().is_some_and(|log| standing_reports(log).iter().any(|key|
            key == &job.key || key.strip_prefix("delegation/").is_some_and(|keys| keys.split('/').any(|k| k == job.key))));
        if standing {
            if let Some(receipt) = self.delegate.shown.get(&job.key) {
                if child == 0 || self.delegate.evidence.has_row(parent, child) {
                    return Ok(receipt.clone());
                }
            }
            if job.kind == ReportKind::Result {
                let (_, said) = row_words(job.kind, &job.text, job.cut);
                self.delegate_note_result(parent, child, &job.task, &said, cx);
            }
            let receipt = format!("row-{parent}-{}", job.key);
            self.delegate.shown.insert(job.key.clone(), receipt.clone());
            return Ok(receipt);
        }
        let (state, said) = row_words(job.kind, &job.text, job.cut);
        let batch = tasks.get(&job.task).and_then(|task| self.request_recap(task, parent, &tasks, &people, cx));
        if let Some(recap) = batch {
            // The individual receipt is visible in the parent's worker roster.
            // Keep the transcript to one row, keyed by every operation round.
            self.delegate.forget();
            if let Some(view) = self.panes.get(&parent).and_then(|pane| pane.chat.as_ref()) {
                view.update(cx, |_, cx| cx.notify());
            }
            self.publish_recap(parent, &recap, Some(&job.key), cx);
        } else {
            terminal.update(cx, |terminal, cx| terminal.chat_put(chat::Item::Report {
                pane: child, name: job.title.clone(), state, said: said.clone(), task_key: Some(job.key.clone()),
            }, cx));
        }
        let receipt = format!("row-{parent}-{}", job.key);
        self.delegate.shown.insert(job.key.clone(), receipt.clone());
        // What the task changed and which checks were seen to end is looked at once, for this row only (`evidence.rs`).
        if job.kind == ReportKind::Result {
            self.delegate_note_result(parent, child, &job.task, &said, cx);
        }
        cx.notify();
        Ok(receipt)
    }

    /// What the window can say of a Thread that was begun: it is there and at work, or at rest, or it is not one that this window holds (which proves nothing).
    fn delegate_find_here(&self, job: &FindJob, cx: &mut Context<Self>) -> Found {
        // Only a Thread of this Computer, run as this window's own account, can be looked at from here.
        if !job.host.is_empty() || !job.account.is_empty() {
            return Found::Unknown;
        }
        // The Thread of a start that never said its conversation is the one that began with the key of that start, for that task and that agent.
        let native = match (&job.native, &job.key) {
            (Some(native), _) => native.clone(),
            (None, Some(key)) => match self.delegate.begun.iter().find(|one| one.key == *key && one.id == job.id && one.agent == job.agent) {
                Some(one) => one.native.clone(),
                None => return Found::Unknown,
            },
            (None, None) => return Found::Unknown,
        };
        let Some(pane) = self.delegate_pane_of(&native, &job.agent, cx) else { return Found::Unknown };
        let Some(terminal) = self.panes.get(&pane).map(|pane| pane.terminal.clone()) else { return Found::Unknown };
        let working = terminal.read(cx).chat().is_some_and(|log| log.working.is_some());
        if working { Found::Live { native } } else { Found::Resting { native, last: None } }
    }

    /// Looks at the Threads that were begun, now and while any is there: a start that waits is answered when the engine reports the turn, a question is told when it opens, and the end is told once.
    pub(super) fn delegate_watch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.delegate.watching {
            return;
        }
        self.delegate.watching = true;
        cx.spawn_in(window, async move |this, cx| {
            let mut delay = WATCH_EVERY;
            loop {
                cx.background_executor().timer(delay).await;
                let more = this.update_in(cx, |this, window, cx| {
                    let more = this.delegate_look_after(window, cx);
                    delay = if this.delegate.starting.is_empty() { WATCH_EVERY } else { Duration::from_millis(50) };
                    more
                });
                if !more.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    /// One look at the Threads that were begun. True while there is any left to look after.
    fn delegate_look_after(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let waiting = std::mem::take(&mut self.delegate.starting);
        for mut start in waiting {
            let outcome = (|| {
                let terminal = self.panes.get(&start.pane).map(|pane| pane.terminal.read(cx));
                let unsent = || tr!("The worker did not confirm the brief. Review the task before trying again.").to_string();
                let Some(terminal) = terminal else { return Err(unsent()) };
                let over = terminal.chat().is_some_and(|log| log.over);
                let expired = start.since.elapsed() >= START_WAIT;
                if let (Some(native), Some(log)) = (terminal.session(), terminal.chat()) {
                    if start.after.is_some_and(|(at, replay)| replay != log.replays || at > log.items.len()) {
                        return Err(unsent());
                    }
                    let turns = log.items.iter().skip(start.after.map_or(log.history, |(at, _)| at)).filter_map(|item| match item {
                        chat::Item::User { text, queued: false, files } => Some((text.as_str(), files.as_slice())),
                        _ => None,
                    });
                    let open = !expired && !over && log.ready && !terminal.picks_wait;
                    match start.brief.advance(native, open, turns, |text, files| {
                        (start.check)(self, terminal)?;
                        if !files.is_empty() && log.no_images { return Err(NO_IMAGES.into()) }
                        Ok(terminal.send_chat(&chat::Input::Say { text: text.to_string(), files }))
                    })? {
                        delivery::Step::Received => return Ok(Some(native.to_string())),
                        delivery::Step::Changed => return Err(unsent()),
                        delivery::Step::Waiting => {}
                    }
                }
                if over || expired { Err(unsent()) } else { Ok(None) }
            })();
            match outcome {
                Ok(Some(native)) => {
                    if start.after.is_none() {
                        self.delegate.begun.push(Begun { id: start.id, key: start.key, agent: start.agent, native: native.clone() });
                    }
                    let _ = start.back.send(Ok(Started { native }));
                }
                Ok(None) => self.delegate.starting.push(start),
                Err(why) => {
                    let failed = if start.brief.submitted() { Failed::Unknown(why) } else { Failed::Nothing(why) };
                    let _ = start.back.send(Err(failed));
                }
            }
        }
        self.check_worker_waits(cx);
        self.poll_recaps(cx);
        let mut events: Vec<(Link, DelegateEvent)> = Vec::new();
        for one in self.delegate.live.iter_mut().filter(|one| !one.ended) {
            let Some(terminal) = self.panes.get(&one.pane).map(|pane| pane.terminal.read(cx)).filter(|terminal| {
                terminal.session().is_none_or(|session| session == one.link.thread)
                    && Self::assistant_provider(terminal).is_none_or(|agent| agent == one.link.agent)
            }) else {
                one.ended = true;
                // Losing the view proves nothing about the provider. Watch the same
                // conversation again when it returns through delegate_relink.
                continue;
            };
            // A replay can briefly lose its identity. Wait for both parts before consuming any rows.
            if terminal.session().is_none() || !Self::assistant_agent_matches(terminal, &one.link.agent) { continue }
            let Some(log) = terminal.chat() else { continue };
            let running = log.items[log.turn_start()..].iter().rev().find_map(|row| match row {
                chat::Item::Tool(tool) if tool.state == chat::ToolState::Running => Some(&tool.id),
                _ => None,
            });
            if let Some(call) = running {
                let watch = self.delegate.tools.entry(one.report_key.clone()).or_insert_with(|| ToolWatch {
                    call: call.clone(), news: log.news, quiet: Instant::now(),
                });
                if watch.call != *call || watch.news != log.news {
                    *watch = ToolWatch { call: call.clone(), news: log.news, quiet: Instant::now() };
                }
            } else { self.delegate.tools.remove(&one.report_key); }
            // The last turn of the Thread, as its own footer says how it came out: a turn that was too short to be seen at work is seen by it. The footer of a turn before it is not its end.
            let turn = last_turn::last_turn(&log.items, log.history);
            if log.working.is_some() || turn.how.is_some() {
                one.worked = true;
            }
            // Exit can erase the card without answering it. Let finish withdraw
            // the persisted request in the same write as the blocker.
            if let Some(card) = one.asked.capture(log, log.working.is_some() || turn.how.is_some()) {
                events.push((one.link.clone(), DelegateEvent::Card { id: one.op.clone(), key: one.report_key.clone(), pane: one.pane, card }));
            }
            // A successful footer while the book still waits would be recorded as blocked.
            if one.asked.writing() { continue }
            // How it ended: a turn that came out well is done, one that failed failed, one that was stopped could not go on, and a Thread that is over with no turn that ended (one that was cut says what it had said, and is
            // no success) said nothing of its work. The words are those of that turn alone.
            let (footer, said) = turn.outcome(&log.items);
            let how = match footer {
                Some(chat::How::Fine) => Some(Ending::Done),
                Some(chat::How::Failed) => Some(Ending::Failed),
                Some(chat::How::Stopped) => Some(Ending::Blocked),
                None => None,
            };
            let said = match (how, said) {
                (Some(Ending::Done), None) => Some(tr!("Done").to_string()),
                (_, words) => words,
            };
            if log.over {
                one.ended = true;
                match how {
                    Some(how) => events.push((one.link.clone(), DelegateEvent::Ended { key: one.report_key.clone(), how, words: said.unwrap_or_default() })),
                    None => events.push((one.link.clone(), DelegateEvent::Ended { key: one.report_key.clone(), how: Ending::Failed, words: said.unwrap_or_else(|| tr!("The Thread ended before it finished a turn").to_string()) })),
                }
            } else if let Some(how) = how.filter(|_| one.worked && log.working.is_none() && log.asked().is_none() && log.ready) {
                one.ended = true;
                events.push((one.link.clone(), DelegateEvent::Ended { key: one.report_key.clone(), how, words: said.unwrap_or_default() }));
            }
        }
        if !events.is_empty() {
            self.delegate_report(events, window, cx);
        }
        self.delegate_settle_results(cx);
        self.delegate.tools.retain(|key, _| self.delegate.live.iter().any(|live| !live.ended && &live.report_key == key));
        let more = !self.delegate.recaps.is_empty() || self.waiting_for_check() || !self.delegate.starting.is_empty() || self.delegate.live.iter().any(|one| !one.ended) || !self.delegate.settling.is_empty();
        if !more {
            self.delegate.watching = false;
        }
        more
    }

    /// What the Threads said of themselves is told to the records by a worker, which also tells the Thread that handed the work out.
    fn delegate_report(&mut self, events: Vec<(Link, DelegateEvent)>, window: &mut Window, cx: &mut Context<Self>) {
        let doors = self.delegate_doors(window, cx);
        let (stores, run) = (self.delegate.stores.clone(), self.delegate.run.clone());
        let events: Vec<_> = events.into_iter().map(|(link, event)| {
            let captured = if matches!(&event, DelegateEvent::Ended { .. }) { self.delegate_capture(&link, cx) } else { None };
            (link, event, captured)
        }).collect();
        let work = cx.background_executor().spawn(async move {
            let dispatcher = Dispatcher::new(&stores.tasks, &stores.people, &*doors, &*doors, &run).reporting_to(&*doors);
            use crate::assistant_notifications::{Delivery as Route, Milestone, pending_request};
            let mut notices = Vec::new();
            let mut observed = Vec::new();
            for (link, event, captured) in events {
                match event {
                    #[cfg(test)]
                    DelegateEvent::Asked { request, words } => {
                        if let Ok(crate::assistant_tasks::answer::Raised::New(route)) = dispatcher.asked(&link, &Question { request: &request, text: &words, kind: AskKind::Question, until: None }) {
                            if let Some(task) = stores.tasks.read().get(&route.task) {
                                notices.push(Route::reserve(&route.task, task.round, Milestone::Permission(route.seq)));
                            }
                        }
                    }
                    DelegateEvent::Card { id, key, pane, card } => {
                        let asks: Vec<_> = card.iter().map(|one| Question {
                            request: &one.request, text: &one.words, kind: one.kind, until: None,
                        }).collect();
                        let saved = dispatcher.observe_cards(&id, &key, &link, &asks);
                        if let Ok(seqs) = &saved && !seqs.is_empty()
                            && let Some(task) = stores.tasks.read().get(&id)
                            && key == id.report_key(task.round) && task.is_active()
                        {
                            for ask in &task.asks {
                                if seqs.contains(&ask.seq) && pending_request(
                                    matches!(ask.state, crate::assistant_tasks::record::AskState::Open), ask.until, stores.tasks.now())
                                {
                                    notices.push(Route::reserve(&id, task.round, Milestone::Permission(ask.seq)));
                                }
                            }
                        }
                        observed.push((id, key, pane, card, saved.is_ok()));
                    }
                    DelegateEvent::Ended { key, how, words } => {
                        let words: String = crate::graphemes::head(&words, MOST_WORDS).to_string();
                        let (how, words, snapshot) = evidence::handoff(&stores, &link, how, words, captured.as_ref());
                        let end = End { how, words: &words };
                        let _ = dispatcher.finish_captured(&link, &key, &end,
                            |task| evidence::capture_result(&stores, task, captured.as_ref(), snapshot.as_ref()),
                            |id, round, outcome| {
                                if let Some(event) = Milestone::reported(None, Some(outcome)) {
                                    notices.push(Route::reserve(id, round, event));
                                }
                            },
                        );
                    }
                }
            }
            (notices, observed)
        });
        cx.spawn_in(window, async move |this, cx| {
            let (notices, observed) = work.await;
            this.update_in(cx, |this, window, cx| {
                for (id, key, pane, card, written) in observed {
                    if let Some(one) = this.delegate.live.iter_mut().find(|one| one.op == id && one.report_key == key && one.pane == pane) {
                        one.asked.complete(card, written);
                    }
                }
                if !notices.is_empty() {
                    let tasks = this.notice_tasks();
                    for (route, posting) in notices {
                        let Some(task) = tasks.get(&route.id).filter(|task| task.round == route.round) else { continue };
                        this.record_task_notice(task, route.event, Some(route.resume(posting)), window, cx);
                        if task.phase == Phase::Ended { this.settle_single_request(task, window, cx); }
                        this.wake_worker(task, window, cx);
                    }
                }
                this.delegate.forget();
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// A Thread said its conversation, and it was not looked at for that one yet: the children that it handed work to are tied to it again (a restart, or a tab that was closed and is opened again,
    /// left the window knowing none of it), the first look at the tasks of this window is made, and a result that was owed to this conversation, because it was not open when the work ended, is told
    /// now that it is.
    pub(super) fn delegate_thread_told(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if self.assistant_waits_for_tie(pane) { return }
        let Some(terminal) = self.panes.get(&pane).map(|pane| pane.terminal.clone()) else { return };
        let entity = terminal.entity_id();
        let heard = terminal.read(cx);
        let Some((session, provider)) = heard.session().zip(Self::assistant_provider(heard)) else {
            if self.delegate.told.remove(&entity).is_some() {
                self.delegate.forget();
            }
            return;
        };
        let session = session.to_string();
        let replays = heard.chat().map_or(0, |log| log.replays);
        // A session that is told again from its beginning (the link to the pane was found again) is the same conversation, and has none of the rows that the window made for it: the results of its tasks that
        // were told in it are put back once its rows stand still (`delegate_restore_results`).
        let replayed = self.delegate.replayed.insert(entity, replays).is_some_and(|before| before != replays);
        let known = self.delegate.restored && self.delegate.told.get(&entity)
            .is_some_and(|known| known.session == session && known.provider == provider);
        // A reconnect can keep the terminal and session while the result
        // was refused during the gap. Retry only on a new replay.
        if known && !replayed {
            return;
        }
        let tasks = self.delegate.stores.tasks.read();
        if !self.delegate.restored { self.restore_requests(&tasks, cx); }
        let mut watch = tasks.all().iter().any(|task| task.phase == Phase::Waiting);
        if !known {
            let child = tasks.child_of_thread("", provider, &session).is_some();
            self.delegate.told.insert(entity, Conversation { session: session.clone(), provider, child });
            self.delegate.forget();
            watch |= self.delegate_relink(&tasks, &session, pane, cx);
            self.restore_task_notices(tasks.all(), &session, window, cx);
        }
        watch |= self.delegate_restore_later(pane, cx);
        if watch {
            self.delegate_watch(window, cx);
        }
        let first = !std::mem::replace(&mut self.delegate.restored, true);
        let owed = tasks.all().iter().any(|task| task.phase == Phase::Ended && task.delivery == Delivery::Owed
            && task.caller.thread == session && task.caller.agent == provider);
        if !first && !owed {
            for task in tasks.all().iter().filter(|task| task.queued()
                && (task.caller.thread == session || task.child.as_ref().is_some_and(|child| child.native == session))) {
                self.wake_worker(task, window, cx);
            }
            return;
        }
        let doors = self.delegate_doors(window, cx);
        let (stores, run) = (self.delegate.stores.clone(), self.delegate.run.clone());
        let work = cx.background_executor().spawn(async move {
            let dispatcher = Dispatcher::new(&stores.tasks, &stores.people, &*doors, &*doors, &run).reporting_to(&*doors);
            let recovered = if first {
                // What a run that was cut short left marked is settled from what became of the Threads (the tasks first, which adopt the Thread of a start that had no answer), and the yes's and the rules
                // that no longer hold are taken back.
                let recovered = dispatcher.restore_with_grants(&stores.grants).is_ok();
                with_handoffs(&stores, &run, &*doors, |handoffs| {
                    handoffs.restore();
                    handoffs.refresh();
                });
                recovered
            } else { true };
            dispatcher.deliver_owed().is_ok() && recovered
        });
        cx.spawn_in(window, async move |this, cx| {
            let restored = work.await;
            this.update_in(cx, |this, window, cx| {
                this.delegate.forget();
                if !restored {
                    // A read or write failed. The next session announcement can retry.
                    this.delegate.restored = false;
                }
                if restored {
                    for task in this.notice_tasks().all().iter().filter(|task| task.queued()) {
                        this.wake_worker(task, window, cx);
                    }
                }
                if first {
                    // Either conversation can arrive during the background read.
                    // A recovered child needs its watcher even if it arrived first.
                    let tasks = this.delegate.stores.tasks.read();
                    let sessions: Vec<_> = this.panes.iter().filter_map(|(id, held)| {
                        let key = held.terminal.entity_id();
                        this.delegate.told.get(&key).map(|one| (*id, one.session.clone()))
                    }).collect();
                    let mut watch = false;
                    for (id, session) in sessions {
                        watch |= this.delegate_relink(&tasks, &session, id, cx);
                        // Recovery can confirm a receipt for a different tab
                        // that finished loading while the store was being read.
                        watch |= this.delegate_restore_later(id, cx);
                    }
                    if watch {
                        this.delegate_watch(window, cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn saved_notice(&self, task: &crate::assistant_tasks::record::Operation) -> Option<(u64, TellJob)> {
        if let Some(job) = stopped_job(task) {
            return Some((task.changed, job));
        }
        if task.phase != Phase::Ended {
            return None;
        }
        let key = task.id.report_key(task.round);
        if !has_receipt(&task.delivery, &self.delegate.run, &self.delegate.shown, &key) {
            return None;
        }
        let report = task.report.as_ref()?;
        if !current_report(task, &report.link) {
            return None;
        }
        let job = TellJob {
            to: task.caller.clone(),
            task: task.id.clone(),
            title: task.title.clone(),
            key,
            kind: report.kind,
            text: report.text.clone(),
            cut: report.cut,
            link: report.link.clone(),
        };
        Some((report.at, job))
    }

    /// Reuse the same receipt checks even for a result older than the replay limit.
    pub(super) fn delegate_visit_result(&mut self, task: &crate::assistant_tasks::record::Operation,
        window: &mut Window, cx: &mut Context<Self>) -> Option<String>
    {
        if let Some((_, job)) = self.saved_notice(task) {
            self.delegate_tell_here(&job, cx).ok()?;
            let parent = self.delegate_parent_of(&task.caller, cx)?;
            let log = self.panes.get(&parent)?.terminal.read(cx).chat()?;
            return standing_reports(log).into_iter().find(|key| key == &job.key
                || key.strip_prefix("delegation/").is_some_and(|keys| keys.split('/').any(|k| k == job.key)));
        }
        // A refused delivery can be retried after an explicit unarchive.
        // Never repeat an uncertain send or let a stale click deliver a newer round.
        if task.phase == Phase::Ended && task.delivery == Delivery::Owed && task.report.is_some() {
            let key = task.id.report_key(task.round);
            let id = task.id.clone();
            let doors = self.delegate_doors(window, cx);
            let (stores, run) = (self.delegate.stores.clone(), self.delegate.run.clone());
            cx.background_executor().spawn(async move {
                let dispatcher = Dispatcher::new(&stores.tasks, &stores.people, &*doors, &*doors, &run).reporting_to(&*doors);
                let _ = dispatcher.deliver_for(&id, Some(&key));
            }).detach();
        }
        None
    }

    /// The results that the records say were told in the Thread of `pane` (`Delivery::Delivered`), the oldest first and no more than `MOST_RESTORED` of the newest: the results of the tasks that its own assistant
    /// handed out from the very conversation that it holds, as the records tie that conversation to the assistant now. A task of another assistant, of another conversation or of another Computer is none of
    /// them, and a second Thread that holds the same conversation has none (the results are told in the first, `delegate_pane_of`). Nothing is written here: the records are only read.
    fn delegate_held(&self, pane: PaneId, cx: &gpui_kit::App) -> Vec<TellJob> {
        let Ok((owner, caller)) = self.delegate_caller(pane, cx) else { return Vec::new() };
        if self.delegate_parent_of(&caller, cx) != Some(pane) {
            return Vec::new();
        }
        let book = self.delegate.stores.tasks.read();
        let people = self.delegate.stores.people.read();
        let Some((holder, binding)) = people.sole_holder_of(&caller.thread) else { return Vec::new() };
        let mut held: Vec<(u64, TellJob)> = book
            .all()
            .iter()
            .filter(|task| task.owner == owner && task.caller == caller
                && crate::assistant_tasks::recover::supervised_by(task, &holder.id, binding))
            .filter_map(|task| self.saved_notice(task))
            .collect();
        held.sort_by_key(|(at, _)| *at);
        let older = held.len().saturating_sub(MOST_RESTORED);
        held.drain(..older);
        held.into_iter().map(|(_, job)| job).collect()
    }

    // These are local rows only. Never send a replay or a sibling recap to a worker.
    fn project_notices(&self, pane: PaneId, cx: &gpui_kit::App) -> Vec<chat::Item> {
        let Ok((owner, caller)) = self.delegate_caller(pane, cx) else { return Vec::new() };
        let people = self.delegate.stores.people.read();
        if self.delegate_parent_from(&caller, &people, cx) != Some(pane) { return Vec::new() }
        let book = self.delegate.stores.tasks.read();
        let now = self.delegate.stores.tasks.now();
        let mut rows = Vec::new();
        for task in book.all().iter().filter(|task| task.caller == caller && task.owner == owner && task.phase == Phase::NeedsAnswer) {
            if self.question_parent(task, &people, cx) != Some(pane) { continue }
            let Some(child) = &task.child else { continue };
            let worker = self.delegate_pane_of(&child.native, &task.executor.agent, cx).unwrap_or_default();
            for (key, said) in task.pending_questions(now) {
                rows.push(chat::Item::Report { pane: worker, name: crate::report::redact(&task.title),
                    state: crate::wire::AgentState::Waiting, said, task_key: Some(key) });
            }
        }
        if let Some(packet) = crate::assistants::handover::sibling_context(&people, &book, &owner, &caller, now) {
            rows.push(chat::Item::Report { pane: 0, name: tr!("Tasks in this Project").to_string(),
                state: crate::wire::AgentState::Done, said: packet.text, task_key: Some(packet.receipt) });
        }
        rows
    }

    /// The Thread of `pane` was told its session again, or was made anew for it: its results are put back when its rows stand still (`delegate_settle_results`). Says whether there is any to wait for.
    pub(super) fn delegate_restore_later(&mut self, pane: PaneId, cx: &gpui_kit::App) -> bool {
        if self.delegate_held(pane, cx).is_empty() && self.project_notices(pane, cx).is_empty() {
            return false;
        }
        self.delegate.settling.retain(|one| one.pane != pane);
        self.delegate.settling.push(Settling { pane, rows: None, looks: 0 });
        true
    }

    /// One look at the Threads that wait for their rows to stand still. A telling of a session has no end of its own (`Engine::window_resend` says the rows one after the other), so a Thread that has some rows and
    /// the same number as at the look before is taken to have been told them all, and gets its results back. A Thread that goes on changing is not waited for beyond `MOST_SETTLING_LOOKS`: it is one that works.
    fn delegate_settle_results(&mut self, cx: &mut Context<Self>) {
        for mut one in std::mem::take(&mut self.delegate.settling) {
            let Some(rows) = self.panes.get(&one.pane).and_then(|found| found.terminal.read(cx).chat().map(|log| log.items.len())) else { continue };
            one.looks += 1;
            if (rows > 0 && one.rows == Some(rows)) || one.looks >= MOST_SETTLING_LOOKS {
                self.delegate_restore_results(one.pane, cx);
            } else {
                one.rows = Some(rows);
                self.delegate.settling.push(one);
            }
        }
    }

    /// Puts back, in the Thread of `pane`, the results that the records say were told in it and that it does not show: a session that is told again from its beginning is the agent's own history, and the rows that
    /// the window made for the Thread were never in it (`ChatLog::put`), so a reconnect or a start of Cursio took every result out. Each is told again as the notice that first told it was, through the same door, so it stands
    /// at the end of the Thread, once, with the line that says what its task changed. A result that the Thread shows is not made again, and a notice that comes late with the key of one that was put back is that row.
    /// Nothing is said aloud of what is put back (`delegate_put_back`). Says how many rows were put.
    fn delegate_restore_results(&mut self, pane: PaneId, cx: &mut Context<Self>) -> usize {
        let held = self.delegate_held(pane, cx);
        let Some(terminal) = self.panes.get(&pane).map(|found| found.terminal.clone()) else { return 0 };
        let Some((replays, mut standing)) = terminal.read(cx).chat().map(|log| (log.replays, standing_reports(log))) else { return 0 };
        let mut put = Vec::new();
        for row in self.project_notices(pane, cx) {
            if let chat::Item::Report { name, state, said, task_key: Some(key), .. } = &row
                && standing.insert(key.clone())
            {
                put.push((name.clone(), *state, said.clone()));
                terminal.update(cx, |terminal, cx| terminal.chat_put(row, cx));
            }
        }
        let tasks = self.notice_tasks();
        for job in held {
            if let Some(task) = tasks.get(&job.task).filter(|task| task.caller == job.to
                && task.id.report_key(task.round) == job.key && matches!(task.delivery, Delivery::Delivered { .. })) {
                self.queue_recap(task, &tasks, true);
            }
            let (state, said) = row_words(job.kind, &job.text, job.cut);
            if standing.contains(&job.key) {
                let _ = self.delegate_tell_here(&job, cx);
                continue;
            }
            // Keep the acknowledgement across a failed restore. Outside
            // settling, only a standing keyed row can suppress insertion.
            if self.delegate_tell_here(&job, cx).is_ok() {
                put.push((job.title.clone(), state, said));
            }
        }
        let count = put.len();
        if count > 0 {
            let marks = self.delegate.put_back.entry(pane).or_insert_with(|| (replays, Vec::new()));
            if marks.0 != replays {
                *marks = (replays, Vec::new());
            }
            marks.1.extend(put);
        }
        count
    }

    /// How many of the rows in the Thread of `pane` that say `said` of `name` in `state` were put back (`delegate_restore_results`) after its session was told for the `replays`th time. They are as old as the
    /// results that they tell, so a conversation that began between the telling and their return, or went on through them, does not take them for news (`voice_helper_news`).
    pub(super) fn delegate_put_back(&self, pane: PaneId, replays: u32, name: &str, state: crate::wire::AgentState, said: &str) -> usize {
        let Some((at, rows)) = self.delegate.put_back.get(&pane) else { return 0 };
        if *at != replays {
            return 0;
        }
        rows.iter().filter(|(was, how, words)| was == name && *how == state && words == said).count()
    }

    /// The Threads of the tasks that the conversation `session` is a part of, as far as they are open here, are tied again, and those that were at work are looked after again. The Thread in `pane` is
    /// either the one that handed work out, and the Threads that did it are its helpers, or the one that did it, and it is a helper of the Thread that handed it out where that is open: whichever of
    /// the two says its conversation first, the other is found when it does. Says whether there are any to look after.
    pub(super) fn delegate_relink(&mut self, tasks: &crate::assistant_tasks::book::Book, session: &str, pane: PaneId, cx: &mut Context<Self>) -> bool {
        // Either side may have opened first. Their agents may even have given the two sides the same id.
        let mine: Vec<(OperationId, u32, Link, bool)> = tasks
            .all()
            .iter()
            .filter_map(|task| {
                let child = task.child.as_ref()?;
                if !task.host.is_empty() || !task.account.is_empty() || (task.caller.thread != session && child.native != session) {
                    return None;
                }
                let link = Link { host: task.host.clone(), agent: task.executor.agent.clone(), thread: child.native.clone() };
                Some((task.id.clone(), task.round, link, matches!(task.phase, Phase::Running | Phase::NeedsAnswer) || task.reason == Some(crate::assistant_tasks::phase::Reason::StopUnproven)))
            })
            .collect();
        let mut watch = false;
        let stores = &self.delegate.stores;
        let people = std::cell::LazyCell::new(|| stores.people.read());
        for (id, round, link, live) in mine {
            let Some(task) = tasks.get(&id) else { continue };
            // A restored watcher must not mirror a different pane's cards
            // while two providers or windows are claiming this session.
            if self.task_worker_session(task) != Some(link.thread.as_str()) {
                continue;
            }
            let Ok(Some(helper)) = self.assistant_holder(&link.thread, &link.agent, cx) else { continue };
            let parent = self.question_parent(task, &people, cx);
            if parent != Some(pane) && helper != pane {
                continue;
            }
            if let Some(parent) = parent {
                self.session.note_parent_pane(helper, parent);
                self.delegate.forget();
            }
            if live {
                let key = id.report_key(round);
                self.delegate.live.retain(|one| one.op != id || (!one.ended && one.pane == helper && one.report_key == key));
            }
            if live && !self.delegate.live.iter().any(|one| one.op == id) {
                self.delegate.live.push(Live { report_key: id.report_key(round), op: id.clone(), pane: helper, link, worked: false, asked: questions::Watch::reattached(task.phase == Phase::NeedsAnswer), ended: false });
                watch = true;
            }
        }
        watch
    }
}

/// What a Thread that was begun said of itself.
enum DelegateEvent {
    #[cfg(test)]
    Asked { request: String, words: String },
    Card { id: OperationId, key: String, pane: PaneId, card: Vec<questions::Pending> },
    Ended { key: String, how: Ending, words: String },
}

/// A thing that goes along, as the Thread draws it.
fn delegate_piece(item: &Piece) -> DelegatePiece {
    DelegatePiece { id: item.id.clone(), kind: item.kind, label: item.label.clone(), lines: lines_of(&item.text), out: item.out }
}

// What the card of an assistant's background work asks of the triggers and the tasks (`assistant_notes_background.rs`).
pub(super) mod wake;
mod carry;
mod delivery;
mod executor;
#[path = "assistant_persona/task.rs"]
mod personality;
mod evidence;
mod last_turn;
mod questions;
mod ship;
mod recap;
mod stop_all;

impl Workspace {
    fn run_stop_plan(&mut self, owner: AssistantId, project: ProjectId, plan: stop_all::ConfirmStopAll,
        window: &mut Window, cx: &mut Context<Self>) {
        let pending = self.pending_work(&owner, &project, cx);
        let doors = self.delegate_doors(window, cx);
        let bridge = self.delegate.bridge.clone();
        let (stores, run) = (self.delegate.stores.clone(), self.delegate.run.clone());
        let work = cx.background_executor().spawn(async move {
            let dispatcher = Dispatcher::new(&stores.tasks, &stores.people, &*doors, &*doors, &run).reporting_to(&*doors);
            let mut pending = pending.ok()?;
            let (cancelled, results) = plan.answer(true, &dispatcher, &mut pending, |work| {
                if work.turns.is_empty() && work.recaps.is_empty() { return true }
                bridge.is_some_and(|bridge| matches!(bridge.ask(WINDOW_WAIT, |back| Job::Cancel(owner, project, work, back)), Some(Ok(true))))
            }).ok()??;
            Some(cancelled && results.iter().all(|r| r.reply.is_ok() && r.recorded.is_ok()))
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = work.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.delegate.forget();
                this.delegate_watch(window, cx);
                let message = match result {
                    None => tr!("Review the current tasks and try again"),
                    Some(false) => tr!("Some tasks could not be stopped"),
                    Some(true) => tr!("Stop requested"),
                };
                this.say_plain_here(message.to_string(), cx);
                cx.notify();
            });
        }).detach();
    }
}
#[cfg(all(test, feature = "offscreen"))]
mod tests;

impl Workspace {
    pub(super) fn access_withdraw_orphans(&self) {
        with_handoffs(&self.delegate.stores, &self.delegate.run, &Idle, |handoffs| handoffs.withdraw_orphans());
        self.delegate.forget();
    }
}

impl Workspace {
    /// Quick entry can reach a busy worker before its engine is ready.
    /// Keep plain text for a read-only turn. Attachments stay with the composer.
    pub(super) fn queue_worker_message(&self, pane: PaneId, text: &str, cx: &gpui_kit::App) -> Result<bool, String> {
        use crate::assistant_tasks::steer::FollowUp;
        let Some(terminal) = self.panes.get(&pane).map(|p| p.terminal.read(cx)) else { return Ok(false) };
        let Some(id) = terminal.assistant_worker.as_ref() else { return Ok(false) };
        let stores = &self.delegate.stores;
        let tasks = stores.tasks.read();
        let unavailable = || tr!("This task is unavailable").to_string();
        let task = tasks.get(id).ok_or_else(unavailable)?;
        if task.access != Access::Read { return Ok(false) }
        if task.caller.binding.is_none() || task.child.is_none() || !self.question_worker(task, pane, false, cx)
            || !super::assistant_toolbox::worker::current(task, &stores.people.read()) {
            return Err(unavailable());
        }
        let cover = crate::assistant_grants::authority::Covering { grants: &stores.grants, people: &stores.people };
        let door = Dispatcher::new(&stores.tasks, &stores.people, &Idle, &Idle, &self.delegate.run).granting(&cover);
        let ask = FollowUp { id, by: Actor::Person, press: &crate::assistant_tasks::id::run_token(), text };
        door.queue_follow_up(&ask, &self.delegate_where(&task.owner).here()).map_err(|why| why.to_string())?;
        self.delegate.forget();
        Ok(true)
    }

    fn wake_worker(&mut self, task: &crate::assistant_tasks::record::Operation, window: &mut Window, cx: &mut Context<Self>) {
        if !task.queued() || task.access != Access::Read || task.phase != Phase::Ended || task.caller.binding.is_none()
            || !task.account.is_empty() || !task.host.is_empty() || task.owes_delivery() { return }
        let Some(child) = &task.child else { return };
        let Ok(Some(pane)) = self.assistant_holder(&child.native, &task.executor.agent, cx) else { return };
        if !self.question_worker(task, pane, true, cx) { return }
        let place = self.delegate_where(&task.owner);
        let doors = self.delegate_doors(window, cx);
        let (stores, run, id, native) = (self.delegate.stores.clone(), self.delegate.run.clone(), task.id.clone(), child.native.clone());
        cx.spawn_in(window, async move |this, cx| {
            let sent = cx.background_executor().spawn(async move {
                let cover = crate::assistant_grants::authority::Covering { grants: &stores.grants, people: &stores.people };
                Dispatcher::new(&stores.tasks, &stores.people, &*doors, &*doors, &run).granting(&cover).metered(&*doors)
                    .wake_queued(&id, &place.here(), false)
            }).await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.delegate.forget();
                if matches!(sent, Ok(Some(crate::assistant_tasks::steer::Followed::Sent { .. }))) {
                    if this.delegate_relink(&this.notice_tasks(), &native, pane, cx) { this.delegate_watch(window, cx); }
                } else if let Err(why) = sent {
                    this.say_here(why.to_string(), true, cx);
                }
            });
        }).detach();
    }

    fn queued_turn(&self, id: OperationId, key: String, native: String, message: String,
        back: SyncSender<Result<Started, Failed>>, cx: &gpui_kit::App) -> Option<Starting> {
        use super::assistant_toolbox::worker;
        let tasks = self.notice_tasks();
        let task = tasks.get(&id)?.clone();
        let pane = self.assistant_holder(&native, &task.executor.agent, cx).ok()??;
        if task.access != Access::Read || task.phase != Phase::Ended || !self.question_worker(&task, pane, true, cx)
            || !task.follows.iter().any(|f| f.key == key && f.run == self.delegate.run && f.text.as_deref() == Some(&message)
                && f.state == crate::assistant_tasks::record::FollowState::Claimed) { return None }
        let log = self.panes.get(&pane)?.terminal.read(cx).chat()?;
        let after = Some((log.items.len(), log.replays));
        let agent = task.executor.agent.clone();
        let check = move |this: &Workspace, terminal: &crate::terminal::Terminal| {
            let stores = &this.delegate.stores;
            let tasks = stores.tasks.read();
            let people = stores.people.read();
            if tasks.get(&task.id) != Some(&task) || terminal.session() != Some(native.as_str())
                || terminal.assistant_worker.as_ref() != Some(&task.id) || Self::assistant_provider(terminal) != Some(&task.executor.agent)
                || !worker::current(&task, &people) || !worker::exclusive(&task, &native, &people, &tasks)
                || !worker::model_matches(terminal, task.executor.model.as_deref())
                || !worker::authorized(&task, &people, &stores.grants, None)
                || !terminal.chat().is_some_and(|log| log.working.is_none() && log.asked().is_none()
                    && log.folder().is_some_and(|cwd| worker::location(&task, &cwd))) {
                return Err(tr!("This task is unavailable").to_string());
            }
            this.recheck_executor(&task.owner, &task.executor)
        };
        Some(Starting { id, key, agent, pane, after, brief: delivery::Brief::new(message), check: Box::new(check), back, since: Instant::now() })
    }
}

/// A synchronous door cannot wait on the window's normal job pump. Service
/// only the stop claim for this request, on the window that received it.
struct DirectStop(std::sync::mpsc::Sender<(StopJob, SyncSender<Result<(), Failed>>)>);

impl Starter for DirectStop {
    fn computer(&self) -> &str { "" }
    fn start(&self, request: &StartRequest<'_>) -> Result<Started, Failed> { Idle.start(request) }
    fn stop(&self, request: &StopRequest<'_>) -> Result<(), Failed> {
        let (back, reply) = sync_channel(1);
        let job = StopJob { id: request.id.clone(), key: request.key.into(), host: request.host.into(),
            account: request.account.into(), agent: request.agent.into(), native: request.native.into() };
        self.0.send((job, back)).map_err(|_| Failed::Nothing(tr!("The window is closed").to_string()))?;
        reply.recv().unwrap_or_else(|_| Err(Failed::Unknown(tr!("The window is closed").to_string())))
    }
}

fn peer_failure(why: crate::assistants::routing::PeerFailure) -> String {
    use crate::assistants::routing::PeerFailure::*;
    let choose = tr!("Choose an assistant from the list");
    match why {
        Missing => format!("{} · {choose}", tr!("There is no such assistant: it may have been let go of")),
        Paused => format!("{} · {}", tr!("This assistant is paused"), tr!("Resume bot")),
        Project => format!("{} · {choose}", tr!("The assistant is not allowed in that Project")),
        Ambiguous => tr!("Several assistants match. Mention one to choose.").to_owned(),
        InvalidPath => tr!("Use paths relative to the Project.").to_owned(),
        NoOwner => format!("{} · {choose}", tr!("No matches")),
        SelfRequest => format!("{} · {choose}", tr!("This Thread")),
    }
}

impl Workspace {
    /// Opening a peer is a separate user action. Never carry the brief into
    /// the new Thread or retry a proposal under a newly created binding.
    fn offer_peer_thread(&mut self, pane: PaneId, live: &crate::assistant_hand::Scope,
        peer: &crate::assistants::record::Assistant, window: &mut Window, cx: &mut Context<Self>) -> String
    {
        use gpui_kit::{PromptButton, PromptLevel};
        let title = tr_f!("Open {name}", name = crate::report::redact(&peer.name));
        let detail = tr!("Open the assistant’s Thread and try again");
        if !self.delegate.opening_peer && self.tabs.get(self.active).is_some_and(|tab| tab.focused == pane) {
            let answer = window.prompt(PromptLevel::Info, &title, Some(detail),
                &[PromptButton::cancel(tr!("Dismiss")), PromptButton::new(tr!("Open Thread"))], cx);
            self.delegate.opening_peer = true;
            let (source, id, revision) = (live.clone(), peer.id.clone(), peer.revision);
            cx.spawn_in(window, async move |this, cx| {
                let open = matches!(answer.await, Ok(1));
                let _ = this.update_in(cx, |this, window, cx| {
                    this.delegate.opening_peer = false;
                    if !open { return }
                    let people = this.delegate.stores.people.inspect();
                    if this.hand_scope(pane, cx).as_ref() != Some(&source)
                        || crate::assistant_availability::paused(id.as_str())
                        || !people.get(&id).is_some_and(|one| one.is_active() && one.revision == revision
                            && one.host.is_empty() && one.bound_folder(&source.project).is_some())
                    {
                        this.say_here_error(tr!("The Project changed. Choose the assistant again.").into(), cx);
                        return;
                    }
                    let act = this.assistant_act_in(id.as_str(), Some(&source.project), cx);
                    this.assistant_do(act, window, cx);
                });
            }).detach();
        }
        format!("{title} · {detail}")
    }

    pub(crate) fn answer_assistant_extra(&mut self, body: &str, window: &mut Window, cx: &mut Context<Self>) -> String {
        use crate::assistant_cmd::extra::{Action, Envelope};
        use crate::assistant_memory::store::Memory;
        use super::assistant_offer_card::Card;
        let denied = tr!("This task is unavailable");
        let mut directed = None;
        let result = (|| -> Result<serde_json::Value, String> {
            let envelope: Envelope = serde_json::from_str(body).map_err(|_| denied)?;
            let live = self.hand_scope(envelope.pane, cx).ok_or(tr!("Open the assistant’s Thread again"))?;
            let (owner, caller) = self.delegate_caller(envelope.pane, cx)?;
            if owner != live.assistant { return Err(tr!("This request belongs to another assistant or Thread").into()) }
            let stores = self.delegate.stores.clone();
            let run = self.delegate.run.clone();
            let place = self.delegate_where(&owner);
            let cover = crate::assistant_grants::authority::Covering { grants: &stores.grants, people: &stores.people };
            let memory = Memory::here();
            let mut answer = if let Action::AskPeer { peer, path, brief, press } = &envelope.action {
                let people = stores.people.inspect();
                let root = envelope.authorize(&live, &caller, &people).map_err(|why| {
                    if why == "assistant unavailable in this Thread" { tr!("Open the assistant’s Thread again").to_owned() }
                    else { why }
                })?;
                directed = Some(envelope.pane);
                // Pin the unique Project owner before asking the dispatcher to
                // check the roster, binding, retry key and chain again.
                let one = crate::assistants::routing::directed(people.all(), &owner, &live.project, &root,
                    peer.as_deref(), path.as_deref()).map_err(peer_failure)?;
                let resolved = Envelope { pane: envelope.pane, target: envelope.target.clone(), action: Action::AskPeer {
                    peer: Some(one.id.to_string()), path: None, brief: brief.clone(), press: press.clone(),
                } };
                let Some(binding) = people.binding_of(&one.id, Part::Talks, &live.project)
                    .filter(|binding| binding.conversation.is_some()) else {
                    return Err(self.offer_peer_thread(envelope.pane, &live, one, window, cx));
                };
                let door = Dispatcher::new(&stores.tasks, &stores.people, &Idle, &Idle, &run).granting(&cover);
                let peer = resolved.ask_peer(&live, &caller, &door).map_err(|why| {
                    if why == "assistant unavailable in this Thread" { tr!("Review the current tasks and try again").to_owned() }
                    else { why }
                })?;
                let changed = tr!("The Project changed. Choose the assistant again.");
                if peer.target.assistant != one.id || peer.target.binding != binding.id || peer.root != root {
                    return Err(changed.into())
                }
                let Some(pane) = self.delegate_pane_of(&peer.thread, &peer.agent, cx) else {
                    return Err(self.offer_peer_thread(envelope.pane, &live, one, window, cx));
                };
                let scope = self.hand_scope(pane, cx).ok_or(tr!("Open the assistant’s Thread again"))?;
                let (_, recipient) = self.delegate_caller(pane, cx)?;
                if scope.project != live.project || scope.assistant != one.id {
                    return Err(changed.into())
                }
                if !["assistant_hand", "assistant_ask_peer"].iter().all(|tool| scope.offered.iter().any(|name| name == *tool)) {
                    return Err(format!("{} · {} · {}", tr!("Hand over"), tr!("Unavailable here"),
                        tr!("Open Settings from the assistant’s sidebar menu")))
                }
                // Validate both ends of the handoff. Only the peer's own bound
                // Thread can host its approval card and receive the result.
                let check = Envelope { pane, target: peer.target, action: envelope.action.clone() };
                let current = stores.people.inspect();
                if check.authorize(&scope, &recipient, &current).map_err(|_| changed)? != peer.root
                    || envelope.authorize(&live, &caller, &current).map_err(|_| changed)? != peer.root
                    || current.get(&one.id) != Some(one) {
                    return Err(changed.into())
                }
                let proposal = Proposal {
                    title: tr_f!("from {from}", from = peer.sender),
                    statement: peer.brief, passages: Vec::new(), files: Vec::new(),
                    access: Access::Read, folder: Some(peer.root), press: Some(peer.key),
                    spoken: self.asked_by_voice(envelope.pane, cx) || self.asked_by_voice(pane, cx),
                };
                let (task, state) = match self.propose_for_turn(envelope.pane, pane, proposal, window, cx)? {
                    Proposed::Asked { op } => (op, "awaiting_user"),
                    Proposed::Begun { op } => (op, "submitted"),
                };
                if let Some(chat) = self.panes.get(&envelope.pane).and_then(|p| p.chat.as_ref()) {
                    chat.update(cx, |_, cx| cx.notify());
                }
                serde_json::json!({"peer":scope.assistant,"task":task,"state":state})
            } else if matches!(envelope.action, Action::Stop { .. }) {
                std::thread::scope(|scope| {
                    let (send, receive) = std::sync::mpsc::channel();
                    let args = (&stores, &run, &cover, &envelope, &live, &caller, &place, &memory);
                    let worker = scope.spawn(move || {
                        let (stores, run, cover, envelope, live, caller, place, memory) = args;
                        let starter = DirectStop(send);
                        let door = Dispatcher::new(&stores.tasks, &stores.people, &starter, &Idle, run).granting(cover);
                        envelope.handle(live, caller, &door, &place.here(), memory, |_, _, _| Err(denied.into()))
                    });
                    for (job, back) in receive {
                        let _ = back.send(self.delegate_stop_here(&job, cx));
                    }
                    worker.join().map_err(|_| denied)?
                })?
            } else {
                let door = Dispatcher::new(&stores.tasks, &stores.people, &Idle, &Idle, &run).granting(&cover);
                envelope.handle(&live, &caller, &door, &place.here(), &memory, |target, project, offer| {
                    let card = Card::present(&crate::config::data_dir(), target, project, offer)?;
                    let receipt = card.receipt();
                    self.show_assistant_offer(envelope.pane, card, window, cx)?;
                    Ok(receipt)
                })?
            };
            self.delegate.forget();
            if let Action::Follow { task, .. } | Action::Stop { task } = &envelope.action
                && let Some(op) = stores.tasks.read().get(task)
            {
                use crate::assistants::routing::RouteDecision;
                match self.route_task_paths(op) {
                    Some(RouteDecision::Matched(owner)) => answer["route"] = serde_json::json!(owner),
                    Some(RouteDecision::Ambiguous(ids)) => answer["route_ambiguity"] = serde_json::json!(ids),
                    Some(RouteDecision::None) => answer["route_unavailable"] = serde_json::json!(true),
                    None => {}
                }
                if matches!(envelope.action, Action::Follow { .. }) { self.wake_worker(op, window, cx); }
                else { self.settle_single_request(op, window, cx); }
                self.delegate_watch(window, cx);
            }
            cx.notify();
            Ok(answer)
        })();
        if let (Some(pane), Err(why)) = (directed, &result) {
            self.say_error(pane, tr_f!("Nothing is handed over: {why}", why = crate::report::redact(why)), cx);
        }
        serde_json::to_string(&result).unwrap_or_else(|_| String::from(r#"{"Err":"invalid_response"}"#)) + "\n"
    }

    /// Keep a bound call on its original Thread. File ownership is a hint only.
    fn route_task_paths(&self, task: &Operation) -> Option<crate::assistants::routing::RouteDecision> {
        let grants = self.delegate.stores.grants.read();
        let grant = grants.grant(&GrantId::parse(task.grant.as_deref()?)?)?;
        if grant.operation != task.id || grant.project != task.project || grant.owner != task.owner { return None }
        let paths = if let Some(preview) = &grant.shown {
            preview.files().iter().map(|file| file.path.as_str()).collect::<Vec<_>>()
        } else {
            self.delegate.extras.get(task.id.as_str())?.items.iter()
                .filter(|item| !item.out && matches!(item.kind, DelegateKind::File)).map(|item| item.label.as_str()).collect()
        };
        if paths.is_empty() { return None }
        let people = self.delegate.stores.people.read();
        Some(crate::assistants::routing::route_paths(people.active(), &task.project, &paths))
    }
}

fn retry_press(id: &OperationId, phase: Phase, outcome: Option<crate::assistant_tasks::phase::Outcome>, press: &str) -> Option<(String, String)> {
    use crate::assistant_tasks::phase::Outcome;
    if !matches!((phase, outcome),
        (Phase::Interrupted, None) | (Phase::Ended, Some(Outcome::Failed | Outcome::Stopped))) { return None }
    let gate = format!("reissue-{id}");
    // Preserve the full peer ancestry and the key length limit across retries.
    let next = if let Some(key) = press.strip_prefix("peer:") {
        let (chain, _) = key.split_once(':')?;
        format!("peer:{chain}:{}", &crate::sha256::hex(gate.as_bytes())[..32])
    } else { gate.clone() };
    Some((gate, next))
}

#[cfg(test)]
#[test]
fn restart_retry_addresses_one_fresh_proposal_only_for_a_dead_task() {
    use crate::assistant_tasks::phase::Outcome;
    let id = OperationId::fresh(|_| false).unwrap();
    let retry = |phase, outcome| retry_press(&id, phase, outcome, "request");
    let next = retry(Phase::Ended, Some(Outcome::Failed)).unwrap();
    assert_ne!(next.1, "request");
    let peer = retry_press(&id, Phase::Ended, Some(Outcome::Failed), "peer:origin:original").unwrap();
    assert_eq!(peer.0, next.0);
    assert!(peer.1.starts_with("peer:origin:"));
    assert_ne!(peer.1, "peer:origin:original");
    assert_eq!(retry(Phase::Interrupted, None), Some(next));
    assert_eq!(retry(Phase::Uncertain, None), None);
    assert_eq!(retry(Phase::Running, None), None);
    assert_eq!(retry(Phase::Ended, Some(Outcome::Done)), None);
}

//! The assignments on the disk: new work that a Manager handed out with `--anywhere`, each in one state at a time, and the steps that move it from one to the next.
//!
//! What is promised, and what keeps it:
//! - An assignment has a stable id, which is also the key of its start (`--idem`). A Manager that asks again with its own key is given the assignment it made, in whatever state it is in,
//!   and never a second one; the id of such an assignment is made from the key, so it is the same one after a restart that lost the file.
//! - Every step is made under the turn to change the file (`install::hold_for`, shared by every program of Cursio on this Computer), on the newest copy, and is written whole or not at all. A
//!   step that finds the assignment somewhere else than it expects does nothing, so of two programs that reserve the same place one takes it, and of two that send, one sends.
//! - A start is written down as sent BEFORE it is made. A program that dies in between leaves `Sent`, which is held for the person once `ACK_WAIT` has passed (`Unknown`) and is never sent
//!   again: the Computer may have made it, and sending it a second time could make a second one. A program that dies before leaves `Reserved`, whose lease runs out and which goes back to
//!   waiting, because nothing was sent. A program that is only slow, and hears a refusal after that hold, ends the assignment as refused and frees its place (`result`): a refusal says that nothing began.
//! - A place is counted for as long as an assignment may be using it: reserved, sent, started and not known to be over, or held for the person (`Unknown`). A Computer that does not say how its
//!   panes stand keeps every started worker counted.
//! - What a Computer said of its Threads at work is true of the moment it was asked: a place held, a start on its way, or a worker that began after that look is counted with it (`judged`), so
//!   that two requests that come together do not both take the last place of a Computer that is at its limit. So is a worker that began before the look and whose program has not taken its
//!   place yet: it is counted until the Computer says more Threads at work than it did when the worker was placed (`Assignment::counted`), and at most for `SHOWS_WITHIN`.
//! - A file of a newer build, or one that cannot be read, is left as it is and nothing is written over it.

use super::drive::Sent;
use super::facts::{Facts, Need, Standing};
use super::judge::{Allowance, Target, Verdict, Why, judge};
use super::relay::Relay;
use super::{ACK_WAIT, KEPT, LEASE, OVER_KEPT, SHOWS_WITHIN, WAIT_MOST};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// What this build writes, and the newest that it reads.
pub const VERSION: u32 = 1;

/// The longest that the file is read, and written: far more than `KEPT` assignments of `MOST_PROMPT` need.
const READ_AT_MOST: u64 = 16 * 1024 * 1024;

/// The most bytes of a first prompt that an assignment keeps. A longer one is refused at the request, never cut: work that was changed on its way is not the work that was asked for.
pub const MOST_PROMPT: usize = 64 * 1024;

const FOLDER: &str = "dispatch";
const NAME: &str = "assignments.json";

/// Why each Computer does not take an assignment (`None` is this Computer), in the order that they were looked at.
type Refusals = Vec<(Option<String>, Why)>;

/// The Computer that was chosen (`None` is this Computer), the folder to start in there, and how many Threads were counted at work there when it was chosen (`Assignment::counted`).
type Pick = Option<(Option<String>, Option<String>, Option<u32>)>;

/// Where the file lies under `data`: in a folder of its own, so that the turn to change it is on a folder that holds nothing else.
pub fn place_in(data: &Path) -> PathBuf {
    data.join(FOLDER).join(NAME)
}

/// Where the file lies for this person on this Computer.
pub fn place() -> PathBuf {
    place_in(&crate::config::data_dir())
}

/// What the new work is, apart from where it goes: what a start is made from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Order {
    /// What starts the agent, word by word as `agent start` was given it after `--` (`["claude"]`, `["omp", "--x"]`); empty is the usual agent of a Thread.
    pub words: Vec<String>,
    pub name: Option<String>,
    /// Its first work, as its first turn.
    pub prompt: Option<String>,
    pub model: Option<String>,
    /// When it wakes the Manager (`end`, `stuck`, `off`), as `agent start --notify` says it.
    pub notify: Option<String>,
    /// `--same-folder`: kept in the folder and not in a Worktree of its own.
    pub same_folder: bool,
    /// `--terminal`: the agent runs in the pane's own screen and not as a Thread.
    #[serde(default)]
    pub terminal: bool,
    /// The project folder on this Computer that the Manager works in.
    pub folder: String,
}

impl Order {
    /// Whether the program of the worker takes a place among its Computer's Threads at work as it begins, so that the Computer comes to count it before any turn: a Thread that is started with a first
    /// message does (`acp::places::Places::for_a_launch`). One with none rests until a turn begins, and an agent that runs in the pane's own screen is no Thread: neither is waited for.
    pub fn takes_a_place_at_launch(&self) -> bool {
        !self.terminal && self.prompt.as_deref().is_some_and(|prompt| !prompt.trim().is_empty())
    }
}

/// A request for a place for new work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// The pane of the Manager that asks; 0 for none.
    pub manager: u32,
    /// The key that the Manager gave (`--idem`): the same key asks for the same assignment.
    pub key: Option<String>,
    pub need: Need,
    pub order: Order,
}

/// Where an assignment stands. Each state says what has been done and what may be done next, and never more.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum State {
    /// No Computer fits now. `Assignment::reasons` says why not, one for each.
    Waiting,
    /// A place is held on `computer` (none: this one) until `until`. Nothing has been sent.
    Reserved { computer: Option<String>, folder: Option<String>, until: u64 },
    /// The start was written down as sent at `at` and no answer is known yet.
    Sent { computer: Option<String>, folder: Option<String>, at: u64 },
    /// It began, as pane `pane` of `computer`.
    Started { computer: Option<String>, pane: u32, at: u64 },
    /// It began and is over: its pane is gone, or its agent is done. Its place is free.
    Over { computer: Option<String>, pane: u32, at: u64 },
    /// It will not be sent, and why: every Computer has a reason that waiting does not change, the Computer refused the start, or it waited too long.
    Refused { why: String },
    /// The person or the Manager took it back before it was sent.
    Cancelled { at: u64 },
    /// A start was sent and what became of it cannot be told: it may be running on `computer`. It is held for the person and is never sent again.
    Unknown { computer: Option<String>, why: String, at: u64 },
}

impl State {
    /// Whether it is finished with one way or the other, and takes no place.
    pub fn is_over(&self) -> bool {
        matches!(self, State::Over { .. } | State::Refused { .. } | State::Cancelled { .. })
    }

    /// Whether something is still to be done for it: it waits for a place, a place is held for it, or its start is not answered yet.
    pub fn in_flight(&self) -> bool {
        matches!(self, State::Waiting | State::Reserved { .. } | State::Sent { .. })
    }

    /// The Computer whose place it takes, when it takes one (`Some(None)` is this Computer).
    pub fn place(&self) -> Option<Option<&str>> {
        match self {
            State::Reserved { computer, .. } | State::Sent { computer, .. } | State::Started { computer, .. } | State::Unknown { computer, .. } => Some(computer.as_deref()),
            State::Waiting | State::Over { .. } | State::Refused { .. } | State::Cancelled { .. } => None,
        }
    }
}

/// One assignment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Assignment {
    /// Its stable id: `dsp-` and twelve hexadecimal digits. It is the key of the start on the other Computer.
    pub id: String,
    pub manager: u32,
    /// The Manager's own key, when it gave one.
    pub key: Option<String>,
    pub made: u64,
    /// When its state last changed.
    pub updated: u64,
    pub need: Need,
    pub order: Order,
    pub state: State,
    /// Why each Computer did not fit at the last look (`None` is this Computer). Empty once it is placed.
    pub reasons: Vec<(Option<String>, Why)>,
    /// When it was last looked at for a place.
    pub looked: u64,
    /// What is followed of a worker that began on another Computer, and what its Manager has been told of it (`relay`); none for any other work, and for what an older ledger holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<Relay>,
    /// The run of this Computer's session server that the Manager was a pane of when it asked (`drive::request`). A pane's number is its own only within one run, and a server that was started
    /// again gives the numbers to other panes, so work of an earlier run is not for the pane that has the number now (`Ledger::let_go_of_stale`, and `is_of` for what a Manager or a caller may
    /// find). None where the server could not be asked, and for what an older ledger holds: that goes by the number alone, as it always did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manager_server: Option<u64>,
    /// How many Threads were counted at work on its Computer, the workers of this ledger that were on their way there included, when the place for it was chosen (`Ledger::reserve`, and again by
    /// `Ledger::recheck`). The program of its Thread takes a place a while after its pane began, and a Computer that says no more than this has not shown that place yet (`Ledger::unseen_on`). Kept
    /// only for a worker that takes a place as it begins (`Order::takes_a_place_at_launch`), and let go of once a look shows the place (`Ledger::note_shown`): what the Computer says is counted
    /// once. It means something only while the worker is started. None for every other worker, and for what an older ledger holds, which is counted as it always was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counted: Option<u32>,
}

/// Whether a Manager that asked in the run `then` of the session server may be the Manager of the same number in the run `now`: not where both runs are known and differ, for the session server that
/// was started again gives the numbers to other panes. Where either is not known (an older ledger, a server that could not be asked) the number alone decides: not knowing is not another run.
pub fn same_run(then: Option<u64>, now: Option<u64>) -> bool {
    then.zip(now).is_none_or(|(then, now)| then == now)
}

/// Whether `a` and `b` are the same Computer (none: this Computer). The settings find a machine however its name is written in capitals (`Config::machine`), so the ledger counts, holds and lets go
/// of places by it the same way: a Computer that the person wrote with other capitals is the machine that it was, with the workers that it already has, and not a new one with a limit of its own.
pub fn same_computer(a: Option<&str>, b: Option<&str>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.trim().eq_ignore_ascii_case(b.trim()),
        _ => false,
    }
}

impl Assignment {
    /// Whether the Manager that asked was a pane of an earlier run of the session server than `run`, which is there now.
    pub fn of_an_earlier_run(&self, run: u64) -> bool {
        self.manager != 0 && !same_run(self.manager_server, Some(run))
    }

    /// Whether the Manager that asked is the pane `pane` of the run `run` that is there now: the same number, and, where both say which run, the same run (`same_run`).
    pub fn is_of(&self, pane: u32, run: Option<u64>) -> bool {
        self.manager == pane && same_run(self.manager_server, run)
    }

    /// Whether `other` was handed out by the same Manager: the same number and the same run (`same_run`), so that what is not known to be another Manager's is counted as this one's.
    fn is_of_the_manager_of(&self, other: &Assignment) -> bool {
        self.manager == other.manager && same_run(self.manager_server, other.manager_server)
    }

    /// Whether a caller may look at it and take it back: a person's shell (`pane` none) may for every assignment, and an agent's pane (its number, and the run of the session server that it is in, as far as
    /// that is known) only for the work that its own pane handed out (`is_of`).
    pub fn is_for(&self, pane: Option<u32>, run: Option<u64>) -> bool {
        pane.is_none_or(|pane| self.is_of(pane, run))
    }

    /// Whether this worker, which began at `at`, before `facts` was asked, may still be on its way to the place that its Computer will count it by: until a look says more Threads at work than
    /// `counted`, nothing says its program has taken one. A bound and not a measure: only for `SHOWS_WITHIN` from the answer to its start, so that a place that never shows is not kept back for ever.
    fn may_still_show(&self, at: u64, facts: &Facts, now: u64) -> bool {
        self.counted.is_some_and(|counted| now.saturating_sub(at) <= SHOWS_WITHIN && facts.working.is_some_and(|working| working <= counted))
    }
}

/// Why work of an earlier run of the session server is let go of: its Manager's number is another pane's now.
pub const EARLIER_RUN: &str = "the Manager that asked for it was in a session that ended (the session server was started again)";

/// Why a start that was made is held for the person: the session server was started again while it was made, so the worker may be a child of the pane that has its Manager's number now.
pub const RESTARTED_DURING_START: &str = "the session server was started again while the start was made, so the worker may be a child of another Manager's pane";

/// Why a start that was written down as sent, with no answer written after it, is held for the person once `ACK_WAIT` has passed (`Ledger::hold_unanswered`). It is also the one hold that the program
/// that made the start may still answer, when it was only slow to hear (`Ledger::result`): a start that is held because its answer said it was lost has had its one answer.
pub const UNANSWERED: &str = "the start was written down as sent and no answer was written: the program that made it ended before it heard";

/// What a step of the ledger could not do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The disk said no: the words of `io_words::why`.
    Disk(String),
    /// A newer build wrote the file (this is its version): it is left as it is until that build is back.
    Newer(u64),
    /// The file could not be read as a ledger and is left as it is (the words say why).
    Unreadable(String),
    /// Another program had the turn to change the file for too long.
    Busy,
    /// No assignment has this id.
    Unknown(String),
    /// The key was used for another command (the id is of the first).
    KeyUsed(String),
    /// The ledger holds as many assignments that are not over as it keeps.
    Full,
    /// The person allowed no Computer for new work, so `anywhere` has nothing to choose from.
    NoneAllowed,
    /// The first prompt is longer than an assignment keeps.
    TooLong,
    /// It cannot be taken back where it stands (`state`: how it stands, in words).
    Cannot { id: String, state: String },
}

/// The assignments, as the file holds them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger {
    #[serde(default)]
    pub items: Vec<Assignment>,
}

/// What a decision needs to know besides the ledger.
pub struct Inputs<'a> {
    pub now: u64,
    /// The Computers the person allowed, as the config says it now.
    pub allowed: &'a [Allowance],
    /// What each said.
    pub looks: &'a Looks,
    /// How many workers one Manager may have at work (`orchestration.max_children`).
    pub cap: u32,
    /// How many of the Manager's workers are at work that the ledger does not hold (the ones on this Computer that were started the usual way).
    pub elsewhere: u32,
}

/// What each Computer said of itself, as a decision holds it.
#[derive(Clone, Debug, Default)]
pub struct Looks {
    pub here: Option<Facts>,
    pub there: BTreeMap<String, Facts>,
}

impl Looks {
    /// What `computer` said (none: this Computer), if it was asked.
    pub fn of(&self, computer: Option<&str>) -> Option<&Facts> {
        match computer {
            None => self.here.as_ref(),
            Some(name) => self.there.get(name),
        }
    }
}

/// What reserving a place for an assignment came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reserved {
    /// No assignment has the id.
    Gone,
    /// It was not waiting, so nothing was done: it stands as this says.
    NotWaiting(State),
    /// The place is held until the lease runs out.
    Took { computer: Option<String>, folder: Option<String> },
    /// No Computer fits now, and at least one may later: it goes on waiting.
    Waits,
    /// Every Computer has a reason that waiting does not change: it is refused.
    Refused,
}

/// What looking again at a place that is held came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rechecked {
    Gone,
    /// It is not held for the caller any more (taken back, let go of by its lease, or held by another pass on another Computer by now): nothing is sent.
    NotReserved(State),
    /// It still fits.
    Fits { computer: Option<String>, folder: Option<String> },
    /// It does not any more: the place is let go of and the assignment waits again.
    Released,
}

/// What the start of an assignment is made from, once it is written down as sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sending {
    pub id: String,
    pub computer: Option<String>,
    pub folder: Option<String>,
    pub manager: u32,
    pub order: Order,
}

impl Ledger {
    pub fn get(&self, id: &str) -> Option<&Assignment> {
        self.items.iter().find(|item| item.id == id)
    }

    fn at(&self, id: &str) -> Option<usize> {
        self.items.iter().position(|item| item.id == id)
    }

    /// The assignment that the Manager `manager` of the run `run` of the session server made with `key`, if it did (`Assignment::is_of`): a key is the Manager's own, and the pane that has its number
    /// in a later run is not that Manager, so what an earlier one asked for is never handed to it as its answer.
    pub fn by_key(&self, manager: u32, run: Option<u64>, key: &str) -> Option<&Assignment> {
        self.items.iter().find(|item| item.is_of(manager, run) && item.key.as_deref() == Some(key))
    }

    /// How many places on `computer` (none: this Computer) assignments are using, `apart` excepted: the same Computer however its name is written in capitals (`same_computer`).
    pub fn ours_on(&self, computer: Option<&str>, apart: Option<&str>) -> u32 {
        self.items.iter().filter(|item| Some(item.id.as_str()) != apart).filter(|item| item.state.place().is_some_and(|place| same_computer(place, computer))).count() as u32
    }

    /// The panes of this Computer that the ledger started for the Manager `manager` of the run `run` of the session server and still holds: the server lists them too, so a count of the live panes leaves
    /// them out and counts them here. What a Manager of an earlier run started is not its (`Assignment::is_of`): the panes of that run are not listed any more.
    pub fn local_panes_of(&self, manager: u32, run: Option<u64>) -> Vec<u32> {
        self.items
            .iter()
            .filter(|item| item.is_of(manager, run))
            .filter_map(|item| match &item.state {
                State::Started { computer: None, pane, .. } => Some(*pane),
                _ => None,
            })
            .collect()
    }

    /// How many workers of the Manager that handed `of` out the ledger holds that take a place, `of` itself excepted. What the pane of the same number handed out in an earlier run of the session server
    /// is another Manager's and does not count against this one's cap (`Assignment::is_of_the_manager_of`).
    pub fn at_work_with(&self, of: &Assignment) -> u32 {
        self.items.iter().filter(|item| item.id != of.id && item.state.place().is_some() && item.is_of_the_manager_of(of)).count() as u32
    }

    /// The assignments that wait, the oldest first.
    pub fn waiting(&self) -> Vec<&Assignment> {
        let mut waiting: Vec<&Assignment> = self.items.iter().filter(|item| item.state == State::Waiting).collect();
        waiting.sort_by_key(|item| item.made);
        waiting
    }

    /// Makes a new assignment, waiting, or finds the one that `request` asks for again (`by_key`). `run` is the run of the session server that the Manager is a pane of, where that is known: it is the run
    /// that the assignment found by the key must be of, and it is written down with a new one in the step that makes it (`Assignment::manager_server`). The answer is its id and whether it is new.
    pub fn request(&mut self, request: Request, run: Option<u64>, now: u64, random: impl Fn() -> String) -> Result<(String, bool), Fault> {
        if request.order.prompt.as_ref().is_some_and(|prompt| prompt.len() > MOST_PROMPT) {
            return Err(Fault::TooLong);
        }
        let run = if request.manager == 0 { None } else { run };
        if let Some(key) = &request.key
            && let Some(first) = self.by_key(request.manager, run, key)
        {
            return if first.order.words == request.order.words { Ok((first.id.clone(), false)) } else { Err(Fault::KeyUsed(first.id.clone())) };
        }
        self.prune(now);
        if self.items.iter().filter(|item| !item.state.is_over()).count() >= KEPT {
            return Err(Fault::Full);
        }
        let mut id = match &request.key {
            Some(key) => id_from(request.manager, key),
            None => random(),
        };
        if self.get(&id).is_some() {
            id = random();
        }
        self.items.push(Assignment {
            id: id.clone(),
            manager: request.manager,
            key: request.key,
            made: now,
            updated: now,
            need: request.need,
            order: request.order,
            state: State::Waiting,
            reasons: Vec::new(),
            looked: 0,
            relay: None,
            manager_server: run,
            counted: None,
        });
        Ok((id, true))
    }

    /// Looks at every Computer for a place for the assignment `id`, in the order of this one and then each that the person allowed, and holds the first that fits. Of two programs that do
    /// this for the same assignment at once, one finds it waiting and the other finds it held.
    pub fn reserve(&mut self, id: &str, inputs: &Inputs<'_>) -> Reserved {
        let Some(at) = self.at(id) else { return Reserved::Gone };
        if self.items[at].state != State::Waiting {
            return Reserved::NotWaiting(self.items[at].state.clone());
        }
        self.note_looks(inputs.looks);
        let (reasons, pick) = self.look(at, inputs);
        let item = &mut self.items[at];
        item.looked = inputs.now;
        match pick {
            Some((computer, folder, counted)) => {
                item.reasons.clear();
                item.state = State::Reserved { computer: computer.clone(), folder: folder.clone(), until: inputs.now + LEASE };
                item.counted = counted.filter(|_| item.order.takes_a_place_at_launch());
                item.updated = inputs.now;
                Reserved::Took { computer, folder }
            }
            None if !reasons.is_empty() && reasons.iter().all(|(_, why)| !why.may_pass()) => {
                item.state = State::Refused { why: super::words::all_refuse(&reasons) };
                item.updated = inputs.now;
                item.reasons = reasons;
                Reserved::Refused
            }
            None => {
                item.reasons = reasons;
                Reserved::Waits
            }
        }
    }

    /// The reasons that each Computer has not to take the assignment at position `at`, and the first that fits, as things stand with it counted for nowhere.
    fn look(&self, at: usize, inputs: &Inputs<'_>) -> (Refusals, Pick) {
        let item = &self.items[at];
        let candidates = candidates(inputs.allowed);
        let at_work = self.at_work_with(item) + inputs.elsewhere;
        if at_work >= inputs.cap {
            return (candidates.into_iter().map(|(name, _)| (name.map(str::to_string), Why::ManagerFull { at_work, cap: inputs.cap })).collect(), None);
        }
        let mut reasons = Vec::new();
        for (name, target) in candidates {
            let Some(facts) = inputs.looks.of(name) else {
                reasons.push((name.map(str::to_string), Why::Unsaid { what: "anything: it was not asked".to_string() }));
                continue;
            };
            match self.judged(target, facts, item, name, inputs.now) {
                (Verdict::Fits { folder }, counted) => return (Vec::new(), Some((name.map(str::to_string), folder, counted))),
                (Verdict::Not(why), _) => reasons.push((name.map(str::to_string), why)),
            }
        }
        (reasons, None)
    }

    /// Whether `item` fits `computer` (none: this one), as it said of itself in `facts`, with the starts that this ledger made there since it was asked counted among its Threads at work: what it
    /// said was true when it said it, and the work that was sent after that is not in it. Without them, work that comes while another start is on its way, or that waits in the same pass, finds the
    /// last place of a Computer that is at its limit free again and is sent there too. The answer is also how many Threads it was judged to have at work, those counted included.
    fn judged(&self, target: Target<'_>, facts: &Facts, item: &Assignment, computer: Option<&str>, now: u64) -> (Verdict, Option<u32>) {
        let ours = self.ours_on(computer, Some(&item.id));
        let unseen = self.unseen_on(computer, &item.id, facts, now);
        let working = facts.working.map(|working| working.saturating_add(unseen));
        if unseen == 0 {
            return (judge(target, facts, &item.need, ours, now), working);
        }
        let mut counted = facts.clone();
        counted.working = working;
        (judge(target, &counted, &item.need, ours, now), working)
    }

    /// How many workers of the assignments other than `apart` are on `computer` that a Computer which said `facts` cannot have counted among its Threads at work: a place that is held, a start that
    /// is sent and not answered, a worker that began at or after that look, and a worker that began before it and whose place the Computer has not shown yet (`Assignment::may_still_show`). A
    /// Thread takes a place there when its program begins, or when its turn does, which is later than its start, so these are the ones that the ledger knows to be missing from what the Computer said.
    fn unseen_on(&self, computer: Option<&str>, apart: &str, facts: &Facts, now: u64) -> u32 {
        self.items
            .iter()
            .filter(|item| item.id != apart)
            .filter(|item| match &item.state {
                State::Reserved { computer: there, .. } | State::Sent { computer: there, .. } => same_computer(there.as_deref(), computer),
                State::Started { computer: there, at, .. } => same_computer(there.as_deref(), computer) && (*at >= facts.at || item.may_still_show(*at, facts, now)),
                _ => false,
            })
            .count() as u32
    }

    /// Lets go of what was kept of a worker whose place a look shows (`Assignment::counted`): a worker that began on `computer` before `facts` was asked, and that the Computer says more Threads at
    /// work than it did when the worker was placed. From then on the Computer counts it, and a look that says fewer (its turn ended, and the place is free) is not read as a worker that is on its
    /// way again. Which of several workers took the place does not matter: they are counted by how many places have shown, as each was placed one after the other.
    fn note_shown(&mut self, computer: Option<&str>, facts: &Facts) {
        if facts.down.is_some() {
            return;
        }
        let Some(working) = facts.working else { return };
        for item in &mut self.items {
            let State::Started { computer: there, at, .. } = &item.state else { continue };
            if *at < facts.at && same_computer(there.as_deref(), computer) && item.counted.is_some_and(|counted| working > counted) {
                item.counted = None;
            }
        }
    }

    /// `note_shown` for each Computer that was looked at.
    fn note_looks(&mut self, looks: &Looks) {
        if let Some(facts) = &looks.here {
            self.note_shown(None, facts);
        }
        for (name, facts) in &looks.there {
            self.note_shown(Some(name), facts);
        }
    }

    /// Looks again at the place that is held for `id`, with what its Computer says now and what the person allows now: the start is only sent when it still fits. `inputs.looks` is what the caller
    /// looked at again, which is the Computer of the place that it holds. A place on any other Computer is another pass's, for the caller's own was let go of by its lease while it waited and the
    /// work was given a place again: it is left as it is for that pass to look at and send, and is not judged here by a look that was never made of that Computer.
    pub fn recheck(&mut self, id: &str, inputs: &Inputs<'_>) -> Rechecked {
        let Some(at) = self.at(id) else { return Rechecked::Gone };
        let State::Reserved { computer, .. } = self.items[at].state.clone() else {
            return Rechecked::NotReserved(self.items[at].state.clone());
        };
        let Some(facts) = inputs.looks.of(computer.as_deref()) else {
            return Rechecked::NotReserved(self.items[at].state.clone());
        };
        self.note_shown(computer.as_deref(), facts);
        let item = &self.items[at];
        let at_work = self.at_work_with(item) + inputs.elsewhere;
        let (verdict, counted) = if at_work >= inputs.cap {
            (Verdict::Not(Why::ManagerFull { at_work, cap: inputs.cap }), None)
        } else {
            match self.target_of(computer.as_deref(), inputs.allowed) {
                None => (Verdict::Not(Why::NotAllowed), None),
                Some(target) => self.judged(target, facts, item, computer.as_deref(), inputs.now),
            }
        };
        let item = &mut self.items[at];
        item.looked = inputs.now;
        match verdict {
            Verdict::Fits { folder } => {
                item.state = State::Reserved { computer: computer.clone(), folder: folder.clone(), until: inputs.now + LEASE };
                item.counted = counted.filter(|_| item.order.takes_a_place_at_launch());
                Rechecked::Fits { computer, folder }
            }
            Verdict::Not(why) => {
                item.reasons = vec![(computer, why)];
                item.state = State::Waiting;
                item.counted = None;
                item.updated = inputs.now;
                Rechecked::Released
            }
        }
    }

    fn target_of<'a>(&self, computer: Option<&str>, allowed: &'a [Allowance]) -> Option<Target<'a>> {
        match computer {
            None => Some(Target::Here),
            Some(name) => allowed.iter().find(|allowance| same_computer(Some(&allowance.name), Some(name))).map(Target::There),
        }
    }

    /// Writes the start of `id` down as sent, if the place is still held for it. Only the program that gets `Some` makes the start.
    pub fn mark_sent(&mut self, id: &str, now: u64) -> Option<Sending> {
        let at = self.at(id)?;
        let item = &mut self.items[at];
        let State::Reserved { computer, folder, .. } = item.state.clone() else { return None };
        item.state = State::Sent { computer: computer.clone(), folder: folder.clone(), at: now };
        item.updated = now;
        Some(Sending { id: item.id.clone(), computer, folder, manager: item.manager, order: item.order.clone() })
    }

    /// Writes down what the start of `id` came to. An answer to something that is not sent is dropped, but for one kind (below). A start whose answer was lost is held for the person: the Computer may have made it.
    ///
    /// The one kind is a refusal that comes after the start was held only because no answer was written in time (`hold_unanswered`): the program that made it was slow to hear (the machine slept), and the Computer
    /// said no. A start is made once, so that refusal is its one answer, and it says that nothing began: the place that was held for it is free, and the assignment ends as refused, whichever of the timer and the
    /// program reached the ledger first. The same refusal again finds it ended and changes nothing. A success that comes this late is still dropped, for the pane that it names may be another worker's by now, and so is
    /// an answer that says it was lost, which says nothing new.
    pub fn result(&mut self, id: &str, sent: Sent, now: u64) {
        let Some(at) = self.at(id) else { return };
        let item = &mut self.items[at];
        let computer = match &item.state {
            State::Sent { computer, .. } => computer.clone(),
            State::Unknown { computer, why, .. } if why == UNANSWERED && matches!(sent, Sent::Refused(_)) => computer.clone(),
            _ => return,
        };
        item.state = match sent {
            Sent::Pane(pane) => State::Started { computer, pane, at: now },
            Sent::Refused(why) => State::Refused { why },
            Sent::Lost(why) => State::Unknown { computer, why, at: now },
        };
        if !matches!(item.state, State::Started { .. }) {
            item.counted = None;
        }
        item.updated = now;
        // A worker that began on another Computer is followed, so that what it asks and how it ends come back to its Manager.
        if matches!(item.state, State::Started { computer: Some(_), .. }) {
            item.relay = super::relay::begin(item.manager, item.order.notify.as_deref(), now);
        }
    }

    /// Holds for the person every start that was written down as sent more than `ACK_WAIT` ago and has no answer written: the program that made it ended before it heard, and the Computer may
    /// have made it. Nothing is sent.
    pub fn hold_unanswered(&mut self, now: u64) -> Vec<String> {
        let mut held = Vec::new();
        for item in &mut self.items {
            if let State::Sent { computer, at, .. } = &item.state
                && now.saturating_sub(*at) > ACK_WAIT
            {
                item.state = State::Unknown { computer: computer.clone(), why: UNANSWERED.to_string(), at: now };
                item.updated = now;
                held.push(item.id.clone());
            }
        }
        held
    }

    /// Takes an assignment back. A start that is sent or made is not taken back, here or anywhere: it is a Thread that may be working.
    pub fn cancel(&mut self, id: &str, now: u64) -> Result<State, Fault> {
        let Some(at) = self.at(id) else { return Err(Fault::Unknown(id.to_string())) };
        let item = &mut self.items[at];
        match &item.state {
            State::Waiting | State::Reserved { .. } | State::Unknown { .. } => {
                item.state = State::Cancelled { at: now };
                item.updated = now;
                Ok(item.state.clone())
            }
            State::Cancelled { .. } | State::Refused { .. } | State::Over { .. } => Ok(item.state.clone()),
            State::Sent { .. } | State::Started { .. } => Err(Fault::Cannot { id: id.to_string(), state: super::words::state(&item.state) }),
        }
    }

    /// Lets go of the places whose lease ran out: the program that held one died or stopped before it wrote the start down as sent, so nothing was sent and the assignment waits again.
    pub fn release_stale(&mut self, now: u64) -> Vec<String> {
        let mut released = Vec::new();
        for item in &mut self.items {
            if let State::Reserved { until, .. } = item.state
                && until < now
            {
                item.state = State::Waiting;
                item.updated = now;
                released.push(item.id.clone());
            }
        }
        released
    }

    /// Frees the places of workers that `computer` says are over or gone, among the panes that it was asked about (`asked`). A Computer that did not say how its panes stand, or could not be
    /// reached, frees nothing; and neither does what it said before a worker began for a pane that it was not asked about: that pane is not in its list because it was not there yet.
    ///
    /// A worker of this Computer began in the run of the session server that its Manager asked in (`Assignment::manager_server`), and went with that run: a server that was started again lists other
    /// panes under the same numbers, and what it says of a number is not evidence about the worker. Where both runs are known and differ the worker is gone, whatever the list says of its number.
    pub fn reap(&mut self, computer: Option<&str>, asked: &[u32], facts: &Facts, now: u64) -> Vec<String> {
        let mut over = Vec::new();
        if facts.down.is_some() {
            return over;
        }
        self.note_shown(computer, facts);
        for item in &mut self.items {
            let State::Started { computer: there, pane, .. } = &item.state else { continue };
            if there.as_deref() != computer || !asked.contains(pane) {
                continue;
            }
            let pane = *pane;
            let standing = if computer.is_none() && !same_run(item.manager_server, facts.server) { Some(None) } else { facts.standing_of(pane) };
            match standing {
                Some(Some(Standing::AtWork)) | None => {}
                Some(Some(Standing::Over) | None) => {
                    item.state = State::Over { computer: there.clone(), pane, at: now };
                    item.updated = now;
                    over.push(item.id.clone());
                }
            }
        }
        over
    }

    /// Lets go of what waited longer than a claim may.
    pub fn expire(&mut self, now: u64) -> Vec<String> {
        let mut gone = Vec::new();
        for item in &mut self.items {
            if item.state == State::Waiting && now.saturating_sub(item.made) > WAIT_MOST {
                item.state = State::Refused { why: "no Computer fit for twelve hours".to_string() };
                item.updated = now;
                gone.push(item.id.clone());
            }
        }
        gone
    }

    /// Lets go of what waits for a Manager whose pane was closed (`drive::let_go_of_closed`): nobody is left to be told of it, and it is not started for a Manager that is not there.
    pub fn let_go_of_closed(&mut self, closed: &[u32], now: u64) -> Vec<String> {
        let mut gone = Vec::new();
        for item in &mut self.items {
            if item.state == State::Waiting && item.manager != 0 && closed.contains(&item.manager) {
                item.state = State::Refused { why: "the Manager that asked for it was closed".to_string() };
                item.updated = now;
                gone.push(item.id.clone());
            }
        }
        gone
    }

    /// Lets go of what a Manager of an earlier run of the session server handed out (`drive::let_go_of_closed`): its number is another pane's now, which must not be told of the work or be the
    /// Manager that a start is made for. What waits, or has a place held that its start is not written down for yet, is not started, and what was to be told of a worker on another Computer is let go
    /// of and the following of it ends. A start that was sent or that began is left as it is.
    pub fn let_go_of_stale(&mut self, run: u64, now: u64) -> Vec<String> {
        let mut gone = Vec::new();
        for item in &mut self.items {
            if !item.of_an_earlier_run(run) {
                continue;
            }
            if matches!(item.state, State::Waiting | State::Reserved { .. }) {
                item.state = State::Refused { why: EARLIER_RUN.to_string() };
                item.updated = now;
                gone.push(item.id.clone());
            }
            if let Some(relay) = item.relay.as_mut() {
                relay.notice = None;
                relay.ended.get_or_insert_with(|| EARLIER_RUN.to_string());
            }
        }
        gone
    }

    /// Forgets what is over and was last changed long ago, and the oldest of what is over when there are more than are kept.
    pub fn prune(&mut self, now: u64) {
        self.items.retain(|item| !item.state.is_over() || now.saturating_sub(item.updated) <= OVER_KEPT);
        while self.items.len() > KEPT {
            let Some(oldest) = self.items.iter().enumerate().filter(|(_, item)| item.state.is_over()).min_by_key(|(_, item)| item.updated).map(|(at, _)| at) else { break };
            self.items.remove(oldest);
        }
    }
}

/// This Computer, then each that the person allowed, in the order of the file: the order that a decision looks in. A Computer is one candidate however many entries name it, in whatever capitals
/// (`same_computer`): the first entry stands, as `real::allowances` keeps it, so that one limit counts for its places, one list of folders is looked in, and it is looked at once.
pub fn candidates(allowed: &[Allowance]) -> Vec<(Option<&str>, Target<'_>)> {
    let mut found: Vec<(Option<&str>, Target<'_>)> = vec![(None, Target::Here)];
    for allowance in allowed {
        if !found.iter().any(|(name, _)| same_computer(*name, Some(allowance.name.as_str()))) {
            found.push((Some(allowance.name.as_str()), Target::There(allowance)));
        }
    }
    found
}

/// The id of the assignment that `manager` made with `key`: the same every time, so that what a lost file forgot is found again by the key.
pub fn id_from(manager: u32, key: &str) -> String {
    let digest = crate::sha256::hex(format!("{manager}:{key}").as_bytes());
    format!("dsp-{}", &digest[..12])
}

/// A new id that is no key's.
pub fn random_id() -> String {
    let mut bytes = [0u8; 6];
    if crate::os_fs::random_bytes(&mut bytes).is_none() {
        // The system gave no random numbers: the moment, which two programs do not share to the nanosecond.
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|since| since.as_nanos()).unwrap_or_default();
        bytes.copy_from_slice(&nanos.to_le_bytes()[..6]);
    }
    let mut id = String::from("dsp-");
    for byte in bytes {
        id.push_str(&format!("{byte:02x}"));
    }
    id
}

/// The file of the ledger on the disk: the one place that reads it and the one that writes it.
#[derive(Clone)]
pub struct Store {
    file: PathBuf,
    clock: std::sync::Arc<dyn Fn() -> u64 + Send + Sync>,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "Store({})", self.file.display())
    }
}

#[derive(Serialize, Deserialize)]
struct Doc {
    version: u32,
    #[serde(default)]
    revision: u64,
    #[serde(default)]
    items: Vec<Assignment>,
}

impl Store {
    /// The ledger of this person on this Computer.
    pub fn here() -> Store {
        Store::at(place())
    }

    /// The ledger kept in the file at `file`: how a test, or a Computer with its data elsewhere, says where.
    pub fn at(file: PathBuf) -> Store {
        Store { file, clock: std::sync::Arc::new(crate::manager_notes::now) }
    }

    /// The same with a clock of its own, for a test that says when things happen.
    #[cfg(any(test, test_support))]
    pub fn with_clock(self, clock: impl Fn() -> u64 + Send + Sync + 'static) -> Store {
        Store { clock: std::sync::Arc::new(clock), ..self }
    }

    /// The moment now, in seconds since 1970, as this handle tells it.
    pub fn now(&self) -> u64 {
        (self.clock)()
    }

    /// The file that the ledger is kept in.
    pub fn file(&self) -> &Path {
        &self.file
    }

    /// The ledger as the file holds it now. A file of a newer build, or one that cannot be read, is a fault: it is never read as nothing.
    pub fn read(&self) -> Result<Ledger, Fault> {
        load(&self.file).map(|(ledger, _)| ledger)
    }

    /// Makes `change` to the newest copy of the ledger and writes the result whole, or writes nothing when `change` says no or changes nothing. It is the only way to change the file, and
    /// it waits for the turn: where the turn is not had, nothing is changed.
    pub fn change<T>(&self, change: impl FnOnce(&mut Ledger, u64) -> Result<T, Fault>) -> Result<T, Fault> {
        if let Some(folder) = self.file.parent() {
            crate::atomic_file::make_private_folders(folder).map_err(|error| Fault::Disk(crate::io_words::why(&error)))?;
        }
        // The wait is the usual one, and a change that would be made without the turn is not made: it might write over what another program changed a moment ago.
        let held = crate::install::hold_for(&self.file, std::time::Duration::from_secs(10), |_| {});
        if held.gave_up() {
            return Err(Fault::Busy);
        }
        let (mut ledger, revision) = load(&self.file)?;
        let before = ledger.clone();
        let now = (self.clock)();
        let made = change(&mut ledger, now)?;
        if ledger != before {
            ledger.prune(now);
            save(&self.file, &ledger, revision + 1)?;
        }
        Ok(made)
    }
}

/// Reads the file at `file`: nothing where there is none, and the ledger and the number of times it was written where there is one.
fn load(file: &Path) -> Result<(Ledger, u64), Fault> {
    use std::io::Read as _;
    let opened = match std::fs::File::open(file) {
        Ok(opened) => opened,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok((Ledger::default(), 0)),
        Err(error) => return Err(Fault::Unreadable(crate::io_words::why(&error))),
    };
    let mut bytes = Vec::new();
    if let Err(error) = opened.take(READ_AT_MOST + 1).read_to_end(&mut bytes) {
        return Err(Fault::Unreadable(crate::io_words::why(&error)));
    }
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return Ok((Ledger::default(), 0));
    }
    if bytes.len() as u64 > READ_AT_MOST {
        return Err(Fault::Unreadable("it is larger than a ledger of this build is".to_string()));
    }
    let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(|error| Fault::Unreadable(format!("it is not JSON: {error}")))?;
    let version = value.get("version").and_then(serde_json::Value::as_u64).ok_or_else(|| Fault::Unreadable("it says no version".to_string()))?;
    if version > u64::from(VERSION) {
        return Err(Fault::Newer(version));
    }
    let doc: Doc = serde_json::from_value(value).map_err(|error| Fault::Unreadable(format!("it holds what this build cannot read: {error}")))?;
    Ok((Ledger { items: doc.items }, doc.revision))
}

fn save(file: &Path, ledger: &Ledger, revision: u64) -> Result<(), Fault> {
    let doc = Doc { version: VERSION, revision, items: ledger.items.clone() };
    let bytes = serde_json::to_vec_pretty(&doc).map_err(|error| Fault::Disk(error.to_string()))?;
    if bytes.len() as u64 > READ_AT_MOST {
        return Err(Fault::Full);
    }
    crate::atomic_file::write(file, &bytes, crate::atomic_file::PRIVATE).map_err(|error| Fault::Disk(crate::io_words::why(&error)))
}

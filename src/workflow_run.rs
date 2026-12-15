//! A workflow run (`cursio workflow`, b2778): a job that an agent takes in phases and that a restart does not forget. It is kept in a small file
//! (`workflows.json` in Cursio's data folder) with what each of its helpers did, and the Thread of the agent shows it as a card (the Agents card
//! over its field): the phase it is in, the helpers that were started in each phase and how they stand, and a way to stop it or, once Cursio
//! was restarted, to go on from where it was. It is a RECORD, not an engine: nothing here runs a script or starts an agent. The agent that works
//! the job says where it is (`cursio workflow start|phase|done|fail|stop|resume`), and the helpers that it starts as a Manager (`cursio agent
//! start`) are found in `lineage.json`, so a run needs no second way of saying who started whom.
//!
//! Nothing here reads a clock, a socket or a pane: the server (`server_workflow.rs`) says what happened and WHEN, so every rule is a plain
//! function that a test runs on a list. A run is known across a restart by its agent's OWN session id and by nothing else: a pane number means
//! something to the server run that gave it (`Run::here`), and a title or a folder is never enough to say that two agents are one.
//!
//! What a restart does: a run that worked is `Interrupted` (nothing says how it would have ended), and a helper of it that was still open is lost
//! (`End::Lost`). The agent comes back in its Thread, the person presses `Continue` on the card (or says so), and the agent takes the run up
//! again with `resume`; the phase that was at work is at work again. Bounded: 40 runs, 30 days, 12 phases and 48 helpers a run, the oldest out
//! first. The file is Cursio's own and is written whole or not at all (`atomic_file`). A file that is no list, or that a newer Cursio wrote, is
//! read as EMPTY and kept beside as `workflows.json.bad`; one that another program holds open is read when it lets go and is not written over
//! while it does not (`lineage::Read::Unreadable`, the same rule as `lineage.json`).

use crate::graphemes;
use crate::lineage::{self, Ended, Lead, Lineage};
use crate::wire::{WorkflowCall, WorkflowPhase, WorkflowRun, WorkflowVerb};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::Duration;

/// The file's name, in the folder of Cursio's own data (`config::data_dir`).
pub const FILE: &str = "workflows.json";

/// The shape of the file. A file with a higher number was written by a newer Cursio, whose shape this one does not guess at.
pub const VERSION: u32 = 1;

/// The most runs kept. When there are more, the oldest that are over go first, and only then the oldest that are still open.
pub const MOST_RUNS: usize = 40;

/// How long a run that is over, or that waits to be taken up again, is kept after the last thing that happened to it, in seconds: 30 days.
pub const KEPT_FOR: u64 = 30 * 24 * 60 * 60;

/// The most phases a run has, and the most helpers that are kept of it (the oldest are kept when more were started: a long run is not a long list).
pub const MOST_PHASES: usize = 12;
pub const MOST_CALLS: usize = 48;

/// The most letters of a run's title and of a phase's title.
pub const MOST_TITLE: usize = 80;
pub const MOST_PHASE: usize = 40;

/// How long the agent of a run may be in no pane before the run is interrupted, in seconds.
pub const GONE_FOR: u64 = 5;

/// How long a read of the file is asked again while another program holds it open (see `lineage::HELD_FOR`).
const HELD_FOR: Duration = Duration::from_secs(1);

/// Where a run stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Its agent works it.
    #[default]
    Running,
    /// Its agent said that it is done.
    Done,
    /// Its agent said that it failed.
    Failed,
    /// The person (or the agent) stopped it.
    Stopped,
    /// Cursio ended while it worked, or its agent went and no other took it: nothing says how it would have ended, and it can be taken up again.
    Interrupted,
}

impl State {
    /// The word of the state, as the command line and the JSON say it.
    pub fn word(self) -> &'static str {
        match self {
            State::Running => "running",
            State::Done => "done",
            State::Failed => "failed",
            State::Stopped => "stopped",
            State::Interrupted => "interrupted",
        }
    }

    /// Whether it is over for good: done, failed or stopped.
    pub fn is_over(self) -> bool {
        matches!(self, State::Done | State::Failed | State::Stopped)
    }

    /// Whether it still asks for something: it works, or it waits to be taken up again. What keeps the chip of the Agents card where there are no helpers.
    pub fn is_open(self) -> bool {
        matches!(self, State::Running | State::Interrupted)
    }

    /// Whether `resume` may take it up again: what a restart interrupted, what the person stopped and what failed.
    pub fn can_resume(self) -> bool {
        matches!(self, State::Interrupted | State::Stopped | State::Failed)
    }
}

/// Where a phase stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    /// Not begun.
    #[default]
    Waiting,
    /// The one that is at work (or was, in a run that is not).
    Running,
    /// Left for the next.
    Done,
}

impl Step {
    pub fn word(self) -> &'static str {
        match self {
            Step::Waiting => "waiting",
            Step::Running => "running",
            Step::Done => "done",
        }
    }
}

/// One phase of a run: a name and when it began and ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Phase {
    pub title: String,
    #[serde(default)]
    pub step: Step,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub began: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<u64>,
}

/// A helper that the run's agent started while the run worked: what is kept of it in the run, so that the lineage's own limits (200 entries, a helper that
/// is brought back) take nothing from the record of how the run went.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Call {
    /// The helper's entry in `lineage.json` (`lineage::Kin::id`): what finds it again to say how it stands.
    pub kin: u64,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// The phase that was at work when the helper began: an index into `Run::phases`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<usize>,
    pub began: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<Ended>,
    /// Its last words, in one line, with the secrets taken out (`lineage::Kin::said`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
}

/// One run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    /// Its own number, never used again in the file: what the commands and the card name it by.
    pub id: u64,
    pub title: String,
    /// The agent that works it, as its helpers remember it (`lineage::Lead`): by its session, so that a pane with a new number is the same agent.
    pub lead: Lead,
    #[serde(default)]
    pub state: State,
    #[serde(default)]
    pub phases: Vec<Phase>,
    #[serde(default)]
    pub calls: Vec<Call>,
    pub began: u64,
    /// When it was last started or taken up again: a helper that began before is not its.
    #[serde(default)]
    pub since: u64,
    /// When it ended; for an interrupted run, when it was interrupted (the bounds count its thirty days from there).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<u64>,
    /// The words it ended with (`done`, `fail`, `stop` take some), in one line with the secrets taken out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    /// Whether `lead.pane` is a pane of the server that holds this memory now. Not kept: a pane number means something to the run of the server that gave it.
    #[serde(skip)]
    pub here: bool,
    /// Since when its agent has been in no pane, while the run works: it is interrupted once that has lasted `GONE_FOR`, so that a pane that is replaced (the agent in its other
    /// form, a Thread opened again) does not interrupt it. Not kept.
    #[serde(skip)]
    pub gone: Option<u64>,
}

impl Run {
    /// The phase that is at work, or was when the run stopped.
    pub fn current(&self) -> Option<usize> {
        self.phases.iter().position(|phase| phase.step == Step::Running)
    }

    /// The last time something happened to it: what the bounds go by.
    fn touched(&self) -> u64 {
        let calls = self.calls.iter().map(|call| call.ended.map_or(call.began, |ended| ended.at)).max().unwrap_or(0);
        self.ended.unwrap_or(0).max(self.since).max(self.began).max(calls)
    }

    /// Whether `lead` is the agent that works this run: by its session where both have one (two sessions are two agents whatever the pane), else by the pane while
    /// the run is of this server (`here`).
    fn is_led_by(&self, lead: &Lead) -> bool {
        match (&self.lead.session, &lead.session) {
            (Some(mine), Some(theirs)) => mine == theirs,
            _ => self.here && self.lead.pane == lead.pane,
        }
    }

    /// How the run is told to a window or a command (`wire::WorkflowRun`): `pane` is where its agent is now (none when it is in no pane of this server), and
    /// `pane_of` where a helper of it is now (the helper's entry in `lineage.json` is asked).
    pub fn told(&self, pane: Option<u32>, pane_of: impl Fn(&Call) -> Option<u32>) -> WorkflowRun {
        WorkflowRun {
            id: self.id,
            title: self.title.clone(),
            state: self.state,
            pane,
            phases: self.phases.iter().map(|phase| WorkflowPhase { title: phase.title.clone(), step: phase.step }).collect(),
            calls: self
                .calls
                .iter()
                .map(|call| WorkflowCall {
                    pane: if call.ended.is_none() { pane_of(call) } else { None },
                    name: call.name.clone(),
                    agent: call.agent.clone(),
                    phase: call.phase.and_then(|phase| u32::try_from(phase).ok()),
                    how: call.ended.map(|ended| ended.how),
                    said: call.said.clone(),
                })
                .collect(),
            began: self.began,
            ended: self.ended,
            said: self.said.clone(),
        }
    }
}

/// How a run ends by the agent's word, or the person's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Close {
    Done,
    Failed,
    Stopped,
}

/// What a command may not do, in the words that it is answered with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A run with no name.
    NoTitle,
    /// More phases than a run has room for.
    TooManyPhases,
    /// This agent works a run already, and one at a time is the rule: what a helper that is started is attached to is then not in doubt.
    Busy { id: u64, title: String },
    /// No run has that number.
    NoSuch(u64),
    /// The command names no run and the caller has none that it applies to.
    NoRun,
    /// The run is another agent's.
    NotYours(u64),
    /// The run is not at work (`phase`, `done` and `fail` are for one that is).
    NotWorking { id: u64, state: State },
    /// The run is not one that can be taken up again.
    NotResumable { id: u64, state: State },
    /// No phase is waiting after the one that is at work.
    NoNext(u64),
    /// A run is started or taken up by an agent, and the command was not given in the pane of one.
    NoLead,
}

impl Refusal {
    /// The words, as the command prints them. The ones that begin `refused:` are a rule that held the command back (exit 5), the others are a fault of the question.
    pub fn words(&self) -> String {
        match self {
            Refusal::NoTitle => "name the run: cursio workflow start TITLE [--phase NAME]...".to_string(),
            Refusal::TooManyPhases => format!("refused: a workflow run has at most {MOST_PHASES} phases"),
            Refusal::Busy { id, title } => format!(
                "refused: workflow {id} ({title}) is still at work for this agent; one run at a time: end it first (cursio workflow done --id {id}, cursio workflow fail --id {id}) or stop it (cursio workflow stop {id})"
            ),
            Refusal::NoSuch(id) => format!("no workflow run {id} (cursio workflow list)"),
            Refusal::NoRun => "this agent has no workflow run that this applies to: name one (cursio workflow list) or start one (cursio workflow start TITLE)".to_string(),
            Refusal::NotYours(id) => format!("refused: workflow {id} is another agent's; a run is moved only by the agent that works it, and stopped by it or by the person"),
            Refusal::NotWorking { id, state: State::Interrupted } => {
                format!("refused: workflow {id} was interrupted (Cursio was restarted or its agent went): take it up again first with cursio workflow resume {id}")
            }
            Refusal::NotWorking { id, state: State::Stopped } => format!("refused: workflow {id} was stopped: do not start more workers for it (cursio workflow resume {id} takes it up again, if the person wants that)"),
            Refusal::NotWorking { id, state } => format!("refused: workflow {id} is {} already", state.word()),
            Refusal::NotResumable { id, state } => format!("refused: workflow {id} is {}, which is not a run to take up again", state.word()),
            Refusal::NoNext(id) => format!("workflow {id} has no phase waiting after the one at work: name one (cursio workflow phase NAME) or end the run (cursio workflow done)"),
            Refusal::NoLead => "a workflow run is started or taken up by the agent that works it: give this command in that agent's pane (or name it: --pane N)".to_string(),
        }
    }
}

/// What a command did, for the answer: the run it is about (none for a list), and whether it changed what is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Applied {
    pub id: Option<u64>,
    pub changed: bool,
}

/// Which of an agent's runs a command is about when it names none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Want {
    /// A run that works.
    Working,
    /// A run that works or waits to be taken up again.
    Open,
    /// A run that `resume` may take up.
    Resumable,
    /// Any, the newest.
    Any,
}

/// The memory of runs: what the file says, and what the server learns.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Runs {
    version: u32,
    /// The number the next run gets.
    #[serde(default)]
    next: u64,
    /// Oldest first.
    #[serde(default)]
    runs: Vec<Run>,
}

impl Default for Runs {
    fn default() -> Self {
        Runs { version: VERSION, next: 1, runs: Vec::new() }
    }
}

/// A text of a run as it is kept: one line, the secrets and the controls gone, cut at a whole cluster with an ellipsis where it was longer than `most` letters.
fn plain(text: &str, most: usize) -> String {
    let redacted = crate::report::redact(text.trim());
    let spaced: String = redacted.chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect();
    let line = spaced.split_whitespace().collect::<Vec<_>>().join(" ");
    if graphemes::head(&line, most).len() == line.len() {
        return line;
    }
    let mut cut = graphemes::head(&line, most.saturating_sub(1)).trim_end().to_string();
    cut.push('\u{2026}');
    cut
}

/// What a title is when two are compared: the letters as they are, the case and the blanks aside.
fn key(title: &str) -> String {
    title.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// A lead as the file keeps it: every text made as safe as the lineage makes it.
fn lead_of(lead: &Lead) -> Lead {
    Lead {
        pane: lead.pane,
        agent: lead.agent.as_deref().and_then(lineage::agent_of),
        session: lead.session.as_deref().and_then(lineage::session_of),
        folder: lead.folder.as_deref().and_then(lineage::folder_of),
    }
}

impl Runs {
    /// The runs that are kept, oldest first.
    pub fn runs(&self) -> &[Run] {
        &self.runs
    }

    /// The run with this number.
    pub fn get(&self, id: u64) -> Option<&Run> {
        self.runs.iter().find(|run| run.id == id)
    }

    /// The memory of a server that starts over the file at `path`: what the file says (empty when it cannot be read), and every run that worked then
    /// turned into `Interrupted`, for the server that held it is gone. A file that cannot be read is kept beside itself first (`atomic_file::set_aside`),
    /// so that the write that comes next takes nothing away that a person could still get. It never fails: a memory that cannot be read is an empty one.
    pub fn load(path: &Path, now: u64) -> (Runs, lineage::Read) {
        Runs::load_within(path, now, HELD_FOR)
    }

    /// `load`, asking again for no longer than `patience` while another program holds the file (none: it is asked once).
    pub fn load_within(path: &Path, now: u64, patience: Duration) -> (Runs, lineage::Read) {
        let (mut runs, read) = Runs::read_file(path, patience);
        runs.start_over(now);
        (runs, read)
    }

    /// The runs of a server that takes the place of another build of itself with every pane still running (`server_swap`): what the file says, with a run that works still working and its agent still in
    /// the pane that it was in (the pane numbers are the same), where a start over the file interrupts it.
    #[cfg(unix)]
    pub fn load_carrying(path: &Path) -> (Runs, lineage::Read) {
        let (mut runs, read) = Runs::read_file(path, HELD_FOR);
        for run in runs.runs.iter_mut().filter(|run| run.state == State::Running) {
            run.here = true;
        }
        (runs, read)
    }

    /// What the file at `path` says, with none of what a start over it does (`start_over`), and what that is.
    fn read_file(path: &Path, patience: Duration) -> (Runs, lineage::Read) {
        use lineage::Read;
        match lineage::read_bytes(path, patience) {
            Ok(bytes) if bytes.iter().all(u8::is_ascii_whitespace) => (Runs::default(), Read::Missing),
            Ok(bytes) => match Runs::parse(&bytes) {
                Ok(runs) => (runs, Read::Whole),
                Err(read) => {
                    let _ = crate::atomic_file::set_aside(path, crate::atomic_file::Aside::Copy);
                    (Runs::default(), read)
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (Runs::default(), Read::Missing),
            // A folder where the file should be cannot be read at all, whatever is waited for.
            Err(_) if path.is_dir() => {
                let _ = crate::atomic_file::set_aside(path, crate::atomic_file::Aside::Copy);
                (Runs::default(), Read::Damaged)
            }
            // The file is there and nothing is known of what it holds: it is not taken for a damaged one, which a write would put over.
            Err(_) => (Runs::default(), Read::Unreadable),
        }
    }

    /// What `bytes` say, or why they say nothing. The version is read first and alone, so that a file of a newer shape is known for what it is.
    fn parse(bytes: &[u8]) -> Result<Runs, lineage::Read> {
        #[derive(Deserialize)]
        struct Head {
            #[serde(default)]
            version: u32,
        }
        let head: Head = serde_json::from_slice(bytes).map_err(|_| lineage::Read::Damaged)?;
        if head.version > VERSION {
            return Err(lineage::Read::Newer(head.version));
        }
        if head.version == 0 {
            return Err(lineage::Read::Damaged);
        }
        let mut runs: Runs = serde_json::from_slice(bytes).map_err(|_| lineage::Read::Damaged)?;
        runs.sanitize();
        Ok(runs)
    }

    /// Makes what was read as safe as what is added: a file that a person edited, or that another build wrote, is not trusted to have kept the cuts.
    fn sanitize(&mut self) {
        self.version = VERSION;
        let mut next = self.next.max(1);
        for run in &mut self.runs {
            run.title = plain(&run.title, MOST_TITLE);
            run.lead = lead_of(&run.lead);
            run.said = run.said.take().map(|said| plain(&said, lineage::MOST_SAID)).filter(|said| !said.is_empty());
            run.phases.truncate(MOST_PHASES);
            for phase in &mut run.phases {
                phase.title = plain(&phase.title, MOST_PHASE);
            }
            run.calls.truncate(MOST_CALLS);
            for call in &mut run.calls {
                call.name = plain(&call.name, lineage::MOST_NAME);
                call.agent = call.agent.take().and_then(|agent| lineage::agent_of(&agent));
                call.said = call.said.take().map(|said| plain(&said, lineage::MOST_SAID)).filter(|said| !said.is_empty());
                call.phase = call.phase.filter(|phase| *phase < MOST_PHASES);
            }
            run.here = false;
            next = next.max(run.id.saturating_add(1));
        }
        self.next = next;
    }

    /// A server starts over this memory: a run that worked is interrupted, and a helper of it that was open is lost. How many runs were interrupted.
    pub fn start_over(&mut self, now: u64) -> usize {
        let mut count = 0;
        for run in &mut self.runs {
            run.here = false;
            run.gone = None;
            for call in run.calls.iter_mut().filter(|call| call.ended.is_none()) {
                call.ended = Some(Ended { how: lineage::End::Lost, at: now });
            }
            if run.state == State::Running {
                run.state = State::Interrupted;
                run.ended = Some(now);
                count += 1;
            }
        }
        self.prune(now);
        count
    }

    /// What a runs does when the server ends: the same as it does when one starts over the file. How many runs were interrupted.
    pub fn end_open(&mut self, now: u64) -> usize {
        self.start_over(now)
    }

    /// What a server that began over a file that it could not read (`lineage::Read::Unreadable`) has learned since, put after what the file has now that it can
    /// be read: the runs of `mine` began from nothing, so their numbers are theirs alone and are numbered after those of the file.
    pub fn adopt(&mut self, mine: &Runs, now: u64) {
        for run in &mine.runs {
            let mut run = run.clone();
            run.id = self.next;
            self.next = self.next.saturating_add(1);
            self.runs.push(run);
        }
        self.prune(now);
    }

    /// The file's bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }

    /// Writes the file: whole or not at all, and the person's alone (`atomic_file::write`, which waits for the disk).
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        crate::atomic_file::write(path, &self.to_bytes(), crate::atomic_file::PRIVATE)
    }

    // ---- what is asked of it ---------------------------------------------------------------------------------------------

    /// The run of `lead` that works now, if it has one.
    pub fn running_of(&self, lead: &Lead) -> Option<&Run> {
        self.runs.iter().rev().find(|run| run.state == State::Running && run.is_led_by(lead))
    }

    /// The index of the run that a command is about: the one it names (which must be the caller's when the caller is an agent: a person, which is `by` none, may name
    /// any), else the caller's newest that fits what is wanted.
    fn pick(&self, id: Option<u64>, by: Option<&Lead>, want: Want) -> Result<usize, Refusal> {
        match (id, by) {
            (Some(id), by) => {
                let at = self.runs.iter().position(|run| run.id == id).ok_or(Refusal::NoSuch(id))?;
                if by.is_some_and(|lead| !self.runs[at].is_led_by(lead)) {
                    return Err(Refusal::NotYours(id));
                }
                Ok(at)
            }
            (None, Some(lead)) => {
                let fits = |run: &Run| match want {
                    Want::Working => run.state == State::Running,
                    Want::Open => run.state.is_open(),
                    Want::Resumable => run.state.can_resume(),
                    Want::Any => true,
                };
                // The caller's runs, the newest first. The newest that fits is the one; where none fits the newest is still the one, so that the command says what is the matter with it
                // (`workflow 3 is done already`, `was interrupted`) and not that the agent has none.
                let mut mine: Vec<(usize, &Run)> = self.runs.iter().enumerate().filter(|(_, run)| run.is_led_by(lead)).collect();
                mine.reverse();
                mine.iter().find(|(_, run)| fits(run)).or(mine.first()).map(|(at, _)| *at).ok_or(Refusal::NoRun)
            }
            (None, None) => Err(Refusal::NoRun),
        }
    }

    /// An agent starts a run: `title`, and the names of its phases when it has said them (the first is at work at once). One run at a time for an agent.
    pub fn start(&mut self, lead: &Lead, title: &str, phases: &[String], now: u64) -> Result<u64, Refusal> {
        let title = plain(title, MOST_TITLE);
        if title.is_empty() {
            return Err(Refusal::NoTitle);
        }
        if let Some(open) = self.running_of(lead) {
            return Err(Refusal::Busy { id: open.id, title: open.title.clone() });
        }
        let mut named: Vec<Phase> = Vec::new();
        for text in phases {
            let phase = plain(text, MOST_PHASE);
            if phase.is_empty() || named.iter().any(|known| key(&known.title) == key(&phase)) {
                continue;
            }
            named.push(Phase { title: phase, step: Step::Waiting, began: None, ended: None });
        }
        if named.len() > MOST_PHASES {
            return Err(Refusal::TooManyPhases);
        }
        if let Some(first) = named.first_mut() {
            first.step = Step::Running;
            first.began = Some(now);
        }
        let id = self.next;
        self.next = self.next.saturating_add(1);
        self.runs.push(Run {
            id,
            title,
            lead: lead_of(lead),
            state: State::Running,
            phases: named,
            calls: Vec::new(),
            began: now,
            since: now,
            ended: None,
            said: None,
            here: true,
            gone: None,
        });
        self.prune(now);
        Ok(id)
    }

    /// The run goes to the phase `to` (a phase that the run has not got is added at the end), or to the next one that waits when `to` is none. The one that was at
    /// work is done. Gives the run's number.
    pub fn phase(&mut self, id: Option<u64>, by: Option<&Lead>, to: Option<&str>, now: u64) -> Result<u64, Refusal> {
        let at = self.pick(id, by, Want::Working)?;
        let run = &mut self.runs[at];
        if run.state != State::Running {
            return Err(Refusal::NotWorking { id: run.id, state: run.state });
        }
        let target = match to.map(|to| plain(to, MOST_PHASE)).filter(|to| !to.is_empty()) {
            Some(to) => match run.phases.iter().position(|phase| key(&phase.title) == key(&to)) {
                Some(found) => found,
                None => {
                    if run.phases.len() >= MOST_PHASES {
                        return Err(Refusal::TooManyPhases);
                    }
                    run.phases.push(Phase { title: to, step: Step::Waiting, began: None, ended: None });
                    run.phases.len() - 1
                }
            },
            None => {
                let from = run.current().map_or(0, |current| current + 1);
                let next = run.phases.iter().enumerate().skip(from).find(|(_, phase)| phase.step == Step::Waiting).map(|(found, _)| found);
                next.ok_or(Refusal::NoNext(run.id))?
            }
        };
        for (ix, phase) in run.phases.iter_mut().enumerate() {
            if ix != target && phase.step == Step::Running {
                phase.step = Step::Done;
                phase.ended = Some(now);
            }
        }
        let phase = &mut run.phases[target];
        phase.step = Step::Running;
        phase.began = Some(now);
        phase.ended = None;
        Ok(run.id)
    }

    /// The run is over: done or failed by its agent's word, stopped by the agent or the person. A run that works or waits to be taken up again may end so, and one that
    /// is over already may not. Gives the run's number.
    pub fn finish(&mut self, id: Option<u64>, by: Option<&Lead>, how: Close, said: Option<&str>, now: u64) -> Result<u64, Refusal> {
        let at = self.pick(id, by, Want::Open)?;
        let run = &mut self.runs[at];
        if run.state.is_over() {
            return Err(Refusal::NotWorking { id: run.id, state: run.state });
        }
        run.state = match how {
            Close::Done => State::Done,
            Close::Failed => State::Failed,
            Close::Stopped => State::Stopped,
        };
        run.ended = Some(now);
        run.said = said.map(|said| plain(said, lineage::MOST_SAID)).filter(|said| !said.is_empty());
        for phase in run.phases.iter_mut().filter(|phase| phase.step == Step::Running) {
            phase.ended = Some(now);
            if how == Close::Done {
                phase.step = Step::Done;
            }
        }
        Ok(run.id)
    }

    /// The agent takes a run up again: what a restart interrupted, what the person stopped and what failed. The phase that was at work is at work again (the first
    /// that waits where none was), and the helpers that began before are not its. Gives the run's number.
    pub fn resume(&mut self, id: Option<u64>, by: &Lead, now: u64) -> Result<u64, Refusal> {
        let at = match id {
            // A run that was interrupted may be taken up by another agent that is told its number: the agent that worked it is gone, which is what interrupted it, and the
            // one who tells the number is the person (`Continue` on the card). A run that was stopped or failed is its agent's alone.
            Some(id) => {
                let at = self.runs.iter().position(|run| run.id == id).ok_or(Refusal::NoSuch(id))?;
                if !self.runs[at].is_led_by(by) && self.runs[at].state != State::Interrupted {
                    return Err(Refusal::NotYours(id));
                }
                at
            }
            None => self.pick(None, Some(by), Want::Resumable)?,
        };
        if !self.runs[at].state.can_resume() {
            return Err(Refusal::NotResumable { id: self.runs[at].id, state: self.runs[at].state });
        }
        if let Some(open) = self.running_of(by) {
            return Err(Refusal::Busy { id: open.id, title: open.title.clone() });
        }
        let run = &mut self.runs[at];
        run.state = State::Running;
        run.lead = lead_of(by);
        run.here = true;
        run.since = now;
        run.ended = None;
        run.said = None;
        run.gone = None;
        match run.current() {
            Some(current) => run.phases[current].ended = None,
            None => {
                if let Some(first) = run.phases.iter_mut().find(|phase| phase.step == Step::Waiting) {
                    first.step = Step::Running;
                    first.began = Some(now);
                }
            }
        }
        Ok(run.id)
    }

    /// What the server has learned of the helpers, as one pass: the helpers that began under a run's agent while it worked are its calls (each in the phase that was at
    /// work when it began), how each ended is read from `lineage.json` (`lineage`), and a run whose agent has been in no pane for `GONE_FOR` seconds (`lives` says where a
    /// run's agent is, as the pane tells it, and none where it is nowhere) is interrupted; what the pane has come to say of its agent since (its session, once it is known)
    /// is learned. Whether anything that is kept changed.
    pub fn sync(&mut self, lineage: &Lineage, lives: &dyn Fn(&Run) -> Option<Lead>, now: u64) -> bool {
        let mut changed = false;
        let current = lineage.run();
        for run in &mut self.runs {
            // Only a helper that is still open is looked up: how one that ended ended is final, and a run never takes back what it recorded (a helper that was lost
            // with its run stays lost, whatever its entry still says).
            for call in run.calls.iter_mut().filter(|call| call.ended.is_none()) {
                let Some(kin) = lineage.kin().iter().find(|kin| kin.id == call.kin) else {
                    // An entry that is gone while the helper was open (it was brought back in another entry, or the lineage let it go): nothing says how it ended.
                    call.ended = Some(Ended { how: lineage::End::Lost, at: now });
                    changed = true;
                    continue;
                };
                // What it says while it works is not kept every time: its end is, and carries the last of it.
                if kin.ended.is_some() {
                    call.ended = kin.ended;
                    call.said = kin.said.clone();
                    changed = true;
                }
                if !kin.name.is_empty() && call.name != kin.name {
                    call.name = kin.name.clone();
                    changed = true;
                }
            }
            if run.state != State::Running {
                continue;
            }
            let (since, lead, here) = (run.since, run.lead.clone(), run.here);
            let belongs = |kin: &lineage::Kin| match (&lead.session, &kin.lead.session) {
                (Some(mine), Some(theirs)) => mine == theirs,
                _ => here && kin.run == current && kin.lead.pane == lead.pane,
            };
            for kin in lineage.kin().iter().filter(|kin| kin.began >= since && belongs(kin)) {
                if run.calls.len() >= MOST_CALLS || run.calls.iter().any(|call| call.kin == kin.id) {
                    continue;
                }
                let phase = run
                    .phases
                    .iter()
                    .enumerate()
                    .filter(|(_, phase)| phase.began.is_some_and(|began| began <= kin.began))
                    .max_by_key(|(_, phase)| phase.began)
                    .map(|(at, _)| at);
                run.calls.push(Call { kin: kin.id, name: kin.name.clone(), agent: kin.agent_name(), phase, began: kin.began, ended: kin.ended, said: kin.said.clone() });
                changed = true;
            }
        }
        // The agent of a run is somewhere or the run waits: asked after the helpers, with the runs as they are.
        for run in self.runs.iter_mut().filter(|run| run.state == State::Running) {
            match lives(run) {
                Some(now_lead) => {
                    run.gone = None;
                    let known = lead_of(&now_lead);
                    // What the pane has come to say of its agent is kept (its session is known a moment after it starts); what was said already is not taken back.
                    for (slot, said) in [(&mut run.lead.agent, known.agent), (&mut run.lead.session, known.session), (&mut run.lead.folder, known.folder)] {
                        if slot.is_none() && said.is_some() {
                            *slot = said;
                            changed = true;
                        }
                    }
                    if run.here && run.lead.pane != known.pane {
                        run.lead.pane = known.pane;
                        changed = true;
                    }
                }
                None => {
                    let since = *run.gone.get_or_insert(now);
                    if now.saturating_sub(since) >= GONE_FOR {
                        run.state = State::Interrupted;
                        run.ended = Some(now);
                        run.here = false;
                        run.gone = None;
                        for call in run.calls.iter_mut().filter(|call| call.ended.is_none()) {
                            call.ended = Some(Ended { how: lineage::End::Lost, at: now });
                        }
                        changed = true;
                    }
                }
            }
        }
        if changed {
            self.prune(now);
        }
        changed
    }

    /// What one command does to the runs. `by` is the pane's agent that gave it, or none for a person's own hand (a window, a command outside any pane), which names
    /// the run it means and may end or move any, and starts or takes up none (a run has the agent that works it).
    pub fn apply(&mut self, verb: &WorkflowVerb, by: Option<&Lead>, now: u64) -> Result<Applied, Refusal> {
        let changes = |id: u64| Ok(Applied { id: Some(id), changed: true });
        match verb {
            WorkflowVerb::Start { title, phases } => changes(self.start(by.ok_or(Refusal::NoLead)?, title, phases, now)?),
            WorkflowVerb::Phase { id, to } => changes(self.phase(*id, by, to.as_deref(), now)?),
            WorkflowVerb::Done { id, said } => changes(self.finish(*id, by, Close::Done, said.as_deref(), now)?),
            WorkflowVerb::Fail { id, said } => changes(self.finish(*id, by, Close::Failed, said.as_deref(), now)?),
            WorkflowVerb::Stop { id } => changes(self.finish(*id, by, Close::Stopped, None, now)?),
            WorkflowVerb::Resume { id } => changes(self.resume(*id, by.ok_or(Refusal::NoLead)?, now)?),
            WorkflowVerb::Status { id } => {
                let found = match (id, by) {
                    (Some(id), _) => self.get(*id).map(|run| run.id).ok_or(Refusal::NoSuch(*id))?,
                    (None, Some(lead)) => self.runs[self.pick(None, Some(lead), Want::Any)?].id,
                    (None, None) => self.runs.last().map(|run| run.id).ok_or(Refusal::NoRun)?,
                };
                Ok(Applied { id: Some(found), changed: false })
            }
            WorkflowVerb::List | WorkflowVerb::Watch => Ok(Applied { id: None, changed: false }),
        }
    }

    /// The runs that a `list` tells, newest first and at most `most`: all of them for a person, and for an agent its own and the ones that wait to be taken up again
    /// (an agent that came back in a new session finds the number of its run here).
    pub fn listed(&self, by: Option<&Lead>, most: usize) -> Vec<&Run> {
        self.runs.iter().rev().filter(|run| by.is_none_or(|lead| run.is_led_by(lead) || run.state == State::Interrupted)).take(most).collect()
    }

    /// Lets go of what is older than `KEPT_FOR` (a run that works is not), and of the oldest while there are more than `MOST_RUNS` (runs that are over first).
    pub fn prune(&mut self, now: u64) {
        let floor = now.saturating_sub(KEPT_FOR);
        self.runs.retain(|run| run.state == State::Running || run.touched() >= floor);
        if self.runs.len() > MOST_RUNS {
            let mut order: Vec<(bool, u64, u64)> = self.runs.iter().map(|run| (run.state.is_open(), run.touched(), run.id)).collect();
            order.sort_unstable();
            let go: std::collections::HashSet<u64> = order.iter().take(self.runs.len() - MOST_RUNS).map(|&(_, _, id)| id).collect();
            self.runs.retain(|run| !go.contains(&run.id));
        }
    }
}

// ---- what a command says of a run -----------------------------------------------------------------------------------------------

/// How a helper of a run stands, in a word: at work, or how it ended.
pub fn call_word(call: &WorkflowCall) -> &'static str {
    match call.how {
        None => "working",
        Some(lineage::End::Done) => "done",
        Some(lineage::End::Failed) => "failed",
        Some(lineage::End::Closed) => "closed",
        Some(lineage::End::Lost) => "lost",
    }
}

/// How far the run is: the phase that is at work (or the last that was) and its place among the phases, `Build 2/3`; none for a run with no phases.
pub fn phase_note(run: &WorkflowRun) -> Option<String> {
    let current = run.phases.iter().position(|phase| phase.step == Step::Running).or_else(|| run.phases.iter().rposition(|phase| phase.step == Step::Done))?;
    Some(format!("{} {}/{}", run.phases[current].title, current + 1, run.phases.len()))
}

/// The runs, one line each, newest first: the number, the state, the title and how far it is. `now` is the server's clock when they were told.
pub fn list_text(runs: &[WorkflowRun]) -> String {
    if runs.is_empty() {
        return "no workflow runs".to_string();
    }
    let mut lines = Vec::new();
    for run in runs {
        let note = phase_note(run).map(|note| format!(" ({note})")).unwrap_or_default();
        lines.push(format!("{:<4} {:<12} {}{note}", run.id, run.state.word(), run.title));
    }
    lines.join("\n")
}

/// One run in full, as `cursio workflow status` prints it: where it stands, its phases, and each worker of it with how it stands. `now` is the server's clock when it was told.
pub fn status_text(run: &WorkflowRun, now: u64) -> String {
    let span = |from: u64, to: u64| crate::elapsed::took_secs(to.saturating_sub(from));
    let mut out = format!("workflow {}: {}\n", run.id, run.title);
    let how = match run.ended {
        Some(ended) => format!("{} after {}", run.state.word(), span(run.began, ended)),
        None if run.state == State::Running => format!("running for {}", span(run.began, now)),
        None => format!("{} (began {} ago)", run.state.word(), span(run.began, now)),
    };
    out.push_str(&format!("state:    {how}\n"));
    if let Some(note) = phase_note(run) {
        out.push_str(&format!("phase:    {note}\n"));
    }
    if !run.phases.is_empty() {
        let phases: Vec<String> = run.phases.iter().map(|phase| format!("{} ({})", phase.title, phase.step.word())).collect();
        out.push_str(&format!("phases:   {}\n", phases.join(", ")));
    }
    let (working, done, failed) = (
        run.calls.iter().filter(|call| call.how.is_none()).count(),
        run.calls.iter().filter(|call| call.how == Some(lineage::End::Done)).count(),
        run.calls.iter().filter(|call| matches!(call.how, Some(lineage::End::Failed | lineage::End::Lost | lineage::End::Closed))).count(),
    );
    out.push_str(&format!("workers:  {} ({working} at work, {done} done, {failed} failed or gone)\n", run.calls.len()));
    for call in run.calls.iter().take(12) {
        let phase = call.phase.and_then(|phase| run.phases.get(phase as usize)).map(|phase| format!(" [{}]", phase.title)).unwrap_or_default();
        let said = call.said.as_deref().map(|said| format!(": {said}")).unwrap_or_default();
        out.push_str(&format!("  {}{phase}: {}{said}\n", if call.name.is_empty() { "worker" } else { &call.name }, call_word(call)));
    }
    if run.calls.len() > 12 {
        out.push_str(&format!("  and {} more\n", run.calls.len() - 12));
    }
    if let Some(said) = &run.said {
        out.push_str(&format!("said:     {said}\n"));
    }
    out
}

/// One run as the JSON that `cursio workflow status --json` prints: every key is always there (`null` where there is nothing to say), whatever the run is.
pub fn run_json(run: &WorkflowRun) -> serde_json::Value {
    serde_json::json!({
        "id": run.id,
        "title": run.title,
        "state": run.state.word(),
        "pane": run.pane,
        "phase": run.phases.iter().find(|phase| phase.step == Step::Running).map(|phase| phase.title.clone()),
        "phases": run.phases.iter().map(|phase| serde_json::json!({ "title": phase.title, "state": phase.step.word() })).collect::<Vec<_>>(),
        "helpers": run.calls.iter().map(|call| serde_json::json!({
            "pane": call.pane,
            "name": call.name,
            "agent": call.agent,
            "phase": call.phase.and_then(|phase| run.phases.get(phase as usize)).map(|phase| phase.title.clone()),
            "state": call_word(call),
            "said": call.said,
        })).collect::<Vec<_>>(),
        "began": run.began,
        "ended": run.ended,
        "said": run.said,
    })
}

#[cfg(test)]
mod tests;

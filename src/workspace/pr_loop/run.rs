//! The window's side of the pull request that looks after itself: it reads what the decision needs (the logs of the red checks, what the
//! reviewers wrote), asks `pr_loop::decide` at every look at the pull request, and does what it says, by the doors that already exist:
//! `Workspace::say_to_agent` for the one message to the branch's agent (a Thread's, or one that runs in its own Terminal pane, which is asked once
//! more at the door in the very call that types), `gitops::pr_merge` for the squash. It sends nothing the person did not switch on, never to a
//! pane that is not the branch's own, never to an agent whose power is not what it was when the switch was turned on or cannot be read, never over
//! a question, a person at the keys or words in an agent's box, and it allows no permission ask of anybody (a message to an agent that is there is
//! all it ever sends).
//!
//! It runs where the checks are watched: `ship/branch.rs` asks GitHub for each folder with a Thread, and calls `loop_look` with what it
//! heard (`branch_polled`, `branch_fed`); between looks a timer of ten seconds looks again at what only the window knows (the agent is at work,
//! the person types). What must outlive the window (the switches, the tries, the stops) is in `store`, by the address of the pull request.

use super::store;
use super::terminal_agent::Seated;
use super::{
    Agent, Asked, Line, Look, MERGED_NOTE, Power, Reason, Record, Sent, Step, Switches, Typing, UNREAD, Waiting, Which, comment_hash, decide, gate, line, line_for_agent,
    line_for_comments, line_for_conflict, log_hash, note, words_for_agent,
};
use crate::gitops::{self, CheckState, Mergeable, Pr, PrState};
use crate::workspace::ship::{Do, ask, field, place_of};
use crate::workspace::*;
use serde_json::Value;

/// How often the loop looks again at what only the window knows, while it waits for it.
const RECHECK: Duration = Duration::from_secs(10);

/// How old what reviewers wrote may be when a merge or a send goes by it.
const COMMENTS_FRESH: Duration = Duration::from_secs(20);

/// What the loop read of the checks that failed: their names, the hash of each log and the words the hand way would put on a line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct Ci {
    at: Instant,
    /// The names, sorted, of what the report says failed.
    names: Vec<String>,
    /// The red checks of the pull request as the loop saw them when it asked for the report (the name and the link of the run, sorted): the
    /// logs are those of THESE runs, and a check that fails again in a new run has the same name and another link (`logs_of`).
    runs: Vec<(String, Option<String>)>,
    logs: Vec<(String, u64)>,
    text: String,
}

/// What the loop read of the words of reviewers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct Comments {
    at: Instant,
    /// A hash for each note that is not an approval.
    hashes: Vec<u64>,
    /// The words for a line: none where there is nothing to answer.
    text: Option<String>,
}

/// What the window keeps of the loop of one folder's pull request: not what must outlive it (`Record`, in the file) but what is of this run.
#[derive(Default)]
pub(in crate::workspace) struct Looking {
    /// The pull request that `record` is of: its address. A folder that moves to another branch is another pull request.
    url: Option<String>,
    record: Record,
    /// The pane whose agent is asked: the branch's own Thread, or, where it has none, a Terminal pane with an agent in it (build143); chosen when
    /// a switch is turned on, and by the same rule again where it is gone.
    pane: Option<PaneId>,
    /// Whether some agent stands in a pane of this Task at the last look, whichever agent it is. `pane` cannot tell it since b882: the loop's pane is
    /// only one that holds the agent the loop was turned on for, so a Codex that stands where Claude was has no `pane`, and the stop of an agent that
    /// left must still say that another stands there (b969).
    another: bool,
    /// How that pane was seated when the loop last found one. It stays when the pane goes, so that what is said is what became of it: a Thread
    /// that is gone, or an agent that left its Pane.
    seated: Option<Seated>,
    /// When the loop last sent a message to the pane: a key that follows it within a moment is the loop's own paste and Return, not the person's.
    sent_at: Option<Instant>,
    /// What the loop decided at the last look.
    step: Option<Step>,
    /// A read or a merge that is out.
    busy: Option<Task<()>>,
    timer: Option<Task<()>>,
    /// Since when the agent has been idle after it was last asked.
    idle_since: Option<Instant>,
    ci: Option<Ci>,
    comments: Option<Comments>,
    /// When a read was last tried, so that one that fails is not tried again at once.
    ci_tried: Option<Instant>,
    comments_tried: Option<Instant>,
}

/// What the Branch view needs of the loop of a folder: the switches as the person left them, and the one line under them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct LoopView {
    pub switches: Switches,
    pub line: Option<Line>,
}

impl Looking {
    /// Whether the loop is to do anything for this pull request now: a switch is on and was not stopped.
    pub(in crate::workspace) fn on(&self) -> bool {
        let on = self.record.effective();
        on.fix || on.merge
    }

    /// What the view says of it. A stop that is kept shows over what the decision says, unless the pull request is done. Whether an agent stands in the
    /// pane is what the last look found (`another` is set at every look, and is false where it found none; `loop_stop` takes it away where the door of a
    /// send found a shell): the stop of an agent that left its Pane says so while the Task has none, and says that another stands there where one has
    /// been started in it (b969).
    pub(in crate::workspace) fn view(&self) -> LoopView {
        let done = matches!(self.step, Some(Step::Stop(Reason::Merged | Reason::Closed)));
        let line = match (&self.step, self.record.shown_stop()) {
            (_, Some(reason)) if !done => Some(Line { words: reason.words_where(self.another), tone: reason.tone() }),
            (Some(step), _) => line(step, &self.record.tries),
            (None, _) => None,
        };
        LoopView { switches: self.record.switches, line }
    }
}

/// The words of what `cursio git ci-report` said, as the loop reads them: none where the branch has no pull request or nothing failed.
fn ci_of(value: &Value, at: Instant, runs: Vec<(String, Option<String>)>) -> Option<Ci> {
    let report = field::<gitops::CiReport>(value, "ci")?.received();
    let gitops::Told::Prompt { text, .. } = report.told() else { return None };
    let mut logs: Vec<(String, u64)> =
        report.failed.iter().map(|failed| (failed.name.clone(), if failed.unread.is_some() { UNREAD } else { log_hash(&failed.log) })).collect();
    logs.extend(report.more.iter().map(|name| (name.clone(), UNREAD)));
    let mut names: Vec<String> = logs.iter().map(|(name, _)| name.clone()).collect();
    names.sort();
    Some(Ci { at, names, runs, logs, text })
}

/// What `cursio git pr-comments` said, as the loop reads it: a hash for each note that is not an approval (an approval is nobody asking for
/// anything), and the words for a line.
fn comments_of(value: &Value, at: Instant) -> Option<Comments> {
    let report = field::<gitops::ReviewReport>(value, "comments")?.received();
    // `NoteKind` is not a name this side can write, so it is read by how it is spelled; `approval_is_spelled_as_it_is` pins that.
    let hashes = report.notes.iter().filter(|note| format!("{:?}", note.kind) != "Approved").map(|note| comment_hash(&note.author, note.path.as_deref(), note.line, &note.text)).collect();
    let text = match report.told() {
        gitops::Told::Prompt { text, .. } => Some(text),
        gitops::Told::Nothing(_) => None,
    };
    Some(Comments { at, hashes, text })
}

/// The checks of a pull request that are red, each with the link of the run it is, sorted.
fn red_runs(pr: &Pr) -> Vec<(String, Option<String>)> {
    let mut runs: Vec<(String, Option<String>)> =
        pr.checks.items.iter().filter(|check| check.state == CheckState::Failed).map(|check| (check.name.clone(), check.url.clone())).collect();
    runs.sort();
    runs
}

/// The logs that the loop may judge by: those it read of the very runs that are red now. A check that fails AGAIN in a new run has the same
/// name and another link, and the log that was read is not its log: nothing is said of it until it is read (the end of the first try of the
/// first e2e run of this: the second red run was judged "the same failure" by the log of the run before, and never read).
fn logs_of(ci: Option<&Ci>, red: &[(String, Option<String>)]) -> Vec<(String, u64)> {
    ci.filter(|ci| ci.runs == red).map(|ci| ci.logs.clone()).unwrap_or_default()
}

/// Whether every check of the pull request is done and none is red, cancelled or unclear: what is read of the reviewers is then what decides.
fn settled(pr: &Pr) -> bool {
    pr.state == PrState::Open && !pr.checks.items.iter().any(|check| matches!(check.state, CheckState::Pending | CheckState::Failed | CheckState::Cancelled | CheckState::Unknown))
}

/// What a failed merge is: one that will pass by itself (a look again, a network that comes back, a check that turned red between the look
/// and the merge, a push that came after the commit that was read) is not a refusal, and nothing is stopped for it. A `gh` that could not reach GitHub, or met its rate limit, is that too
/// (fix132 r5, F17: a dropped connection used to stop the loop with `Post "https://api.github.com/graphql": unexpected EOF` as GitHub's
/// own refusal); a certificate that is not accepted stays so, and is a stop.
fn passes_by_itself(error: &gitops::Error) -> bool {
    matches!(error, gitops::Error::Offline { .. } | gitops::Error::Timeout { .. } | gitops::Error::NotReady { .. } | gitops::Error::HeadMoved | gitops::Error::Busy)
        || matches!(error, gitops::Error::GhUnreachable { why, .. } if why.passes())
}

/// `on` or `off`, as the line of `describe` says a switch.
fn on_off(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

/// What GitHub's rules said of a merge they refused, as they said it: the first line of `gh`'s own words, or what the error says where it
/// kept none, less what `gh` puts round them and a person does not read (see `tidy_refusal`). It is for the person's eyes (the line under the
/// switches) and goes to no agent.
fn refusal_words(error: &gitops::Error) -> String {
    // GitHub's rules said nothing where `gh` could not reach it: the sentence is what a person reads, and `gh`'s own line stays behind it.
    if let gitops::Error::GhUnreachable { .. } = error {
        return error.to_string();
    }
    let said = error.output().and_then(|said| said.lines().map(str::trim).find(|line| !line.is_empty())).map_or_else(|| error.to_string(), str::to_string);
    tidy_refusal(&said)
}

/// The words of a refusal without the cross that `gh` draws before them, the `GraphQL:` that names the interface it asked, the `(mergePullRequest)`
/// that names the call, and a full stop at the end: the line under the switches has room for about 70 characters, and those would take a third
/// of it. Words that are nothing but those stay as they were.
fn tidy_refusal(said: &str) -> String {
    let mut words = said.trim();
    for lead in ["X ", "GraphQL: "] {
        words = words.strip_prefix(lead).unwrap_or(words).trim_start();
    }
    if let Some(open) = words.rfind(" (")
        && words.ends_with(')')
        && !words[open + 2..words.len() - 1].contains(' ')
    {
        words = words[..open].trim_end();
    }
    let words = words.trim_end_matches('.');
    if words.is_empty() { said.to_string() } else { words.to_string() }
}

impl Workspace {
    /// Whether the switches are offered in this window: the squash is made by `gh` on this computer, so a window of another computer has
    /// none.
    pub(in crate::workspace) fn loop_offered(&self) -> bool {
        self.machine.is_none()
    }

    /// What the Branch view says of the loop of a folder.
    pub(in crate::workspace) fn loop_view_of(&self, root: &Path) -> Option<LoopView> {
        if !self.loop_offered() {
            return None;
        }
        Some(self.files.card.ship.folders.get(root)?.looking.view())
    }

    /// What a scripted run reads of the loop: a line for each folder whose pull request the loop has looked at, `loop: FOLDER: fix on|off,
    /// merge on|off, WORDS` (`no line` where it has nothing to say). The words are the line under the switches as the person reads it; the
    /// switches are what the person left, so a fix that stopped still says `fix on` and why it stopped.
    pub(in crate::workspace) fn loop_describe(&self, out: &mut String) {
        if !self.loop_offered() {
            return;
        }
        let mut lines: Vec<String> = Vec::new();
        for (root, folder) in &self.files.card.ship.folders {
            if folder.looking.url.is_none() {
                continue;
            }
            let view = folder.looking.view();
            let name = root.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            let words = view.line.map_or_else(|| "no line".to_string(), |line| line.words);
            lines.push(format!("loop: {name}: fix {}, merge {}, {words}\n", on_off(view.switches.fix), on_off(view.switches.merge)));
        }
        lines.sort();
        out.extend(lines);
    }

    fn loop_mut(&mut self, root: &Path) -> Option<&mut Looking> {
        self.files.card.ship.folders.get_mut(root).map(|folder| &mut folder.looking)
    }

    /// The pull request the folder's branch has, as GitHub last said.
    fn loop_pr(&self, root: &Path) -> Option<Pr> {
        match self.files.card.ship.folders.get(root)?.pr.as_ref()? {
            Ok(Some(pr)) => Some(pr.clone()),
            _ => None,
        }
    }

    /// Reads what the file keeps of this pull request, when the folder has not read it yet or has moved to another.
    fn loop_load(&mut self, root: &Path, pr: &Pr) {
        let Some(looking) = self.loop_mut(root) else { return };
        if looking.url.as_deref() != Some(pr.url.as_str()) {
            *looking = Looking { url: Some(pr.url.clone()), record: store::load(&pr.url), ..Looking::default() };
        }
    }

    /// Keeps the record of this folder's pull request. A file that cannot be written is told once, and the record in memory goes on.
    fn loop_save(&mut self, root: &Path, cx: &mut Context<Self>) {
        let Some(looking) = self.files.card.ship.folders.get(root).map(|folder| &folder.looking) else { return };
        let Some(url) = looking.url.clone() else { return };
        if let Err(error) = store::save(&url, &looking.record) {
            let why = crate::io_words::why(&error);
            self.say_here_error(tr_f!("The loop could not keep its tries: {why}", why = why), cx);
        }
    }

    /// The pane that owns the branch of a folder, whose agent is asked. It is a pane in this folder, on the pull request's own branch, that
    /// holds a Thread or, for a Task whose agent was started in its own screen, a Terminal pane with an agent in it (`terminal_agent`: a shell in
    /// front is never one). The pane the loop was given stays while it fits, and what a Task later gains does not take it away. Else a Thread
    /// comes first, the focused one and then the lowest by number, and a Terminal agent after it, chosen the same way. Where the loop was turned on
    /// for a Terminal agent (`Record::agent`), only a pane that holds THAT agent fits: another agent in the same folder and branch is not the Task's
    /// (b882). A pane whose agent cannot be read is not turned away for it.
    fn loop_pane(&mut self, root: &Path, branch: Option<&str>, cx: &gpui_kit::App) -> Option<PaneId> {
        let here = |this: &Self, id: PaneId| {
            this.panes.get(&id).is_some_and(|pane| {
                pane.project.as_ref().is_some_and(|project| project.kind == projects::Kind::Git && project.worktree() == root && project.branch.as_deref() == branch)
            })
        };
        let thread = |this: &Self, id: PaneId| here(this, id) && this.panes.get(&id).is_some_and(|pane| pane.chat.is_some());
        let kept_agent = self.files.card.ship.folders.get(root).and_then(|folder| folder.looking.record.agent.clone());
        let terminal = |this: &Self, id: PaneId| {
            here(this, id)
                && this.loop_terminal_agent_in(id, cx)
                && kept_agent.as_deref().is_none_or(|kept| this.loop_terminal_agent_key(id, cx).is_none_or(|now| now == kept))
        };
        let lowest = |this: &Self, fits: &dyn Fn(&Self, PaneId) -> bool| this.panes.keys().copied().filter(|id| fits(this, *id)).min();
        let given = self.files.card.ship.folders.get(root).and_then(|folder| folder.looking.pane);
        let focused = self.tabs.get(self.active).map(|tab| tab.focused);
        let found = given
            .filter(|id| thread(self, *id) || terminal(self, *id))
            .or_else(|| focused.filter(|id| thread(self, *id)))
            .or_else(|| lowest(self, &thread))
            .or_else(|| focused.filter(|id| terminal(self, *id)))
            .or_else(|| lowest(self, &terminal));
        let seat = found.map(|id| if self.panes.get(&id).is_some_and(|pane| pane.chat.is_some()) { Seated::Thread } else { Seated::Terminal });
        // Whether ANY agent stands in a pane of this Task, not only the one the loop was turned on for: what the line of a stop for an agent that left says.
        let anyone = |this: &Self, id: PaneId| here(this, id) && (this.panes.get(&id).is_some_and(|pane| pane.chat.is_some()) || this.loop_terminal_agent_in(id, cx));
        let another = found.is_some() || lowest(self, &anyone).is_some();
        if let Some(looking) = self.loop_mut(root) {
            looking.pane = found;
            looking.another = another;
            if seat.is_some() {
                looking.seated = seat;
            }
        }
        found
    }

    /// What the agent of a pane may do unasked, now: what a Thread says of itself, and for an agent in a Terminal pane what the words it was
    /// started with say (`terminal_agent`). None where that cannot be read.
    fn loop_power_of(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<Power> {
        let terminal = self.panes.get(&pane)?.terminal.read(cx);
        match terminal.chat() {
            Some(log) => Some(Power::of(&log.who, &log.settings)),
            None => self.loop_terminal_power(pane),
        }
    }

    /// How the agent of a pane stands, and whether the person may be writing to it. A Thread's agent that is not up yet, is at work or waits for an
    /// answer is `Busy`; one whose power is not what it was when the switch was turned on is `Changed`. An agent in a Terminal pane is read by what
    /// the window knows of it (`terminal_agent`), and `sent` is when the loop last sent to the pane.
    fn loop_agent_of(&self, pane: Option<PaneId>, power: Option<&Power>, sent: Option<Instant>, cx: &gpui_kit::App) -> (Agent, Typing) {
        let Some((id, pane)) = pane.and_then(|id| self.panes.get(&id).map(|pane| (id, pane))) else { return (Agent::Gone, Typing::No) };
        let terminal = pane.terminal.read(cx);
        let Some(log) = terminal.chat() else {
            return if pane.chat.is_none() { self.loop_terminal_state(id, power, sent, cx) } else { (Agent::Gone, Typing::No) };
        };
        if log.over {
            return (Agent::Gone, Typing::No);
        }
        let typing = if pane.chat.as_ref().is_some_and(|chat| !chat.read(cx).draft(cx).trim().is_empty()) { Typing::Thread } else { Typing::No };
        if !log.ready {
            return (Agent::Busy, typing);
        }
        if power.is_some_and(|power| *power != Power::of(&log.who, &log.settings)) {
            return (Agent::Changed, typing);
        }
        if log.working.is_some() || log.asked().is_some() {
            return (Agent::Busy, typing);
        }
        (Agent::Idle, typing)
    }

    /// The person turned a switch of the loop on or off for the pull request of this folder. Turning one on fixes what the Thread's agent may
    /// do, so that the loop can tell a change; the tries stay whatever is turned.
    pub(in crate::workspace) fn loop_turn(&mut self, root: &Path, which: Which, on: bool, cx: &mut Context<Self>) {
        let Some(pr) = self.loop_pr(root).filter(|pr| pr.state == PrState::Open) else { return };
        if !self.loop_offered() {
            return;
        }
        self.loop_load(root, &pr);
        // Turning a switch on is the person's choice of the agent again: what the record kept of an earlier choice is not held against the panes now.
        if on && let Some(looking) = self.loop_mut(root) {
            looking.record.agent = None;
        }
        let branch = self.files.card.ship.folders.get(root).and_then(|folder| folder.branch.clone());
        let pane = self.loop_pane(root, branch.as_deref(), cx);
        let power = pane.and_then(|id| self.loop_power_of(id, cx));
        // With no pane to ask there is no agent; an agent in a Terminal pane whose power cannot be read is one that the loop does not know the
        // reach of. The line under the switches says which. What the loop remembers of how the pane was seated tells an agent that left its Pane
        // from a Task that never had one.
        let terminal_seat = pane.is_some_and(|id| self.panes.get(&id).is_some_and(|pane| pane.chat.is_none()));
        let agent = pane.filter(|_| terminal_seat).and_then(|id| self.loop_terminal_agent_key(id, cx));
        let remembered = self.files.card.ship.folders.get(root).and_then(|folder| folder.looking.seated);
        let no_agent = match pane {
            None if remembered == Some(Seated::Terminal) => Some(Reason::AgentLeft),
            None => Some(Reason::AgentGone),
            Some(_) if terminal_seat && power.is_none() => Some(Reason::PowerUnread),
            Some(_) => None,
        };
        let Some(looking) = self.loop_mut(root) else { return };
        looking.record.turn(which, on);
        if on {
            looking.record.power = power;
            looking.record.agent = agent;
            if which == Which::Fix
                && let Some(reason) = no_agent
            {
                looking.record.fix_stop = Some(reason);
            }
        }
        self.loop_save(root, cx);
        self.loop_look(root, cx);
        cx.notify();
    }

    /// A look at the pull request of a folder, with what is known now: what GitHub last said, what was read, how the agent stands. Called
    /// when a poll came back and by the timer. It does what `decide` says, and at most one thing.
    pub(in crate::workspace) fn loop_look(&mut self, root: &Path, cx: &mut Context<Self>) {
        if !self.loop_offered() {
            return;
        }
        let Some(pr) = self.loop_pr(root) else { return };
        self.loop_load(root, &pr);
        let branch = self.files.card.ship.folders.get(root).and_then(|folder| folder.branch.clone());
        let Some(looking) = self.files.card.ship.folders.get(root).map(|folder| &folder.looking) else { return };
        // Both switches are off (nothing was turned on, or the person turned them off again): there is nothing to look after, and a stop that
        // a switch left behind says nothing.
        if looking.record.switches == Switches::default() {
            if let Some(looking) = self.loop_mut(root) {
                looking.step = None;
                looking.timer = None;
            }
            return;
        }
        let power = looking.record.power.clone();
        let sent = looking.sent_at;
        // A conflict with the base is told by the head of the pull request and the commit that the base stands at (`Tries::told_conflict`). The base
        // is read only where the pull request conflicts and the loop is to mend it: a look that has no conflict to tell asks git nothing.
        let conflict: Option<(String, String)> = (looking.record.effective().fix && pr.mergeable == Mergeable::Conflicting)
            .then(|| (pr.head_sha.clone(), gitops::base_tip(root, &pr.base).unwrap_or_default()));
        let conflict_new = conflict.as_ref().is_some_and(|(head, base)| !looking.record.tries.told_conflict(head, base));
        let pane = self.loop_pane(root, branch.as_deref(), cx);
        let (mut agent, typing) = self.loop_agent_of(pane, power.as_ref(), sent, cx);
        // The pane of an agent that was in its own screen is gone: it left its Pane, which is not a Thread that is gone.
        if pane.is_none() && self.files.card.ship.folders.get(root).and_then(|folder| folder.looking.seated) == Some(Seated::Terminal) {
            agent = Agent::Left;
        }
        let now = Instant::now();
        let current = if power.is_none() && agent == Agent::Idle { pane.and_then(|id| self.loop_power_of(id, cx)) } else { None };
        let Some(looking) = self.loop_mut(root) else { return };
        // A power that was not fixed (a file of an older build) is fixed now, as the person sees the Thread at rest.
        if looking.record.power.is_none() {
            looking.record.power = current;
        }
        match agent {
            Agent::Idle if looking.record.tries.sent > 0 => {
                looking.idle_since.get_or_insert(now);
            }
            Agent::Idle => {}
            _ => looking.idle_since = None,
        }
        let quiet = looking.idle_since.map(|since| now.saturating_duration_since(since));
        let switches = looking.record.effective();
        let busy = looking.busy.is_some();
        // What reviewers wrote decides once the checks are done, so it is read then: fresh enough for a send or a merge to go by it.
        let fresh = |at: Instant| now.saturating_duration_since(at) < COMMENTS_FRESH;
        let retry = |tried: Option<Instant>| tried.is_none_or(|at| now.saturating_duration_since(at) >= RECHECK);
        let wants_comments = (switches.fix || switches.merge) && settled(&pr) && !looking.comments.as_ref().is_some_and(|comments| fresh(comments.at));
        if wants_comments {
            if !busy && retry(looking.comments_tried) {
                looking.comments_tried = Some(now);
                self.loop_read_comments(root, cx);
            } else {
                self.loop_stand(root, Step::Wait(Waiting::Reading), cx);
            }
            return;
        }
        let new_comments = looking.comments.as_ref().map_or(0, |comments| looking.record.tries.new_of(&comments.hashes));
        let logs = logs_of(looking.ci.as_ref(), &red_runs(&pr));
        let look = Look { pr: &pr, logs: &logs, new_comments, switches, tries: &looking.record.tries, agent, typing, sending: busy, quiet, conflict_new };
        let step = decide(&look);
        let unread = look.unread();
        let ci_tried = looking.ci_tried;
        match step {
            Step::SendFix { .. } if !unread.is_empty() => {
                if !busy && retry(ci_tried) {
                    if let Some(looking) = self.loop_mut(root) {
                        looking.ci_tried = Some(now);
                    }
                    self.loop_read_ci(root, cx);
                } else {
                    self.loop_stand(root, Step::Wait(Waiting::Reading), cx);
                }
            }
            Step::SendFix { checks } => self.loop_send_fix(root, &pr, checks, cx),
            Step::SendComments => self.loop_send_comments(root, cx),
            Step::SendConflict => self.loop_send_conflict(root, &pr, conflict.unwrap_or_default(), cx),
            Step::Merge => self.loop_merge(root, pr.number, &pr.head_sha, cx),
            Step::Stop(reason) => self.loop_stop(root, reason, cx),
            step @ Step::Wait(_) => self.loop_stand(root, step, cx),
        }
    }

    /// The pull request is asked of GitHub again as soon as the watcher lets two asks be: by the folder's own watcher, and by the panel's
    /// when the panel shows this folder, for then it is the panel's poll that asks for it (`branch_covered`, `branch_fed`) and the folder's
    /// own watcher is never asked (the first e2e run of this: after a send the next look came two minutes on, the panel's quiet look).
    pub(in crate::workspace) fn loop_nudge(&mut self, root: &Path, cx: &mut Context<Self>) {
        self.branch_nudge(root, cx);
        if self.branch_covered(root) {
            self.ship_refresh_pr(cx);
        }
    }

    /// The loop stands at this step: it is what the line says. Where what it waits for is what only the window knows, a timer looks again.
    fn loop_stand(&mut self, root: &Path, step: Step, cx: &mut Context<Self>) {
        let local = matches!(
            step,
            Step::Wait(Waiting::Agent | Waiting::Typing | Waiting::PaneTyping | Waiting::BoxUnread | Waiting::Sending | Waiting::Fixed | Waiting::Reading)
        );
        let fixed = step == Step::Wait(Waiting::Fixed);
        let Some(looking) = self.loop_mut(root) else { return };
        let changed = looking.step.as_ref() != Some(&step);
        looking.step = Some(step);
        looking.timer = None;
        if local {
            let asked = root.to_path_buf();
            looking.timer = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(RECHECK).await;
                let _ = this.update(cx, |this, cx| this.loop_look(&asked, cx));
            }));
        }
        if fixed {
            // The checks are asked again: the push of the agent shows there. The watcher never lets two asks be less than 15 seconds apart.
            self.loop_nudge(root, cx);
        }
        if changed {
            cx.notify();
        }
    }

    /// The loop stopped, or the pull request is done. What stops the fixing stays until the person turns the switch off and on again.
    fn loop_stop(&mut self, root: &Path, reason: Reason, cx: &mut Context<Self>) {
        let keeps = !matches!(reason, Reason::Merged | Reason::Closed);
        if let Some(looking) = self.loop_mut(root) {
            // An agent that left its Pane has no pane now, whatever the look before found: the door of a send finds it where a shell took the pane
            // between that look and the send, and the line must say that the agent is not there, not that another stands in its place (b969).
            if matches!(reason, Reason::AgentLeft) {
                looking.pane = None;
                looking.another = false;
            }
            if keeps && looking.record.fix_stop.is_none() {
                looking.record.fix_stop = Some(reason.clone());
            }
            looking.step = Some(Step::Stop(reason));
            looking.timer = None;
        }
        if keeps {
            self.loop_save(root, cx);
        }
        cx.notify();
    }

    // ---- reading ---------------------------------------------------------------------------------

    fn loop_read_ci(&mut self, root: &Path, cx: &mut Context<Self>) {
        let Ok(place) = place_of(&self.config, self.machine.as_deref()) else { return };
        let asked = root.to_path_buf();
        // What is read is the log of the runs that are red as the loop sees them now.
        let runs = self.loop_pr(root).map(|pr| red_runs(&pr)).unwrap_or_default();
        let Some(looking) = self.loop_mut(root) else { return };
        looking.busy = Some(cx.spawn(async move |this, cx| {
            let at = asked.clone();
            let said = cx.background_executor().spawn(async move { ask(&place, &at, &Do::CiReport) }).await;
            let _ = this.update(cx, |this, cx| {
                let ci = said.ok().and_then(|value| ci_of(&value, Instant::now(), runs));
                if let Some(looking) = this.loop_mut(&asked) {
                    looking.busy = None;
                    looking.ci = ci;
                }
                this.loop_look(&asked, cx);
            });
        }));
    }

    fn loop_read_comments(&mut self, root: &Path, cx: &mut Context<Self>) {
        let Ok(place) = place_of(&self.config, self.machine.as_deref()) else { return };
        let asked = root.to_path_buf();
        let Some(looking) = self.loop_mut(root) else { return };
        looking.busy = Some(cx.spawn(async move |this, cx| {
            let at = asked.clone();
            let said = cx.background_executor().spawn(async move { ask(&place, &at, &Do::PrComments) }).await;
            let _ = this.update(cx, |this, cx| {
                let read = said.ok().and_then(|value| comments_of(&value, Instant::now()));
                let mut first = false;
                if let Some(looking) = this.loop_mut(&asked) {
                    looking.busy = None;
                    // What was written before the loop began to look is not for the loop to answer.
                    if let Some(read) = &read
                        && !looking.record.tries.looked
                    {
                        looking.record.tries.first_look(&read.hashes);
                        first = true;
                    }
                    if read.is_some() {
                        looking.comments = read;
                    }
                }
                if first {
                    this.loop_save(&asked, cx);
                }
                this.loop_look(&asked, cx);
            });
        }));
    }

    // ---- doing -----------------------------------------------------------------------------------

    /// Says words to the agent of a pane, in the one way there is (`say_to_agent`), and tells the Thread so where the pane is one. Why it was not sent
    /// comes back. An agent in its own screen is told by what is typed there, and the Branch view's line and the tries say it: a Terminal pane has no
    /// history to leave a note in.
    fn loop_say(&mut self, pane: PaneId, words: &str, note_words: String, cx: &mut Context<Self>) -> Result<(), String> {
        self.say_to_agent(pane, words, &crate::quick_entry::Carry::default(), cx)?;
        if self.panes.get(&pane).is_some_and(|pane| pane.chat.is_some()) {
            self.loop_note(pane, note_words, cx);
        }
        Ok(())
    }

    /// Whether what goes to this pane is ONE line: it is a Terminal pane (no Thread) whose program does not keep a paste as one piece, so a text of
    /// several lines would run as commands there (`keeps_pastes`, the question that `say_to_agent` asks as well).
    fn loop_takes_one_line(&self, pane: PaneId, cx: &gpui_kit::App) -> bool {
        self.panes.get(&pane).is_some_and(|pane| pane.chat.is_none()) && !self.keeps_pastes(pane, cx)
    }

    /// What stands at the door of a Terminal pane at the moment of the send: the pane asked once more, in this very call, with what it is now and
    /// not what the look saw: the program in front must still be an agent (a shell that took the pane would run what is typed), nothing is asked on
    /// the screen, no key was just pressed and no words are in the box. The same gate as `decide`'s (`gate`). None for a Thread, whose door is
    /// `say_to_agent`, and where the pane may be told something.
    fn loop_door(&self, root: &Path, pane: PaneId, cx: &gpui_kit::App) -> Option<Step> {
        if self.panes.get(&pane).is_none_or(|pane| pane.chat.is_some()) {
            return None;
        }
        let looking = self.files.card.ship.folders.get(root).map(|folder| &folder.looking)?;
        let (agent, typing) = self.loop_terminal_state(pane, looking.record.power.as_ref(), looking.sent_at, cx);
        gate(agent, typing)
    }

    /// Leaves a line in the Thread's history: nothing the loop does is hidden.
    fn loop_note(&self, pane: PaneId, text: String, cx: &mut Context<Self>) {
        if let Some(terminal) = self.panes.get(&pane).map(|pane| pane.terminal.clone()) {
            terminal.read(cx).send_chat(&crate::chat::Input::Note { text });
        }
    }

    fn loop_send_fix(&mut self, root: &Path, pr: &Pr, checks: Vec<String>, cx: &mut Context<Self>) {
        let Some(looking) = self.files.card.ship.folders.get(root).map(|folder| &folder.looking) else { return };
        let (Some(pane), Some(ci)) = (looking.pane, looking.ci.clone()) else { return };
        let tries = looking.record.tries.sent.saturating_add(1);
        let words = if self.loop_takes_one_line(pane, cx) { line_for_agent(&checks, &pr.head, tries) } else { words_for_agent(&ci.text, &pr.head, tries) };
        let red: Vec<Sent> = checks
            .iter()
            .map(|name| Sent {
                name: name.clone(),
                url: pr.checks.items.iter().find(|check| check.name == *name).and_then(|check| check.url.clone()),
                log: ci.logs.iter().find(|(known, _)| known == name).map_or(UNREAD, |(_, hash)| *hash),
            })
            .collect();
        let mut after = looking.record.tries.clone();
        after.asked_fix(red);
        let said = note(Asked::Checks, &after);
        self.loop_sent(root, pane, &words, said, after, cx);
    }

    fn loop_send_comments(&mut self, root: &Path, cx: &mut Context<Self>) {
        let Some(looking) = self.files.card.ship.folders.get(root).map(|folder| &folder.looking) else { return };
        let (Some(pane), Some(comments)) = (looking.pane, looking.comments.clone()) else { return };
        let Some(text) = comments.text.clone() else { return };
        let tries = looking.record.tries.sent.saturating_add(1);
        let branch = self.loop_pr(root).map(|pr| pr.head).unwrap_or_default();
        let words = if self.loop_takes_one_line(pane, cx) { line_for_comments(&branch, tries) } else { words_for_agent(&text, &branch, tries) };
        let mut after = looking.record.tries.clone();
        after.asked_comments(&comments.hashes);
        let said = note(Asked::Comments, &after);
        self.loop_sent(root, pane, &words, said, after, cx);
    }

    /// The pull request conflicts with its base and this head and this base were not told: one line that names them. The same words go to a Thread and
    /// to a pane that runs lines as commands, for they carry nothing of anybody's but the two names. The pair is kept with the try.
    fn loop_send_conflict(&mut self, root: &Path, pr: &Pr, pair: (String, String), cx: &mut Context<Self>) {
        let Some(looking) = self.files.card.ship.folders.get(root).map(|folder| &folder.looking) else { return };
        let Some(pane) = looking.pane else { return };
        let tries = looking.record.tries.sent.saturating_add(1);
        let words = line_for_conflict(&pr.base, &pr.head, tries);
        let mut after = looking.record.tries.clone();
        after.asked_conflict(&pair.0, &pair.1);
        let said = note(Asked::Conflict, &after);
        self.loop_sent(root, pane, &words, said, after, cx);
    }

    /// The message goes: when it is taken the tries are what they are after it, the Thread keeps a note, and the pull request is looked at
    /// again soon (the push of the agent shows in its checks); when it is refused the loop stops, and says why.
    fn loop_sent(&mut self, root: &Path, pane: PaneId, words: &str, said: String, after: super::Tries, cx: &mut Context<Self>) {
        // A pane of its own screen is asked once more before the first byte: nothing is typed into what it is not now (a shell, a question, a person).
        match self.loop_door(root, pane, cx) {
            Some(Step::Stop(reason)) => return self.loop_stop(root, reason, cx),
            Some(step) => return self.loop_stand(root, step, cx),
            None => {}
        }
        // The time of the send is taken BEFORE the words go: the keys that the window writes for them (the paste, then the Return) come after it,
        // and they are the loop's own, not a person's (`terminal_agent::is_person`).
        let was = self.loop_mut(root).and_then(|looking| looking.sent_at.replace(Instant::now()));
        match self.loop_say(pane, words, said, cx) {
            Ok(()) => {
                if let Some(looking) = self.loop_mut(root) {
                    looking.record.tries = after;
                    looking.idle_since = None;
                    // What was read has been told: the agent is about to change what is red, so the next red is read again, whatever its link.
                    looking.ci = None;
                    looking.ci_tried = None;
                }
                self.loop_save(root, cx);
                self.loop_stand(root, Step::Wait(Waiting::Agent), cx);
                self.loop_nudge(root, cx);
            }
            Err(why) => {
                if let Some(looking) = self.loop_mut(root) {
                    looking.sent_at = was;
                }
                self.loop_stop(root, Reason::SendRefused(why), cx)
            }
        }
    }

    fn loop_merge(&mut self, root: &Path, number: u64, head: &str, cx: &mut Context<Self>) {
        let asked = root.to_path_buf();
        // The commit whose checks the loop read: a push that came after it is not merged under them (`pr_merge` refuses it, and the next look decides).
        let seen = Some(head.to_string()).filter(|sha| !sha.is_empty());
        // As for the sheet of a Task: the lines that name an agent are left out of the message only when the key says so.
        let how = gitops::MergeAs { drop_agent_line: self.config.merge_drop_agent_line };
        let Some(looking) = self.loop_mut(root) else { return };
        looking.step = Some(Step::Merge);
        looking.busy = Some(cx.spawn(async move |this, cx| {
            let at = asked.clone();
            let result = cx.background_executor().spawn(async move { gitops::pr_merge_with(&at, number, seen.as_deref(), how) }).await;
            let _ = this.update(cx, |this, cx| this.loop_merged(&asked, result, cx));
        }));
        cx.notify();
    }

    /// The merge came back: it is done (and the Thread says so), or GitHub's own rules refused it and the line says what they said and
    /// nothing else happens, or it was not the time (a check turned red, the network went) and the next look decides again.
    fn loop_merged(&mut self, root: &Path, result: Result<(), gitops::Error>, cx: &mut Context<Self>) {
        let pane = self.loop_mut(root).map(|looking| {
            looking.busy = None;
            looking.pane
        });
        match result {
            Ok(()) => {
                if let Some(pane) = pane.flatten() {
                    self.loop_note(pane, tr!(MERGED_NOTE).to_string(), cx);
                }
                if let Some(looking) = self.loop_mut(root) {
                    looking.step = Some(Step::Stop(Reason::Merged));
                    looking.timer = None;
                }
                // GitHub has just said it squashed the pull request: the chip and the Branch view say so at once (the foot that offers the merge
                // must not stand there for the 15 seconds that two looks are apart), and the look that follows confirms it.
                if let Some(Ok(Some(pr))) = self.files.card.ship.folders.get_mut(root).and_then(|folder| folder.pr.as_mut()) {
                    pr.state = PrState::Merged;
                }
                self.branch_nudge(root, cx);
                // The panel that stands on this folder asks about its pull request now, as it does when a merge from the Board ends: it keeps
                // its own look, and would keep the old words until the next quiet one (two minutes on).
                if self.files.tree.as_ref().is_some_and(|tree| tree.root() == root) {
                    self.ship_pr_changed(cx);
                }
            }
            Err(error) if passes_by_itself(&error) => self.loop_stand(root, Step::Wait(Waiting::Checks), cx),
            Err(error) => {
                if let Some(looking) = self.loop_mut(root) {
                    looking.record.merge_stop = Some(Reason::MergeRefused(refusal_words(&error)));
                    looking.step = Some(Step::Wait(Waiting::Off));
                }
                self.loop_save(root, cx);
            }
        }
        cx.notify();
    }
}

#[cfg(test)]
#[path = "run_tests.rs"]
mod tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "run_window_tests.rs"]
mod window_tests;

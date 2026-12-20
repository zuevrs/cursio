//! What holds the answer of a Thread, told from what the agent said and nothing else.
//!
//! A turn that is not over can be waiting on very different things: a question or an approval that only the person can answer, a command whose call is still
//! open, a helper that the turn waits for, a background task that will wake the agent when it ends. And beside those, things that only run: a program the
//! agent left going, a task that wakes nobody. The Thread said these in four places (the card over the field, the live line, the helpers' list, the tray)
//! and none of them said which was which. This file joins them by identity, once, as plain data (`join`), so that the line under the last row
//! (`work_block`) says each thing once and a test needs no window.
//!
//! The rules are the agent's own words and no guess. A question is the call it is about (`Ask::call`), so an approval and the command it asks about are one entry.
//! A helper holds the turn when the call that began it is still open, or when it was told to run apart and will wake the agent (`Subagent::detached` and
//! `wakes_nobody`); a task that wakes nobody only runs. A helper whose call is not known to be open, and that was not said to run apart, is listed and not claimed
//! either way (`Role::Unknown`). A foreground command is listed once it has been going for a while (`LONG_CALL`, the pause after which Cursor offers to put a command in
//! the background), so that a call of a second comes and goes without the line flickering.

use crate::acp::plan::{AgentStatus, Subagent};
use crate::chat::{Ask, AskKind};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How many entries are listed before the rest are counted (`and 3 more`).
pub(super) const MOST: usize = 6;

/// How long a command is going before it is listed.
pub(super) const LONG_CALL: Duration = Duration::from_secs(5);

/// How long what the Thread saw of its open commands waits for them to be told open again after the Thread was told again from its start (`Seen::told_again`). A long Thread is told in parts
/// over seconds, so the wait is far longer than any telling; a command that is not told open by then is not coming back, and what was kept of it is let go.
const CARRIED_FOR: Duration = Duration::from_secs(120);

/// How many finished entries are kept to be looked at again.
const KEPT: usize = 12;

/// What an entry is, for as long as it is the same thing: a question is its number, a call and a helper and a task are the id that the agent gave.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Key {
    Ask(u64),
    Call(String),
    Helper(String),
    Task(String),
}

impl Key {
    /// Whether what ended is kept to be looked at again: a helper and a task have no line of their own in the Thread once they are over, as a question (the line it leaves
    /// when it is answered) and a command (its row) have.
    fn keeps(&self) -> bool {
        matches!(self, Key::Helper(_) | Key::Task(_))
    }
}

/// What is known of whether the turn waits for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    /// The agent's data says the turn waits for it.
    Holds,
    /// Listed, and not claimed either way.
    Unknown,
}

/// Why the turn waits for it, as the data says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Why {
    /// Only the person can answer it.
    Answer(AskKind),
    /// The call that began it is still open.
    Call,
    /// It runs apart and wakes the agent when it ends.
    Wakes,
}

/// Where `Go to` takes the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Go {
    /// The card that asks, over the field.
    Question,
    /// The row of a call, by the id that the agent gave it: the row is looked for when the press comes, and not by a number that rows may have left.
    Call(String),
    /// The list of what the agent left running, where a task's Log, Stop and Terminal are (`ChatView::show_running`).
    Tray,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Entry {
    pub key: Key,
    pub role: Role,
    pub why: Option<Why>,
    pub label: String,
    /// What it is doing now, in one line, where it said.
    pub doing: Option<String>,
    pub go: Option<Go>,
}

/// A call of this turn, as far as the join needs it. Only the calls that matter are given: the ones that are open, the one a question is about and the ones that
/// began a helper.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Call {
    pub id: String,
    pub label: String,
    pub open: bool,
    /// A command, and not a read or a search: only commands are listed on their own.
    pub command: bool,
}

pub(super) struct Given<'a> {
    pub asked: Option<&'a Ask>,
    pub calls: &'a [Call],
    pub roster: &'a [Subagent],
    /// Programs that the agent left running: they only run, and the tray lists them.
    pub programs: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Join {
    pub holds: Vec<Entry>,
    pub unknown: Vec<Entry>,
    /// Things that only run beside the turn (tasks that wake nobody, programs left running): counted, and listed by the tray.
    pub alone: usize,
}

impl Join {
    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.holds.is_empty() && self.unknown.is_empty() && self.alone == 0
    }

    /// Whether anything is worth a line under the last row: something that the agent's own data says the turn waits for. What only runs (a program, a task that wakes nobody) is the tray's
    /// business, and a helper that is not known to be waited for is listed beside the things that are and is no reason for a line of its own: the line does not guess.
    pub(super) fn has_lines(&self) -> bool {
        !self.holds.is_empty()
    }

    pub(super) fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.holds.iter().chain(self.unknown.iter())
    }

    /// Whether the turn waits on one question or approval and on nothing else: the card over the field asks it, and a line under the last row would say it twice.
    pub(super) fn only_asks(&self) -> bool {
        self.unknown.is_empty() && matches!(self.holds.as_slice(), [only] if matches!(only.key, Key::Ask(_)))
    }
}

/// A row that the agent told as a background task of its own (it has a kind). The agent's own turn run as a job is one of them too, and `join` leaves it out: it is not a helper.
fn is_task(row: &Subagent) -> bool {
    row.task_type.is_some()
}

pub(super) fn at_work(row: &Subagent) -> bool {
    matches!(row.status, AgentStatus::Pending | AgentStatus::Running)
}

fn clean(text: &str) -> Option<String> {
    crate::wire::tidy(text, crate::running::LABEL_MOST)
}

/// What a helper is doing, in the words it gave: the step it says it is at, what it said it means to do, or the tool it uses.
fn helper_doing(row: &Subagent) -> Option<String> {
    let glance = row.glance.as_ref();
    let said = glance.and_then(|glance| [glance.stage.as_deref(), glance.intent.as_deref(), glance.tool.as_deref()].into_iter().flatten().find_map(clean));
    said.or_else(|| (row.status == AgentStatus::Pending).then(|| tr!("Starting").to_string()))
}

fn helper_label(row: &Subagent) -> String {
    [&row.description, &row.task, &row.agent].into_iter().find_map(|text| clean(text)).unwrap_or_else(|| tr!("Helper").to_string())
}

fn call_of<'a>(calls: &'a [Call], id: &str) -> Option<&'a Call> {
    calls.iter().find(|call| call.id == id)
}

/// The entries of one Thread, joined. `old_enough` says of a command's id whether it has been going for `LONG_CALL`.
pub(super) fn join(given: &Given, old_enough: &dyn Fn(&str) -> bool) -> Join {
    let mut out = Join::default();
    // The call that a question is about stands for it (the approval of a command is the command's line), and the call that began a helper stands for the helper.
    let asked_call = given.asked.and_then(|ask| ask.call());
    let mut joined: Vec<&str> = Vec::new();
    if let Some(ask) = given.asked {
        let words = match ask.what {
            AskKind::Question => tr!("Waiting for your answer"),
            AskKind::Permission | AskKind::Plan => tr!("Waiting for your approval"),
        };
        let call = asked_call.and_then(|id| call_of(given.calls, id));
        let label = call.map(|call| call.label.clone()).filter(|label| !label.is_empty()).or_else(|| clean(&ask.title)).unwrap_or_else(|| tr!("A question").to_string());
        if let Some(call) = call {
            joined.push(call.id.as_str());
        }
        out.holds.push(Entry {
            key: Key::Ask(ask.id),
            role: Role::Holds,
            why: Some(Why::Answer(ask.what)),
            label,
            doing: Some(words.to_string()),
            go: Some(Go::Question),
        });
    }
    // Helpers, and tasks that will wake the agent.
    for row in given.roster.iter().filter(|row| at_work(row) && !row.id.trim().is_empty()) {
        if is_task(row) {
            // A task is told as one when it runs apart (`tray::tasks_of`): one that wakes nobody only runs.
            if !row.detached || row.task_type.as_deref() == Some("turn") {
                continue;
            }
            if row.wakes_nobody {
                out.alone += 1;
                continue;
            }
            if out.holds.iter().any(|entry| entry.key == Key::Task(row.id.clone())) {
                continue;
            }
            out.holds.push(Entry {
                key: Key::Task(row.id.clone()),
                role: Role::Holds,
                why: Some(Why::Wakes),
                label: clean(&row.description).unwrap_or_else(|| tr!(crate::words_running::PROCESSES.unnamed_task).to_string()),
                doing: row.task_type.as_deref().map(|kind| super::tray::kind_words(kind)),
                go: Some(Go::Tray),
            });
            continue;
        }
        if out.holds.iter().chain(out.unknown.iter()).any(|entry| entry.key == Key::Helper(row.id.clone())) {
            continue;
        }
        let parent = row.parent_call.as_deref().filter(|id| !id.is_empty()).and_then(|id| call_of(given.calls, id));
        let (role, why) = if row.detached {
            if row.wakes_nobody { out.alone += 1; continue } else { (Role::Holds, Some(Why::Wakes)) }
        } else if parent.is_some_and(|call| call.open) {
            (Role::Holds, Some(Why::Call))
        } else {
            (Role::Unknown, None)
        };
        let entry = Entry {
            key: Key::Helper(row.id.clone()),
            role,
            why,
            label: helper_label(row),
            doing: helper_doing(row),
            go: parent.map(|call| Go::Call(call.id.clone())),
        };
        match role {
            Role::Holds => out.holds.push(entry),
            Role::Unknown => out.unknown.push(entry),
        }
        if let Some(call) = parent {
            joined.push(call.id.as_str());
        }
    }
    // Commands that have been going for a while and are not told by a question or a helper already.
    for call in given.calls.iter().filter(|call| call.open && call.command && !joined.contains(&call.id.as_str()) && old_enough(&call.id)) {
        out.holds.push(Entry {
            key: Key::Call(call.id.clone()),
            role: Role::Holds,
            why: Some(Why::Call),
            label: call.label.clone(),
            doing: Some(tr!("Running").to_string()),
            go: Some(Go::Call(call.id.clone())),
        });
    }
    out.alone += given.programs;
    out
}

/// What a finished entry is kept as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Ended {
    pub key: Key,
    pub label: String,
    /// How long it stood, in seconds, as far as it was watched.
    pub secs: u64,
}

/// Whose turn a command was seen in: the session and the agent of the Thread, and how many of the person's messages had had their turn. After the Thread is told again from its start a command
/// with the same call id is the same command only where all three are the same: another message is another turn, and an agent gives the same ids again to the next one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct TurnId {
    pub session: Option<String>,
    pub who: String,
    pub sent: usize,
}

/// What the Thread saw of its open commands when it was told again from its start: the time each was first seen, and whose turn it was, until they are told open again (`Seen::told_again`).
struct Carried {
    of: TurnId,
    calls: HashMap<String, Instant>,
    /// When the Thread was last told again: what is kept is let go `CARRIED_FOR` after it.
    since: Instant,
}

/// The first time each entry was seen, and what went. It is the Thread's own record of its turn: a turn that has none of it (a window opened after the work
/// began) lists what is going on and nothing of what went.
#[derive(Default)]
pub(super) struct Seen {
    first: HashMap<Key, Instant>,
    calls: HashMap<String, Instant>,
    /// Whose turn `calls` were seen in, at the last look that had one open: what the Thread tells again is matched with it.
    stood_for: Option<TurnId>,
    /// The open commands that were seen before the Thread was told again from its start, while they wait to be told open again.
    carried: Option<Carried>,
    ended: Vec<Ended>,
    turn: usize,
    /// What stood at the last look, to tell what has gone.
    last: Vec<(Key, String)>,
}

impl Seen {
    pub(super) fn ended(&self) -> &[Ended] {
        &self.ended
    }

    /// The turn that was last written down (`note`), for a look at a time when the rows are not walked.
    pub(super) fn turn(&self) -> usize {
        self.turn
    }

    /// The commands that are open now are written down with the time they were first seen, and the ones that are not are let go. A command that was seen open before the Thread was told again
    /// from its start, in the same turn (`of`), is the same command and has that time (`told_again`): its pause is not counted from the start again. No time is made up for a command that was
    /// not seen: it is counted from now.
    pub(super) fn note_open<'a>(&mut self, open: impl Iterator<Item = &'a str>, now: Instant, of: &TurnId) {
        let open: Vec<&str> = open.collect();
        self.calls.retain(|id, _| open.contains(&id.as_str()));
        if self.carried.as_ref().is_some_and(|kept| now.saturating_duration_since(kept.since) >= CARRIED_FOR) {
            self.carried = None;
        }
        for id in open {
            let kept = self.carried.as_mut().filter(|kept| kept.of == *of).and_then(|kept| kept.calls.remove(id));
            let first = self.calls.entry(id.to_string()).or_insert(now);
            // The earlier of the two is the true one: a command that was told open before the turn was told in full is not younger for it.
            if let Some(kept) = kept {
                *first = (*first).min(kept);
            }
        }
        if self.carried.as_ref().is_some_and(|kept| kept.calls.is_empty()) {
            self.carried = None;
        }
        self.stood_for = (!self.calls.is_empty()).then(|| of.clone());
    }

    /// The Thread was told again from its start (`ChatLog::replays`): the commands that were open, and when each was first seen, are kept aside for the same commands to come back with. The rows
    /// are made again in the meantime, a long Thread in parts with frames between them, and in a frame between two parts nothing is open, so the times would be let go with the commands.
    /// Only what was seen is kept; a command that is told open and was never seen is counted from when it is seen.
    pub(super) fn told_again(&mut self, now: Instant) {
        let fresh = |kept: &Carried| now.saturating_duration_since(kept.since) < CARRIED_FOR;
        let held = std::mem::take(&mut self.calls);
        let of = self.stood_for.take();
        let before = self.carried.take().filter(fresh);
        self.carried = match of {
            Some(of) if !held.is_empty() => {
                let mut calls = held;
                // What an earlier telling kept for this turn and nothing has claimed yet goes along, with the earlier time for a command that is in both.
                for (id, first) in before.filter(|before| before.of == of).into_iter().flat_map(|before| before.calls) {
                    let slot = calls.entry(id).or_insert(first);
                    *slot = (*slot).min(first);
                }
                Some(Carried { of, calls, since: now })
            }
            // Nothing was open: what an earlier telling kept is kept as it was, for as long again.
            _ => before.map(|before| Carried { since: now, ..before }),
        };
    }

    pub(super) fn old_enough(&self, id: &str, now: Instant, long: Duration) -> bool {
        self.calls.get(id).is_some_and(|first| now.saturating_duration_since(*first) >= long)
    }

    /// Writes down what stands now; what stood at the last look and does not any more goes into the record of this turn. A new turn (`turn` counts the messages of the
    /// person that have had theirs) starts the record again.
    pub(super) fn note(&mut self, join: &Join, turn: usize, now: Instant) {
        if turn != self.turn {
            self.turn = turn;
            self.ended.clear();
            self.first.clear();
            self.last.clear();
        }
        let standing: Vec<(Key, String)> = join.entries().map(|entry| (entry.key.clone(), entry.label.clone())).collect();
        for (key, label) in std::mem::take(&mut self.last) {
            if standing.iter().any(|(now_key, _)| *now_key == key) {
                continue;
            }
            let first = self.first.remove(&key);
            if key.keeps() {
                let secs = first.map_or(0, |first| now.saturating_duration_since(first).as_secs());
                // A thing that is told again under its number is one entry, and one that ended is kept once.
                self.ended.retain(|ended| ended.key != key);
                self.ended.push(Ended { key, label, secs });
            }
        }
        if self.ended.len() > KEPT {
            let drop = self.ended.len() - KEPT;
            self.ended.drain(..drop);
        }
        for (key, _) in &standing {
            self.first.entry(key.clone()).or_insert(now);
            self.ended.retain(|ended| ended.key != *key);
        }
        self.last = standing;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{Ask, Shape};

    fn ask(id: u64, what: AskKind, call: Option<&str>) -> Ask {
        Ask { id, what, title: format!("Allow {id}?"), details: Vec::new(), offers: vec!["Allow".into(), "Reject".into()], shape: Shape { call: call.map(str::to_string), ..Shape::default() }, answer: None }
    }

    fn call(id: &str, open: bool, command: bool) -> Call {
        Call { id: id.into(), label: format!("run {id}"), open, command }
    }

    fn helper(id: &str, parent: Option<&str>, status: AgentStatus) -> Subagent {
        Subagent { id: id.into(), description: format!("look into {id}"), status, parent_call: parent.map(str::to_string), ..Subagent::default() }
    }

    fn task(id: &str, wakes_nobody: bool) -> Subagent {
        Subagent {
            id: id.into(),
            description: format!("watch {id}"),
            status: AgentStatus::Running,
            detached: true,
            task_type: Some("shell".into()),
            wakes_nobody,
            ..Subagent::default()
        }
    }

    fn given<'a>(asked: Option<&'a Ask>, calls: &'a [Call], roster: &'a [Subagent], programs: usize) -> Given<'a> {
        Given { asked, calls, roster, programs }
    }

    fn keys(join: &Join) -> Vec<Key> {
        join.entries().map(|entry| entry.key.clone()).collect()
    }

    #[test]
    fn nothing_going_on_is_nothing() {
        let join = join(&given(None, &[], &[], 0), &|_| true);
        assert!(join.is_empty() && !join.has_lines());
    }

    #[test]
    fn an_approval_and_the_command_it_is_about_are_one_entry() {
        let asked = ask(7, AskKind::Permission, Some("c1"));
        let calls = [call("c1", true, true)];
        let join = join(&given(Some(&asked), &calls, &[], 0), &|_| true);
        assert_eq!(keys(&join), vec![Key::Ask(7)], "{join:?}");
        let entry = &join.holds[0];
        assert_eq!((entry.label.as_str(), entry.why, entry.go.clone()), ("run c1", Some(Why::Answer(AskKind::Permission)), Some(Go::Question)));
    }

    #[test]
    fn a_question_alone_is_left_to_its_card_and_with_anything_beside_it_it_is_listed() {
        let asked = ask(7, AskKind::Permission, Some("c1"));
        let calls = [call("c1", true, true)];
        let alone = join(&given(Some(&asked), &calls, &[], 0), &|_| true);
        assert!(alone.only_asks(), "{alone:?}");
        let roster = [helper("h1", None, AgentStatus::Running)];
        let beside = join(&given(Some(&asked), &calls, &roster, 0), &|_| true);
        assert!(!beside.only_asks() && beside.has_lines(), "{beside:?}");
        assert!(!join(&given(None, &calls, &[], 0), &|_| true).only_asks(), "a command that has not been going on for a while is no question");
        assert!(!join(&given(None, &[], &[], 0), &|_| true).only_asks());
    }

    #[test]
    fn a_question_that_is_about_no_call_is_listed_by_its_own_title() {
        let asked = ask(3, AskKind::Question, None);
        let join = join(&given(Some(&asked), &[], &[], 0), &|_| true);
        assert_eq!(join.holds[0].label, "Allow 3?");
        assert_eq!(join.holds[0].why, Some(Why::Answer(AskKind::Question)));
    }

    #[test]
    fn a_helper_whose_call_is_open_holds_the_turn_and_goes_to_the_row_of_the_call() {
        let calls = [call("task-1", true, false)];
        let roster = [helper("h1", Some("task-1"), AgentStatus::Running)];
        let join = join(&given(None, &calls, &roster, 0), &|_| true);
        assert_eq!(keys(&join), vec![Key::Helper("h1".into())]);
        assert_eq!((join.holds[0].why, join.holds[0].go.clone()), (Some(Why::Call), Some(Go::Call("task-1".into()))));
        assert!(join.unknown.is_empty());
    }

    #[test]
    fn the_call_that_began_a_helper_is_not_listed_again_as_a_command() {
        let calls = [call("task-1", true, true)];
        let roster = [helper("h1", Some("task-1"), AgentStatus::Running)];
        let join = join(&given(None, &calls, &roster, 0), &|_| true);
        assert_eq!(keys(&join), vec![Key::Helper("h1".into())], "one entry for the helper and its call: {join:?}");
    }

    #[test]
    fn a_helper_that_is_not_known_to_be_held_is_listed_and_not_claimed() {
        // Its call is not open any more (or is not known) and it was not said to run apart.
        let calls = [call("task-1", false, false)];
        let roster = [helper("h1", Some("task-1"), AgentStatus::Running), helper("h2", None, AgentStatus::Running)];
        let join = join(&given(None, &calls, &roster, 0), &|_| true);
        assert!(join.holds.is_empty(), "{join:?}");
        assert_eq!(join.unknown.len(), 2);
        assert!(join.unknown.iter().all(|entry| entry.role == Role::Unknown && entry.why.is_none()));
        assert_eq!(join.unknown[0].go, Some(Go::Call("task-1".into())));
        assert_eq!(join.unknown[1].go, None);
        assert!(!join.has_lines(), "nothing is known to be waited for, and the line does not guess");
        // Beside something that is, they are listed under it.
        let calls = [call("task-1", false, false), call("c9", true, true)];
        let both = super::join(&given(None, &calls, &roster, 0), &|_| true);
        assert!(both.has_lines() && both.unknown.len() == 2, "{both:?}");
    }

    #[test]
    fn a_task_that_will_wake_the_agent_holds_and_one_that_wakes_nobody_only_runs() {
        let roster = [task("t1", false), task("t2", true)];
        let join = join(&given(None, &[], &roster, 0), &|_| true);
        assert_eq!(keys(&join), vec![Key::Task("t1".into())]);
        assert_eq!(join.holds[0].why, Some(Why::Wakes));
        assert_eq!(join.alone, 1);
        // A task has no row in the Thread: what it goes to is the list of what the agent left running, where its Log and its Stop are.
        assert_eq!(join.holds[0].go, Some(Go::Tray));
    }

    #[test]
    fn a_helper_told_to_run_apart_holds_only_when_it_wakes_the_agent() {
        let mut waking = helper("h1", Some("c"), AgentStatus::Running);
        waking.detached = true;
        let mut quiet = helper("h2", Some("c"), AgentStatus::Running);
        quiet.detached = true;
        quiet.wakes_nobody = true;
        let join = join(&given(None, &[], &[waking, quiet], 0), &|_| true);
        assert_eq!(keys(&join), vec![Key::Helper("h1".into())]);
        assert_eq!(join.holds[0].why, Some(Why::Wakes));
        assert_eq!(join.alone, 1);
    }

    #[test]
    fn helpers_and_tasks_that_are_over_are_not_listed() {
        let roster = [
            helper("h1", None, AgentStatus::Completed),
            helper("h2", None, AgentStatus::Failed),
            helper("h3", None, AgentStatus::Aborted),
            Subagent { status: AgentStatus::Completed, ..task("t1", false) },
        ];
        assert!(join(&given(None, &[], &roster, 0), &|_| true).is_empty());
    }

    #[test]
    fn a_turn_of_its_own_in_the_roster_is_no_task_and_no_hold() {
        let own = Subagent { task_type: Some("turn".into()), ..task("o1", false) };
        assert!(join(&given(None, &[], &[own], 0), &|_| true).is_empty());
    }

    #[test]
    fn a_roster_told_again_lists_each_helper_once() {
        let roster = [helper("h1", None, AgentStatus::Running), helper("h1", None, AgentStatus::Running), task("t1", false), task("t1", false)];
        let join = join(&given(None, &[], &roster, 0), &|_| true);
        assert_eq!(join.entries().count(), 2, "{join:?}");
    }

    #[test]
    fn a_command_is_listed_once_it_has_gone_on_for_a_while_and_not_before() {
        let calls = [call("c1", true, true), call("c2", true, false), call("c3", false, true)];
        let before = join(&given(None, &calls, &[], 0), &|_| false);
        assert!(before.is_empty());
        let after = join(&given(None, &calls, &[], 0), &|_| true);
        // A read that is open is no command, and a command that is over is no hold.
        assert_eq!(keys(&after), vec![Key::Call("c1".into())]);
        assert_eq!(after.holds[0].go, Some(Go::Call("c1".into())));
    }

    #[test]
    fn programs_that_only_run_are_counted_and_are_no_line() {
        let join = join(&given(None, &[], &[], 3), &|_| true);
        assert_eq!((join.alone, join.has_lines(), join.is_empty()), (3, false, false));
    }

    #[test]
    fn a_helper_says_the_step_it_is_at_before_what_it_means_to_do_and_before_its_tool() {
        use crate::acp::plan::Glance;
        let mut row = helper("h1", Some("c"), AgentStatus::Running);
        row.glance = Some(Glance { tool: Some("read".into()), intent: Some("Check the loader".into()), stage: Some("Reading the loaders".into()), ..Glance::default() });
        assert_eq!(helper_doing(&row).as_deref(), Some("Reading the loaders"));
        row.glance = Some(Glance { tool: Some("read".into()), intent: Some("Check the loader".into()), ..Glance::default() });
        assert_eq!(helper_doing(&row).as_deref(), Some("Check the loader"));
        row.glance = Some(Glance { tool: Some("read".into()), ..Glance::default() });
        assert_eq!(helper_doing(&row).as_deref(), Some("read"));
        row.glance = None;
        assert_eq!(helper_doing(&row), None, "it says nothing that it did not say");
    }

    fn entry(key: Key, label: &str) -> Entry {
        Entry { key, role: Role::Holds, why: Some(Why::Call), label: label.into(), doing: None, go: None }
    }

    fn standing(entries: Vec<Entry>) -> Join {
        Join { holds: entries, ..Join::default() }
    }

    #[test]
    fn what_goes_is_kept_once_for_the_turn_with_how_long_it_stood() {
        let mut seen = Seen::default();
        let base = Instant::now();
        let both = standing(vec![entry(Key::Helper("a".into()), "a"), entry(Key::Helper("b".into()), "b")]);
        seen.note(&both, 1, base);
        // The same list told again changes nothing.
        seen.note(&both, 1, base + Duration::from_secs(1));
        assert!(seen.ended().is_empty());
        seen.note(&standing(vec![entry(Key::Helper("b".into()), "b")]), 1, base + Duration::from_secs(30));
        assert_eq!(seen.ended().len(), 1);
        assert_eq!((seen.ended()[0].label.as_str(), seen.ended()[0].secs), ("a", 30));
        // Told again as over, once more: not kept twice.
        seen.note(&standing(vec![entry(Key::Helper("b".into()), "b")]), 1, base + Duration::from_secs(31));
        assert_eq!(seen.ended().len(), 1);
        seen.note(&Join::default(), 1, base + Duration::from_secs(40));
        assert_eq!(seen.ended().iter().map(|ended| ended.label.as_str()).collect::<Vec<_>>(), vec!["a", "b"]);
    }

    #[test]
    fn an_entry_that_comes_back_under_its_number_is_standing_and_no_longer_kept_as_gone() {
        let mut seen = Seen::default();
        let base = Instant::now();
        let one = standing(vec![entry(Key::Helper("a".into()), "a")]);
        seen.note(&one, 1, base);
        seen.note(&Join::default(), 1, base + Duration::from_secs(2));
        assert_eq!(seen.ended().len(), 1);
        seen.note(&one, 1, base + Duration::from_secs(3));
        assert!(seen.ended().is_empty(), "it stands again");
    }

    #[test]
    fn a_new_turn_starts_the_record_again() {
        let mut seen = Seen::default();
        let base = Instant::now();
        seen.note(&standing(vec![entry(Key::Task("t".into()), "t")]), 1, base);
        seen.note(&Join::default(), 1, base + Duration::from_secs(1));
        assert_eq!(seen.ended().len(), 1);
        seen.note(&Join::default(), 2, base + Duration::from_secs(2));
        assert!(seen.ended().is_empty());
    }

    #[test]
    fn the_record_is_kept_short() {
        let mut seen = Seen::default();
        let base = Instant::now();
        for n in 0..40 {
            seen.note(&standing(vec![entry(Key::Task(format!("t{n}")), "t")]), 1, base + Duration::from_secs(n));
        }
        seen.note(&Join::default(), 1, base + Duration::from_secs(100));
        assert_eq!(seen.ended().len(), KEPT);
        assert_eq!(seen.ended().last().map(|ended| ended.key.clone()), Some(Key::Task("t39".into())));
    }

    /// Whose turn: the first session of the agent, at its `sent`th message.
    fn turn(sent: usize) -> TurnId {
        TurnId { session: Some("s1".into()), who: "Claude".into(), sent }
    }

    #[test]
    fn a_command_is_old_enough_after_the_pause_counted_from_when_it_was_first_seen() {
        let mut seen = Seen::default();
        let base = Instant::now();
        seen.note_open(["c1"].into_iter(), base, &turn(1));
        assert!(!seen.old_enough("c1", base + Duration::from_secs(4), LONG_CALL));
        // Seen again later, it is the same command and keeps its first time.
        seen.note_open(["c1"].into_iter(), base + Duration::from_secs(4), &turn(1));
        assert!(seen.old_enough("c1", base + Duration::from_secs(5), LONG_CALL));
        // One that is over is forgotten, and the same number that comes again starts from nothing.
        seen.note_open(std::iter::empty(), base + Duration::from_secs(6), &turn(1));
        seen.note_open(["c1"].into_iter(), base + Duration::from_secs(7), &turn(1));
        assert!(!seen.old_enough("c1", base + Duration::from_secs(8), LONG_CALL));
    }

    /// The Thread is told again from its start at `at`, a long one in parts: in a frame between two parts nothing is open, and then the command is told open again with the turn.
    fn told_again_in_parts(seen: &mut Seen, at: Instant, of: &TurnId, back: &[&str]) {
        seen.told_again(at);
        seen.note_open(std::iter::empty(), at, &TurnId::default());
        seen.note_open(std::iter::empty(), at + Duration::from_millis(40), &TurnId::default());
        seen.note_open(back.iter().copied(), at + Duration::from_millis(80), of);
    }

    #[test]
    fn a_command_that_is_told_open_again_with_its_turn_keeps_the_time_it_was_first_seen() {
        let mut seen = Seen::default();
        let base = Instant::now();
        seen.note_open(["c1"].into_iter(), base, &turn(1));
        // Seen for eight seconds when the Thread is told again, and told open at once: it is listed in the frame that has it, and not five seconds after.
        let at = base + Duration::from_secs(8);
        told_again_in_parts(&mut seen, at, &turn(1), &["c1"]);
        assert!(seen.old_enough("c1", at + Duration::from_millis(80), LONG_CALL), "the eight seconds that it was seen for count");
        // And it is the time of the first sight and no other: seen for two seconds, it is not listed yet when it comes back, and is when the pause of its first sight has gone.
        let mut seen = Seen::default();
        seen.note_open(["c1"].into_iter(), base, &turn(1));
        let at = base + Duration::from_secs(2);
        told_again_in_parts(&mut seen, at, &turn(1), &["c1"]);
        assert!(!seen.old_enough("c1", base + Duration::from_millis(4900), LONG_CALL), "the pause is the pause");
        assert!(seen.old_enough("c1", base + Duration::from_secs(5), LONG_CALL), "and counts from the first sight, and not from the telling");
    }

    #[test]
    fn a_command_that_was_not_seen_before_the_telling_is_counted_from_when_it_is_seen() {
        let mut seen = Seen::default();
        let base = Instant::now();
        // The first telling of a window: nothing was seen, so nothing is kept and no time is made up.
        told_again_in_parts(&mut seen, base, &turn(1), &["c1"]);
        assert!(!seen.old_enough("c1", base + Duration::from_secs(4), LONG_CALL));
        assert!(seen.old_enough("c1", base + Duration::from_millis(5080), LONG_CALL), "five seconds from the frame that had it");
        // A command that begins after the telling is counted from its own first sight as well.
        seen.note_open(["c1", "c2"].into_iter(), base + Duration::from_secs(10), &turn(1));
        assert!(seen.old_enough("c1", base + Duration::from_secs(11), LONG_CALL));
        assert!(!seen.old_enough("c2", base + Duration::from_secs(11), LONG_CALL));
    }

    #[test]
    fn a_command_of_another_turn_session_or_agent_is_not_given_the_time_of_the_one_that_was_seen() {
        let base = Instant::now();
        let at = base + Duration::from_secs(8);
        let other = [
            ("another message of the person", turn(2)),
            ("another session", TurnId { session: Some("s2".into()), ..turn(1) }),
            ("no session", TurnId { session: None, ..turn(1) }),
            ("another agent", TurnId { who: "Codex".into(), ..turn(1) }),
        ];
        for (why, of) in other {
            let mut seen = Seen::default();
            seen.note_open(["c1"].into_iter(), base, &turn(1));
            // The same call id, told open after the telling, is another command: it is counted from its own sight.
            told_again_in_parts(&mut seen, at, &of, &["c1"]);
            assert!(!seen.old_enough("c1", at + Duration::from_millis(80), LONG_CALL), "{why}: the earlier time was given to another command");
            assert!(seen.old_enough("c1", at + Duration::from_millis(5080), LONG_CALL), "{why}: its own pause goes");
        }
    }

    #[test]
    fn a_command_that_is_not_told_open_again_is_not_listed_and_what_was_kept_of_it_goes_after_a_while() {
        let mut seen = Seen::default();
        let base = Instant::now();
        seen.note_open(["c1"].into_iter(), base, &turn(1));
        let at = base + Duration::from_secs(8);
        // It ended while the link was away (or failed): the telling does not have it open.
        told_again_in_parts(&mut seen, at, &turn(1), &[]);
        assert!(!seen.old_enough("c1", at + Duration::from_secs(1), LONG_CALL), "a command that is not open is not old enough for anything");
        // Long after, the same call id is told open in the same turn (a call that is told again under its number): it is counted from now, and not from what was kept.
        let late = at + CARRIED_FOR + Duration::from_secs(1);
        seen.note_open(["c1"].into_iter(), late, &turn(1));
        assert!(!seen.old_enough("c1", late + Duration::from_secs(1), LONG_CALL), "what was kept is let go after a while");
        assert!(seen.old_enough("c1", late + LONG_CALL, LONG_CALL));
    }

    #[test]
    fn a_second_telling_before_the_first_is_over_keeps_what_the_first_kept() {
        let mut seen = Seen::default();
        let base = Instant::now();
        seen.note_open(["c1", "c2"].into_iter(), base, &turn(1));
        let first = base + Duration::from_secs(8);
        seen.told_again(first);
        seen.note_open(std::iter::empty(), first, &TurnId::default());
        // The link breaks again half-way, and the Thread is told again from its start: nothing was open, and what was kept is kept.
        let second = first + Duration::from_secs(1);
        seen.told_again(second);
        seen.note_open(std::iter::empty(), second, &TurnId::default());
        seen.note_open(["c1"].into_iter(), second + Duration::from_millis(50), &turn(1));
        assert!(seen.old_enough("c1", second + Duration::from_millis(50), LONG_CALL), "the first command comes back with its time");
        // The other one is still waited for, for the turn it was in, and it comes back as late as the telling is.
        seen.note_open(["c1", "c2"].into_iter(), second + Duration::from_millis(90), &turn(1));
        assert!(seen.old_enough("c2", second + Duration::from_millis(90), LONG_CALL), "the second command comes back with its time too");
    }

    #[test]
    fn a_telling_that_is_told_while_commands_are_open_puts_them_with_what_an_earlier_telling_kept_with_the_earlier_time() {
        let mut seen = Seen::default();
        let base = Instant::now();
        seen.note_open(["c1", "c2"].into_iter(), base, &turn(1));
        let first = base + Duration::from_secs(8);
        seen.told_again(first);
        // Only c1 came back before the link broke again, and c2 is still waited for.
        seen.note_open(["c1"].into_iter(), first + Duration::from_millis(30), &turn(1));
        let second = first + Duration::from_secs(1);
        seen.told_again(second);
        seen.note_open(["c2"].into_iter(), second + Duration::from_millis(30), &turn(1));
        let after = second + Duration::from_millis(30);
        assert!(seen.old_enough("c2", after, LONG_CALL), "c2 has its first time: it was kept through both tellings");
        assert!(!seen.old_enough("c1", after, LONG_CALL), "c1 is not open in the last telling, so nothing of it is old enough");
    }

    #[test]
    fn a_command_that_ends_after_the_telling_is_forgotten_and_the_same_id_that_comes_again_starts_from_nothing() {
        let mut seen = Seen::default();
        let base = Instant::now();
        seen.note_open(["c1"].into_iter(), base, &turn(1));
        let at = base + Duration::from_secs(8);
        told_again_in_parts(&mut seen, at, &turn(1), &["c1"]);
        assert!(seen.old_enough("c1", at + Duration::from_millis(80), LONG_CALL));
        // It ends (the late end of a command that was listed), and the same id comes again in the same turn: nothing of the earlier one is left.
        seen.note_open(std::iter::empty(), at + Duration::from_secs(1), &turn(1));
        seen.note_open(["c1"].into_iter(), at + Duration::from_secs(2), &turn(1));
        assert!(!seen.old_enough("c1", at + Duration::from_secs(3), LONG_CALL));
    }
}
